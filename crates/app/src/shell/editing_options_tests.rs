use kelvin_engine::geom::V2;
use rune::Mods;

use super::tools::{editor};use super::State;

use crate::test_ref::installed_pic as board;

fn anchor_count(s: &State) -> usize {
    let big = V2::new(1_000_000_000, 1_000_000_000);
    editor(s).anchors(s, V2::new(-big.x, -big.y), big, &|_| true).len()
}



#[test]
fn pads_and_tracks_are_snap_points_only_when_their_magnetic_setting_is_always() {
    let mut s = board();
    let stock = anchor_count(&s);
    s.ui.pcbnew.editing_magnetic_pads = 2;
    let pads = anchor_count(&s);
    assert!(pads > stock, "pad centers join the snap points: {stock} then {pads}");
    s.ui.pcbnew.editing_magnetic_tracks = 2;
    assert!(anchor_count(&s) > pads, "track ends and via centers join them");
    s.ui.pcbnew.editing_magnetic_pads = 1;
    s.ui.pcbnew.editing_magnetic_tracks = 1;
    assert_eq!(anchor_count(&s), stock, "the stock settings give the stock anchors back");
}

#[test]
fn snap_points_come_from_the_active_layer_unless_the_all_layers_flag_is_set() {
    let mut s = board();
    s.ui.pcbnew.editing_magnetic_tracks = 2;
    let on = |s: &mut State, name: &str| s.doc.active_layer = s.doc.layers.iter().find(|row| row.name == name).unwrap().id;
    on(&mut s, "top_layer");
    let front = anchor_count(&s);
    on(&mut s, "bottom_layer");
    let back = anchor_count(&s);
    on(&mut s, "F.Adhesive");
    let fab = anchor_count(&s);
    s.ui.pcbnew.editing_magnetic_all_layers = true;
    let all = anchor_count(&s);
    assert!(front < all && back < all, "tracks on the other copper layer do not snap with the flag false: {front}, {back} against {all}");
    assert!(fab < front.min(back), "a layer without tracks keeps only what lies on it: {fab}");
    on(&mut s, "top_layer");
    assert_eq!(anchor_count(&s), all, "the all layers flag ignores the active layer");
}


#[test]
fn a_cursor_near_the_horizontal_line_of_a_snapped_anchor_snaps_to_that_line() {
    use super::tools::grid::{Snapper, align, best_snap};
    let mut s = board();
    s.ui.pcbnew.editing_magnetic_pads = 2;
    let big = V2::new(1_000_000_000, 1_000_000_000);
    let anchors = editor(&s).anchors(&s, V2::new(-big.x, -big.y), big, &|_| true);
    let grid = s.grid() as f64;
    let origin = editor(&s).grid_origin(&s);
    let free = |s: &State, at: V2| editor(s).anchors(s, V2::new(at.x - 5_000_000, at.y - 5_000_000), V2::new(at.x + 5_000_000, at.y + 5_000_000), &|_| true).is_empty();
    let picked = anchors.iter().find_map(|anchor| {
        let off_grid = align(anchor.pos, grid, origin).y != anchor.pos.y;
        let target = V2::new(anchor.pos.x + 30_000_000, anchor.pos.y + 1_000);
        (off_grid && free(&s, target)).then_some((anchor.pos, target))
    });
    let Some((anchor, target)) = picked else { panic!("the board has an off-grid anchor with free space 30 mm to its right") };
    let mut snapper = Snapper::default();
    let (at_anchor, held) = best_snap(&s, anchor, Mods::default(), &mut snapper, &|_| true);
    assert_eq!((at_anchor, held.map(|a| a.pos)), (anchor, Some(anchor)), "the cursor on the anchor snaps to it");
    assert!(snapper.lines.get_snap_line_origin() == Some(anchor), "a snapped anchor is the origin of the snap lines");
    let (on_line, none) = best_snap(&s, target, Mods::default(), &mut snapper, &|_| true);
    assert!(none.is_none() && on_line.y == anchor.y, "the cursor 1 um off the line snaps onto the line of the anchor: {on_line:?} against {anchor:?}");
    assert!(snapper.lines.has_complete_snap_line(), "the snap line has its end");
    let (plain, _) = best_snap(&s, target, Mods::default(), &mut Snapper::default(), &|_| true);
    assert_ne!(plain.y, anchor.y, "without a snap line origin the grid decides: {plain:?}");
    let (shifted, _) = best_snap(&s, target, Mods { shift: true, ..Mods::default() }, &mut snapper, &|_| true);
    assert_ne!(shifted.y, anchor.y, "shift turns the snap off");
    assert!(!snapper.lines.has_complete_snap_line(), "and ends the snap line");
}

