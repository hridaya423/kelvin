// Port of KiCad 10.0.8 eeschema/sch_edit_frame.cpp (SCH_EDIT_FRAME::SaveCopyForRepeatItem) and eeschema/tools/sch_edit_tool.cpp (SCH_EDIT_TOOL::RepeatDrawItem).

use kelvin_engine::core::{Call, Diff};
use kelvin_engine::kiid::Kiid;
use serde_json::json;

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
    "item.repeat",
];

pub fn remember(s: &mut State, calls: &[Call], diff: &Diff) {
    let Some(call) = calls.last().filter(|call| SAVED_BY.contains(&call.command.as_str())) else { return };
    if s.ui.view != View::Schematic {
        return;
    }
    let main = diff.added.iter().find(|change| change.kind != "junction" || call.command == "junction.add").or(diff.added.first());
    if let Some(id) = main.and_then(|change| Kiid::parse(&change.id)) {
        s.repeat_items = vec![id];
    }
}

pub fn repeat(s: &mut State) {
    if s.repeat_items.is_empty() {
        return;
    }
    let settings = &s.ui.eeschema;
    let mils = |value: i32| i64::from(value) * 25_400;
    let args = json!({
        "ids": s.repeat_items.iter().map(Kiid::to_string).collect::<Vec<_>>(),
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
        Err(error) => {
            s.repeat_items.clear();
            s.toast("Not done", error, false);
        }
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
        let Some(mut s) = schematic() else { return };
        let document = sheet_of(&s).0.unwrap();
        s.run(Action::RepeatItem);
        assert!(s.repeat_items.is_empty(), "nothing has been placed");
        s.engine_call(Call { command: "label.add".into(), args: json!({ "document": document, "text": "REPEAT1", "at": [90_000_000, 90_000_000] }) });
        s.run(Action::RepeatItem);
        s.run(Action::RepeatItem);
        let mut found = labels(&s);
        found.sort();
        let (at, step) = (900_000, 25_400);
        assert_eq!(found, [("REPEAT1".to_owned(), V2::new(at, at)), ("REPEAT2".to_owned(), V2::new(at, at + step)), ("REPEAT3".to_owned(), V2::new(at, at + 2 * step))]);
        assert_eq!(s.selected.len(), 1, "the last copy is selected");
    }
}
