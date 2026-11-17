use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use kelvin_app::canvas::fit_scale;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::connectivity::{ConnectivityData, UnconnectedEdge};
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::layer::{Lset, PcbLayerId};
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::LAYER_RATSNEST;
use kelvin_render::pcb::paint::board_outline_loops;
use kelvin_render::pcb::{BoardScene, HighContrastMode, Inputs, ItemId, Opacities, Palette, ViewOptions, Visibility, board_items};
use kelvin_render::{Emphasis, LayerId, LayerStyle, Scene, Shape};
use rune::Waker;

use super::model::LayerRow;
use super::sheets::{box_of, join};

const REPAINT_ZOOM_STEP: f64 = 0.05;
/// `CROSS_SIZE` of pcbnew/ratsnest/ratsnest_view_item.cpp: the half size of the cross for an edge of zero length.
const CROSS_SIZE: i32 = 200_000;

/// The board view: KiCad's board painter as an incremental scene. The board canvas holds the scene; each change hands it
/// back to the builder for the call.
pub struct Pcb {
    builder: BoardScene,
    inputs: Inputs,
    highlighted: Vec<(ItemId, Emphasis)>,
    ratsnest: LayerId,
    edges: Vec<UnconnectedEdge>,
    /// The box that zoom-to-fit frames: the board outline, else everything drawn.
    pub extent: (V2, V2),
}

/// What the board view takes from connectivity: the pads and vias without copper on their unconnected layers, and the
/// ratsnest.
pub struct Connected {
    inputs: Inputs,
    edges: Vec<UnconnectedEdge>,
}

/// Builds connectivity on a copy of the board, as `BOARD::BuildConnectivity` builds it after a load, on its own thread;
/// `waker` wakes the window when it is ready.
pub fn spawn_connectivity(mut board: Board, waker: Option<Waker>) -> Receiver<Connected> {
    let (send, result) = channel();
    std::thread::Builder::new()
        .name("kelvin-connectivity".into())
        .spawn(move || {
            let started = Instant::now();
            let mut connectivity = ConnectivityData::build(&mut board);
            let inputs = Inputs::from_connectivity(&board, &connectivity);
            let edges = connectivity.unconnected_edges();
            eprintln!("kelvin: connectivity {:.0} ms, {} ratsnest lines", started.elapsed().as_secs_f64() * 1000.0, edges.len());
            let _ = send.send(Connected { inputs, edges });
            if let Some(waker) = waker {
                waker();
            }
        })
        .expect("the connectivity thread starts");
    result
}

impl Pcb {
    /// Builds the scene for a canvas of `viewport` points that shows the whole board, before connectivity is known.
    pub fn new(board: &Board, view: ViewOptions, viewport: [f64; 2], margin: f64) -> (Pcb, Scene) {
        let inputs = Inputs::default();
        let outline = outline_box(board);
        let zoom = outline.map_or(1e-5, |(lo, hi)| fit_scale(lo, hi, viewport, margin));
        let outline = outline.map(|(lo, hi)| if view.flipped { (V2::new(-hi.x, lo.y), V2::new(-lo.x, hi.y)) } else { (lo, hi) });
        let mut builder = BoardScene::build(board, &inputs, view, zoom);
        let extent = outline.or(builder.bounds()).unwrap_or((V2::ZERO, V2::ZERO));
        let mut scene = std::mem::replace(&mut builder.scene, Scene::new([0.0; 3]));
        let ratsnest = scene.add_layer(ratsnest_style(&builder));
        (Pcb { builder, inputs, highlighted: Vec::new(), ratsnest, edges: Vec::new(), extent }, scene)
    }

