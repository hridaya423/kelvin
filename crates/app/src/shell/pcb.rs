use std::collections::{HashMap, HashSet};

use kelvin_app::canvas::fit_scale;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::connectivity::ConnectivityData;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::layer::{Lset, PcbLayerId};
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_render::pcb::paint::board_outline_loops;
use kelvin_render::pcb::{BoardScene, Inputs, ItemId, Palette, ViewOptions, board_items};
use kelvin_render::{Emphasis, Scene};

use super::model::LayerRow;
use super::sheets::{box_of, join};

const REPAINT_ZOOM_STEP: f64 = 0.05;

/// The board view: KiCad's board painter as an incremental scene. The board canvas holds the scene; each change hands it
/// back to the builder for the call.
pub struct Pcb {
    builder: BoardScene,
    inputs: Inputs,
    highlighted: Vec<ItemId>,
    /// The box that zoom-to-fit frames: the board outline, else everything drawn.
    pub extent: (V2, V2),
}

impl Pcb {
    /// Builds the scene for a canvas of `viewport` points that shows the whole board. Connectivity decides which pads and
    /// vias keep copper on their unconnected layers.
    pub fn new(board: &Board, view: ViewOptions, viewport: [f64; 2], margin: f64) -> (Pcb, Scene) {
        let mut connectivity = ConnectivityData::default();
        connectivity.algo.build(board);
        let inputs = Inputs::from_connectivity(board, &connectivity);
        let outline = outline_box(board);
        let zoom = outline.map_or(1e-5, |(lo, hi)| fit_scale(lo, hi, viewport, margin));
        let mut builder = BoardScene::build(board, &inputs, view, zoom);
        let extent = outline.or(builder.bounds()).unwrap_or((V2::ZERO, V2::ZERO));
        let scene = std::mem::replace(&mut builder.scene, Scene::new([0.0; 3]));
        (Pcb { builder, inputs, highlighted: Vec::new(), extent }, scene)
    }

    /// Runs `change` on the builder with the canvas scene inside it, then lights the selection again, because a repaint
    /// gives an item new primitives.
    fn with(&mut self, scene: &mut Scene, change: impl FnOnce(&mut BoardScene, &Inputs)) {
        std::mem::swap(scene, &mut self.builder.scene);
        change(&mut self.builder, &self.inputs);
        for &item in &self.highlighted {
            self.builder.set_emphasis(item, Emphasis::Highlight);
        }
        std::mem::swap(scene, &mut self.builder.scene);
    }

    /// Paints the items whose level of detail changes at the new zoom, once the zoom has moved far enough to matter.
    pub fn set_zoom(&mut self, scene: &mut Scene, board: &Board, points_per_nm: f64) -> bool {
        if (points_per_nm / self.builder.pixels_per_nm()).ln().abs() < REPAINT_ZOOM_STEP {
            return false;
        }
        self.with(scene, |b, inputs| b.set_zoom(board, inputs, points_per_nm));
        true
    }

    pub fn show(&mut self, scene: &mut Scene, board: &Board, layers: Lset, active: i32, palette: Palette) {
        self.with(scene, |b, inputs| {
            let mut visibility = b.view().visibility.clone();
            visibility.layers = layers;
            b.set_visibility(board, inputs, visibility);
            b.set_active_layer(board, inputs, active, b.view().high_contrast);
            if b.view().palette != palette {
                b.set_palette(palette);
            }
        });
    }

    pub fn step_layer_alpha(&mut self, scene: &mut Scene, layer: i32, up: bool) -> bool {
        let mut stepped = false;
        self.with(scene, |b, _| stepped = b.step_layer_alpha(layer, up));
        stepped
    }

    pub fn layer_color(&self, layer: i32) -> Color4d {
        self.builder.settings().layer_color(layer)
    }

