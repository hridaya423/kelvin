// Port of KiCad 10.0.8 eeschema/tools/symbol_editor_*.cpp.

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;

use super::super::symbol_editor::Part;
use super::super::{State, SYMBOL};
use super::filter::Row;
use super::grid::Anchor;
use super::select::{Area, Candidate, Modifiers, Picked};
use super::{Editor, Moving};

pub struct SymbolEditor;

fn candidate(part: &Part) -> Candidate {
    Candidate { id: part.id, label: part.label.clone(), handles: part.handles.clone() }
}

fn area_of((lo, hi): (V2, V2)) -> f64 {
    f64::from(hi.x - lo.x) * f64::from(hi.y - lo.y)
}

impl Editor for SymbolEditor {
    fn canvas(&self) -> usize {
        SYMBOL
    }

    fn nm_per_iu(&self) -> f64 {
        100.0
    }

    fn filter_rows(&self) -> &'static [Row] {
        &[]
    }

    fn point(&self, s: &State, at: V2, accuracy: f64, mods: Modifiers) -> Picked {
        let editor = &s.symbol_editor;
        let scene = &s.canvases[SYMBOL].scene;
        let mut hits: Vec<(usize, f64)> = Vec::new();
        for (handle, distance) in scene.hit_test(at, accuracy.round() as i32) {
            let Some(&index) = editor.owner.get(&handle) else { continue };
            match hits.iter_mut().find(|hit| hit.0 == index) {
                Some(hit) => hit.1 = hit.1.min(distance),
                None => hits.push((index, distance)),
            }
        }
        if mods.subtractive {
            hits.retain(|&(index, _)| s.selected.contains(&editor.parts[index].id));
        }
        let size = |index: usize| super::super::sheets::box_of(scene, &editor.parts[index].handles).map_or(f64::MAX, area_of);
        hits.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| size(a.0).total_cmp(&size(b.0))));
        let take = if mods.skip_heuristics { hits.len() } else { hits.len().min(1) };
        let (kept, more) = hits.split_at(take);
        Picked { kept: kept.iter().map(|&(i, _)| candidate(&editor.parts[i])).collect(), more: more.iter().map(|&(i, _)| candidate(&editor.parts[i])).collect(), rejected: Vec::new() }
    }

    fn area(&self, s: &State, area: &Area) -> Vec<Kiid> {
        let scene = &s.canvases[SYMBOL].scene;
        s.symbol_editor.parts.iter().filter(|p| super::super::sheets::box_of(scene, &p.handles).is_some_and(|b| area.takes(b))).map(|p| p.id).collect()
    }

    fn anchors(&self, s: &State, lo: V2, hi: V2, keep: &dyn Fn(Kiid) -> bool) -> Vec<Anchor> {
        let inside = |a: &Anchor| a.pos.x >= lo.x && a.pos.x <= hi.x && a.pos.y >= lo.y && a.pos.y <= hi.y;
        s.symbol_editor.parts.iter().filter(|p| keep(p.id)).flat_map(|p| p.anchors.iter().copied()).filter(inside).collect()
    }

    fn grid_origin(&self, _: &State) -> V2 {
        V2::ZERO
    }

    fn mirror(&self, _: &State, p: V2) -> V2 {
        p
    }

    fn moving(&self, s: &State) -> Moving {
        let picked: Vec<&Part> = s.symbol_editor.parts.iter().filter(|p| s.selected.contains(&p.id)).collect();
        Moving { ids: picked.iter().map(|p| p.id).collect(), handles: picked.iter().flat_map(|p| p.handles.iter().copied()).collect(), locked: 0 }
    }
}

#[cfg(test)]
mod tests {
    use kelvin_engine::sch::lib_symbol::{LibItem, PinOrientation};
    use rune::Mods;

    use super::super::symbol_draw::{self as draw, Kind};
    use super::super::select::{self, Modifiers};
    use super::super::{edit, screen};
    use super::*;
    use crate::shell::keymap::Action;
    use crate::shell::symbol_editor::tests::editor;

    fn open_resistor() -> Option<State> {
        let mut s = editor()?;
        s.canvases[SYMBOL].set_viewport([1200.0, 800.0]);
        s.open_library_symbol("Device:R".into(), true);
        Some(s)
    }

    fn labels(s: &State) -> Vec<String> {
        s.symbol_editor.parts.iter().filter(|p| s.selected.contains(&p.id)).map(|p| p.label.clone()).collect()
    }

    fn pin(s: &State, number: &str) -> Option<kelvin_engine::sch::lib_symbol::Pin> {
        let library = s.engine.as_ref()?.design().library_view("Device").ok()?;
        library.symbol("R")?.items.iter().find_map(|item| match item {
            LibItem::Pin(pin) if pin.number == number => Some(pin.clone()),
            _ => None,
        })
    }

    #[test]
    fn a_click_picks_the_item_under_it_and_nothing_clears_the_selection() {
        let Some(mut s) = open_resistor() else { return crate::test_skip::skipped() };
        let on_pin = screen(&s, V2::new(0, -32_000));
        select::select_point(&mut s, on_pin, Modifiers::default());
        assert_eq!(labels(&s), ["Pin 1"]);
        let on_body = screen(&s, V2::new(10_160, 0));
        select::select_point(&mut s, on_body, Modifiers::default());
        assert_eq!(labels(&s), ["Rectangle"]);
        let away = screen(&s, V2::new(90_000, 90_000));
        select::select_point(&mut s, away, Modifiers::default());
        assert!(s.shown_selection().is_empty());
    }

