use super::*;
use crate::shell::keymap::Action;

use crate::test_ref::pic_project as pic_path;

#[test]
fn the_selection_events_select_add_unselect_toggle_and_clear_and_an_overlap_opens_the_clarify_menu() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
    let ids: Vec<Kiid> = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().take(3).map(|f| f.uuid).collect();
    let none = Modifiers::default();
    apply(&mut s, &ids[..1], none);
    assert!(s.selected.contains(&ids[0]) && !s.selected.contains(&ids[1]), "select item");
    apply(&mut s, &ids[1..], Modifiers { additive: true, ..none });
    assert!(ids.iter().all(|id| s.selected.contains(id)), "select items adds to the selection");
    apply(&mut s, &ids[..1], Modifiers { subtractive: true, ..none });
    assert!(!s.selected.contains(&ids[0]) && s.selected.contains(&ids[1]) && s.selected.contains(&ids[2]), "unselect item");
    apply(&mut s, &ids[1..2], Modifiers { exclusive_or: true, ..none });
    assert!(!s.selected.contains(&ids[1]), "a toggle takes a selected item out");
    apply(&mut s, &ids[1..2], Modifiers { exclusive_or: true, ..none });
    assert!(s.selected.contains(&ids[1]), "a toggle puts an unselected item in");
    apply(&mut s, &ids[..1], none);
    assert!(s.selected.contains(&ids[0]) && !s.selected.contains(&ids[1]) && !s.selected.contains(&ids[2]), "a plain select replaces the selection");
    s.run(Action::ClearSelection);
    assert!(s.selected.is_empty(), "clear");

    let pads: Vec<V2> = {
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        board.footprints.iter().flat_map(|f| f.pads.iter().map(|p| p.pos)).collect()
    };
    let opened = pads.into_iter().any(|at| {
        let point = screen(&s, at);
        select_point(&mut s, point, none);
        s.tools.select.clarify.take().is_some()
    });
    assert!(opened, "a pad that a track ends on offers the clarify menu");
}

#[test]
fn with_a_selection_a_click_in_the_empty_box_of_a_footprint_needs_a_direct_hit_unless_the_selection_is_of_that_footprint() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
    let none = Modifiers::default();
    let kept = |s: &State, at: V2| board::point(s, at, 1000.0, none).kept.into_iter().map(|c| c.id).collect::<Vec<_>>();
    let count = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.len();
    let uuid = |s: &State, f: usize| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[f].uuid;
    let mut found = None;
    'search: for f in 0..count {
        let Some((lo, hi)) = s.pcb.as_ref().unwrap().footprint_box(f, false) else { continue };
        let Some(other) = (0..count).find(|&g| g != f && !s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[g].pads.is_empty()) else { continue };
        let steps = 20;
        for i in 0..=steps {
            for j in 0..=steps {
                let at = V2::new(lo.x + (hi.x - lo.x) * i / steps, lo.y + (hi.y - lo.y) * j / steps);
                s.set_selection(std::collections::HashSet::new());
                if kept(&s, at) != [uuid(&s, f)] {
                    continue;
                }
                s.set_selection(std::collections::HashSet::from([uuid(&s, other)]));
                if kept(&s, at).is_empty() {
                    found = Some((f, at));
                    break 'search;
                }
            }
        }
    }
    s.set_selection(std::collections::HashSet::new());
    let (footprint, at) = found.expect("a footprint has a point in its hull where no part of it is hit");
    let (own, other, pad) = {
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        let other = board.footprints.iter().enumerate().find(|(f, fp)| *f != footprint && fp.pads.first().is_some()).map(|(_, fp)| fp.uuid).unwrap();
        (board.footprints[footprint].uuid, other, board.footprints[footprint].pads.first().map(|pad| pad.uuid))
    };
    s.set_selection(std::collections::HashSet::from([other]));
    assert!(kept(&s, at).is_empty(), "a selection of another footprint: the click needs a direct hit");
    if let Some(pad) = pad {
        s.set_selection(std::collections::HashSet::from([pad]));
        assert_eq!(kept(&s, at), [own], "a selection of one footprint: its box still selects it");
    }
    s.set_selection(std::collections::HashSet::from([other]));
    assert_eq!(board::point(&s, at, 1000.0, Modifiers { additive: true, ..none }).kept.len(), 1, "an additive click does not need the hit");
}

