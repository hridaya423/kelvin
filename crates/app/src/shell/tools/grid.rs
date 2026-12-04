// Port of KiCad 10.0.8 common/tool/grid_helper.cpp (Align, computeNearest), pcbnew/tools/pcb_grid_helper.cpp
// (BestSnapAnchor with the snap lines of the angle snap mode, computeAnchors with the magnetic settings KiCad ships:
// graphics on, pads and tracks only in the track tool) and common/preview_items/snap_indicator.cpp with
// common/origin_viewitem.cpp (the snap marker) and common/preview_items/anchor_debug.cpp (the anchors that the key
// EnableSnapAnchorsDebug of the advanced settings shows).

use std::collections::BTreeSet;
use std::sync::OnceLock;

use kelvin_engine::action::construction_manager::{ConstructionItem, ConstructionManager};
use kelvin_engine::action::grid_helper::{GridHelper, GridHelperGrids, SNAPPABLE};
use kelvin_engine::action::snap_line_manager::SnapLineManager;
use kelvin_engine::core::ViaMagnetic;
use kelvin_engine::action::pcb_grid_helper::{AnchorSpec, get_item_grid, pad_anchors, track_anchors};
use kelvin_engine::geom::V2;
use kelvin_engine::geom::vector2d::V2D;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::geom::point_types::{PT_CENTER, PT_CORNER, PT_END, PT_INTERSECTION, PT_MID, PT_NONE, PT_ON_ELEMENT, PT_QUADRANT};
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::expr::item::ItemId;
use kelvin_engine::pcb::layer::PcbLayerId;
use kelvin_engine::pcb::shape::{EdaShape, ShapeType};
use kelvin_engine::properties::ItemRef;
use kelvin_render::{Handle, Scene, SlotsStamp};
use rune::{Color, El, LineCap, Mods, Shape, canvas, el, text};

use super::super::{State, View};
use super::{Active, board, construction, per_point, screen};
use crate::theme::text as ty;

const SNAP_SIZE: f64 = 25.0;
const SNAP_HYSTERESIS: f64 = 5.0;
const INDICATOR: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub pos: V2,
    pub types: i32,
}

impl Anchor {
    fn distance(self, at: V2) -> f64 {
        f64::from(self.pos.x - at.x).hypot(f64::from(self.pos.y - at.y))
    }
}

pub fn align(p: V2, grid: f64, origin: V2) -> V2 {
    if grid <= 0.0 {
        return p;
    }
    GridHelper { manual_grid: V2D::new(grid, grid), manual_origin: origin, ..GridHelper::default() }.align(p)
}

#[derive(Clone, Debug, Default)]
pub struct Snapper {
    pub item: Option<Anchor>,
    pub lines: SnapLineManager,
    pub construction: ConstructionManager,
    pub clones: Vec<(Kiid, serde_json::Value)>,
    pub references: Vec<V2>,
    pub debug: Option<Box<DebugAnchors>>,
}

#[derive(Clone, Debug, Default)]
pub struct DebugAnchors {
    pub anchors: Vec<V2>,
    pub nearest: Option<V2>,
}

pub fn snap_line_directions(mode: i32) -> &'static [V2] {
    const DEG45: [V2; 4] = [V2::new(1, 0), V2::new(0, 1), V2::new(1, 1), V2::new(1, -1)];
    const DEG90: [V2; 2] = [V2::new(1, 0), V2::new(0, 1)];
    match mode {
        1 => &DEG45,
        2 => &DEG90,
        _ => &[],
    }
}

pub fn grid_size(s: &State, kind: GridHelperGrids) -> i64 {
    let current = s.grid();
    let Some(settings) = super::window(s).map(|window| &window.grid) else { return current };
    if !settings.overrides_enabled {
        return current;
    }
    let (on, index) = match kind {
        GridHelperGrids::Connectable => (settings.override_connected, settings.override_connected_idx),
        GridHelperGrids::Wires => (settings.override_wires, settings.override_wires_idx),
        GridHelperGrids::Vias => (settings.override_vias, settings.override_vias_idx),
        GridHelperGrids::Text => (settings.override_text, settings.override_text_idx),
        GridHelperGrids::Graphics => (settings.override_graphics, settings.override_graphics_idx),
        GridHelperGrids::Current => return current,
    };
    let listed = usize::try_from(index).ok().and_then(|index| settings.grids.get(index));
    listed.filter(|_| on).map_or(current, |grid| super::super::grid_nm(&grid.x))
}

pub fn with_sheet_grids(s: &State, mut args: serde_json::Value) -> serde_json::Value {
    let sizes = [
        ("grid_current", GridHelperGrids::Current),
        ("grid_connectable", GridHelperGrids::Connectable),
        ("grid_wires", GridHelperGrids::Wires),
        ("grid_text", GridHelperGrids::Text),
        ("grid_graphics", GridHelperGrids::Graphics),
    ];
    for (name, kind) in sizes {
        args[name] = grid_size(s, kind).into();
    }
    args
}

pub fn selection_grid(s: &State, ids: &[Kiid]) -> GridHelperGrids {
    let Some(host) = board::host(s) else { return GridHelperGrids::Current };
    let b = host.board;
    let mut kinds = ids.iter().filter_map(|id| board::item_by_uuid(s, &host, id)).map(|item| get_item_grid(Some(&item.view(b))));
    let Some(first) = kinds.next() else { return GridHelperGrids::Current };
    std::iter::once(first).chain(kinds).fold(first, |largest, kind| if grid_size(s, kind) > grid_size(s, largest) { kind } else { largest })
}