    /// The selected item under `at`: the smallest one whose primitives pass within `slop`. A footprint's pads, graphics
    /// and fields select the footprint.
    pub fn item_at(&self, scene: &Scene, board: &Board, at: V2, slop: i32) -> Option<Kiid> {
        let hits: HashSet<_> = scene.hit_test(at, slop).into_iter().collect();
        let mut best: Option<(i128, Kiid)> = None;
        for item in board_items(board) {
            let handles = self.builder.handles(item);
            if !handles.iter().any(|h| hits.contains(h)) {
                continue;
            }
            let (Some(id), Some((lo, hi))) = (owner(board, item), box_of(scene, handles)) else { continue };
            let area = i128::from(hi.x - lo.x) * i128::from(hi.y - lo.y);
            if best.is_none_or(|(a, _)| area < a) {
                best = Some((area, id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// The items whose boxes lie inside `lo`..`hi`, or touch it when `touching`.
    pub fn items_in(&self, scene: &Scene, board: &Board, lo: V2, hi: V2, touching: bool) -> Vec<Kiid> {
        let mut boxes: HashMap<Kiid, (V2, V2)> = HashMap::new();
        for item in board_items(board) {
            let (Some(id), Some(b)) = (owner(board, item), box_of(scene, self.builder.handles(item))) else { continue };
            boxes.entry(id).and_modify(|a| *a = join(*a, b)).or_insert(b);
        }
        boxes
            .into_iter()
            .filter(|&(_, (a, b))| {
                if touching { a.x <= hi.x && b.x >= lo.x && a.y <= hi.y && b.y >= lo.y } else { a.x >= lo.x && b.x <= hi.x && a.y >= lo.y && b.y <= hi.y }
            })
            .map(|(id, _)| id)
            .collect()
    }

    pub fn bounds(&self, scene: &Scene, board: &Board, ids: &HashSet<Kiid>) -> Option<(V2, V2)> {
        board_items(board)
            .into_iter()
            .filter(|&item| owner(board, item).is_some_and(|id| ids.contains(&id)))
            .filter_map(|item| box_of(scene, self.builder.handles(item)))
            .reduce(join)
    }

    /// Selected items draw bright and the rest dims; with no selection on the board everything draws as usual.
    pub fn emphasize(&mut self, scene: &mut Scene, board: &Board, selected: &HashSet<Kiid>) {
        let lit: Vec<ItemId> = board_items(board).into_iter().filter(|&item| owner(board, item).is_some_and(|id| selected.contains(&id))).collect();
        let any = !lit.is_empty();
        let dark = std::mem::replace(&mut self.highlighted, lit);
        self.with(scene, |b, _| {
            for item in dark {
                b.set_emphasis(item, Emphasis::Normal);
            }
        });
        scene.dim_normal = any;
    }
}

/// The id that selecting `item` selects.
fn owner(board: &Board, item: ItemId) -> Option<Kiid> {
    match item {
        ItemId::Track(i) => Some(board.tracks[i].uuid()),
        ItemId::Drawing(i) => Some(board.drawings[i].uuid()),
        ItemId::Zone(i) => Some(board.zones[i].uuid),
        ItemId::Point(i) => Some(board.points[i].uuid),
        ItemId::Footprint(f) | ItemId::FpPad(f, _) | ItemId::FpDrawing(f, _) | ItemId::FpField(f, _) | ItemId::FpZone(f, _) | ItemId::FpPoint(f, _) => {
            Some(board.footprints[f].uuid)
        }
        ItemId::BoardOutline => None,
    }
}

fn outline_box(board: &Board) -> Option<(V2, V2)> {
    board_outline_loops(board, board.design.max_error).into_iter().flatten().map(|p| (p, p)).reduce(join)
}

/// The board layers that the layer rows show.
pub fn visible_layers(rows: &[LayerRow]) -> Lset {
    Lset::of(&rows.iter().filter(|l| l.visible).map(|l| PcbLayerId(i32::from(l.id.0))).collect::<Vec<_>>())
}

/// The ids among `ids` that name items on the board, in board order.
pub fn on_board(board: &Board, ids: &HashSet<Kiid>) -> Vec<Kiid> {
    let footprints = board.footprints.iter().map(|f| f.uuid);
    let drawings = board.drawings.iter().map(Drawing::uuid);
    let tracks = board.tracks.iter().map(BoardTrack::uuid);
    let zones = board.zones.iter().map(|z| z.uuid);
    let points = board.points.iter().map(|p| p.uuid);
    footprints.chain(drawings).chain(tracks).chain(zones).chain(points).filter(|id| ids.contains(id)).collect()
}