#[test]
fn a_click_in_the_box_of_a_footprint_but_outside_its_hull_does_not_hit_the_footprint() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
    let none = Modifiers::default();
    let mut outside = 0;
    let count = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.len();
    for f in 0..count {
        let (id, corners, hull) = {
            let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
            let (lo, hi) = s.pcb.as_ref().unwrap().footprint_box(f, false).unwrap_or_default();
            let corners = [V2::new(lo.x, lo.y), V2::new(hi.x, lo.y), V2::new(lo.x, hi.y), V2::new(hi.x, hi.y)];
            let hull: Vec<bool> = corners.iter().map(|&at| kelvin_engine::pcb::footprint_hull::hit_test_accurate(board, &board.footprints[f], at, 1000).unwrap_or(true)).collect();
            (board.footprints[f].uuid, corners, hull)
        };
        for (at, inside) in corners.into_iter().zip(hull) {
            if !inside {
                outside += 1;
                let picked = board::point(&s, at, 1000.0, none);
                assert!(!picked.kept.iter().chain(&picked.more).any(|c| c.id == id), "a corner of the box outside the hull does not select the footprint");
            }
        }
    }
    assert!(outside > 0, "some footprint has a box corner outside its hull");
}

#[test]
fn the_distance_of_a_footprint_is_the_distance_to_its_hull_and_nothing_beyond_the_slop() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
    let slop = 1000.0;
    let mut inside = 0;
    let mut beyond = 0;
    for (f, footprint) in board.footprints.iter().enumerate() {
        let Some((lo, hi)) = s.pcb.as_ref().unwrap().footprint_box(f, false) else { continue };
        let Some(hull) = kelvin_engine::pcb::footprint_hull::bounding_hull(board, footprint) else { continue };
        let (stepx, stepy) = ((hi.x - lo.x) / 8 + 1, (hi.y - lo.y) / 8 + 1);
        let mut at = V2::new(lo.x, lo.y);
        while at.y <= hi.y {
            at.x = lo.x;
            while at.x <= hi.x {
                let distance = board::footprint_hull_distance(s.pcb.as_ref().unwrap().geometry(), board, f, at, slop).unwrap();
                if hull.collide_point(at, 0, None, None) {
                    assert_eq!(distance, 0.0, "a point inside the hull is at distance 0");
                    inside += 1;
                } else if distance > slop {
                    assert_eq!(distance, f64::from(i32::MAX), "no collision within the slop keeps INT_MAX");
                    beyond += 1;
                }
                at.x += stepx;
            }
            at.y += stepy;
        }
    }
    assert!(inside > 0 && beyond > 0, "the grid has points inside and beyond ({inside}, {beyond})");
}

#[test]
fn a_footprint_is_hit_in_a_rectangle_only_where_one_of_its_items_on_the_layer_lies() {
    use kelvin_engine::geom::box2::Box2I;
    use kelvin_engine::pcb::footprint_layers::hit_test_on_layer_rect;
    use kelvin_engine::pcb::layer::F_CU;
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
    let footprint = board.footprints.iter().find(|footprint| footprint.pads.iter().any(|pad| pad.padstack.layer_set.contains(F_CU))).expect("a footprint with a pad on F.Cu");
    let pad = footprint.pads.iter().find(|pad| pad.padstack.layer_set.contains(F_CU)).unwrap();
    let bbox = kelvin_engine::pcb::item_bbox::pad_bbox(pad, board.design.max_error);
    let middle = bbox.center();
    let near = bbox;
    let far = Box2I::by_corners(V2::new(middle.x + 500_000_000, middle.y), V2::new(middle.x + 500_001_000, middle.y + 1000));
    assert!(hit_test_on_layer_rect(board, footprint, near, F_CU), "a rectangle over a pad of the layer hits");
    assert!(!hit_test_on_layer_rect(board, footprint, far, F_CU), "a rectangle far away does not");
}

#[test]
fn a_footprint_whose_layer_is_hidden_is_hit_only_where_an_item_on_a_visible_layer_is() {
    use kelvin_engine::pcb::layer::{B_ADHES, B_CU, Lset};
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
    let none = Modifiers::default();
    let (id, at) = {
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        let footprint = board.footprints.iter().find(|footprint| footprint.layer != B_CU && !footprint.pads.is_empty() && kelvin_engine::pcb::footprint_layers::layer_bounding_box(board, footprint, Lset::of(&[B_ADHES])).is_none()).expect("a front footprint with nothing on the back adhesive layer");
        (footprint.uuid, footprint.pads[0].pos)
    };
    let hit = |s: &State| {
        let picked = board::point(s, at, 1000.0, none);
        picked.kept.iter().chain(&picked.more).any(|c| c.id == id)
    };
    assert!(hit(&s), "with every layer visible a click on its pad finds the footprint");
    for row in &mut s.doc.layers {
        row.visible = i32::from(row.id.0) == B_ADHES.0;
    }
    assert!(!hit(&s), "with only the back adhesive layer visible no item of the footprint is on a visible layer: the footprint is not hit");
}