pub fn via_snap(s: &State, mouse: V2, mods: Mods) -> Option<V2> {
    if mods.shift {
        return None;
    }
    let editor = super::editor(s);
    let use_grid = !mods.cmd && super::grid_snapping(s);
    let step = grid_size(s, GridHelperGrids::Current) as f64 / editor.nm_per_iu();
    let manual_grid = if use_grid { V2D::new(step, step) } else { V2D::new(0.0, 0.0) };
    let helper = GridHelper { manual_grid, manual_origin: editor.grid_origin(s), manual_grid_snapping: use_grid, ..GridHelper::default() };
    let (pads, tracks, graphics) = magnetic_settings(s);
    let magnetic = ViaMagnetic { tracks: tracks != NO_EFFECT, pads: pads != NO_EFFECT, graphics };
    s.engine.as_ref()?.via_snap_position(mouse, &helper, magnetic)
}

pub fn best_snap(s: &State, at: V2, mods: Mods, snapper: &mut Snapper, keep: &dyn Fn(Kiid) -> bool) -> (V2, Option<Anchor>) {
    best_snap_on(s, at, mods, snapper, keep, GridHelperGrids::Current)
}

pub fn best_snap_on(s: &State, at: V2, mods: Mods, snapper: &mut Snapper, keep: &dyn Fn(Kiid) -> bool, kind: GridHelperGrids) -> (V2, Option<Anchor>) {
    best_snap_at(s, at, mods, snapper, keep, kind, construction::now_ms())
}

pub fn best_snap_at(s: &State, at: V2, mods: Mods, snapper: &mut Snapper, keep: &dyn Fn(Kiid) -> bool, kind: GridHelperGrids, now_ms: u64) -> (V2, Option<Anchor>) {
    snap(s, at, mods, snapper, keep, kind, now_ms, true)
}

pub fn snap_point(s: &State, at: V2, mods: Mods) -> V2 {
    snap(s, at, mods, &mut Snapper::default(), &|_| true, GridHelperGrids::Current, construction::now_ms(), false).0
}

fn snap(s: &State, at: V2, mods: Mods, snapper: &mut Snapper, keep: &dyn Fn(Kiid) -> bool, kind: GridHelperGrids, now_ms: u64, proposes: bool) -> (V2, Option<Anchor>) {
    let editor = super::editor(s);
    let use_grid = !mods.cmd && super::grid_snapping(s);
    let pixel = per_point(s);
    let grid = s.grid() as f64 / editor.nm_per_iu();
    let snap_scale = SNAP_SIZE * pixel;
    let snap_range = if use_grid { snap_scale.min(grid) } else { snap_scale }.round();
    let hysteresis = (SNAP_HYSTERESIS * pixel).round();
    let (snap_in, snap_out) = ((snap_range - hysteresis).max(0.0), snap_range + hysteresis);
    let grid_step = grid_size(s, kind) as f64 / editor.nm_per_iu();
    let nearest_grid = if use_grid { align(at, grid_step, editor.grid_origin(s)) } else { at };
    if mods.shift {
        snapper.item = None;
        snapper.lines.set_snap_line_end(None);
        return (nearest_grid, None);
    }
    let half = (snap_range / 2.0) as i32;
    let anchors = editor.anchors(s, V2::new(at.x - half, at.y - half), V2::new(at.x + half, at.y + half), keep);
    if s.ui.advanced.enable_snap_anchors_debug {
        snapper.debug.get_or_insert_with(Default::default).anchors = anchors.iter().map(|anchor| anchor.pos).collect();
    }
    let mut anchors = anchors;
    anchors.extend(snapper.references.iter().filter(|point| (at.x - half..=at.x + half).contains(&point.x) && (at.y - half..=at.y + half).contains(&point.y)).map(|&pos| Anchor { pos, types: PT_NONE }));
    let mut nearest = anchors.into_iter().min_by(|a, c| a.distance(at).total_cmp(&c.distance(at)));
    if s.ui.advanced.enable_snap_anchors_debug {
        snapper.debug.get_or_insert_with(Default::default).nearest = nearest.map(|anchor| anchor.pos);
    }
    let extensions = s.ui.advanced.enable_extension_snaps && matches!(s.ui.view, View::Board | View::Footprint);
    let mut built = None;
    if extensions {
        snapper.construction.set_timeout_ms(u64::from(s.ui.advanced.extension_snap_timeout_ms));
        snapper.construction.tick(now_ms);
        if nearest.is_some_and(|anchor| anchor.distance(at) <= snap_in) || snapper.construction.has_active_construction() {
            built = engine_anchor(s, at, &snapper.construction.get_construction_items(), &snapper.clones, use_grid, keep);
            if let Some(constructed) = built.as_ref().filter(|built| built.constructed)
                && nearest.is_none_or(|anchor| constructed.anchor.distance(at) < anchor.distance(at))
            {
                nearest = Some(constructed.anchor);
            }
        }
    }
    if board::host(s).is_some() {
        let snap_dist = nearest.into_iter().chain(snapper.item).map(|anchor| anchor.distance(at)).min_by(f64::total_cmp);
        let grid = if use_grid { V2D::new(grid_step, grid_step) } else { V2D::new(0.0, 0.0) };
        let helper = GridHelper { manual_grid: grid, manual_origin: editor.grid_origin(s), manual_grid_snapping: use_grid, snap_line_manager: snapper.lines.clone(), ..GridHelper::default() };
        let on_line = helper
            .snap_line_manager
            .get_nearest_snap_line_point(at, nearest_grid, snap_dist.map(|dist| dist as i32), snap_range as i32, grid, helper.get_origin())
            .or_else(|| helper.snap_to_construction_lines(at, nearest_grid, grid, snap_range));
        if let Some(point) = on_line.filter(|_| !nearest.is_some_and(|anchor| anchor.distance(at) <= snap_in)) {
            snapper.lines.set_snap_line_end(Some(point));
            if !snapper.references.contains(&point) {
                return (point, None);
            }
        }
    }
    if let Some(held) = snapper.item {
        if held.distance(at) <= snap_out {
            if let Some(reference) = nearest.filter(|anchor| snapper.references.contains(&anchor.pos) && anchor.distance(at) <= snap_range) {
                snapper.lines.set_snap_line_origin(reference.pos);
            }
            snapper.lines.set_snapped_anchor(held.pos);
            return (held.pos, Some(held));
        }
        snapper.item = None;
    }
    let reference = nearest.filter(|anchor| anchor.distance(at) <= snap_in && snapper.references.contains(&anchor.pos));
    if let Some(anchor) = reference {
        snapper.lines.set_snap_line_origin(anchor.pos);
    }
    match nearest {
        Some(anchor) if anchor.distance(at) <= snap_in && reference.is_none() => {
            if let Some(real) = built.filter(|built| !built.constructed && built.anchor.pos == anchor.pos) {
                snapper.construction.propose_construction_items(construction::temporary_batch(&real.items), false, now_ms);
            }
            snapper.item = Some(anchor);
            snapper.lines.set_snapped_anchor(anchor.pos);
            (anchor.pos, Some(anchor))
        }
        _ => {
            snapper.lines.set_snap_line_end(None);
            if extensions && reference.is_none() && proposes {
                let hovered = construction::hover_batch(s, at, keep);
                if hovered.is_empty() || !s.ui.advanced.extension_snap_activate_on_hover {
                    snapper.construction.cancel_proposal();
                } else {
                    snapper.construction.propose_construction_items(hovered, false, now_ms);
                }
            }
            match on_element(s, at, use_grid, keep) {
                Some(pos) => (pos, Some(Anchor { pos, types: PT_ON_ELEMENT })),
                None => (nearest_grid, None),
            }
        }
    }
}

