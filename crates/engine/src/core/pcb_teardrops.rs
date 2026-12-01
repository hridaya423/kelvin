// Port of KiCad 10.0.8 pcbnew/board_commit.cpp: the teardrop part of BOARD_COMMIT::Push.

use std::collections::{BTreeMap, BTreeSet};

use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::item::Drawing;
use crate::pcb::dimension_geom::dimension_bbox;
use crate::pcb::footprint::Footprint;
use crate::pcb::item_bbox::{drawing_bbox, text_bbox};
use crate::pcb::layer::{Lset, PcbLayerId};
use crate::pcb::teardrop::{DirtyCopper, TeardropEdit};
use crate::pcb::track::BoardTrack;
use crate::pcb::zone::Zone;

use super::commit::{Commit, Seen};
use super::design::{DocId, Item};
use super::pcb_item::{BoardItem, BoardRef};
use super::CommandError;

fn copper_layers(board: &Board, set: Lset) -> Vec<PcbLayerId> {
    let board_copper = Lset::all_cu_mask(board.copper_layer_count);
    set.cu_stack().into_iter().filter(|layer| board_copper.contains(*layer)).collect()
}

fn drawing_copper(edit: &mut TeardropEdit, board: &Board, footprint: Option<&Footprint>, drawing: &Drawing) {
    let layers = copper_layers(board, drawing.layer_set());
    if layers.is_empty() {
        return;
    }
    let (bbox, net) = match drawing {
        Drawing::Shape(shape) => (shape.base.bounding_box(board.design.max_error), shape.net),
        Drawing::Dimension(dimension) => (dimension_bbox(board, footprint, dimension), 0),
        _ => match drawing_bbox(board, footprint, drawing) {
            Some(bbox) => (bbox, 0),
            None => return,
        },
    };
    edit.copper.push(DirtyCopper { bbox, net, layers });
}

fn collect(commit: &Commit, board: &Board, max_error: i32) -> TeardropEdit {
    let mut items = Vec::new();
    for (_, before, after) in commit.touched(|doc| doc == DocId::Board) {
        for item in [before, after] {
            if let Some(Seen::Board(item)) = item {
                items.push(item);
            }
        }
    }
    teardrop_edit(board, &items, |track| commit.track_links(track).copied().collect(), |footprint| commit.design().pad_boxes(footprint, max_error))
}

pub fn teardrop_edit(board: &Board, items: &[BoardRef], track_links: impl Fn(&Kiid) -> Vec<Kiid>, pad_boxes: impl Fn(&Footprint) -> std::sync::Arc<Vec<crate::geom::box2::Box2I>>) -> TeardropEdit {
    let mut edit = TeardropEdit::default();
    for &item in items {
        match item {
            BoardRef::Footprint(footprint) => {
                for (pad, &bbox) in footprint.pads.iter().zip(pad_boxes(footprint).iter()) {
                    edit.pads_and_vias.insert(pad.uuid);
                    let layers = copper_layers(board, pad.padstack.layer_set);
                    edit.copper.push(DirtyCopper { bbox, net: pad.net, layers });
                }
                for drawing in &footprint.drawings {
                    drawing_copper(&mut edit, board, Some(footprint), drawing);
                }
                for field in &footprint.fields {
                    let layers = copper_layers(board, Lset::of(&[field.text.layer]));
                    if !layers.is_empty() {
                        edit.copper.push(DirtyCopper { bbox: text_bbox(board, Some(footprint), &field.text), net: 0, layers });
                    }
                }
            }
            BoardRef::Track(BoardTrack::Track(track)) => {
                edit.tracks.insert(track.uuid);
                edit.copper.push(DirtyCopper { bbox: track.bounding_box(board), net: track.net, layers: vec![track.layer] });
                edit.pads_and_vias.extend(track_links(&track.uuid));
            }
            BoardRef::Track(BoardTrack::Via(via)) => {
                edit.pads_and_vias.insert(via.uuid);
                let board_copper = Lset::all_cu_mask(board.copper_layer_count);
                let layers: Vec<PcbLayerId> = board_copper.cu_stack().into_iter().filter(|layer| via.is_on_layer(*layer, board)).collect();
                edit.copper.push(DirtyCopper { bbox: via.bounding_box(), net: via.net, layers });
            }
            BoardRef::Drawing(drawing) => drawing_copper(&mut edit, board, None, drawing),
            _ => {}
        }
    }
    edit
}

