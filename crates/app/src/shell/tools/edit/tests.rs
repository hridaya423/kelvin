use kelvin_engine::sch::items::LineLayer;
use kelvin_engine::sch::screen::SchItem;

use super::*;
use crate::shell::keymap::Action;

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

fn items(s: &State) -> Vec<SchItem> {
    let design = s.engine.as_ref().unwrap().design();
    let document = sheet_of(s).0.unwrap();
    design.screen(design.document(&document).unwrap()).items.clone()
}

#[test]
fn a_move_that_ends_over_a_sheet_drops_the_items_into_it_and_undo_brings_them_back() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.ui.move_keeps_wires = false;
    let (sheet, body) = items(&s)
        .into_iter()
        .find_map(|item| match item {
            SchItem::Sheet(sheet) => Some((sheet.uuid, [sheet.position, sheet.position + sheet.size])),
            _ => None,
        })
        .expect("the root sheet of the project holds a sheet");
    let wire = items(&s)
        .into_iter()
        .filter_map(|item| match item {
            SchItem::Line(line) if line.layer == LineLayer::Wire => Some(line),
            _ => None,
        })
        .min_by_key(|line| (line.end.x - line.start.x).abs() + (line.end.y - line.start.y).abs())
        .unwrap();
    let on_root = |s: &State, id: Kiid| items(s).iter().any(|item| item.uuid() == id);
    s.set_selection([wire.uuid].into_iter().collect());
    s.ui.pointer = Some(screen(&s, wire.start));
    s.run(Action::Move);
    assert!(matches!(&s.tools.active, Some(Active::Move(_))));
    let outside = screen(&s, V2::new(body[1].x + 200_000, body[1].y + 200_000));
    moved(&mut s, outside, Mods::default());
    let Some(Active::Move(m)) = &s.tools.active else { unreachable!() };
    assert!(m.drop.is_none(), "no sheet under the cursor");
    let plain = overlay(&s, m).len();
    let centre = screen(&s, V2::new((body[0].x + body[1].x) / 2, (body[0].y + body[1].y) / 2));
    moved(&mut s, centre, Mods::default());
    assert!(matches!(&s.tools.active, Some(Active::Move(m)) if m.drop.map(|(id, _)| id) == Some(sheet)), "the sheet under the cursor is the target");
    let Some(Active::Move(m)) = &s.tools.active else { unreachable!() };
    assert_eq!(overlay(&s, m).len(), plain + 1, "the sheet is outlined");
    commit(&mut s);
    assert!(!on_root(&s, wire.uuid), "the wire left the root sheet");
    let found = s.engine.as_ref().unwrap().design().find(wire.uuid);
    assert_eq!(found.len(), 1, "the wire is on the schematic of the sheet");
    assert!(s.shown_selection().is_empty());
    s.history_apply(false).unwrap();
    assert!(on_root(&s, wire.uuid));
}

#[test]
fn the_move_of_the_board_snaps_to_the_lines_of_the_angle_snap_mode_from_the_origin_of_the_drag() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints[0].clone();
    let shown = |s: &State| match &s.tools.active {
        Some(Active::Move(m)) => m.shown,
        _ => panic!("the move tool runs"),
    };
    let measure = |s: &mut State, mode: Action, pointer: [f32; 2], mods: Mods| {
        s.run(mode);
        s.set_selection([footprint.uuid].into_iter().collect());
        let from = screen(s, footprint.pos);
        s.ui.pointer = Some(from);
        s.run(Action::Move);
        moved(s, [from[0] + pointer[0], from[1] + pointer[1]], mods);
        let by = shown(s);
        cancel(s);
        by
    };
    let cell = screen(&s, V2::new(s.grid() as i32, 0))[0] - screen(&s, V2::ZERO)[0];
    let (near, far_off) = (0.9 * cell, 3.0 * cell);
    let free = measure(&mut s, Action::BoardLineModeFree, [200.0, near], Mods::default());
    assert_ne!(free.y, 0, "without a mode the footprint follows the pointer: {free:?}");
    let ninety = measure(&mut s, Action::BoardLineMode90, [200.0, near], Mods::default());
    assert_eq!(ninety.y, 0, "90 degrees keeps the footprint on the horizontal line through the origin of the drag: {ninety:?}");
    assert_ne!(ninety.x, 0);
    let vertical = measure(&mut s, Action::BoardLineMode90, [near, 200.0], Mods::default());
    assert_eq!(vertical.x, 0, "{vertical:?}");
    let horizontal = measure(&mut s, Action::BoardLineMode45, [200.0, near], Mods::default());
    assert_eq!(horizontal.y, 0, "45 degrees keeps the horizontal line too: {horizontal:?}");
    let off_diagonal = measure(&mut s, Action::BoardLineModeFree, [200.0, 200.0 - near], Mods::default());
    let diagonal = measure(&mut s, Action::BoardLineMode45, [200.0, 200.0 - near], Mods::default());
    assert!((diagonal.x - diagonal.y).abs() < (off_diagonal.x - off_diagonal.y).abs(), "45 degrees pulls the footprint onto the diagonal: {off_diagonal:?} to {diagonal:?}");
    let far = measure(&mut s, Action::BoardLineMode90, [200.0, far_off], Mods::default());
    assert_ne!(far.y, 0, "far from every line the footprint is free: {far:?}");
}