struct Built {
    anchor: Anchor,
    items: Vec<Kiid>,
    constructed: bool,
}

fn snap_args(s: &State, at: V2, use_grid: bool, keep: &dyn Fn(Kiid) -> bool) -> Option<serde_json::Value> {
    let active = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone())?;
    let magnetic = Magnetic::of(s);
    let world = board::mirror(s, at);
    let skip: Vec<String> = s.selected.iter().filter(|id| !keep(**id)).map(Kiid::to_string).collect();
    let grid = s.grid();
    let mut args = serde_json::json!({
        "point": [world.x, world.y],
        "layers": [active],
        "pixel": per_point(s),
        "grid": [grid, grid],
        "grid_origin": [board::mirror(s, super::editor(s).grid_origin(s)).x, board::mirror(s, super::editor(s).grid_origin(s)).y],
        "use_grid": use_grid,
        "grid_snapping": use_grid,
        "magnetic_pads": magnetic.pads,
        "magnetic_tracks": magnetic.tracks,
        "magnetic_graphics": magnetic.graphics,
        "all_layers": s.snap_all_layers(),
    });
    if !skip.is_empty() {
        args["skip"] = serde_json::json!(skip);
    }
    Some(args)
}

fn snap_query(s: &State, args: &serde_json::Value) -> Option<serde_json::Value> {
    let host = board::host(s)?;
    if host.footprint_editor {
        return kelvin_engine::core::snap_board(host.board, args).ok();
    }
    s.engine.as_ref()?.query("board.snap", args).ok()
}

fn engine_anchor(s: &State, at: V2, items: &[ConstructionItem], clones: &[(Kiid, serde_json::Value)], use_grid: bool, keep: &dyn Fn(Kiid) -> bool) -> Option<Built> {
    let mut args = snap_args(s, at, use_grid, keep)?;
    args["construction"] = items
        .iter()
        .map(|entry| {
            let mut item = serde_json::json!({ "id": entry.item.to_string(), "extension_only": entry.extension_only });
            if let Some((_, geometry)) = clones.iter().find(|(id, _)| *id == entry.item) {
                item["geometry"] = geometry.clone();
            }
            item
        })
        .collect();
    let answer = snap_query(s, &args)?;
    if answer["snapped"] != "anchor" {
        return None;
    }
    let [x, y] = [0, 1].map(|k| answer["point"][k].as_i64().unwrap_or(0) as i32);
    let names = answer["types"].as_array()?;
    let types = [("center", PT_CENTER), ("end", PT_END), ("mid", PT_MID), ("quadrant", PT_QUADRANT), ("corner", PT_CORNER), ("intersection", PT_INTERSECTION)]
        .into_iter()
        .filter(|(name, _)| names.iter().any(|listed| listed == name))
        .fold(PT_NONE, |all, (_, bit)| all | bit);
    let items = answer["items"].as_array()?.iter().filter_map(|id| id.as_str().and_then(Kiid::parse)).collect();
    Some(Built { anchor: Anchor { pos: board::mirror(s, V2::new(x, y)), types }, items, constructed: answer["constructed"].as_bool()? })
}