pub fn teardrops_possible(board: &Board, anchored: bool, track_enabled: bool) -> bool {
    anchored
        || track_enabled
        || board.footprints.iter().flat_map(|footprint| &footprint.pads).any(|pad| pad.teardrop.enabled)
        || board.tracks.iter().any(|track| matches!(track, BoardTrack::Via(via) if via.teardrop.enabled))
}

pub(super) fn push_hook(commit: &mut Commit) -> Result<(), CommandError> {
    if commit.skips_teardrops() {
        return Ok(());
    }
    let Some(anchors) = commit.teardrop_anchors().cloned() else { return Ok(()) };
    let Some((path, board)) = &commit.design().board else { return Ok(()) };
    if board.legacy_teardrops {
        return Ok(());
    }
    let project = commit.project_file().ok();
    let settings = BoardDesignSettings::load(project, board);
    if !teardrops_possible(board, !anchors.is_empty(), settings.teardrop_track.enabled) {
        return Ok(());
    }
    let edit = collect(commit, board, settings.max_error);
    if edit.copper.is_empty() && edit.pads_and_vias.is_empty() && edit.tracks.is_empty() {
        return Ok(());
    }
    let (path, mut rebuilt) = (path.clone(), (**board).clone());
    let mut taken = commit.design().reader_ids(DocId::Board);
    for id in teardrop_zones(board).keys() {
        taken.remove(id);
    }
    crate::pcb::zone_fill::update_board_teardrops_after_edit(&mut rebuilt, &path, project, &anchors, edit);
    free_teardrop_ids(&mut rebuilt, taken);
    merge_teardrops(commit, &rebuilt)
}

pub fn free_teardrop_ids(rebuilt: &mut Board, mut taken: BTreeSet<Kiid>) {
    for zone in rebuilt.zones.iter_mut().filter(|zone| zone.is_teardrop_area()) {
        // Forced by the item ids of Kelvin's boards: every id is unique, and the id of a teardrop (the combined ids of a track and a pad) can equal the id of another item, so the teardrop takes the next free id.
        while taken.contains(&zone.uuid) {
            zone.uuid.increment();
        }
        taken.insert(zone.uuid);
    }
}

fn teardrop_zones(board: &Board) -> BTreeMap<Kiid, &Zone> {
    board.zones.iter().filter(|zone| zone.is_teardrop_area()).map(|zone| (zone.uuid, zone)).collect()
}

