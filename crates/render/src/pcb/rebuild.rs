use std::collections::HashSet;

use rayon::prelude::*;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;

use super::*;

const LOD_SLACK: f64 = 1e-6;

#[derive(Clone)]
pub(super) struct Built {
    view: ViewOptions,
    plain: bool,
    pixels_per_nm: f64,
    uuids: Vec<Kiid>,
}

impl Built {
    pub(super) fn of(board: &Board, inputs: &Inputs, view: &ViewOptions, pixels_per_nm: f64) -> Built {
        Built { view: view.clone(), plain: plain(inputs), pixels_per_nm, uuids: top_uuids(board) }
    }
}

fn same_painting(a: &ViewOptions, b: &ViewOptions) -> bool {
    (&a.display, &a.visibility, a.active_layer, a.high_contrast, a.flipped) == (&b.display, &b.visibility, b.active_layer, b.high_contrast, b.flipped)
        && (&a.net_color_index, &a.selected_footprints, &a.forced_transparency) == (&b.net_color_index, &b.selected_footprints, &b.forced_transparency)
}

fn plain(inputs: &Inputs) -> bool {
    inputs.unconnected.is_empty() && inputs.clearance.is_empty() && inputs.net_names.is_empty()
}

fn top_uuids(board: &Board) -> Vec<Kiid> {
    let tracks = board.tracks.iter().map(|t| t.uuid());
    let drawings = board.drawings.iter().map(|d| d.uuid());
    let zones = board.zones.iter().map(|z| z.uuid);
    let points = board.points.iter().map(|p| p.uuid);
    tracks.chain(drawings).chain(zones).chain(points).chain(board.footprints.iter().map(|f| f.uuid)).collect()
}

fn footprint_items(board: &Board, f: usize) -> impl Iterator<Item = ItemId> {
    let fp = &board.footprints[f];
    let pads = (0..fp.pads.len()).map(move |i| ItemId::FpPad(f, i));
    let drawings = (0..fp.drawings.len()).map(move |i| ItemId::FpDrawing(f, i));
    let fields = (0..fp.fields.len()).map(move |i| ItemId::FpField(f, i));
    let zones = (0..fp.zones.len()).map(move |i| ItemId::FpZone(f, i));
    let points = (0..fp.points.len()).map(move |i| ItemId::FpPoint(f, i));
    std::iter::once(ItemId::Footprint(f)).chain(pads).chain(drawings).chain(fields).chain(zones).chain(points)
}

impl BoardScene {
    pub fn rebuild(mut old: BoardScene, board: &Board, inputs: &Inputs, view: ViewOptions, pixels_per_nm: f64, changed: &[Kiid]) -> BoardScene {
        let Some(repaint) = old.repaint_for(board, inputs, &view, pixels_per_nm, changed) else {
            drop(old);
            return BoardScene::build(board, inputs, view, pixels_per_nm);
        };
        old.scene.settle();
        let built = BoardScene::build_with(board, inputs, view, pixels_per_nm, |bs, items| bs.copied_runs(&old, board, inputs, items, &repaint));
        std::thread::spawn(move || drop(old));
        built
    }

