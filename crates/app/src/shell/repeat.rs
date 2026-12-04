// Port of KiCad 10.0.8 eeschema/sch_edit_frame.cpp (SCH_EDIT_FRAME::SaveCopyForRepeatItem) and eeschema/tools/sch_edit_tool.cpp (SCH_EDIT_TOOL::RepeatDrawItem).

use kelvin_engine::core::{Call, Diff};
use kelvin_engine::kiid::Kiid;
use serde_json::json;

use super::palette::form::sheet_of;
use super::{State, View};

const SAVED_BY: &[&str] = &[
    "symbol.place",
    "symbol.place_unit",
    "label.add",
    "text.add",
    "text_box.add",
    "sheet.add",
    "image.add",
    "bus_entry.add",
    "bus.unfold",
    "wire.add",
    "bus.add",
    "line.add",
    "shape.add",
    "table.add",
    "junction.add",
    "no_connect.add",
    "clipboard.paste",
];

pub fn remember(s: &mut State, calls: &[Call], diff: &Diff) {
    let Some(call) = calls.last().filter(|call| SAVED_BY.contains(&call.command.as_str())) else { return };
    if s.ui.view != View::Schematic || (call.command == "clipboard.paste" && diff.added.len() != 1) {
        return;
    }
    let main = diff.added.iter().find(|change| change.kind != "junction" || call.command == "junction.add").or(diff.added.first());
    if let Some(change) = main
        && let Some(engine) = s.engine.as_mut()
    {
        let _ = engine.apply_appending(&[Call { command: "item.save_repeat".into(), args: json!({ "ids": [change.id] }) }]);
    }
}

pub fn has_items(s: &State) -> bool {
    s.engine.as_ref().is_some_and(|engine| !engine.design().repeat_items.is_empty())
}

pub fn repeat(s: &mut State) {
    if !has_items(s) {
        return;
    }
    let Some(document) = sheet_of(s).0 else { return };
    let settings = &s.ui.eeschema;
    let mils = |value: i32| i64::from(value) * 25_400;
    let args = json!({
        "document": document,
        "dx": mils(settings.drawing_default_repeat_offset_x),
        "dy": mils(settings.drawing_default_repeat_offset_y),
        "increment": settings.drawing_repeat_label_increment,
    });
    match s.engine_apply(Call { command: "item.repeat".into(), args }) {
        Ok(Some(_)) => {
            let copies = s.last_added.iter().copied().collect();
            s.set_selection(copies);
        }
        Ok(None) => {}
        Err(error) => s.toast("Not done", error, false),
    }
}

#[cfg(test)]
mod tests {
    use kelvin_engine::geom::V2;
    use kelvin_engine::sch::screen::SchItem;
    use serde_json::json;

    use super::super::keymap::Action;
    use super::*;
    use crate::shell::palette::form::sheet_of;

    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

    fn schematic() -> Option<State> {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return None;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        Some(s)
    }

    fn labels(s: &State) -> Vec<(String, V2)> {
        let design = s.engine.as_ref().unwrap().design();
        let doc = design.document(&sheet_of(s).0.unwrap()).unwrap();
        design
            .screen(doc)
            .items
            .iter()
            .filter_map(|item| match item {
                SchItem::Label(label) if label.text.text.starts_with("REPEAT") => Some((label.text.text.clone(), label.text.pos)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn repeat_copies_the_last_placed_item_with_the_offset_and_the_next_number_and_the_copy_is_the_next_source() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        s.run(Action::RepeatItem);
        assert!(!has_items(&s), "nothing has been placed");
        s.engine_call(Call { command: "label.add".into(), args: json!({ "document": document, "text": "REPEAT1", "at": [90_000_000, 90_000_000] }) });
        s.run(Action::RepeatItem);
        s.run(Action::RepeatItem);
        let mut found = labels(&s);
        found.sort();
        let (at, step) = (900_000, 25_400);
        assert_eq!(found, [("REPEAT1".to_owned(), V2::new(at, at)), ("REPEAT2".to_owned(), V2::new(at, at + step)), ("REPEAT3".to_owned(), V2::new(at, at + 2 * step))]);
        assert_eq!(s.selected.len(), 1, "the last copy is selected");
    }

    #[test]
    fn the_paste_of_one_item_is_the_next_source_and_the_paste_of_two_is_not() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        s.engine_call(Call { command: "label.add".into(), args: json!({ "document": document, "text": "REPEAT1", "at": [90_000_000, 90_000_000] }) });
        let first = s.last_added.iter().next().copied().unwrap();
        s.engine_call(Call { command: "label.add".into(), args: json!({ "document": document, "text": "REPEAT9", "at": [80_000_000, 80_000_000] }) });
        let second = s.last_added.iter().next().copied().unwrap();
        let copied = |s: &State, ids: &[Kiid]| {
            let ids: Vec<String> = ids.iter().map(Kiid::to_string).collect();
            s.engine.as_ref().unwrap().query("clipboard.copy", &json!({ "ids": ids })).unwrap()["text"].as_str().unwrap().to_owned()
        };
        let one = copied(&s, &[first]);
        let two = copied(&s, &[first, second]);
        assert!(has_items(&s), "the labels placed before are a source");
        let again = crate::shell::open::open(std::path::Path::new(PIC), s.look(), None).unwrap();
        s.install(again);
        s.set_view(View::Schematic);
        assert!(!has_items(&s), "opening a file clears the list");
        let document = sheet_of(&s).0.unwrap();
        s.engine_call(Call { command: "clipboard.paste".into(), args: json!({ "document": document, "text": two, "at": [60_000_000, 60_000_000] }) });
        assert!(!has_items(&s), "a paste of two items is no source");
        s.engine_call(Call { command: "clipboard.paste".into(), args: json!({ "document": document, "text": one, "at": [70_000_000, 70_000_000] }) });
        let saved = &s.engine.as_ref().unwrap().design().repeat_items;
        assert!(matches!(saved.as_slice(), [(SchItem::Label(label), _)] if label.text.text == "REPEAT1"), "a paste of one item is the next source");
    }

    #[test]
    fn the_saved_copy_repeats_after_the_source_is_deleted_and_undo_brings_back_the_list_of_before() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        s.engine_call(Call { command: "label.add".into(), args: json!({ "document": document, "text": "REPEAT1", "at": [90_000_000, 90_000_000] }) });
        let source = s.last_added.iter().next().copied().unwrap();
        s.engine_call(Call { command: "item.delete".into(), args: json!({ "ids": [source.to_string()] }) });
        assert!(labels(&s).is_empty(), "the source is gone");
        s.run(Action::RepeatItem);
        assert_eq!(labels(&s).iter().map(|(text, _)| text.as_str()).collect::<Vec<_>>(), ["REPEAT2"], "the copy of the deleted label repeats");
        s.run(Action::RepeatItem);
        assert_eq!(labels(&s).len(), 2);
        s.engine.as_mut().unwrap().undo();
        let saved = &s.engine.as_ref().unwrap().design().repeat_items;
        assert!(matches!(saved.as_slice(), [(SchItem::Label(label), _)] if label.text.text == "REPEAT2"), "undo of a repeat brings back the saved items of before");
    }
}