fn merge_teardrops(commit: &mut Commit, rebuilt: &Board) -> Result<(), CommandError> {
    let Some((_, board)) = &commit.design().board else { return Ok(()) };
    let old = teardrop_zones(board);
    let new = teardrop_zones(rebuilt);
    let removed: Vec<Kiid> = old.keys().filter(|id| !new.contains_key(id)).copied().collect();
    let changed: Vec<Zone> = new.iter().filter(|(id, zone)| old.get(id).is_some_and(|before| before != *zone)).map(|(_, zone)| (*zone).clone()).collect();
    let added: Vec<Zone> = rebuilt.zones.iter().filter(|zone| zone.is_teardrop_area() && !old.contains_key(&zone.uuid)).cloned().collect();
    for id in removed {
        commit.remove(DocId::Board, id)?;
    }
    for zone in changed {
        commit.replace(DocId::Board, zone.uuid, Item::Board(BoardItem::Zone(zone)))?;
    }
    for zone in added {
        commit.add(DocId::Board, Item::Board(BoardItem::Zone(zone)))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::pcb_tests::{board, call};
    use super::super::*;

    const PARAMETERS: &str = "(teardrops (best_length_ratio 0.5) (max_length 1) (best_width_ratio 1) (max_width 2) (curved_edges no) (filter_ratio 0.9) (enabled yes) (allow_two_segments yes) (prefer_zone_connections yes))";
    const VIA: &str = "dddddddd-0000-4000-8000-000000000001";
    const TRACK: &str = "dddddddd-0000-4000-8000-000000000002";
    const FAR_VIA: &str = "dddddddd-0000-4000-8000-000000000003";
    const FAR_TRACK: &str = "dddddddd-0000-4000-8000-000000000004";

    fn via(id: &str, x: f64, y: f64) -> String {
        format!("(via (at {x} {y}) (size 1) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") (net \"N1\") {PARAMETERS} (uuid \"{id}\"))")
    }

    fn track(id: &str, x: f64, y: f64) -> String {
        format!("(segment (start {x} {y}) (end {} {y}) (width 0.2) (layer \"F.Cu\") (net \"N1\") (uuid \"{id}\"))", x + 5.0)
    }

    fn add(engine: &mut Engine, text: String) {
        engine.apply_batch(&[call("item.add", json!({ "document": "b.kicad_pcb", "text": text }))]).unwrap();
    }

    fn teardrops(engine: &Engine) -> Vec<crate::pcb::zone::Zone> {
        engine.design().pcb().zones.iter().filter(|zone| zone.is_teardrop_area()).cloned().collect()
    }

    fn two_pairs() -> Engine {
        let mut engine = board("teardrop-edit", "");
        add(&mut engine, via(VIA, 10.0, 10.0));
        add(&mut engine, track(TRACK, 10.0, 10.0));
        add(&mut engine, via(FAR_VIA, 60.0, 60.0));
        add(&mut engine, track(FAR_TRACK, 60.0, 60.0));
        engine
    }

    #[test]
    fn adding_a_track_to_a_via_with_teardrops_creates_the_teardrop() {
        let engine = two_pairs();
        assert_eq!(teardrops(&engine).len(), 2, "one teardrop for each via and track");
    }

    #[test]
    fn moving_a_via_rebuilds_only_its_teardrop_and_undo_restores_it() {
        let mut engine = two_pairs();
        let before = teardrops(&engine);
        let ids = |zones: &[crate::pcb::zone::Zone]| zones.iter().map(|zone| zone.uuid).collect::<Vec<_>>();
        engine.apply_batch(&[call("item.move", json!({ "ids": [VIA], "dx": 0, "dy": 100_000 }))]).unwrap();
        let after = teardrops(&engine);
        assert_eq!(ids(&before), ids(&after));
        let changed: Vec<_> = before.iter().zip(&after).filter(|(old, new)| old != new).collect();
        assert_eq!(changed.len(), 1, "only the teardrop of the moved via changes");
        engine.undo().unwrap();
        assert_eq!(teardrops(&engine), before);
    }

    #[test]
    fn deleting_a_track_removes_its_teardrop_and_keeps_the_other() {
        let mut engine = two_pairs();
        let before = teardrops(&engine);
        engine.apply_batch(&[call("item.delete", json!({ "ids": [TRACK] }))]).unwrap();
        let after = teardrops(&engine);
        assert_eq!(after.len(), 1);
        assert!(before.contains(&after[0]));
    }

    #[test]
    fn a_teardrop_id_that_equals_another_items_id_takes_the_next_free_id() {
        let taken = "00000000-0000-0000-0000-000000000002";
        let mut engine = board("teardrop-id-collision", "");
        add(&mut engine, format!("(gr_line (start 0 0) (end 1 1) (stroke (width 0.1) (type default)) (layer \"Edge.Cuts\") (uuid \"{taken}\"))"));
        add(&mut engine, via("dddddddd-0000-4000-8000-000000000001", 10.0, 10.0));
        add(&mut engine, track("dddddddd-0000-4000-8000-000000000003", 10.0, 10.0));
        let made = teardrops(&engine);
        assert_eq!(made.len(), 1);
        assert_ne!(made[0].uuid.to_string(), taken);
        engine.apply_batch(&[call("item.move", json!({ "ids": ["dddddddd-0000-4000-8000-000000000001"], "dx": 0, "dy": 100_000 }))]).unwrap();
        assert_eq!(teardrops(&engine).iter().map(|zone| zone.uuid).collect::<Vec<_>>(), vec![made[0].uuid]);
    }

    #[test]
    fn locking_a_via_leaves_the_teardrops_alone() {
        let mut engine = two_pairs();
        let before = teardrops(&engine);
        engine.apply_batch(&[call("item.set", json!({ "id": VIA, "property": "locked", "value": true }))]).unwrap();
        assert_eq!(teardrops(&engine), before);
    }

    #[test]
    fn an_edit_gives_the_teardrops_of_a_full_rebuild() {
        let mut engine = two_pairs();
        engine.apply_batch(&[call("item.move", json!({ "ids": [VIA, FAR_TRACK], "dx": 100_000, "dy": 150_000 }))]).unwrap();
        let mut rebuilt = engine.design().pcb().clone();
        let project = crate::project::project_file::ProjectFile::parse("{}").unwrap();
        crate::pcb::zone_fill::update_board_teardrops(&mut rebuilt, std::path::Path::new("none.kicad_pcb"), &project);
        let full: Vec<_> = rebuilt.zones.iter().filter(|zone| zone.is_teardrop_area()).collect();
        let incremental = teardrops(&engine);
        assert_eq!(full.len(), incremental.len());
        for zone in full {
            let found = incremental.iter().find(|other| other.uuid == zone.uuid).expect("the same teardrop ids");
            assert_eq!(found.outline, zone.outline);
        }
    }

    #[test]
    fn copper_text_barcodes_and_dimensions_are_dirty_copper_and_silk_is_not() {
        let item = |layer: &str| {
            format!(
                "(gr_text \"T\" (at 10 10 0) (layer \"{layer}\") (uuid \"dddddddd-0000-4000-8000-0000000000a1\") (effects (font (size 1 1) (thickness 0.15))))
(barcode (at 20 20 0) (layer \"{layer}\") (size 5 5) (text \"a\") (text_height 1) (type qr) (ecc_level M) (hide no) (knockout no) (uuid \"dddddddd-0000-4000-8000-0000000000a2\"))
(dimension (type orthogonal) (layer \"{layer}\") (uuid \"dddddddd-0000-4000-8000-0000000000a3\") (pts (xy 30 30) (xy 40 33)) (height 3) (orientation 0) (format (prefix \"\") (suffix \"\") (units 3) (units_format 1) (precision 4)) (style (thickness 0.2) (arrow_length 1.27) (text_position_mode 0) (arrow_direction outward) (extension_height 0.5) (extension_offset 0.5) (keep_text_aligned yes)) (gr_text \"3\" (at 35 35 0) (layer \"{layer}\") (uuid \"dddddddd-0000-4000-8000-0000000000a4\") (effects (font (size 1 1) (thickness 0.15)))))"
            )
        };
        let dirty = |layer: &str| {
            let text = format!("(kicad_pcb (version 20260206) (generator \"pcbnew\") (generator_version \"10.0\") (general (thickness 1.6)) (paper \"A3\") (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user) (37 \"F.SilkS\" user)) (setup (pad_to_mask_clearance 0)) {})", item(layer));
            let board = crate::pcb::parse_board(&text).expect("the board parses");
            let mut edit = crate::pcb::teardrop::TeardropEdit::default();
            for drawing in &board.drawings {
                super::drawing_copper(&mut edit, &board, None, drawing);
            }
            edit.copper.len()
        };
        assert_eq!(dirty("F.Cu"), 3);
        assert_eq!(dirty("F.SilkS"), 0);
    }
}