#[test]
fn a_visibility_ratio_below_one_drops_the_candidates_that_an_opaque_item_above_hides() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
    let none = Modifiers::default();
    let total = |s: &State, at: V2| {
        let picked = board::point(s, at, 1000.0, none);
        picked.kept.len() + picked.more.len()
    };
    let points: Vec<V2> = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().flat_map(|f| f.pads.iter().map(|p| p.pos)).collect();
    let before: Vec<usize> = points.iter().map(|&at| total(&s, at)).collect();
    s.ui.advanced.pcb_selection_visibility_ratio = 0.9;
    let after: Vec<usize> = points.iter().map(|&at| total(&s, at)).collect();
    assert!(before.iter().zip(&after).all(|(b, a)| a <= b && (*b == 0 || *a >= 1)), "pruning only removes, and never the last candidate");
    assert!(before.iter().zip(&after).any(|(b, a)| a < b), "a pad with a track on the other side loses that track: {before:?} against {after:?}");
}

#[test]
fn a_drag_in_a_table_selects_the_block_of_cells_shift_click_extends_it_and_merge_cells_runs_on_it() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap();
    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: serde_json::json!({ "layer": layer, "start": [0, 0], "end": [90_000_000, 20_000_000] }) });
    let table = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.drawings.iter().position(|d| matches!(d, kelvin_engine::pcb::item::Drawing::Table(_))).expect("the table is drawn");
    let cells = board::table_cell_ids(&s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1, table);
    let columns = match &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.drawings[table] {
        kelvin_engine::pcb::item::Drawing::Table(table) => table.col_count as usize,
        _ => 0,
    };
    assert!(columns >= 2 && cells.len() >= 2 * columns, "the table has at least two rows and two columns: {} cells in {columns} columns", cells.len());
    let centre = |s: &State, k: usize| board::cell_box(&s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1, table, k).unwrap().center();
    let none = Modifiers::default();

    s.set_selection(HashSet::new());
    let first = screen(&s, centre(&s, 0));
    assert!(begin_cells(&mut s, first, none), "a drag that starts in a cell takes the cell selection");
    let end = centre(&s, 1);
    update_cells(&mut s, end);
    s.tools.select.cells = None;
    assert_eq!(*s.selected, [cells[0], cells[1]].into_iter().collect::<HashSet<_>>(), "the drag takes the cells between its ends");
    assert_eq!(s.shown_selection().len(), 2);

    let point = screen(&s, centre(&s, columns + 1));
    assert!(extend_cells(&mut s, point), "shift+click extends from the first cell to the clicked one");
    assert_eq!(*s.selected, [cells[0], cells[1], cells[columns], cells[columns + 1]].into_iter().collect::<HashSet<_>>());

    s.set_selection(HashSet::new());
    let away = screen(&s, V2::new(-50_000_000, -50_000_000));
    assert!(!begin_cells(&mut s, away, none), "a drag outside a table is the usual box");

    s.set_selection([cells[0], cells[1]].into_iter().collect());
    let ids: Vec<String> = [cells[0], cells[1]].iter().map(ToString::to_string).collect();
    s.engine_call(kelvin_engine::core::Call { command: "board.table_merge_cells".into(), args: serde_json::json!({ "ids": ids }) });
    let merged = match &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.drawings[table] {
        kelvin_engine::pcb::item::Drawing::Table(table) => table.cells[0].col_span,
        _ => 0,
    };
    assert_eq!(merged, 2, "Merge Cells joins the two selected cells");
}

#[test]
fn copy_and_paste_on_selected_cells_fill_the_block_that_the_paste_selection_starts() {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap();
    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: serde_json::json!({ "layer": layer, "start": [0, 0], "end": [90_000_000, 20_000_000] }) });
    let table = |s: &State| match s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.drawings.iter().rev().find_map(|d| if let kelvin_engine::pcb::item::Drawing::Table(t) = d { Some(t.clone()) } else { None }) {
        Some(found) => found,
        None => panic!("the table is drawn"),
    };
    let found = table(&s);
    let texts: Vec<String> = (0..found.cells.len()).map(|k| format!("c{k}")).collect();
    s.engine_call(kelvin_engine::core::Call { command: "board.edit_table".into(), args: serde_json::json!({ "id": found.uuid.to_string(), "cells": texts }) });
    let found = table(&s);
    let columns = found.col_count as usize;
    let ids: Vec<Kiid> = found.cells.iter().map(|cell| cell.textbox.uuid).collect();
    s.set_selection(ids[..2].iter().copied().collect());
    let text = s.selection_text().expect("the cells copy as a table");
    s.set_selection(std::iter::once(ids[columns + 1]).collect());
    s.paste_text(&text);
    let after = table(&s);
    assert_eq!((after.cells[columns + 1].textbox.text.text.as_str(), after.cells[columns + 2].textbox.text.text.as_str()), ("c0", "c1"), "the cells go into the block of the selected cell");
    assert!(s.tools.active.is_none(), "a paste into cells does not follow the pointer");
}

