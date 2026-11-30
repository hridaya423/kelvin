use std::collections::{HashMap, HashSet};

use rayon::prelude::*;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::footprint::Footprint;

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

fn part_uuids(fp: &Footprint) -> impl Iterator<Item = Kiid> + '_ {
    std::iter::once(fp.uuid).chain(fp.pads.iter().map(|p| p.uuid)).chain(fp.drawings.iter().map(|d| d.uuid())).chain(fp.zones.iter().map(|z| z.uuid)).chain(fp.points.iter().map(|p| p.uuid))
}

fn part_counts(fp: &Footprint) -> [usize; 5] {
    [fp.pads.len(), fp.drawings.len(), fp.fields.len(), fp.zones.len(), fp.points.len()]
}

#[derive(Default)]
struct Remap {
    tops: [Vec<Option<usize>>; 5],
    shifted: bool,
}

impl Remap {
    fn of(&self, item: ItemId) -> Option<ItemId> {
        let [tracks, drawings, zones, points, footprints] = &self.tops;
        let at = |list: &Vec<Option<usize>>, i: usize| list.get(i).copied().flatten();
        Some(match item {
            ItemId::Track(i) => ItemId::Track(at(tracks, i)?),
            ItemId::Drawing(i) => ItemId::Drawing(at(drawings, i)?),
            ItemId::Zone(i) => ItemId::Zone(at(zones, i)?),
            ItemId::Point(i) => ItemId::Point(at(points, i)?),
            ItemId::Footprint(f) => ItemId::Footprint(at(footprints, f)?),
            ItemId::FpPad(f, i) => ItemId::FpPad(at(footprints, f)?, i),
            ItemId::FpDrawing(f, i) => ItemId::FpDrawing(at(footprints, f)?, i),
            ItemId::FpField(f, i) => ItemId::FpField(at(footprints, f)?, i),
            ItemId::FpZone(f, i) => ItemId::FpZone(at(footprints, f)?, i),
            ItemId::FpPoint(f, i) => ItemId::FpPoint(at(footprints, f)?, i),
            ItemId::BoardOutline => ItemId::BoardOutline,
        })
    }
}

struct Plan {
    remap: Remap,
    released: HashSet<ItemId>,
    painted: HashSet<ItemId>,
}

struct Pairing<'a> {
    wanted: &'a HashSet<Kiid>,
    found: HashSet<Kiid>,
    remap: Remap,
    released: HashSet<ItemId>,
    painted: HashSet<ItemId>,
}

