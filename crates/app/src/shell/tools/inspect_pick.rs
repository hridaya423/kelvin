// Port of KiCad 10.0.8 pcbnew/tools/board_inspection_tool.cpp (BOARD_INSPECTION_TOOL::pickItemForInspection and the picker mode of InspectClearance and InspectConstraints: one click picks the item under the pointer, the first item of a clearance resolution stays highlighted while the second is picked).

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::expr::item;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::pcb::item::{PCB_ARC_T, PCB_FIELD_T, PCB_FOOTPRINT_T, PCB_GROUP_T, PCB_PAD_T, PCB_SHAPE_T, PCB_TEXTBOX_T, PCB_TEXT_T, PCB_TRACE_T, PCB_VIA_T, PCB_ZONE_T};
use rune::{Drag, Phase};

use super::select::{self, ACCURACY_PIXELS, Modifiers};
use super::{Active, editor, per_point, world};
use crate::shell::State;

pub struct InspectPick {
    clearance: bool,
    first: Option<Kiid>,
    pub hover: Option<Kiid>,
}

pub fn start(s: &mut State, clearance: bool, first: Option<Kiid>) {
    if s.tools.active.is_some() {
        return;
    }
    s.tools.select.cancel();
    s.set_selection(first.into_iter().collect());
    s.tools.active = Some(Active::InspectPick(InspectPick { clearance, first, hover: None }));
}

pub fn hint(pick: &InspectPick) -> &'static str {
    match (pick.clearance, pick.first) {
        (false, _) => "Select item for constraints resolution... · Esc cancels",
        (true, None) => "Select first item for clearance resolution... · Esc cancels",
        (true, Some(_)) => "Select second item for clearance resolution... · Esc cancels",
    }
}

pub fn primary(s: &mut State, d: &Drag) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        click(s, [d.x, d.y]);
    }
}

const CLEARANCE_TYPES: [i32; 8] = [PCB_PAD_T, PCB_VIA_T, PCB_TRACE_T, PCB_ARC_T, PCB_ZONE_T, PCB_SHAPE_T, PCB_FOOTPRINT_T, PCB_GROUP_T];
const CONSTRAINT_TYPES: [i32; 11] = [PCB_PAD_T, PCB_VIA_T, PCB_TRACE_T, PCB_ARC_T, PCB_ZONE_T, PCB_SHAPE_T, PCB_FOOTPRINT_T, PCB_FIELD_T, PCB_TEXT_T, PCB_TEXTBOX_T, PCB_GROUP_T];

fn first_for_inspection(clearance: bool, candidates: &[(Kiid, i32)]) -> Option<Kiid> {
    let types: &[i32] = if clearance { &CLEARANCE_TYPES } else { &CONSTRAINT_TYPES };
    let allowed: Vec<(Kiid, i32)> = candidates.iter().copied().filter(|(_, kind)| types.contains(kind)).collect();
    let has_pad_or_track = allowed.iter().any(|(_, kind)| [PCB_PAD_T, PCB_VIA_T, PCB_TRACE_T, PCB_ARC_T, PCB_ZONE_T].contains(kind));
    allowed.into_iter().find(|&(_, kind)| kind != PCB_GROUP_T && !(has_pad_or_track && kind == PCB_FOOTPRINT_T)).map(|(id, _)| id)
}

fn kinds_of(s: &State, ids: impl Iterator<Item = Kiid>) -> Vec<(Kiid, i32)> {
    let Some((_, board)) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()) else { return Vec::new() };
    let items = item::all_items(board);
    ids.filter_map(|id| items.iter().find(|item| item.uuid(board) == id).map(|item| (id, item.kicad_type(board)))).collect()
}

fn item_at(s: &State, point: [f32; 2], clearance: bool) -> Option<Kiid> {
    let picked = editor(s).point(s, world(s, point), ACCURACY_PIXELS * per_point(s), Modifiers::default());
    let found = kinds_of(s, picked.kept.iter().chain(&picked.more).map(|candidate| candidate.id));
    first_for_inspection(clearance, &found)
}

