// Port of KiCad 10.0.8 eeschema/tools/sch_selection_tool.cpp (SCH_SELECTION_TOOL::autostartEvent) with IsPointClickableAnchor of eeschema/sch_line.h, sch_label.h, sch_sheet_pin.h, sch_pin.h and sch_symbol.cpp: a click on a dangling end starts the wire, bus or line tool.

use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::connectivity::connection::is_bus_label;
use kelvin_engine::sch::items::LineLayer;
use kelvin_engine::sch::label::LabelKind;
use kelvin_engine::sch::screen::SchItem;
use kelvin_render::sch::{Dangling, SheetContext, symbol_pins, transform_coordinate};
use rune::Mods;

use super::sheet_draw::{self, Kind};
use super::super::{State, View};

pub fn kind_at(s: &State, point: [f32; 2], id: Kiid) -> Option<(Kind, kelvin_engine::geom::V2)> {
    if s.ui.view != View::Schematic || !s.ui.eeschema.drawing_auto_start_wires {
        return None;
    }
    let design = s.engine.as_ref()?.design();
    let schematic = design.schematic.as_ref()?;
    let sheets = s.sheets.as_ref()?;
    let (pos, _) = sheet_draw::snap(s, Kind::Wire, point, Mods::default());
    let dangling = Dangling::compute(&SheetContext::new(schematic, sheets.current, &sheets.settings.text_vars));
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

pub fn start(s: &mut State, point: [f32; 2], id: Kiid) -> bool {
    let Some((kind, at)) = kind_at(s, point, id) else { return false };
    sheet_draw::start_at(s, kind, at, true);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::SHEET;
    use crate::shell::tools::{Active, select, screen};

    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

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
    fn a_click_on_a_dangling_wire_end_starts_the_wire_tool_for_one_wire_unless_the_option_is_off() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return;
        }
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

    #[test]
    fn the_finish_action_runs_only_while_a_drawing_tool_has_a_point_and_it_ends_the_wire() {
        use crate::shell::keymap::Action;
        use crate::shell::palette::{Target, disabled};
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return;
        }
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