    fn repaint_for(&self, board: &Board, inputs: &Inputs, view: &ViewOptions, pixels_per_nm: f64, changed: &[Kiid]) -> Option<HashSet<ItemId>> {
        let built = &self.built;
        if !plain(inputs) || !built.plain || !same_painting(&built.view, view) || built.uuids != top_uuids(board) {
            return None;
        }
        let items = board_items(board);
        if items.len() != self.items.len() || !items.iter().all(|item| self.items.contains_key(item)) {
            return None;
        }
        let wanted: HashSet<Kiid> = changed.iter().copied().collect();
        let mut found: HashSet<Kiid> = HashSet::new();
        let mut repaint = self.repainted.clone();
        repaint.insert(ItemId::BoardOutline);
        if built.pixels_per_nm != pixels_per_nm {
            let (a, b) = (view_scale(built.pixels_per_nm), view_scale(pixels_per_nm));
            let (lo, hi) = (a.min(b) * (1.0 - LOD_SLACK), a.max(b) * (1.0 + LOD_SLACK));
            let crossing = |entry: &Entry| entry.handles.iter().any(|&h| (lo..=hi).contains(&f64::from(self.scene.lod_of(h))));
            repaint.extend(self.items.par_iter().filter(|(_, entry)| crossing(entry)).map(|(&item, _)| item).collect::<Vec<ItemId>>());
        }
        let mut mark = |uuid: Kiid, item: ItemId, repaint: &mut HashSet<ItemId>| {
            if wanted.contains(&uuid) {
                found.insert(uuid);
                repaint.insert(item);
            }
        };
        board.tracks.iter().enumerate().for_each(|(i, t)| mark(t.uuid(), ItemId::Track(i), &mut repaint));
        board.drawings.iter().enumerate().for_each(|(i, d)| mark(d.uuid(), ItemId::Drawing(i), &mut repaint));
        board.zones.iter().enumerate().for_each(|(i, z)| mark(z.uuid, ItemId::Zone(i), &mut repaint));
        board.points.iter().enumerate().for_each(|(i, p)| mark(p.uuid, ItemId::Point(i), &mut repaint));
        for (f, fp) in board.footprints.iter().enumerate() {
            let parts = std::iter::once(fp.uuid).chain(fp.pads.iter().map(|p| p.uuid)).chain(fp.drawings.iter().map(|d| d.uuid())).chain(fp.zones.iter().map(|z| z.uuid)).chain(fp.points.iter().map(|p| p.uuid));
            let hits: Vec<Kiid> = parts.filter(|uuid| wanted.contains(uuid)).collect();
            if !hits.is_empty() {
                found.extend(hits);
                repaint.extend(footprint_items(board, f));
            }
        }
        (found.len() == wanted.len()).then_some(repaint)
    }

    fn copied_runs(&self, old: &BoardScene, board: &Board, inputs: &Inputs, items: &[ItemId], repaint: &HashSet<ItemId>) -> Vec<Painted> {
        let mut keys: Vec<Option<(i32, Paint)>> = vec![None; old.scene.layer_count()];
        for (&key, &id) in &old.layers {
            keys[id.0 as usize] = Some(key);
        }
        items
            .par_chunks(RUN_ITEMS)
            .map(|run| {
                let mut out = Painted::default();
                for &item in run {
                    if repaint.contains(&item) {
                        self.paint_into(board, inputs, item, &mut out);
                    } else {
                        old.copy_into(item, &keys, &mut out);
                    }
                }
                out
            })
            .collect()
    }

    fn copy_into(&self, item: ItemId, keys: &[Option<(i32, Paint)>], out: &mut Painted) {
        let entry = &self.items[&item];
        for &handle in &entry.handles {
            let placed = self.scene.placed(handle);
            let (layer, paint) = keys[placed.layer.0 as usize].expect("an item's shape lies on a board layer");
            if let Some(image) = placed.image {
                out.images.push((out.prims.len(), image));
            }
            out.prims.push(PaintedPrim { layer, paint: Paint { net_color: placed.tint as u16, ..paint }, lod: f64::from(placed.lod[0]), fade: f64::from(placed.lod[1]) });
            out.encoded.push_encoded(placed.prims, placed.tris);
        }
        out.items.push((entry.handles.len(), entry.deps, entry.bounds));
        if let Some(b) = entry.bounds {
            out.bounds = Some(join_bounds(out.bounds, b));
        }
    }
}

#[cfg(test)]
mod tests {
    use kelvin_engine::core::pcb_item::{move_item, BoardItem};

    use super::*;

    fn moved(board: &Board, f: usize, delta: V2) -> Board {
        let mut edited = board.clone();
        let mut item = BoardItem::Footprint((*edited.footprints[f]).clone());
        move_item(&mut item, delta);
        let BoardItem::Footprint(footprint) = item else { unreachable!("a footprint stays a footprint") };
        edited.footprints[f] = footprint.into();
        let mut track = BoardItem::Track(edited.tracks[0].clone());
        move_item(&mut track, delta);
        let BoardItem::Track(track) = track else { unreachable!("a track stays a track") };
        edited.tracks[0] = track;
        edited
    }