fn on_element(s: &State, at: V2, use_grid: bool, keep: &dyn Fn(Kiid) -> bool) -> Option<V2> {
    if use_grid || !matches!(s.ui.view, View::Board | View::Footprint) {
        return None;
    }
    let args = snap_args(s, at, false, keep)?;
    let answer = snap_query(s, &args)?;
    if answer["snapped"] != "element" {
        return None;
    }
    let [x, y] = [0, 1].map(|k| answer["point"][k].as_i64().unwrap_or(0) as i32);
    Some(board::mirror(s, V2::new(x, y)))
}

pub fn board_anchors(s: &State, lo: V2, hi: V2, keep: &dyn Fn(Kiid) -> bool) -> Vec<Anchor> {
    let Some(host) = board::host(s) else { return Vec::new() };
    let (pcb, b) = (host.pcb, host.board);
    let scene = &s.canvases[host.canvas].scene;
    let top = |item: ItemId| host.top(item).uuid(b);
    let mut items: Vec<ItemId> = scene.query(lo, hi).into_iter().filter_map(|h| pcb.item_of(h).and_then(board::engine_item)).filter(|&i| keep(top(i))).collect();
    items.sort();
    items.dedup();
    if !s.snap_all_layers() {
        let active = PcbLayerId(i32::from(s.doc.active_layer.0));
        items.retain(|item| item.is_on_layer(b, active));
    }
    let footprints: BTreeSet<usize> = items.iter().filter_map(|i| i.parent_footprint()).collect();
    let mut out = Vec::new();
    for f in footprints {
        footprint_anchors(s, &host, f, &mut out);
    }
    let magnetic = Magnetic::of(s);
    for item in items {
        item_anchors(b, item, magnetic, &mut out);
    }
    for anchor in &mut out {
        anchor.pos = board::mirror(s, anchor.pos);
    }
    out
}

fn footprint_anchors(s: &State, host: &board::Host, f: usize, out: &mut Vec<Anchor>) {
    let fp = &host.board.footprints[f];
    out.extend(fp.points.iter().map(|p| Anchor { pos: p.pos, types: PT_CENTER }));
    out.push(Anchor { pos: fp.pos, types: PT_CENTER });
    let scene = &s.canvases[host.canvas].scene;
    let live = || part_handles(host, f).filter_map(|h| scene.bounds(h)).reduce(super::super::sheets::join);
    let parts = match part_boxes(s, host) {
        Some(boxes) => boxes.box_of(scene, host, f, live),
        None => live(),
    };
    if let Some((lo, hi)) = parts {
        let center = board::mirror(s, V2::new(lo.x + (hi.x - lo.x) / 2, lo.y + (hi.y - lo.y) / 2));
        let grid = s.grid() as f64;
        if f64::from(center.x - fp.pos.x).hypot(f64::from(center.y - fp.pos.y)) > grid * std::f64::consts::SQRT_2 {
            out.push(Anchor { pos: center, types: PT_CENTER });
        }
    }
}

fn part_handles<'a>(host: &'a board::Host, f: usize) -> impl Iterator<Item = Handle> + 'a {
    let fp = &host.board.footprints[f];
    let parts = (0..fp.pads.len()).map(move |p| kelvin_render::pcb::ItemId::FpPad(f, p)).chain((0..fp.drawings.len()).map(move |d| kelvin_render::pcb::ItemId::FpDrawing(f, d)));
    parts.flat_map(|part| host.pcb.handles(part).iter().copied())
}

pub struct PartBoxes {
    stamp: SlotsStamp,
    revision: u64,
    moving: Vec<u32>,
    boxes: Vec<OnceLock<PartBox>>,
}

#[derive(Clone, Copy)]
enum PartBox {
    Fixed(Option<(V2, V2)>),
    Carried(Option<(V2, V2)>, V2),
    Live,
}

impl PartBoxes {
    pub fn current(s: &State, kept: Option<PartBoxes>) -> Option<PartBoxes> {
        let host = board::host(s).filter(|host| !host.footprint_editor)?;
        let scene = &s.canvases[host.canvas].scene;
        let revision = s.engine.as_ref()?.revision();
        if let Some(kept) = kept.filter(|kept| kept.fits(scene, revision)) {
            return Some(kept);
        }
        let boxes = (0..host.board.footprints.len()).map(|_| OnceLock::new()).collect();
        Some(PartBoxes { stamp: scene.slots_stamp(), revision, moving: scene.moving_handles().to_vec(), boxes })
    }

    fn fits(&self, scene: &Scene, revision: u64) -> bool {
        self.revision == revision && scene.slots_stamp() == self.stamp && scene.moving_handles() == self.moving.as_slice()
    }

    fn box_of(&self, scene: &Scene, host: &board::Host, f: usize, live: impl Fn() -> Option<(V2, V2)>) -> Option<(V2, V2)> {
        let Some(cell) = self.boxes.get(f) else { return live() };
        let entry = *cell.get_or_init(|| {
            let (mut shown, mut moving) = (0, 0);
            for h in part_handles(host, f).filter(|&h| scene.bounds(h).is_some()) {
                shown += 1;
                moving += usize::from(scene.handle_moves(h));
            }
            match moving {
                0 => PartBox::Fixed(live()),
                _ if moving == shown => PartBox::Carried(live(), scene.moved()),
                _ => PartBox::Live,
            }
        });
        match entry {
            PartBox::Fixed(parts) => parts,
            PartBox::Carried(parts, by) => parts.map(|(lo, hi)| (lo - by + scene.moved(), hi - by + scene.moved())),
            PartBox::Live => live(),
        }
    }
}