impl Pairing<'_> {
    fn note(&mut self, uuid: Kiid) -> bool {
        let wanted = self.wanted.contains(&uuid);
        if wanted {
            self.found.insert(uuid);
        }
        wanted
    }

    fn pair(&mut self, kind: usize, old: &[Kiid], new: &[Kiid], item: fn(usize) -> ItemId) -> Option<()> {
        let at: HashMap<Kiid, usize> = old.iter().enumerate().map(|(i, &uuid)| (uuid, i)).collect();
        let fresh: HashSet<Kiid> = new.iter().copied().collect();
        if at.len() != old.len() || fresh.len() != new.len() {
            return None;
        }
        let mut map = vec![None; old.len()];
        for (j, uuid) in new.iter().enumerate() {
            let wanted = self.note(*uuid);
            match at.get(uuid) {
                Some(&i) if !wanted => {
                    map[i] = Some(j);
                    self.remap.shifted |= i != j;
                }
                Some(&i) => {
                    self.released.insert(item(i));
                    self.painted.insert(item(j));
                }
                None => {
                    self.painted.insert(item(j));
                }
            }
        }
        for (i, uuid) in old.iter().enumerate() {
            if !fresh.contains(uuid) {
                self.note(*uuid);
                self.released.insert(item(i));
            }
        }
        self.remap.shifted |= old.len() != new.len();
        self.remap.tops[kind] = map;
        Some(())
    }

    fn pair_footprints(&mut self, old: &Board, new: &Board) -> Option<()> {
        let at: HashMap<Kiid, usize> = old.footprints.iter().enumerate().map(|(i, fp)| (fp.uuid, i)).collect();
        let fresh: HashSet<Kiid> = new.footprints.iter().map(|fp| fp.uuid).collect();
        if at.len() != old.footprints.len() || fresh.len() != new.footprints.len() {
            return None;
        }
        let mut map = vec![None; old.footprints.len()];
        for (g, fp) in new.footprints.iter().enumerate() {
            let touched_new = part_uuids(fp).fold(false, |touched, uuid| self.note(uuid) | touched);
            match at.get(&fp.uuid) {
                Some(&f) => {
                    let touched_old = part_uuids(&old.footprints[f]).fold(false, |touched, uuid| self.note(uuid) | touched);
                    if touched_new || touched_old || part_counts(&old.footprints[f]) != part_counts(fp) {
                        self.released.extend(footprint_items(old, f));
                        self.painted.extend(footprint_items(new, g));
                    } else {
                        map[f] = Some(g);
                        self.remap.shifted |= f != g;
                    }
                }
                None => self.painted.extend(footprint_items(new, g)),
            }
        }
        for (f, fp) in old.footprints.iter().enumerate() {
            if !fresh.contains(&fp.uuid) {
                part_uuids(fp).for_each(|uuid| {
                    self.note(uuid);
                });
                self.released.extend(footprint_items(old, f));
            }
        }
        self.remap.shifted |= old.footprints.len() != new.footprints.len();
        self.remap.tops[4] = map;
        Some(())
    }
}

impl BoardScene {
    pub fn patched(mut self, old_board: &Board, board: &Board, inputs: &Inputs, view: ViewOptions, pixels_per_nm: f64, changed: &[Kiid]) -> Result<BoardScene, BoardScene> {
        let Some(plan) = self.plan(old_board, board, inputs, &view, pixels_per_nm, changed) else { return Err(self) };
        self.scene.clear_emphasis();
        self.scene.redraw_whole();
        let old_items = std::mem::take(&mut self.items);
        let owners = Arc::make_mut(&mut self.owners);
        for item in &plan.released {
            for &h in old_items.get(item).map_or(&[][..], |e| e.handles.as_slice()) {
                self.scene.remove(h);
                owners[h.0 as usize] = None;
            }
        }
        let remap = &plan.remap;
        let kept = |item: &ItemId| !plan.released.contains(item);
        self.items = Arc::new(old_items.par_iter().filter(|(item, _)| kept(item)).map(|(&item, e)| (remap.of(item).expect("a kept item has a place on the new board"), e.clone())).collect());
        if remap.shifted {
            owners.par_iter_mut().for_each(|owner| *owner = owner.and_then(|item| remap.of(item)));
        }
        std::thread::spawn(move || drop(old_items));
        self.view = view;
        self.settings = BoardScene::settings_for(&self.view);
        self.pixels_per_nm = pixels_per_nm;
        self.scene.lod_scale = view_scale(pixels_per_nm) as f32;
        self.scene.faint_alpha = self.settings.faint_text_alpha as f32;
        let order: Vec<ItemId> = board_items(board).into_iter().filter(|item| plan.painted.contains(item)).collect();
        let painted: Vec<Painted> = order.par_iter().map(|&item| self.painted(board, inputs, item)).collect();
        for (item, painted) in order.into_iter().zip(painted) {
            self.commit(item, painted);
        }
        self.bounds = self.items.par_iter().filter_map(|(_, e)| e.bounds).reduce_with(|a, b| join_bounds(Some(a), b));
        self.board_page = BoardPage::of(board, self.view.drawing_sheet.clone(), &self.view.file_name);
        self.built = Built::of(board, inputs, &self.view, pixels_per_nm);
        self.repainted.clear();
        self.restyle();
        Ok(self)
    }