    #[test]
    fn select_node_takes_the_pin_under_the_cursor_and_nothing_else_as_kicad_does_with_its_connected_types() {
        let Some(mut s) = open_resistor() else { return crate::test_skip::skipped() };
        s.ui.pointer = Some(screen(&s, V2::new(0, -32_000)));
        s.run(Action::SelectNode);
        assert_eq!(labels(&s), ["Pin 1"]);
        s.ui.pointer = Some(screen(&s, V2::new(10_160, 0)));
        s.run(Action::SelectNode);
        assert_eq!(labels(&s), ["Pin 1"]);
    }

    #[test]
    fn select_connection_keeps_the_pins_and_shapes_of_the_selection_and_takes_the_item_under_the_cursor_when_nothing_is_selected() {
        let Some(mut s) = open_resistor() else { return crate::test_skip::skipped() };
        s.ui.pointer = Some(screen(&s, V2::new(10_160, 0)));
        s.run(Action::SelectConnection);
        assert_eq!(labels(&s), ["Rectangle"]);
        s.run(Action::SelectAll);
        s.run(Action::SelectConnection);
        let kept = labels(&s);
        assert!(kept.iter().any(|l| l == "Pin 1") && kept.iter().any(|l| l == "Rectangle"));
        assert!(kept.iter().all(|l| l.starts_with("Pin ") || l == "Rectangle"), "{kept:?}");
    }

    #[test]
    fn select_all_takes_every_part_of_the_symbol_and_unselect_all_clears_them() {
        let Some(mut s) = open_resistor() else { return crate::test_skip::skipped() };
        s.run(Action::SelectAll);
        assert_eq!(labels(&s).len(), s.symbol_editor.parts.len());
        assert!(labels(&s).iter().any(|l| l == "Pin 1") && labels(&s).iter().any(|l| l == "Rectangle"));
        s.run(Action::UnselectAll);
        assert!(s.shown_selection().is_empty());
    }

    #[test]
    fn a_move_commits_lib_item_move_and_undo_puts_the_pin_back() {
        let Some(mut s) = open_resistor() else { return crate::test_skip::skipped() };
        let on_pin = screen(&s, V2::new(0, -32_000));
        select::select_point(&mut s, on_pin, Modifiers::default());
        edit::start(&mut s, on_pin, false);
        let target = screen(&s, V2::new(25_400, -32_000));
        edit::moved(&mut s, target, Mods::default());
        edit::commit(&mut s);
        assert_eq!(pin(&s, "1").map(|p| p.position), Some(V2::new(25_400, -38_100)));
        assert!(s.symbol_editor.edited);
        s.history_apply(false).unwrap();
        assert_eq!(pin(&s, "1").map(|p| p.position), Some(V2::new(0, -38_100)));
    }

    #[test]
    fn rotate_and_delete_act_on_the_selection() {
        let Some(mut s) = open_resistor() else { return crate::test_skip::skipped() };
        let on_pin = screen(&s, V2::new(0, -32_000));
        select::select_point(&mut s, on_pin, Modifiers::default());
        let before = pin(&s, "1").map(|p| p.orientation);
        s.run(Action::Rotate);
        assert_ne!(pin(&s, "1").map(|p| p.orientation), before);
        let before = s.symbol_editor.parts.len();
        s.run(Action::Delete);
        assert!(pin(&s, "1").is_none());
        assert_eq!(s.symbol_editor.parts.len(), before - 1);
        assert!(s.shown_selection().is_empty());
    }

    #[test]
    fn drawing_adds_the_item_with_the_next_pin_number_facing_the_body_and_selects_it() {
        let Some(mut s) = open_resistor() else { return crate::test_skip::skipped() };
        draw::commit(&mut s, Kind::Pin, vec![V2::new(-30_480, 0)]);
        assert_eq!(labels(&s), ["Pin 3"]);
        let placed = pin(&s, "3").expect("the pin is in the library");
        assert_eq!((placed.orientation, placed.position), (PinOrientation::Right, V2::new(-30_480, 0)));
        draw::commit(&mut s, Kind::Rectangle, vec![V2::new(15_240, -12_700), V2::new(35_560, 12_700)]);
        assert_eq!(labels(&s), ["Rectangle"]);
        draw::commit(&mut s, Kind::Arc, vec![V2::new(20_320, -12_700), V2::new(30_480, 0), V2::new(20_320, 12_700)]);
        assert_eq!(labels(&s), ["Arc"]);
    }

    #[test]
    fn a_derived_symbol_refuses_the_drawing_tools() {
        let Some(mut s) = editor() else { return crate::test_skip::skipped() };
        s.open_library_symbol("74xx:7400".into(), true);
        assert!(s.symbol_drawing_locked().is_some_and(|reason| reason.contains("74LS00")));
        s.run(Action::PlacePin);
        assert!(s.tools.active.is_none());
    }

    #[test]
    fn a_symbol_of_hundreds_of_pins_lists_them_and_a_click_picks_one() {
        let Some(mut s) = editor() else { return crate::test_skip::skipped() };
        s.canvases[SYMBOL].set_viewport([1200.0, 800.0]);
        s.open_library_symbol("FPGA_Xilinx_Virtex7:XC7VX1140T-FLG1930".into(), true);
        assert!(s.symbol_editor.pin_rows.len() > 100);
        let first = s.symbol_editor.parts.iter().find(|p| p.label.starts_with("Pin ")).and_then(|p| p.anchors.first().copied()).expect("a pin");
        let at = screen(&s, V2::new(first.pos.x + 2_000, first.pos.y));
        select::select_point(&mut s, at, Modifiers::default());
        assert!(s.shown_selection().len() == 1);
    }
}