fn part_boxes<'a>(s: &'a State, host: &board::Host) -> Option<&'a PartBoxes> {
    let Some(Active::Move(m)) = &s.tools.active else { return None };
    let boxes = m.boxes.as_ref()?;
    let revision = s.engine.as_ref()?.revision();
    (!host.footprint_editor && boxes.fits(&s.canvases[host.canvas].scene, revision)).then_some(boxes)
}

#[derive(Clone, Copy)]
struct Magnetic {
    pads: bool,
    tracks: bool,
    graphics: bool,
}

pub const NO_EFFECT: i32 = 0;

fn magnetic_settings(s: &State) -> (i32, i32, bool) {
    if s.ui.view == View::Footprint {
        let settings = &s.ui.footprint_editor;
        (settings.editing_magnetic_pads, NO_EFFECT, settings.editing_magnetic_graphics)
    } else {
        let settings = &s.ui.pcbnew;
        (settings.editing_magnetic_pads, settings.editing_magnetic_tracks, settings.editing_magnetic_graphics)
    }
}
const CAPTURE_ALWAYS: i32 = 2;

impl Magnetic {
    fn of(s: &State) -> Magnetic {
        let (pads, tracks, graphics) = magnetic_settings(s);
        Magnetic { pads: pads == CAPTURE_ALWAYS, tracks: tracks == CAPTURE_ALWAYS, graphics }
    }
}

fn snappable(specs: Vec<AnchorSpec>) -> impl Iterator<Item = Anchor> {
    specs.into_iter().filter(|spec| spec.flags & SNAPPABLE != 0).map(|spec| Anchor { pos: spec.pos, types: spec.point_type })
}

fn item_anchors(b: &Board, item: ItemId, magnetic: Magnetic, out: &mut Vec<Anchor>) {
    match item.view(b) {
        ItemRef::PcbShape(shape) if magnetic.graphics => shape_anchors(&shape.base, out),
        ItemRef::PcbTextBox(textbox) if magnetic.graphics => shape_anchors(&textbox.shape, out),
        ItemRef::Pad(pad) if magnetic.pads => {
            for layer in pad.padstack.unique_layers() {
                out.extend(snappable(pad_anchors(pad, layer, b.design.max_error, false)));
            }
        }
        ItemRef::Via(via) if magnetic.tracks => out.push(Anchor { pos: via.pos, types: PT_CENTER }),
        ItemRef::Track(track) if magnetic.tracks => out.extend(snappable(track_anchors(track, false))),
        ItemRef::Target(target) => out.push(Anchor { pos: target.pos, types: PT_CENTER }),
        ItemRef::Point(point) => out.push(Anchor { pos: point.pos, types: PT_CENTER }),
        ItemRef::Zone(zone) => out.extend(zone.outline.iter().flat_map(|chain| chain.points.iter()).map(|&pos| Anchor { pos, types: PT_CORNER })),
        ItemRef::Dimension(dimension) => out.extend([dimension.start, dimension.end].map(|pos| Anchor { pos, types: PT_NONE })),
        _ => {}
    }
}

fn shape_anchors(shape: &EdaShape, out: &mut Vec<Anchor>) {
    let mid = |a: V2, c: V2| V2::new(a.x + (c.x - a.x) / 2, a.y + (c.y - a.y) / 2);
    let (start, end) = (shape.start, shape.end);
    match shape.shape {
        ShapeType::Circle => {
            let r = f64::from(end.x - start.x).hypot(f64::from(end.y - start.y)).round() as i32;
            out.push(Anchor { pos: start, types: PT_CENTER });
            out.extend([V2::new(start.x - r, start.y), V2::new(start.x + r, start.y), V2::new(start.x, start.y - r), V2::new(start.x, start.y + r)].map(|pos| Anchor { pos, types: PT_QUADRANT }));
        }
        ShapeType::Arc => {
            out.extend([Anchor { pos: start, types: PT_END }, Anchor { pos: end, types: PT_END }, Anchor { pos: shape.arc_mid(), types: PT_MID }, Anchor { pos: shape.arc_center, types: PT_CENTER }]);
        }
        ShapeType::Rectangle => {
            let corners = [start, V2::new(end.x, start.y), end, V2::new(start.x, end.y)];
            out.push(Anchor { pos: mid(start, end), types: PT_CENTER });
            for k in 0..4 {
                out.push(Anchor { pos: corners[k], types: PT_CORNER });
                out.push(Anchor { pos: mid(corners[k], corners[(k + 1) % 4]), types: PT_MID });
            }
        }
        ShapeType::Segment => out.extend([Anchor { pos: start, types: PT_END }, Anchor { pos: end, types: PT_END }, Anchor { pos: mid(start, end), types: PT_MID }]),
        ShapeType::Poly => out.extend(shape.poly.iter().flatten().flat_map(|chain| chain.points.iter()).map(|&pos| Anchor { pos, types: PT_CORNER })),
        ShapeType::Bezier => out.extend([Anchor { pos: start, types: PT_END }, Anchor { pos: end, types: PT_END }]),
    }
}