    /// Paints the pads and vias that lose copper on unconnected layers again, and draws the ratsnest.
    pub fn connect(&mut self, scene: &mut Scene, board: &Board, connected: Connected) {
        self.inputs = connected.inputs;
        let stripped: HashSet<Kiid> = self.inputs.unconnected.iter().map(|&(uuid, _)| uuid).collect();
        let items: Vec<ItemId> = board_items(board).into_iter().filter(|&item| flashed(board, item).is_some_and(|uuid| stripped.contains(&uuid))).collect();
        self.with(scene, |b, inputs| {
            for &item in &items {
                b.update_item(board, inputs, item);
            }
        });
        self.edges = connected.edges;
        self.draw_ratsnest(scene);
    }

    fn draw_ratsnest(&self, scene: &mut Scene) {
        let flipped = self.builder.view().flipped;
        let side = |p: V2| if flipped { V2::new(-p.x, p.y) } else { p };
        for edge in self.edges.iter().filter(|e| e.visible) {
            draw_ratsnest_edge(scene, self.ratsnest, side(edge.source_pos), side(edge.target_pos));
        }
    }

    /// Runs `change` on the builder with the canvas scene inside it, then lights the selection again, because a repaint
    /// gives an item new primitives.
    fn with(&mut self, scene: &mut Scene, change: impl FnOnce(&mut BoardScene, &Inputs)) {
        std::mem::swap(scene, &mut self.builder.scene);
        change(&mut self.builder, &self.inputs);
        for &(item, emphasis) in &self.highlighted {
            self.builder.set_emphasis(item, emphasis);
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
                b.set_palette(palette, None);
            }
        });
        scene.set_layer_style(self.ratsnest, ratsnest_style(&self.builder));
    }

    /// The layers panel's options: hidden objects, per-type opacity, and how inactive layers draw.
    pub fn appear(&mut self, scene: &mut Scene, board: &Board, hidden: &HashSet<i32>, opacity: Opacities, mode: HighContrastMode) {
        self.with(scene, |b, inputs| {
            let visibility = Visibility { hidden_elements: hidden.clone(), ..b.view().visibility.clone() };
            b.set_visibility(board, inputs, visibility);
            b.set_active_layer(board, inputs, b.view().active_layer, mode);
            if b.view().opacity != opacity {
                b.set_opacity(opacity);
            }
        });
        scene.set_layer_style(self.ratsnest, ratsnest_style(&self.builder));
    }

    /// `PCB_BASE_FRAME::SetDisplayOptions` with `m_FlipBoardView` changed: the scene and the ratsnest drawn mirrored.
    pub fn flip(&mut self, scene: &mut Scene, board: &Board, flipped: bool) {
        let view = ViewOptions { flipped, ..self.builder.view().clone() };
        let dim = scene.dim_normal;
        self.with(scene, |b, inputs| b.set_view(board, inputs, view));
        scene.dim_normal = dim;
        let (lo, hi) = self.extent;
        self.extent = (V2::new(-hi.x, lo.y), V2::new(-lo.x, hi.y));
        self.ratsnest = scene.add_layer(ratsnest_style(&self.builder));
        self.draw_ratsnest(scene);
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
        self.smallest_at(scene, board, at, slop, |item| owner(board, item))
    }

    /// What `of` gives for the smallest item, among those it gives a value for, whose primitives pass within `slop`.
    fn smallest_at<T>(&self, scene: &Scene, board: &Board, at: V2, slop: i32, of: impl Fn(ItemId) -> Option<T>) -> Option<T> {
        let hits: HashSet<_> = scene.hit_test(at, slop).into_iter().collect();
        board_items(board)
            .into_iter()
            .filter(|&item| self.builder.handles(item).iter().any(|h| hits.contains(h)))
            .filter_map(|item| {
                let (lo, hi) = box_of(scene, self.builder.handles(item))?;
                Some((i128::from(hi.x - lo.x) * i128::from(hi.y - lo.y), of(item)?))
            })
            .min_by_key(|&(area, _)| area)
            .map(|(_, value)| value)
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

    /// The net under `at`: the net of the smallest pad, track, via, or zone whose primitives pass within `slop`.
    pub fn net_at(&self, scene: &Scene, board: &Board, at: V2, slop: i32) -> Option<i32> {
        self.smallest_at(scene, board, at, slop, |item| net_of(board, item).filter(|&n| n > 0))
    }

    /// The box around the items of net `code`.
    pub fn net_bounds(&self, scene: &Scene, board: &Board, code: i32) -> Option<(V2, V2)> {
        board_items(board).into_iter().filter(|&item| net_of(board, item) == Some(code)).filter_map(|item| box_of(scene, self.builder.handles(item))).reduce(join)
    }

    /// Selected items and the items of the highlighted net draw bright and the rest dims; with neither, everything draws
    /// as usual. The zones of the highlighted net keep their colour, so that a plane does not turn into a pale slab.
    pub fn emphasize(&mut self, scene: &mut Scene, board: &Board, selected: &HashSet<Kiid>, net: Option<i32>) {
        let lit: Vec<(ItemId, Emphasis)> = board_items(board)
            .into_iter()
            .filter_map(|item| {
                if owner(board, item).is_some_and(|id| selected.contains(&id)) {
                    Some((item, Emphasis::Highlight))
                } else if net.is_some() && net_of(board, item) == net {
                    Some((item, if matches!(item, ItemId::Zone(_) | ItemId::FpZone(..)) { Emphasis::Keep } else { Emphasis::Highlight }))
                } else {
                    None
                }
            })
            .collect();
        let any = !lit.is_empty();
        let dark = std::mem::replace(&mut self.highlighted, lit);
        self.with(scene, |b, _| {
            for (item, _) in dark {
                b.set_emphasis(item, Emphasis::Normal);
            }
        });
        scene.dim_normal = any;
    }
}