pub fn moved(s: &mut State, point: [f32; 2]) -> bool {
    let Some(Active::InspectPick(pick)) = &s.tools.active else { return false };
    let hovered = item_at(s, point, pick.clearance).filter(|id| Some(*id) != pick.first);
    if hovered == pick.hover {
        return false;
    }
    if let Some(Active::InspectPick(pick)) = &mut s.tools.active {
        pick.hover = hovered;
    }
    s.emphasize();
    true
}

pub fn click(s: &mut State, point: [f32; 2]) {
    let Some(Active::InspectPick(pick)) = &s.tools.active else { return };
    let (clearance, first) = (pick.clearance, pick.first);
    let Some(id) = item_at(s, point, clearance) else { return };
    match (clearance, first) {
        (true, None) => {
            s.set_selection([id].into_iter().collect());
            s.tools.active = Some(Active::InspectPick(InspectPick { clearance, first: Some(id), hover: None }));
            s.emphasize();
        }
        (true, Some(first)) if first == id => {
            end(s);
            s.toast("Clearance resolution", "Select two different items for clearance resolution.", false);
        }
        (true, Some(first)) => {
            end(s);
            s.inspect_clearance_of(first, id);
        }
        (false, _) => {
            end(s);
            s.inspect_constraints_of(id);
        }
    }
}

pub fn scene(s: &mut State) {
    s.ui.view = crate::shell::View::Board;
    let first = super::route::first_long_track(s);
    start(s, true, first);
    let hover = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| {
        board.tracks.iter().skip(40).find_map(|track| match track {
            BoardTrack::Track(track) if track.mid.is_none() && Some(track.uuid) != first && (track.end.x - track.start.x).abs() > 4_000_000 => Some(track.uuid),
            _ => None,
        })
    });
    if let Some(Active::InspectPick(pick)) = &mut s.tools.active {
        pick.hover = hover;
    }
    s.emphasize();
}

pub fn cancel(s: &mut State) {
    end(s);
}

fn end(s: &mut State) {
    s.tools.active = None;
    s.set_selection(Default::default());
}

