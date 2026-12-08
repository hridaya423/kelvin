// Port of KiCad 10.0.8 eeschema/tools/sch_selection_tool.cpp (SCH_SELECTION_TOOL::autostartEvent) with IsPointClickableAnchor of eeschema/sch_line.h, sch_label.h, sch_sheet_pin.h, sch_pin.h and sch_symbol.cpp: a click on a dangling end starts the wire, bus or line tool.

use kelvin_engine::geom::trigo::is_point_on_segment;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::connectivity::connection::is_bus_label;
use kelvin_engine::sch::items::LineLayer;
use kelvin_engine::sch::label::LabelKind;
use kelvin_engine::sch::screen::SchItem;
use kelvin_render::sch::{symbol_pins, transform_coordinate};
use rune::{Cursor, CursorImage, Mods};

use super::sheet_draw::{self, Kind};
use super::super::{State, View};

pub fn kind_at(s: &State, point: [f32; 2], id: Kiid) -> Option<(Kind, kelvin_engine::geom::V2)> {
    if s.ui.view != View::Schematic || !s.ui.eeschema.drawing_auto_start_wires {
        return None;
    }
    let engine = s.engine.as_ref()?;
    let schematic = engine.design().schematic.as_ref()?;
    let sheets = s.sheets.as_ref()?;
    let (pos, _) = sheet_draw::snap(s, Kind::Wire, point, Mods::default());
    let dangling = sheets.dangling_at(engine.revision(), schematic);
    let screen = sheets.screen(schematic);
    let labelled = |text: &str| if is_bus_label(text) { Kind::Bus } else { Kind::Wire };
    let kind = screen.items.iter().find_map(|item| match item {
        SchItem::Line(line) if line.uuid == id => {
            let (start, end) = dangling.line_ends(id);
            ((line.start == pos && start) || (line.end == pos && end)).then_some(match line.layer {
                LineLayer::Bus => Kind::Bus,
                LineLayer::Wire => Kind::Wire,
                LineLayer::Notes => Kind::Line,
            })
        }
        SchItem::BusEntry(entry) if entry.uuid == id => {
            let ends = [entry.position, entry.position + entry.size];
            let lines = screen.items.iter().filter_map(|other| if let SchItem::Line(line) = other { Some(line) } else { None });
            let wire = ends.map(|end| lines.clone().any(|line| line.layer == LineLayer::Wire && (line.start == end || line.end == end)));
            let bus = ends.map(|end| lines.clone().any(|line| line.layer == LineLayer::Bus && is_point_on_segment(line.start, line.end, end)));
            let dangling = if (wire[0] && bus[1]) || (wire[1] && bus[0]) {
                [false, false]
            } else if wire[0] || bus[0] {
                [false, true]
            } else if wire[1] || bus[1] {
                [true, false]
            } else {
                [true, true]
            };
            let clickable = (ends[0] == pos && dangling[0]) || (ends[1] == pos && dangling[1]);
            clickable.then_some(if bus[0] || bus[1] { Kind::Wire } else { Kind::Bus })
        }
        SchItem::Label(label) if label.uuid == id && matches!(label.kind, LabelKind::Local | LabelKind::Global | LabelKind::Hierarchical) => {
            (dangling.is_label_dangling(id) && label.text.pos == pos).then(|| labelled(&label.text.text))
        }
        SchItem::Sheet(sheet) => sheet.pins.iter().find(|pin| pin.uuid == id).and_then(|pin| (dangling.is_label_dangling(id) && pin.text.pos == pos).then(|| labelled(&pin.text.text))),
        SchItem::Symbol(symbol) if symbol.uuid == id => {
            let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
            symbol_pins(symbol, lib)
                .find(|(index, pin)| {
                    let at = transform_coordinate(&symbol.transform, pin.position) + symbol.position;
                    at == pos && dangling.is_pin_dangling(id, *index) && (pin.visible || s.ui.eeschema.appearance_show_hidden_pins)
                })
                .map(|_| Kind::Wire)
        }
        _ => None,
    })?;
    Some((kind, pos))
}

pub fn hover(s: &State, point: [f32; 2]) -> Option<Kind> {
    if s.ui.view != View::Schematic || !s.ui.eeschema.drawing_auto_start_wires || s.tools.select.lasso.is_some() {
        return None;
    }
    let at = super::world(s, point);
    let picked = super::editor(s).point(s, at, super::select::ACCURACY_PIXELS * super::per_point(s), super::select::Modifiers::default());
    match picked.kept.as_slice() {
        [only] => kind_at(s, point, only.id).map(|(kind, _)| kind),
        _ => None,
    }
}