    fn plan(&self, old: &Board, board: &Board, inputs: &Inputs, view: &ViewOptions, pixels_per_nm: f64, changed: &[Kiid]) -> Option<Plan> {
        let built = &self.built;
        if !plain(inputs) || !built.plain || !same_painting(&built.view, view) || built.uuids != top_uuids(old) {
            return None;
        }
        let wanted: HashSet<Kiid> = changed.iter().copied().collect();
        let mut pairing = Pairing { wanted: &wanted, found: HashSet::new(), remap: Remap::default(), released: HashSet::new(), painted: HashSet::new() };
        let tracks = |b: &Board| b.tracks.iter().map(|t| t.uuid()).collect::<Vec<Kiid>>();
        let drawings = |b: &Board| b.drawings.iter().map(|d| d.uuid()).collect::<Vec<Kiid>>();
        let zones = |b: &Board| b.zones.iter().map(|z| z.uuid).collect::<Vec<Kiid>>();
        let points = |b: &Board| b.points.iter().map(|p| p.uuid).collect::<Vec<Kiid>>();
        pairing.pair(0, &tracks(old), &tracks(board), ItemId::Track)?;
        pairing.pair(1, &drawings(old), &drawings(board), ItemId::Drawing)?;
        pairing.pair(2, &zones(old), &zones(board), ItemId::Zone)?;
        pairing.pair(3, &points(old), &points(board), ItemId::Point)?;
        pairing.pair_footprints(old, board)?;
        if pairing.found.len() != wanted.len() {
            return None;
        }
        let Pairing { remap, mut released, mut painted, .. } = pairing;
        let mut repaint: Vec<ItemId> = self.repainted.iter().copied().collect();
        repaint.push(ItemId::BoardOutline);
        if built.pixels_per_nm != pixels_per_nm {
            let (a, b) = (view_scale(built.pixels_per_nm), view_scale(pixels_per_nm));
            let (lo, hi) = (a.min(b) * (1.0 - LOD_SLACK), a.max(b) * (1.0 + LOD_SLACK));
            let crossing = |entry: &Entry| entry.handles.iter().any(|&h| (lo..=hi).contains(&f64::from(self.scene.lod_of(h))));
            repaint.extend(self.items.par_iter().filter(|(_, entry)| crossing(entry)).map(|(&item, _)| item).collect::<Vec<ItemId>>());
        }
        for item in repaint {
            if released.contains(&item) || !self.items.contains_key(&item) {
                continue;
            }
            if let Some(new) = remap.of(item) {
                released.insert(item);
                painted.insert(new);
            }
        }
        Some(Plan { remap, released, painted })
    }
}

#[cfg(test)]
mod tests {
    use kelvin_engine::core::pcb_item::{move_item, BoardItem};

    use super::*;

    fn moved(board: &Board, f: usize, delta: V2) -> Board {
        let mut edited = board.clone();
        let mut item = BoardItem::Footprint(edited.footprints[f].clone());
        move_item(&mut item, delta);
        let BoardItem::Footprint(footprint) = item else { unreachable!("a footprint stays a footprint") };
        edited.footprints[f] = footprint;
        let mut track = BoardItem::Track(edited.tracks[0].clone());
        move_item(&mut track, delta);
        let BoardItem::Track(track) = track else { unreachable!("a track stays a track") };
        edited.tracks[0] = track;
        edited
    }

    fn patch(old: &Board, board: &Board, view: &ViewOptions, built: f64, zoom: f64, changed: &[Kiid]) -> BoardScene {
        let plain = Inputs::default();
        let scene = BoardScene::build(old, &plain, view.clone(), built);
        scene.patched(old, board, &plain, view.clone(), zoom, changed).unwrap_or_else(|_| panic!("the edit is patched"))
    }