/// `RATSNEST_VIEW_ITEM::ViewDraw`'s colour for a net without its own: `LAYER_RATSNEST`.
fn ratsnest_style(builder: &BoardScene) -> LayerStyle {
    let c = builder.settings().layer_color(LAYER_RATSNEST);
    let visible = builder.view().visibility.is_view_layer_visible(LAYER_RATSNEST);
    LayerStyle { color: [c.r as f32, c.g as f32, c.b as f32], opacity: c.a as f32, visible }
}

/// One line of the static ratsnest, or `drawCross` where the two ends meet.
fn draw_ratsnest_edge(scene: &mut Scene, layer: LayerId, a: V2, b: V2) {
    if a == b {
        let (d, e) = (V2::new(CROSS_SIZE, CROSS_SIZE), V2::new(CROSS_SIZE, -CROSS_SIZE));
        scene.insert(layer, &Shape::Hairline { a: a - d, b: a + d });
        scene.insert(layer, &Shape::Hairline { a: a - e, b: a + e });
    } else {
        scene.insert(layer, &Shape::Hairline { a, b });
    }
}

/// The net of a pad, track, via, or zone.
fn net_of(board: &Board, item: ItemId) -> Option<i32> {
    match item {
        ItemId::Track(i) => Some(match &board.tracks[i] {
            BoardTrack::Track(t) => t.net,
            BoardTrack::Via(v) => v.net,
        }),
        ItemId::Zone(i) => Some(board.zones[i].net),
        ItemId::FpPad(f, p) => Some(board.footprints[f].pads[p].net),
        ItemId::FpZone(f, z) => Some(board.footprints[f].zones[z].net),
        _ => None,
    }
}

/// The uuid of a via or a pad: the items whose copper connectivity can remove from a layer.
fn flashed(board: &Board, item: ItemId) -> Option<Kiid> {
    match item {
        ItemId::Track(i) => match &board.tracks[i] {
            BoardTrack::Via(v) => Some(v.uuid),
            BoardTrack::Track(_) => None,
        },
        ItemId::FpPad(f, p) => Some(board.footprints[f].pads[p].uuid),
        _ => None,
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