pub fn brightened(s: &State) -> Option<Kiid> {
    match &s.tools.active {
        Some(Active::InspectPick(pick)) => pick.hover,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use kelvin_engine::geom::V2;
    use kelvin_engine::pcb::track::BoardTrack;

    use super::super::screen;
    use super::*;
    use crate::shell::keymap::Action;

    fn board_with_two_tracks() -> Option<(State, [f32; 2], [f32; 2], Kiid, Kiid)> {
        let path = Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return None;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let tracks: Vec<(Kiid, V2, i32, i32)> = s
            .engine
            .as_ref()?
            .design()
            .pcb()
            .tracks
            .iter()
            .filter_map(|t| match t {
                BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 6_000_000 => Some((t.uuid, V2::new((t.start.x + t.end.x) / 2, t.start.y), t.net, t.layer.0)),
                _ => None,
            })
            .collect();
        let first = tracks[0];
        let other = tracks.iter().find(|t| t.2 != first.2 && t.3 == first.3 && (t.1.y - first.1.y).abs() > 1_000_000)?;
        let (a, b) = (screen(&s, first.1), screen(&s, other.1));
        Some((s, a, b, first.0, other.0))
    }

    #[test]
    fn the_constraints_action_with_nothing_selected_waits_for_a_click_and_a_click_on_a_track_shows_the_report() {
        let Some((mut s, point, _, _, _)) = board_with_two_tracks() else { return crate::test_skip::skipped() };
        s.set_selection(Default::default());
        s.run(Action::InspectConstraints);
        assert!(matches!(s.tools.active, Some(Active::InspectPick(_))), "the action waits for a pick");
        assert!(s.checks.inspection.is_none());
        click(&mut s, [-5000.0, -5000.0]);
        assert!(matches!(s.tools.active, Some(Active::InspectPick(_))), "a click on nothing keeps waiting");
        click(&mut s, point);
        assert!(s.tools.active.is_none());
        let report = s.checks.inspection.as_ref().expect("the click shows the report");
        assert_eq!(report.title, "Constraints Resolution");
    }

    #[test]
    fn the_clearance_action_with_one_selected_item_keeps_it_highlighted_and_the_second_click_shows_the_report() {
        let Some((mut s, _, other, first, _)) = board_with_two_tracks() else { return crate::test_skip::skipped() };
        s.set_selection([first].into_iter().collect());
        s.run(Action::InspectClearance);
        assert!(matches!(s.tools.active, Some(Active::InspectPick(_))), "one selected item starts the picker");
        assert!(s.selected.contains(&first), "the first item stays highlighted");
        click(&mut s, other);
        assert!(s.tools.active.is_none());
        let report = s.checks.inspection.as_ref().expect("the second click shows the report");
        assert_eq!(report.title, "Clearance Resolution");
        assert!(s.selected.is_empty(), "the pick clears the selection, as the click handler of KiCad does");
    }

    #[test]
    fn the_clearance_picker_with_nothing_selected_takes_two_clicks_and_two_equal_clicks_end_with_an_error() {
        let Some((mut s, point, other, _, _)) = board_with_two_tracks() else { return crate::test_skip::skipped() };
        s.set_selection(Default::default());
        s.run(Action::InspectClearance);
        click(&mut s, point);
        assert!(s.selected.len() == 1, "the first click keeps the item highlighted");
        assert!(s.checks.inspection.is_none() && matches!(s.tools.active, Some(Active::InspectPick(_))));
        click(&mut s, point);
        assert!(s.tools.active.is_none() && s.checks.inspection.is_none(), "the same item twice is refused");
        s.set_selection(Default::default());
        s.run(Action::InspectClearance);
        click(&mut s, point);
        click(&mut s, other);
        assert!(s.checks.inspection.is_some());
    }

    #[test]
    fn the_picker_refuses_the_types_that_its_action_does_not_take_and_drops_a_group_and_a_footprint_under_a_pad() {
        let (a, b, c) = (Kiid::random(), Kiid::random(), Kiid::random());
        assert_eq!(first_for_inspection(true, &[(a, PCB_TEXT_T)]), None, "clearance resolution takes no text");
        assert_eq!(first_for_inspection(false, &[(a, PCB_TEXT_T)]), Some(a), "constraints resolution takes text");
        assert_eq!(first_for_inspection(true, &[(a, PCB_FIELD_T), (b, PCB_TRACE_T)]), Some(b));
        assert_eq!(first_for_inspection(true, &[(a, PCB_GROUP_T), (b, PCB_FOOTPRINT_T), (c, PCB_PAD_T)]), Some(c));
        assert_eq!(first_for_inspection(true, &[(a, PCB_FOOTPRINT_T), (b, PCB_GROUP_T)]), Some(a), "a footprint alone stays");
    }

    #[test]
    fn the_item_under_the_pointer_is_brightened_except_the_locked_first_item_and_the_brightening_ends_with_the_picker() {
        let Some((mut s, point, other, _, _)) = board_with_two_tracks() else { return crate::test_skip::skipped() };
        let locked = item_at(&s, point, true).expect("an item lies under the first point");
        let under_other = item_at(&s, other, true).expect("an item lies under the second point");
        assert_ne!(locked, under_other);
        s.set_selection([locked].into_iter().collect());
        s.run(Action::InspectClearance);
        assert_eq!(brightened(&s), None);
        assert!(moved(&mut s, other));
        assert_eq!(brightened(&s), Some(under_other));
        assert!(!moved(&mut s, other), "the same item changes nothing");
        assert!(moved(&mut s, point));
        assert_eq!(brightened(&s), None, "the locked first item is not brightened a second time");
        assert!(moved(&mut s, other));
        cancel(&mut s);
        assert_eq!(brightened(&s), None);
    }

    #[test]
    fn escape_ends_the_picker_and_clears_the_highlight() {
        let Some((mut s, _, _, first, _)) = board_with_two_tracks() else { return crate::test_skip::skipped() };
        s.set_selection([first].into_iter().collect());
        s.run(Action::InspectClearance);
        cancel(&mut s);
        assert!(s.tools.active.is_none() && s.selected.is_empty());
    }
}