const WIRE_CURSOR: CursorImage = CursorImage::png(include_bytes!("../../../assets/cursors/wire.png"), [16.0, 16.0]);
const BUS_CURSOR: CursorImage = CursorImage::png(include_bytes!("../../../assets/cursors/bus.png"), [16.0, 16.0]);
const LINE_CURSOR: CursorImage = CursorImage::png(include_bytes!("../../../assets/cursors/line.png"), [16.0, 16.0]);

pub fn cursor(s: &State) -> Cursor {
    if super::edit::warns(s) {
        return Cursor::NotAllowed;
    }
    if s.tools.select.busy(s.ui.now) {
        return Cursor::Progress;
    }
    match s.tools.select.autostart {
        Some(Kind::Wire) => Cursor::Image(WIRE_CURSOR),
        Some(Kind::Bus) => Cursor::Image(BUS_CURSOR),
        Some(Kind::Line) => Cursor::Image(LINE_CURSOR),
        _ => Cursor::Default,
    }
}

pub fn start(s: &mut State, point: [f32; 2], id: Kiid) -> bool {
    let Some((kind, at)) = kind_at(s, point, id) else { return false };
    let on_line = s.sheets.as_ref().zip(s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref())).is_some_and(|(sheets, schematic)| sheets.screen(schematic).items.iter().any(|item| matches!(item, SchItem::Line(line) if line.uuid == id)));
    if on_line {
        sheet_draw::start_at_line(s, kind, at, id);
    } else {
        sheet_draw::start_at(s, kind, at, true);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use kelvin_render::sch::{Dangling, SheetContext};
    use kelvin_engine::geom::V2;
    use crate::shell::SHEET;
    use crate::shell::tools::{Active, select, screen};

    fn pic_path() -> &'static str {
        crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
    }

    fn dangling_wire_end(s: &State) -> Option<(Kiid, kelvin_engine::geom::V2)> {
        let design = s.engine.as_ref()?.design();
        let schematic = design.schematic.as_ref()?;
        let sheets = s.sheets.as_ref()?;
        let dangling = Dangling::compute(&SheetContext::new(schematic, sheets.current, &sheets.settings.text_vars));
        sheets.screen(schematic).items.iter().rev().find_map(|item| match item {
            SchItem::Line(line) if line.layer == LineLayer::Wire => {
                let (start, end) = dangling.line_ends(line.uuid);
                if start { Some((line.uuid, line.start)) } else if end { Some((line.uuid, line.end)) } else { None }
            }
            _ => None,
        })
    }

    #[test]
    fn the_dangling_ends_of_a_sheet_are_computed_once_per_revision_and_sheet() {
        let path = std::path::Path::new(pic_path());
        let mut s = State::blank();
        s.open_for_test(path);
        let revision = s.engine.as_ref().unwrap().revision();
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let sheets = s.sheets.as_ref().unwrap();
        let first = sheets.dangling_at(revision, schematic);
        assert!(std::sync::Arc::ptr_eq(&first, &sheets.dangling_at(revision, schematic)), "the second hover reuses the first pass");
        assert!(!std::sync::Arc::ptr_eq(&first, &sheets.dangling_at(revision + 1, schematic)), "an edit asks again");
    }

    #[test]
    fn a_click_on_a_dangling_wire_end_starts_the_wire_tool_for_one_wire_unless_the_option_is_off() {
        let path = std::path::Path::new(pic_path());
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s.canvases[SHEET].set_viewport([1200.0, 800.0]);
        s.fit(View::Schematic, false);
        let document = crate::shell::palette::form::sheet_of(&s).0.expect("the sheet has a document");
        s.engine_call(kelvin_engine::core::Call { command: "wire.add".into(), args: serde_json::json!({ "document": document, "points": [[38_100_000, 25_400_000], [63_500_000, 25_400_000]] }) });
        let (id, end) = dangling_wire_end(&s).expect("the new wire has a dangling end");
        s.canvases[SHEET].jump_to(([f64::from(end.x), f64::from(end.y)], 0.0004));
        let point = screen(&s, end);
        select::select_point(&mut s, point, select::Modifiers::default());
        let Some(Active::SheetDraw(draw)) = &s.tools.active else { panic!("the click starts a tool") };
        assert_eq!(draw.kind(), Kind::Wire);
        s.tools.active = None;
        s.ui.eeschema.drawing_auto_start_wires = false;
        select::select_point(&mut s, point, select::Modifiers::default());
        assert!(s.tools.active.is_none() && s.selected.contains(&id), "with the option off the click selects the wire");
    }

    fn state_over_a_new_dangling_wire() -> (State, V2) {
        let path = std::path::Path::new(pic_path());
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s.canvases[SHEET].set_viewport([1200.0, 800.0]);
        s.fit(View::Schematic, false);
        let document = crate::shell::palette::form::sheet_of(&s).0.expect("the sheet has a document");
        s.engine_call(kelvin_engine::core::Call { command: "wire.add".into(), args: serde_json::json!({ "document": document, "points": [[38_100_000, 25_400_000], [63_500_000, 25_400_000]] }) });
        let (_, end) = dangling_wire_end(&s).expect("the new wire has a dangling end");
        s.canvases[SHEET].jump_to(([f64::from(end.x), f64::from(end.y)], 0.0004));
        (s, end)
    }

    #[test]
    fn the_pointer_over_a_dangling_wire_end_sets_the_wire_cursor_kind_and_away_from_it_clears_it() {
        let (mut s, end) = state_over_a_new_dangling_wire();
        let point = screen(&s, end);
        select::moved(&mut s, point);
        assert_eq!(s.tools.select.autostart, Some(Kind::Wire));
        assert!(matches!(cursor(&s), Cursor::Image(_)));
        select::moved(&mut s, [point[0] + 200.0, point[1] + 200.0]);
        assert_eq!(s.tools.select.autostart, None);
        assert!(matches!(cursor(&s), Cursor::Default));
        s.ui.eeschema.drawing_auto_start_wires = false;
        select::moved(&mut s, point);
        assert_eq!(s.tools.select.autostart, None, "the option off keeps the plain crosshair");
    }

    #[test]
    #[ignore = "judge the window cursor by eye: run kelvin-app on a project, move the pointer over the dangling end of a wire, a bus and a graphic line: the crosshair shows a green bar, a blue bar and a dashed grey bar; the state is checked here"]
    fn interactive_the_window_cursor_over_a_dangling_end_is_the_wire_cursor_of_the_tool() {
        let (mut s, end) = state_over_a_new_dangling_wire();
        let point = screen(&s, end);
        select::moved(&mut s, point);
        assert_eq!(s.tools.select.autostart, Some(Kind::Wire));
        println!("the stage asks the window for the wire cursor image at {point:?}");
    }

    #[test]
    fn a_click_on_a_dangling_bus_entry_end_starts_a_bus_and_a_wire_when_the_other_end_sits_on_a_bus() {
        let path = std::path::Path::new(pic_path());
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s.canvases[SHEET].set_viewport([1200.0, 800.0]);
        s.fit(View::Schematic, false);
        let document = crate::shell::palette::form::sheet_of(&s).0.expect("the sheet has a document");
        s.engine_call(kelvin_engine::core::Call { command: "bus_entry.add".into(), args: serde_json::json!({ "document": document, "at": [38_100_000, 25_400_000], "direction": "down_right" }) });
        let entry = {
            let design = s.engine.as_ref().unwrap().design();
            let sheets = s.sheets.as_ref().unwrap();
            sheets.screen(design.schematic.as_ref().unwrap()).items.iter().find_map(|item| match item {
                SchItem::BusEntry(entry) => Some(entry.clone()),
                _ => None,
            })
        }
        .expect("the entry is placed");
        let entry_at = entry.position;
        let far = entry.position + entry.size;
        s.canvases[SHEET].jump_to(([f64::from(far.x), f64::from(far.y)], 0.0004));
        let (kind, at) = kind_at(&s, screen(&s, far), entry.uuid).expect("a free end starts a tool");
        assert_eq!((kind, at), (Kind::Bus, far), "an entry that touches no bus starts a bus");
        s.engine_call(kelvin_engine::core::Call { command: "bus.add".into(), args: serde_json::json!({ "document": document, "points": [[(entry_at.x - 50_000) * 100, entry_at.y * 100], [(entry_at.x + 50_000) * 100, entry_at.y * 100]] }) });
        let (kind, at) = kind_at(&s, screen(&s, far), entry.uuid).expect("the free end still starts a tool");
        assert_eq!((kind, at), (Kind::Wire, far), "an entry whose other end is on a bus starts a wire");
        assert!(kind_at(&s, screen(&s, entry_at), entry.uuid).is_none(), "the end on the bus is not a start point");
    }

    #[test]
    fn the_finish_action_runs_only_while_a_drawing_tool_has_a_point_and_it_ends_the_wire() {
        use crate::shell::keymap::Action;
        use crate::shell::palette::{Target, disabled};
        let path = std::path::Path::new(pic_path());
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        assert!(disabled(&s, &Target::Command(Action::FinishInteractive)).is_some(), "no tool: Finish has nothing to end");
        sheet_draw::start_at(&mut s, Kind::Wire, kelvin_engine::geom::V2::new(38_100_000, 25_400_000), false);
        assert!(super::super::finishing_tool(&s) && disabled(&s, &Target::Command(Action::FinishInteractive)).is_none());
        s.run(Action::FinishInteractive);
        assert!(!super::super::finishing_tool(&s), "Finish ends the point list of the wire");
    }
}
