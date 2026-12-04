use std::path::Path;

use kelvin_engine::core::find_command;
use kelvin_engine::geom::V2;
use rune::Mods;

use super::palette::form::Form;
use super::tools::{Modifiers, editor};
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    Some(s)
}

fn anchor_count(s: &State) -> usize {
    let big = V2::new(1_000_000_000, 1_000_000_000);
    editor(s).anchors(s, V2::new(-big.x, -big.y), big, &|_| true).len()
}

#[test]
fn the_rotate_and_flip_forms_start_from_the_editing_options() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let args = |s: &State, name: &str| Form::new(s, find_command(name).unwrap()).call().args;
    assert_eq!(args(&s, "board_item.rotate")["angle"].as_f64(), Some(90.0), "the stock angle is 90 degrees");
    assert_eq!(args(&s, "board_item.flip")["direction"], "top_bottom");
    s.ui.pcbnew.editing_rotation_angle = 450;
    s.ui.pcbnew.editing_flip_left_right = true;
    assert_eq!(args(&s, "board_item.rotate")["angle"].as_f64(), Some(45.0), "the editing option sets the angle");
    assert_eq!(args(&s, "board_item.flip")["direction"], "left_right", "the editing option sets the flip axis");
}

#[test]
fn the_repeat_form_starts_from_the_offsets_and_the_label_step_of_the_schematic_editing_options() {
    let mut s = State::blank();
    let args = |s: &State| Form::new(s, find_command("item.repeat").unwrap()).call().args;
    let stock = args(&s);
    assert_eq!((stock["dx"].as_i64(), stock["dy"].as_i64(), stock["increment"].as_i64()), (Some(0), Some(2_540_000), Some(1)), "the stock offset is 0 and 100 mils, the stock step 1");
    s.ui.eeschema.drawing_default_repeat_offset_x = 50;
    s.ui.eeschema.drawing_default_repeat_offset_y = 200;
    s.ui.eeschema.drawing_repeat_label_increment = -2;
    let set = args(&s);
    assert_eq!((set["dx"].as_i64(), set["dy"].as_i64(), set["increment"].as_i64()), (Some(1_270_000), Some(5_080_000), Some(-2)), "the options give the offset in mils and the step");
}

#[test]
fn the_autoplace_form_starts_from_the_autoplace_options_of_the_schematic_editor() {
    let mut s = State::blank();
    let args = |s: &State| Form::new(s, find_command("item.autoplace_fields").unwrap()).call().args;
    let stock = args(&s);
    assert_eq!((stock["allow_rejustify"].as_bool(), stock["align_to_grid"].as_bool()), (Some(true), Some(true)));
    s.ui.eeschema.autoplace_fields_allow_rejustify = false;
    s.ui.eeschema.autoplace_fields_align_to_grid = false;
    let off = args(&s);
    assert_eq!((off["allow_rejustify"].as_bool(), off["align_to_grid"].as_bool()), (Some(false), Some(false)));
}

#[test]
fn ctrl_click_highlights_the_net_only_when_the_option_is_on() {
    let ctrl = Mods { cmd: true, ..Mods::default() };
    let off = Modifiers::of(ctrl, false);
    assert!(off.exclusive_or && !off.highlight_net, "without the option ctrl toggles the selection");
    let on = Modifiers::of(ctrl, true);
    assert!(on.highlight_net && !on.exclusive_or, "with the option ctrl highlights the net");
    let shift = Modifiers::of(Mods { shift: true, ..Mods::default() }, true);
    assert!(shift.additive && !shift.highlight_net);
}

#[test]
fn pads_and_tracks_are_snap_points_only_when_their_magnetic_setting_is_always() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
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
fn escape_clears_the_net_highlight_only_when_the_editor_option_is_on() {
    for view in [super::View::Board, super::View::Schematic] {
        for on in [true, false] {
            let mut s = State::blank();
            s.ui.view = view;
            match view {
                super::View::Schematic => s.ui.eeschema.input_esc_clears_net_highlight = on,
                _ => s.ui.pcbnew.editing_esc_clears_net_highlight = on,
            }
            s.net = Some(7);
            super::tools::cancel(&mut s);
            assert_eq!(s.net, if on { None } else { Some(7) }, "{view:?} with the option {on}: the first Escape that finds nothing else to cancel");
        }
    }
}