pub fn indicator(s: &State, anchor: Anchor, color: Color) -> Shape {
    let p = screen(s, anchor.pos);
    let r = INDICATOR;
    let ring = |c: [f32; 2], radius: f32| (0..=32).map(|k| {
        let a = k as f32 / 32.0 * std::f32::consts::TAU;
        [c[0] + radius * a.cos(), c[1] + radius * a.sin()]
    }).collect::<Vec<_>>();
    let line = |shape: Shape, a: [f32; 2], b: [f32; 2]| shape.line(a, b, 1.0, LineCap::Butt, color);
    let mut shape = Shape::new().stroke_with(ring(p, r), false, 1.0, LineCap::Butt, color);
    shape = line(shape, [p[0] - r, p[1]], [p[0] + r, p[1]]);
    shape = line(shape, [p[0], p[1] - r], [p[0], p[1] + r]);
    let icon = [p[0] + 24.0, p[1] + 10.0];
    let node_radius = INDICATOR / 8.0;
    let node = |shape: Shape, c: [f32; 2]| shape.fill(ring(c, node_radius), color);
    let size = INDICATOR;
    if anchor.types & PT_CORNER != 0 {
        let corner = [icon[0] - size / 2.0 + node_radius, icon[1] - size / 2.0 + node_radius];
        shape = line(shape, corner, [corner[0] + size - node_radius, corner[1]]);
        shape = line(shape, corner, [corner[0], corner[1] + size - node_radius]);
        shape = node(shape, corner);
    } else if anchor.types & PT_END != 0 {
        let start = [icon[0] - (size / 2.0 - node_radius), icon[1]];
        shape = node(shape, start);
        shape = line(shape, start, [start[0] + size - node_radius, start[1]]);
    } else if anchor.types & PT_MID != 0 {
        shape = node(shape, icon);
        shape = line(shape, [icon[0] - size / 2.0, icon[1]], [icon[0] + size / 2.0, icon[1]]);
    } else if anchor.types & PT_CENTER != 0 {
        shape = shape.stroke_with(ring(icon, size / 4.0), false, 1.0, LineCap::Butt, color);
        shape = line(shape, [icon[0] - size / 2.0, icon[1]], [icon[0] + size / 2.0, icon[1]]);
        shape = line(shape, [icon[0], icon[1] - size / 2.0], [icon[0], icon[1] + size / 2.0]);
    } else if anchor.types & PT_ON_ELEMENT != 0 {
        shape = node(shape, [icon[0] + size / 4.0, icon[1]]);
        shape = line(shape, [icon[0] - size / 2.0, icon[1]], [icon[0] + size / 2.0, icon[1]]);
    } else if anchor.types & PT_QUADRANT != 0 {
        let quad = [icon[0], icon[1] - (size / 2.0 - node_radius)];
        let radius = size - node_radius * 2.0;
        let center = [quad[0], quad[1] + radius];
        let arc: Vec<[f32; 2]> = (0..=24).map(|k| {
            let a = (-160.0 + 140.0 * k as f32 / 24.0).to_radians();
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        }).collect();
        shape = node(shape, quad).stroke_with(arc, false, 1.0, LineCap::Butt, color);
    }
    shape
}

pub fn guides(s: &State, snapper: &Snapper) -> Option<El> {
    const DASH: f32 = 8.0;
    const REACH: f32 = 3000.0;
    let debug = s.ui.advanced.enable_snap_anchors_debug && snapper.debug.as_ref().is_some_and(|debug| !debug.anchors.is_empty());
    if snapper.lines.get_snap_line_origin().is_none() && !snapper.construction.has_active_construction() && !debug {
        return None;
    }
    let color = s.theme.c.accent;
    let guides = if snapper.lines.get_snap_line_origin().is_some() { snapper.lines.snap_guides(true) } else { Vec::new() };
    let shape = guides.into_iter().fold(Shape::new(), |shape, guide| {
        let width = if guide.highlighted { 2.0 } else { 1.0 };
        let (from, to) = (screen(s, guide.segment.a), screen(s, guide.segment.b));
        let length = (to[0] - from[0]).hypot(to[1] - from[1]);
        let unit = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
        let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
        let at = |along: f32| [middle[0] + unit[0] * along, middle[1] + unit[1] * along];
        (0..(REACH / DASH) as i32).fold(shape, |shape, step| {
            let start = -REACH + step as f32 * 2.0 * DASH;
            shape.line(at(start), at(start + DASH), width, LineCap::Butt, color)
        })
    });
    let shape = construction::draw(s, &snapper.construction.get_construction_items(), &snapper.clones, shape, color);
    if !debug {
        return Some(canvas(shape).key("snap-guides").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    }
    let (shape, labels) = anchor_debug(s, snapper, shape);
    Some(el().key("snap-guides").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(canvas(shape).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))).children(labels))
}

fn anchor_debug(s: &State, snapper: &Snapper, shape: Shape) -> (Shape, Vec<El>) {
    const YELLOW: Color = Color { r: 1.0, g: 1.0, b: 0.0, a: 1.0 };
    const RED: Color = Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
    let Some(debug) = snapper.debug.as_deref() else { return (shape, Vec::new()) };
    let mut counts: std::collections::BTreeMap<(i32, i32), usize> = std::collections::BTreeMap::new();
    for anchor in &debug.anchors {
        *counts.entry((anchor.x, anchor.y)).or_default() += 1;
    }
    let mut shape = shape;
    let mut labels = Vec::new();
    for (&(x, y), &count) in &counts {
        let at = V2::new(x, y);
        let color = if debug.nearest == Some(at) { RED } else { YELLOW };
        let p = screen(s, at);
        let ring: Vec<[f32; 2]> = (0..=16).map(|k| {
            let a = k as f32 / 16.0 * std::f32::consts::TAU;
            [p[0] + 3.0 * a.cos(), p[1] + 3.0 * a.sin()]
        }).collect();
        shape = shape.stroke_with(ring, false, 1.0, LineCap::Butt, color);
        labels.push(text(count.to_string()).key(format!("anchor-count-{x}-{y}")).font(ty::MICRO).color(color).pin(Some(p[0] + 6.0), Some(p[1] - 6.0), None, None));
    }
    let total = debug.anchors.len();
    labels.push(text(format!("Current snap anchors: {total}")).key("anchor-total").font(ty::LABEL).color(s.theme.c.ink).pin(Some(20.0), None, None, Some(48.0)));
    (shape, labels)
}