fn ready(view: View) -> State {
    let path = std::path::Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
    s.canvases[crate::shell::SHEET].set_viewport([1200.0, 800.0]);
    s.set_view(view);
    s
}

fn item_point(s: &State) -> [f32; 2] {
    if s.ui.view == View::Schematic {
        let sheets = s.sheets.as_ref().unwrap();
        let scene = &s.canvases[crate::shell::SHEET].scene;
        let item = sheets.items.iter().find(|item| sheets.item_of(item.handles[0]).is_some() && !sheets.groups.is_group(item.uuid)).unwrap();
        let (lo, hi) = crate::shell::sheets::box_of(scene, item.handles.iter()).unwrap();
        return screen(s, V2::new((lo.x + hi.x) / 2, (lo.y + hi.y) / 2));
    }
    let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
    screen(s, board.footprints.iter().find_map(|f| f.pads.first().map(|p| p.pos)).unwrap())
}

#[test]
fn the_pointer_over_an_item_hovers_it_in_both_editors_and_leaving_it_clears_the_hover() {
    for view in [View::Board, View::Schematic] {
        let mut s = ready(view);
        let over = item_point(&s);
        let found = [[0.0, 0.0], [0.0, 3.0], [3.0, 0.0], [-3.0, 0.0], [0.0, -3.0]].into_iter().any(|[dx, dy]| {
            super::super::hover::update(&mut s, [over[0] + dx, over[1] + dy]);
            s.tools.select.hover.is_some()
        });
        assert!(found, "the item under the pointer is hovered in {view:?}");
        assert!(super::super::hover::overlay(&s).is_some(), "the hover has a look in {view:?}");
        assert!(super::super::hover::update(&mut s, [-5000.0, -5000.0]) && s.tools.select.hover.is_none(), "a pointer away from every item clears the hover in {view:?}");
    }
}

#[test]
fn a_tool_that_starts_hides_the_hover_of_the_select_tool() {
    let mut s = ready(View::Board);
    let over = item_point(&s);
    super::super::hover::update(&mut s, over);
    assert!(s.tools.select.hover.is_some());
    s.tools.active = Some(super::super::Active::Delete);
    super::super::hover::update(&mut s, over);
    assert!(s.tools.select.hover.is_none(), "a running tool owns the canvas");
}

#[test]
fn a_press_that_moves_under_the_slop_is_a_click_and_one_that_moves_over_it_starts_a_drag_in_both_editors() {
    for view in [View::Board, View::Schematic] {
        let mut s = ready(view);
        s.ui.common.input_mouse_left = DRAG_ANY;
        let at = item_point(&s);
        let drag = |phase, dx: f32| {
            let mut d = Drag::at_point(phase, at[0], at[1], 1200.0, 800.0, 1);
            d.x += dx;
            d.dx = dx;
            d
        };
        let started = |s: &State| s.tools.select.press_due().is_none();
        let mut tx = Tx::default();
        primary(&mut s, &drag(Phase::Down, 0.0), &mut tx);
        primary(&mut s, &drag(Phase::Move, DRAG_SLOP - 1.0), &mut tx);
        assert!(!started(&s), "a move of {} points is no drag in {view:?}", DRAG_SLOP - 1.0);
        primary(&mut s, &drag(Phase::Up, DRAG_SLOP - 1.0), &mut tx);
        assert!(s.tools.select.press_due().is_none() && s.tools.active.is_none() && s.ui.marquee.is_none(), "the release is a click in {view:?}");
        s.tools.select.cancel();
        s.set_selection(HashSet::new());

        primary(&mut s, &drag(Phase::Down, 0.0), &mut tx);
        primary(&mut s, &drag(Phase::Move, DRAG_SLOP + 2.0), &mut tx);
        assert!(started(&s), "a move of {} points starts a drag in {view:?}", DRAG_SLOP + 2.0);
    }
}