    #[test]
    fn a_scene_rebuilt_from_the_old_one_after_an_edit_of_items_equals_a_whole_build() {
        let board = kelvin_engine::pcb::parse_board(include_str!("../color_preview_board.kicad_pcb")).expect("the preview board parses");
        let plain = Inputs::default();
        let zoom = 2e-5;
        let f = board.footprints.iter().position(|fp| fp.reference() == "R74").expect("R74 is on the board");
        let edited = moved(&board, f, V2::new(1_270_000, -635_000));
        let (fp, track) = (edited.footprints[f].uuid, edited.tracks[0].uuid());
        let pad = edited.footprints[f].pads[0].uuid;
        for flipped in [false, true] {
            let view = ViewOptions { flipped, ..ViewOptions::default() };
            let whole = BoardScene::build(&edited, &plain, view.clone(), zoom).digest();
            let old = BoardScene::build(&board, &plain, view.clone(), zoom);
            let stale = BoardScene::build(&board, &plain, view.clone(), zoom).digest();
            assert_ne!(stale, whole, "the edit changes the scene, flipped {flipped}");
            assert!(old.repaint_for(&edited, &plain, &view, zoom, &[fp, track]).is_some(), "an edit of items is rebuilt in place");
            assert_eq!(BoardScene::rebuild(old, &edited, &plain, view.clone(), zoom, &[fp, track]).digest(), whole, "footprint and track, flipped {flipped}");
            let old = BoardScene::build(&board, &plain, view.clone(), zoom);
            assert_eq!(BoardScene::rebuild(old, &edited, &plain, view.clone(), zoom, &[pad, track]).digest(), whole, "named by its pad, flipped {flipped}");
            for other in [zoom / 1000.0, zoom / 50.0, zoom / 4.0, zoom * 6.0, zoom * 200.0] {
                let old = BoardScene::build(&board, &plain, view.clone(), zoom);
                let wanted = BoardScene::build(&edited, &plain, view.clone(), other).digest();
                assert_eq!(BoardScene::rebuild(old, &edited, &plain, view.clone(), other, &[fp, track]).digest(), wanted, "built at {zoom}, rebuilt at {other}, flipped {flipped}");
            }
            let styled = ViewOptions { palette: Palette::KiCadClassic, opacity: Opacities { zone: 0.3, ..Opacities::default() }, ..view.clone() };
            let old = BoardScene::build(&board, &plain, styled, zoom);
            assert!(old.repaint_for(&edited, &plain, &view, zoom, &[fp, track]).is_some(), "colours do not change the painting");
            assert_eq!(BoardScene::rebuild(old, &edited, &plain, view.clone(), zoom, &[fp, track]).digest(), whole, "built with other colours, flipped {flipped}");
            let mut old = BoardScene::build(&board, &plain, view.clone(), zoom);
            old.set_selected_footprints(&board, &plain, [board.footprints[f].uuid].into_iter().collect());
            assert_eq!(BoardScene::rebuild(old, &edited, &plain, view.clone(), zoom, &[fp, track]).digest(), whole, "with a selection painted after the build, flipped {flipped}");
            let old = BoardScene::build(&board, &plain, view.clone(), zoom);
            assert!(old.repaint_for(&edited, &plain, &view, zoom, &[Kiid::default()]).is_none(), "an unknown id falls back to a whole build");
            assert_eq!(BoardScene::rebuild(old, &edited, &plain, view.clone(), zoom, &[Kiid::default()]).digest(), whole, "fallback, flipped {flipped}");
            let old = BoardScene::build(&board, &plain, view.clone(), zoom);
            assert_ne!(BoardScene::rebuild(old, &edited, &plain, view.clone(), zoom, &[fp]).digest(), whole, "a change left out of the list stays stale: the list decides");
        }
    }
}