#[test]
fn without_the_grid_the_cursor_near_a_line_snaps_onto_it_and_with_the_grid_it_does_not() {
    use super::tools::grid::{Snapper, best_snap};
    use kelvin_engine::core::Call;
    use kelvin_engine::geom::point_types::PT_ON_ELEMENT;
    let mut s = board();
    s.set_view(super::View::Board);
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).expect("an active layer");
    let (start, end) = (V2::new(-300_000_000, -300_000_000), V2::new(-280_000_000, -293_000_000));
    s.engine_apply(Call { command: "board.add_line".into(), args: serde_json::json!({ "layer": layer, "start": [start.x, start.y], "end": [end.x, end.y] }) }).expect("a line is added");
    s.canvases[super::BOARD].jump_to(([-290_000_000.0, -296_500_000.0], 2e-5));
    let near = V2::new(-294_000_000, -298_100_000 + 20_000);
    let off_line = |p: V2| {
        let (dx, dy, px, py) = (f64::from(end.x - start.x), f64::from(end.y - start.y), f64::from(p.x - start.x), f64::from(p.y - start.y));
        (dx * py - dy * px).abs() / dx.hypot(dy)
    };
    let (gridless, anchor) = best_snap(&s, near, Mods { cmd: true, ..Mods::default() }, &mut Snapper::default(), &|_| true);
    assert!(off_line(gridless) < 2.0, "the cursor lands on the line: {} nm off", off_line(gridless));
    assert!(anchor.is_some_and(|anchor| anchor.types & PT_ON_ELEMENT != 0), "the marker is the on-element one");
    let (with_grid, none) = best_snap(&s, near, Mods::default(), &mut Snapper::default(), &|_| true);
    assert!(none.is_none() && off_line(with_grid) > 2.0, "with the grid the cursor snaps to the grid, not to the line");
}


#[test]
fn hovering_two_lines_activates_their_extensions_and_the_crossing_of_the_extension_snaps() {
    use super::tools::grid::{Snapper, best_snap_at};
    use kelvin_engine::core::Call;
    use kelvin_engine::geom::point_types::PT_INTERSECTION;
    let mut s = board();
    s.set_view(super::View::Board);
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).expect("an active layer");
    let line = |s: &mut State, from: V2, to: V2| s.engine_apply(Call { command: "board.add_line".into(), args: serde_json::json!({ "layer": layer, "start": [from.x, from.y], "end": [to.x, to.y] }) }).expect("a line is added");
    line(&mut s, V2::new(-300_000_000, -300_000_000), V2::new(-290_000_000, -300_000_000));
    line(&mut s, V2::new(-310_000_000, -310_000_000), V2::new(-310_000_000, -296_000_000));
    s.canvases[super::BOARD].jump_to(([-305_000_000.0, -300_000_000.0], 2e-5));
    let gridless = Mods { cmd: true, ..Mods::default() };
    let crossing = V2::new(-310_000_000, -300_000_000);
    let near = V2::new(crossing.x + 30_000, crossing.y + 20_000);
    let mut fresh = Snapper::default();
    let (before, _) = best_snap_at(&s, near, gridless, &mut fresh, &|_| true, kelvin_engine::action::grid_helper::GridHelperGrids::Current, 0);
    assert_ne!(before, crossing, "no extension is active: the cursor snaps onto the vertical line only, not to the crossing");
    let mut snapper = Snapper::default();
    for hover in [V2::new(-297_000_000, -300_000_000), V2::new(-310_000_000, -307_000_000)] {
        best_snap_at(&s, hover, gridless, &mut snapper, &|_| true, kelvin_engine::action::grid_helper::GridHelperGrids::Current, 0);
    }
    assert!(snapper.construction.has_active_construction(), "the hover of a line proposes its extension");
    let (after, anchor) = best_snap_at(&s, near, gridless, &mut snapper, &|_| true, kelvin_engine::action::grid_helper::GridHelperGrids::Current, 10);
    assert_eq!((after, anchor.map(|anchor| anchor.types & PT_INTERSECTION != 0)), (crossing, Some(true)), "the extension of one line crosses the other: the cursor snaps to the crossing");
    s.ui.advanced.extension_snap_activate_on_hover = false;
    let mut off = Snapper::default();
    best_snap_at(&s, V2::new(-297_000_000, -300_000_000), gridless, &mut off, &|_| true, kelvin_engine::action::grid_helper::GridHelperGrids::Current, 0);
    assert!(!off.construction.has_active_construction(), "with ExtensionSnapActivateOnHover off the hover proposes nothing");
}