#[test]
fn a_cursor_near_the_horizontal_line_of_a_snapped_anchor_snaps_to_that_line() {
    use super::tools::grid::{Snapper, align, best_snap};
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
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
fn a_mouse_drag_in_the_schematic_keeps_the_wires_attached_unless_the_option_drag_is_move_is_on() {
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.set_view(super::View::Schematic);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    let symbol = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol.uuid),
            _ => None,
        })
    };
    let symbol = symbol.expect("the schematic has a symbol");
    let mut started = |s: &mut State| {
        s.set_selection([symbol].into_iter().collect());
        super::tools::cancel(s);
        s.set_selection([symbol].into_iter().collect());
        super::tools::edit_start(s, [600.0, 400.0], true);
        super::tools::move_keeps_connections(s)
    };
    assert_eq!(started(&mut s), Some(true), "stock: a drag is the Drag (G) action");
    s.ui.eeschema.input_drag_is_move = true;
    assert_eq!(started(&mut s), Some(false), "with Mouse drag performs Drag off a drag is a move");
}

#[test]
fn hovering_two_lines_activates_their_extensions_and_the_crossing_of_the_extension_snaps() {
    use super::tools::grid::{Snapper, best_snap_at};
    use kelvin_engine::core::Call;
    use kelvin_engine::geom::point_types::PT_INTERSECTION;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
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

#[test]
fn an_edit_hands_the_autoplace_options_of_the_editor_to_the_engine() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.set_view(super::View::Schematic);
    s.ui.eeschema.autoplace_fields_allow_rejustify = false;
    s.ui.eeschema.autoplace_fields_align_to_grid = false;
    let document = super::palette::form::sheet_of(&s).0.expect("the sheet has a document");
    s.engine_call(kelvin_engine::core::Call { command: "symbol.place".into(), args: serde_json::json!({ "document": document, "lib_id": "Amplifier_Operational:LM358", "at": [127_000_000, 127_000_000], "annotate": true }) });
    let options = s.engine.as_ref().unwrap().design().autoplace_options;
    assert!(!options.allow_rejustify && !options.align_to_grid);
}

#[test]
fn an_engine_form_shows_the_names_of_the_selected_items_and_sends_their_ids() {
    use super::palette::form::Input;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let (id, reference) = {
        let footprint = &s.engine.as_ref().unwrap().design().pcb().footprints[0];
        (footprint.uuid.to_string(), footprint.reference().to_owned())
    };
    s.set_selection(std::iter::once(footprint_id(&s)).collect());
    let form = Form::new(&s, find_command("item.move").unwrap());
    let shown = form.fields.iter().find(|field| field.def.name == "ids").map(|field| match &field.input {
        Input::Text(edit) => edit.text.clone(),
        _ => String::new(),
    });
    assert_eq!(shown.as_deref(), Some(reference.as_str()), "the field shows the reference and no id");
    assert_eq!(form.call().args["ids"], serde_json::json!([id]), "the command still gets the id");
}

fn footprint_id(s: &State) -> kelvin_engine::kiid::Kiid {
    s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid
}

#[test]
fn a_camera_flight_that_a_key_starts_lands_at_once_and_one_that_the_pointer_starts_flies() {
    use super::keymap::Action;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.set_view(super::View::Board);
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.canvases[super::BOARD].jump_to(([0.0, 0.0], 1e-5));
    s.run(Action::ZoomFit);
    assert!(s.canvases[super::BOARD].flying(), "a command from a menu or button keeps its short flight");
    s.canvases[super::BOARD].land();
    s.canvases[super::BOARD].jump_to(([0.0, 0.0], 1e-5));
    s.run_deferred(Action::ZoomFit);
    assert!(!s.canvases[super::BOARD].flying(), "the same command from a key lands in the same frame");
    let (_, scale) = s.canvases[super::BOARD].destination();
    assert!(scale != 1e-5, "and it did frame the board");
}