    #[test]
    fn a_scene_patched_after_an_edit_draws_the_content_of_a_whole_build() {
        let board = kelvin_engine::pcb::parse_board(include_str!("../color_preview_board.kicad_pcb")).expect("the preview board parses");
        let plain = Inputs::default();
        let zoom = 2e-5;
        let f = board.footprints.iter().position(|fp| fp.reference() == "R74").expect("R74 is on the board");
        let edited = moved(&board, f, V2::new(1_270_000, -635_000));
        let (fp, track) = (edited.footprints[f].uuid, edited.tracks[0].uuid());
        let pad = edited.footprints[f].pads[0].uuid;
        let mut deleted = board.clone();
        deleted.footprints.remove(f);
        deleted.tracks.remove(0);
        let removed = [board.footprints[f].uuid, board.tracks[0].uuid()];
        for flipped in [false, true] {
            let view = ViewOptions { flipped, ..ViewOptions::default() };
            let whole = |b: &Board, z: f64| BoardScene::build(b, &plain, view.clone(), z).drawn_digest();
            assert_ne!(whole(&board, zoom), whole(&edited, zoom), "the edit changes the scene, flipped {flipped}");
            assert_eq!(patch(&board, &edited, &view, zoom, zoom, &[fp, track]).drawn_digest(), whole(&edited, zoom), "footprint and track, flipped {flipped}");
            assert_eq!(patch(&board, &edited, &view, zoom, zoom, &[pad, track]).drawn_digest(), whole(&edited, zoom), "named by its pad, flipped {flipped}");
            for other in [zoom / 1000.0, zoom / 50.0, zoom / 4.0, zoom * 6.0, zoom * 200.0] {
                assert_eq!(patch(&board, &edited, &view, zoom, other, &[fp, track]).drawn_digest(), whole(&edited, other), "built at {zoom}, patched at {other}, flipped {flipped}");
            }
            let gone = patch(&board, &deleted, &view, zoom, zoom, &removed);
            assert_eq!(gone.drawn_digest(), whole(&deleted, zoom), "a footprint and a track deleted, flipped {flipped}");
            let back = gone.patched(&deleted, &board, &plain, view.clone(), zoom, &removed).unwrap_or_else(|_| panic!("the undo is patched"));
            assert_eq!(back.drawn_digest(), whole(&board, zoom), "the delete undone, flipped {flipped}");
            let again = back.patched(&board, &edited, &plain, view.clone(), zoom, &[fp, track]).unwrap_or_else(|_| panic!("a move after the undo is patched"));
            assert_eq!(again.drawn_digest(), whole(&edited, zoom), "a move after the undo, flipped {flipped}");
            let styled = ViewOptions { palette: Palette::KiCadClassic, opacity: Opacities { zone: 0.3, ..Opacities::default() }, ..view.clone() };
            let old = BoardScene::build(&board, &plain, styled, zoom);
            assert_eq!(old.patched(&board, &edited, &plain, view.clone(), zoom, &[fp, track]).unwrap_or_else(|_| panic!("colours do not change the painting")).drawn_digest(), whole(&edited, zoom), "built with other colours, flipped {flipped}");
            let mut old = BoardScene::build(&board, &plain, view.clone(), zoom);
            old.set_selected_footprints(&board, &plain, [board.footprints[f].uuid].into_iter().collect());
            assert_eq!(old.patched(&board, &edited, &plain, view.clone(), zoom, &[fp, track]).unwrap_or_else(|_| panic!("a selection painted after the build")).drawn_digest(), whole(&edited, zoom), "with a selection painted after the build, flipped {flipped}");
            let old = BoardScene::build(&board, &plain, view.clone(), zoom);
            assert!(old.patched(&board, &edited, &plain, view.clone(), zoom, &[Kiid::default()]).is_err(), "an unknown id falls back to a whole build");
            let stale = patch(&board, &edited, &view, zoom, zoom, &[fp]).drawn_digest();
            assert_ne!(stale, whole(&edited, zoom), "a change left out of the list stays stale: the list decides");
        }
    }
}