#[test]
fn allow_free_pads_lets_the_move_tool_carry_one_pad_without_its_footprint() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    let first = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints[0].clone();
    let before = first(&s);
    let pad = before.pads[0].clone();
    let carry = |s: &mut State| {
        s.set_selection([pad.uuid].into_iter().collect());
        let from = screen(s, pad.pos);
        s.ui.pointer = Some(from);
        s.run(Action::Move);
        moved(s, [from[0] + 60.0, from[1]], Mods::default());
        commit(s);
    };
    carry(&mut s);
    let promoted = first(&s);
    assert_ne!(promoted.pos, before.pos, "the footprint moves when free pads are off");
    s.run(Action::Undo);
    assert_eq!(first(&s).pos, before.pos);
    s.ui.pcbnew.editing_allow_free_pads = true;
    carry(&mut s);
    let after = first(&s);
    assert_eq!(after.pos, before.pos, "the footprint stays when free pads are on");
    assert_ne!(after.pads[0].pos, before.pads[0].pos, "the pad moved");
    assert_eq!(after.pads[1].pos, before.pads[1].pos, "the other pads stay");
}

#[test]
fn allow_free_pads_lets_position_x_of_a_pad_in_the_properties_move_the_pad_alone() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    let first = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints[0].clone();
    let before = first(&s);
    let pad = before.pads[0].clone();
    let type_x = |s: &mut State| {
        s.set_selection([pad.uuid].into_iter().collect());
        let mut tx = rune::Tx::default();
        s.begin_edit("Position X", &mut tx);
        s.ui.inspect.field = rune::TextEdit::new(format!("{}", f64::from(pad.pos.x) / 1e6 + 1.0));
        s.ui.inspect.field.focused = true;
        assert!(s.commit_edit(&mut tx), "{:?}", s.ui.inspect.error);
    };
    type_x(&mut s);
    assert_eq!(first(&s).pos.x, before.pos.x + 1_000_000, "the footprint moves when free pads are off");
    s.run(Action::Undo);
    s.ui.pcbnew.editing_allow_free_pads = true;
    type_x(&mut s);
    let after = first(&s);
    assert_eq!(after.pos, before.pos, "the footprint stays when free pads are on");
    assert_eq!(after.pads[0].pos.x, before.pads[0].pos.x + 1_000_000, "the pad moved");
    assert_eq!(after.pads[1].pos, before.pads[1].pos, "the other pads stay");
}

#[test]
fn allow_free_pads_lets_the_orientation_of_a_pad_in_the_properties_turn_the_pad_alone() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.ui.pcbnew.editing_allow_free_pads = true;
    let first = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints[0].clone();
    let before = first(&s);
    let pad = before.pads[0].clone();
    s.set_selection([pad.uuid].into_iter().collect());
    let mut tx = rune::Tx::default();
    s.begin_edit("Orientation", &mut tx);
    s.ui.inspect.field = rune::TextEdit::new("37");
    s.ui.inspect.field.focused = true;
    assert!(s.commit_edit(&mut tx), "{:?}", s.ui.inspect.error);
    let after = first(&s);
    assert_eq!(after.pads[0].padstack.orientation.degrees(), 37.0, "the pad turned");
    assert_eq!((after.pos, after.orient.0), (before.pos, before.orient.0), "the footprint stays");
    assert_eq!((after.pads[0].pos, after.pads[1].padstack.orientation.degrees()), (before.pads[0].pos, before.pads[1].padstack.orientation.degrees()), "the pad keeps its place and the other pads keep their angles");
}

#[test]
fn a_board_check_that_ends_under_a_sheet_drag_leaves_the_drag_or_the_sheet() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.ui.move_keeps_wires = true;
    let wire = items(&s)
        .into_iter()
        .find_map(|item| match item {
            SchItem::Line(line) if line.layer == LineLayer::Wire => Some(line),
            _ => None,
        })
        .expect("the root sheet has a wire");
    s.set_selection([wire.uuid].into_iter().collect());
    s.ui.pointer = Some(screen(&s, wire.start));
    s.run(Action::Move);
    let away = screen(&s, V2::new(wire.start.x + 100_000, wire.start.y + 100_000));
    moved(&mut s, away, Mods::default());
    let drawn = |s: &State| s.canvases[SHEET].scene.digest_drawn();
    let preview = drawn(&s);
    s.delete_board_markers();
    let after = drawn(&s);
    s.rebuild_sheet();
    let sheet = drawn(&s);
    assert_ne!(preview, sheet, "the drag draws something else than the sheet");
    assert!(after == preview || after == sheet, "the sheet's highlight showed the items that the drag had hidden");
}