pub fn marker(s: &State, anchor: Anchor) -> El {
    canvas(indicator(s, anchor, s.theme.c.accent)).key("snap").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

#[cfg(test)]
#[path = "snap_drag_tests.rs"]
mod snap_drag_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snap_mark_of_each_kind_of_anchor_looks_different() {
        use crate::shell::{State, View};
        let mut s = State::blank();
        s.set_view(View::Board);
        let kinds = [PT_CORNER, PT_END, PT_MID, PT_CENTER, PT_ON_ELEMENT, PT_QUADRANT];
        let looks: Vec<String> = kinds.iter().map(|&types| format!("{:?}", indicator(&s, Anchor { pos: V2::ZERO, types }, rune::Color::TRANSPARENT))).collect();
        for (a, b) in (0..kinds.len()).flat_map(|a| (a + 1..kinds.len()).map(move |b| (a, b))) {
            assert_ne!(looks[a], looks[b], "kind {} and kind {} have the same mark", kinds[a], kinds[b]);
        }
    }

    #[test]
    fn align_rounds_to_the_grid_about_the_origin() {
        assert_eq!(align(V2::new(1_240_000, -760_000), 500_000.0, V2::ZERO), V2::new(1_000_000, -1_000_000));
        assert_eq!(align(V2::new(1_260_000, 0), 500_000.0, V2::new(10, 0)), V2::new(1_500_010, 0));
    }

    #[test]
    fn the_snap_to_grid_setting_of_the_gal_panel_decides_whether_the_tools_snap_to_the_grid() {
        use crate::shell::tools::grid_snapping;
        use crate::shell::{State, View};
        use kelvin_engine::geom::V2;
        let mut s = State::blank();
        s.set_view(View::Board);
        let at = V2::new(1_234_567, 7_654_321);
        let snapped = |s: &State| best_snap(s, at, rune::Mods::default(), &mut Snapper::default(), &|_| true).0;
        for (snap, shown, snaps) in [(0, true, true), (0, false, true), (1, true, true), (1, false, false), (2, true, false), (2, false, false)] {
            let grid = &mut s.ui.pcbnew.base.window.inner.grid;
            (grid.snap, grid.show) = (snap, shown);
            assert_eq!(grid_snapping(&s), snaps, "snap {snap}, grid shown {shown}");
            assert_eq!(snapped(&s) != at, snaps, "snap {snap}, grid shown {shown}: the pointer position {}", if snaps { "moves to a grid point" } else { "stays where it is" });
        }
        s.set_view(View::Gerber);
        assert!(grid_snapping(&s), "a view without an editor grid keeps the default");
    }

    #[test]
    fn the_footprint_editor_reads_its_own_magnetic_settings_and_the_board_editor_reads_its_own() {
        use crate::shell::{State, View};
        let mut s = State::blank();
        s.ui.pcbnew.editing_magnetic_pads = NO_EFFECT;
        s.ui.pcbnew.editing_magnetic_graphics = false;
        s.ui.footprint_editor.editing_magnetic_pads = CAPTURE_ALWAYS;
        s.ui.footprint_editor.editing_magnetic_graphics = true;
        s.set_view(View::Footprint);
        let footprint = Magnetic::of(&s);
        assert!(footprint.pads && footprint.graphics && !footprint.tracks, "the footprint editor snaps by its own settings and has no tracks");
        s.set_view(View::Board);
        let board = Magnetic::of(&s);
        assert!(!board.pads && !board.graphics, "the board editor keeps its own settings");
    }

    use std::path::Path;

    use kelvin_engine::pcb::expr::item::all_items;
    use crate::shell::keymap::Action;
    use crate::shell::{State, open};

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

    fn uuid_where(s: &State, wanted: GridHelperGrids) -> Kiid {
        let b = board::host(s).unwrap().board;
        all_items(b).into_iter().find(|item| get_item_grid(Some(&item.view(b))) == wanted).map(|item| item.uuid(b)).unwrap()
    }

    #[test]
    fn item_grids_apply_only_while_the_overrides_are_on_and_the_move_takes_the_largest_grid_of_the_selection() {
        let Some(mut s) = board() else { return crate::test_skip::skipped() };
        let current = s.grid();
        let listed = |s: &State, index: usize| crate::shell::grid_nm(&s.ui.pcbnew.base.window.inner.grid.grids[index].x);
        let (wide, narrow) = {
            let sizes: Vec<(usize, i64)> = (0..s.ui.pcbnew.base.window.inner.grid.grids.len()).map(|index| (index, listed(&s, index))).collect();
            (sizes.iter().filter(|(_, size)| *size > current).map(|(index, _)| *index).next().expect("a grid wider than the current one"), sizes.iter().filter(|(_, size)| *size < current).map(|(index, _)| *index).next().expect("a grid finer than the current one"))
        };
        {
            let grid = &mut s.ui.pcbnew.base.window.inner.grid;
            grid.overrides_enabled = false;
            (grid.override_connected, grid.override_connected_idx) = (true, wide as i32);
            (grid.override_wires, grid.override_wires_idx) = (true, narrow as i32);
            (grid.override_vias, grid.override_vias_idx) = (false, 0);
        }
        assert_eq!(grid_size(&s, GridHelperGrids::Connectable), current, "with the overrides off every item takes the current grid");
        let schematic = s.ui.eeschema.base.window.inner.grid.overrides_enabled;
        s.run(Action::ToggleGridOverrides);
        assert!(s.ui.pcbnew.base.window.inner.grid.overrides_enabled && s.ui.eeschema.base.window.inner.grid.overrides_enabled == schematic, "each editor keeps its own flag");
        assert_eq!(grid_size(&s, GridHelperGrids::Connectable), listed(&s, wide));
        assert_eq!(grid_size(&s, GridHelperGrids::Wires), listed(&s, narrow));
        assert_eq!(grid_size(&s, GridHelperGrids::Vias), current, "an item kind whose override is off takes the current grid");
        assert_eq!(grid_size(&s, GridHelperGrids::Current), current);

        let (footprint, track) = (uuid_where(&s, GridHelperGrids::Connectable), uuid_where(&s, GridHelperGrids::Wires));
        assert_eq!(selection_grid(&s, &[track, footprint]), GridHelperGrids::Connectable, "the largest grid of the items wins");
        assert_eq!(selection_grid(&s, &[track]), GridHelperGrids::Wires);

        let at = V2::new(12_345_678, 23_456_789);
        let origin = super::super::editor(&s).grid_origin(&s);
        let size = listed(&s, wide);
        let placed = best_snap_on(&s, at, Mods::default(), &mut Snapper::default(), &|_| false, GridHelperGrids::Connectable).0;
        assert_eq!(((placed.x - origin.x) as i64 % size, (placed.y - origin.y) as i64 % size), (0, 0), "the point lands on the override grid");
        let plain = best_snap(&s, at, Mods::default(), &mut Snapper::default(), &|_| false).0;
        assert_eq!((plain.x - origin.x) as i64 % current, 0, "the current grid stays for items without an override");

        s.run(Action::ToggleGridOverrides);
        assert_eq!(grid_size(&s, GridHelperGrids::Connectable), current, "the toggle turns the overrides off again");
    }

    #[test]
    fn the_schematic_snaps_to_the_grids_of_the_overrides_and_to_the_current_grid_without_them() {
        let Some(mut s) = board() else { return crate::test_skip::skipped() };
        s.set_view(crate::shell::View::Schematic);
        let sizes = |s: &State| {
            let args = with_sheet_grids(s, serde_json::json!({}));
            ["grid_current", "grid_connectable", "grid_wires", "grid_text", "grid_graphics"].map(|name| args[name].as_i64().unwrap())
        };
        let current = s.grid();
        assert!(s.ui.eeschema.base.window.inner.grid.overrides_enabled, "the stock schematic overrides are on");
        let stock = sizes(&s);
        assert_eq!((stock[1], stock[2], stock[3], stock[4]), (1_270_000, 1_270_000, 254_000, current), "connectable items and wires on 50 mils, text on 10 mils, graphics on the current grid");
        s.ui.eeschema.base.window.inner.grid.overrides_enabled = false;
        assert_eq!(sizes(&s), [current; 5], "without the overrides every item takes the current grid");
        let slot = crate::shell::grid_slot(crate::shell::View::Schematic);
        s.ui.grid[slot] = s.ui.grids[slot].iter().position(|&size| size < 1_270_000).unwrap();
        let finer = s.grid();
        assert!(finer < current);
        let (document, _) = crate::shell::palette::form::sheet_of(&s);
        let reply = s.engine.as_ref().unwrap().query("grid.snap", &with_sheet_grids(&s, serde_json::json!({ "document": document.unwrap(), "at": [700_000, 1_900_000], "grid": "connectable" }))).unwrap();
        assert_eq!(reply["grid"].as_i64(), Some(finer), "the engine snaps to the grid that the editor shows");
    }

    #[test]
    fn align_to_grid_in_the_schematic_uses_the_grid_that_the_editor_shows() {
        use kelvin_engine::core::Call;
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = board() else { return crate::test_skip::skipped() };
        s.set_view(crate::shell::View::Schematic);
        let (document, _) = crate::shell::palette::form::sheet_of(&s);
        let document = document.unwrap();
        s.engine_call(Call { command: "label.add".into(), args: serde_json::json!({ "document": document, "kind": "label", "text": "GRID", "at": [127_300_000, 127_700_000] }) });
        let id = *s.last_added.iter().next().expect("the label is added");
        let position = |s: &State| {
            let design = s.engine.as_ref().unwrap().design();
            s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap()).items.iter().find_map(|item| match item {
                SchItem::Label(label) if label.uuid == id => Some(label.text.pos),
                _ => None,
            })
        };
        let align = |s: &mut State| s.engine_call(Call { command: "item.align_to_grid".into(), args: serde_json::json!({ "ids": [id.to_string()] }) });
        align(&mut s);
        let stock = position(&s).unwrap();
        assert_eq!((stock.x % 12_700, stock.y % 12_700), (0, 0), "the stock grid is 50 mils: {stock:?}");
        s.engine.as_mut().unwrap().undo().unwrap();
        s.ui.eeschema.base.window.inner.grid.overrides_enabled = false;
        let slot = crate::shell::grid_slot(crate::shell::View::Schematic);
        s.ui.grid[slot] = s.ui.grids[slot].iter().position(|&size| size == 254_000).expect("the 10 mil grid is in the list");
        align(&mut s);
        let fine = position(&s).unwrap();
        assert_eq!((fine.x % 2_540, fine.y % 2_540), (0, 0), "the 10 mil grid is 2,540 internal units: {fine:?}");
        assert_ne!(fine, stock, "the label follows the grid that the editor shows, not the stock 50 mils");
    }
}
