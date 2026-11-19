use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use kelvin_app::canvas::fit_scale;
use kelvin_engine::geom::V2;
use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::connectivity::{ConnectivityData, UnconnectedEdge};
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::item_bbox::footprint_bbox;
use kelvin_engine::pcb::layer::{Lset, PcbLayerId};
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::{LAYER_DRC_ERROR, LAYER_DRC_EXCLUSION, LAYER_DRC_WARNING, LAYER_MARKER_SHADOWS, LAYER_RATSNEST};
use kelvin_render::pcb::paint::board_outline_loops;
use kelvin_render::pcb::{BoardScene, HighContrastMode, Inputs, ItemId, Opacities, Palette, ViewOptions, Visibility, board_items};
use kelvin_render::{Emphasis, Handle, LayerId, LayerStyle, Scene, Shape};
use rune::Waker;

use super::POINTS_PER_INCH;
use super::layers_panel::colors::Theme;
use super::model::{LayerRow, Severity};
use super::sheets::{box_of, join};
use super::tools::engine_item;

const REPAINT_ZOOM_STEP: f64 = 0.05;
/// `CROSS_SIZE` of pcbnew/ratsnest/ratsnest_view_item.cpp: the half size of the cross for an edge of zero length.
const CROSS_SIZE: i32 = 200_000;
/// `MarkerShapeCorners` of common/marker_base.cpp, in units of the marker scale.
pub(super) const MARKER_SHAPE: [(i32, i32); 9] = [(0, 0), (8, 1), (4, 3), (13, 8), (9, 9), (8, 13), (3, 4), (1, 8), (0, 0)];
/// `SCALING_FACTOR` of pcbnew/pcb_marker.cpp: 0.1625 mm.
const MARKER_SCALE_NM: f64 = 162_500.0;
const MARKER_LAYERS: [i32; 3] = [LAYER_MARKER_SHADOWS, LAYER_DRC_WARNING, LAYER_DRC_ERROR];

/// The board view: KiCad's board painter as an incremental scene. The board canvas holds the scene; each change hands it
/// back to the builder for the call.
pub struct Pcb {
    builder: BoardScene,
    inputs: Inputs,
    highlighted: Vec<(ItemId, Emphasis)>,
    /// The items that a preview hides (`PNS_KICAD_IFACE::HideItem`).
    hidden: Vec<ItemId>,
    ratsnest: LayerId,
    edges: Vec<UnconnectedEdge>,
    /// The scene layers of `MARKER_LAYERS`.
    marker_layers: [LayerId; 3],
    markers: Vec<(V2, Severity)>,
    marker_shapes: Vec<Handle>,
    /// The box that zoom-to-fit frames: the board outline, else everything drawn.
    pub extent: (V2, V2),
    /// Each footprint's `GetBoundingBox( false )` and `GetBoundingBox( true )` in board coordinates, as `FOOTPRINT`
    /// caches them.
    footprint_boxes: Vec<(Option<Box2I>, Option<Box2I>)>,
    /// Each id that a selection can hold, with its place in board order and the painted items that it lights.
    picks: HashMap<Kiid, (usize, Vec<ItemId>)>,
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
            let connectivity = ConnectivityData::build(&mut board);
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
        let (ratsnest, marker_layers) = add_view_layers(&builder, &mut scene);
        scene.build_hit_index();
        let pcb = Pcb {
            builder,
            inputs,
            highlighted: Vec::new(),
            hidden: Vec::new(),
            ratsnest,
            edges: Vec::new(),
            marker_layers,
            markers: Vec::new(),
            marker_shapes: Vec::new(),
            extent,
            footprint_boxes: board.footprints.iter().map(|fp| (footprint_bbox(board, fp, false), footprint_bbox(board, fp, true))).collect(),
            picks: picks(board),
        };
        (pcb, scene)
    }

    /// Shows `markers`, the DRC violations with their severity, instead of the ones before.
    pub fn mark(&mut self, scene: &mut Scene, markers: Vec<(V2, Severity)>) {
        self.markers = markers;
        self.draw_markers(scene);
    }

    /// `PCB_PAINTER::draw( PCB_MARKER* )`: the marker shape filled on its severity's layer and stroked on the shadow
    /// layer, at the scale that `PCB_MARKER::SetZoom( 1 / sqrt( zoom ) )` gives it. A marker whose colour layer is
    /// hidden is not drawn. The painter has no case for `LAYER_DRC_EXCLUSION`, so an excluded marker draws only its
    /// shadow.
    fn draw_markers(&mut self, scene: &mut Scene) {
        for handle in self.marker_shapes.drain(..) {
            scene.remove(handle);
        }
        let zoom = self.builder.pixels_per_nm() * 25.4e6 / POINTS_PER_INCH;
        let scale = (MARKER_SCALE_NM / zoom.sqrt()) as i32;
        let [shadow, warning, error] = self.marker_layers;
        let side = self.side();
        let visibility = &self.builder.view().visibility;
        for &(at, severity) in &self.markers {
            let (color_layer, fill) = match severity {
                Severity::Error => (LAYER_DRC_ERROR, Some(error)),
                Severity::Warning => (LAYER_DRC_WARNING, Some(warning)),
                Severity::Exclusion => (LAYER_DRC_EXCLUSION, None),
            };
            if !visibility.is_view_layer_visible(color_layer) {
                continue;
            }
            let outline: Vec<V2> = MARKER_SHAPE.iter().map(|&(x, y)| side(at + V2::new(x * scale, y * scale))).collect();
            self.marker_shapes.push(scene.insert(shadow, &Shape::Polyline { points: outline.clone(), width: scale }));
            if let Some(fill) = fill {
                self.marker_shapes.push(scene.insert(fill, &Shape::Polygon { outline, holes: Vec::new() }));
            }
        }
        for &handle in &self.marker_shapes {
            scene.set_emphasis(handle, Emphasis::Keep);
        }
    }

    /// A board point as the scene draws it: mirrored about the y axis while the board view is flipped.
    pub(super) fn side(&self) -> impl Fn(V2) -> V2 + use<> {
        let flipped = self.builder.view().flipped;
        move |p: V2| if flipped { V2::new(-p.x, p.y) } else { p }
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
        let side = self.side();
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
        for &item in &self.hidden {
            self.builder.set_emphasis(item, Emphasis::Hidden);
        }
        std::mem::swap(scene, &mut self.builder.scene);
    }

    /// Paints the items whose level of detail changes at the new zoom, once the zoom has moved far enough to matter.
    pub fn set_zoom(&mut self, scene: &mut Scene, board: &Board, points_per_nm: f64) -> bool {
        if (points_per_nm / self.builder.pixels_per_nm()).ln().abs() < REPAINT_ZOOM_STEP {
            return false;
        }
        self.with(scene, |b, inputs| b.set_zoom(board, inputs, points_per_nm));
        self.draw_markers(scene);
        true
    }

    pub fn show(&mut self, scene: &mut Scene, board: &Board, layers: Lset, active: i32, palette: Palette, theme: Option<Theme>) {
        self.with(scene, |b, inputs| {
            let mut visibility = b.view().visibility.clone();
            visibility.layers = layers;
            b.set_visibility(board, inputs, visibility);
            b.set_active_layer(board, inputs, active, b.view().high_contrast);
            if b.view().palette != palette || b.view().theme != theme {
                b.set_palette(palette, theme);
            }
        });
        self.style_view_layers(scene);
    }

    fn style_view_layers(&self, scene: &mut Scene) {
        scene.set_layer_style(self.ratsnest, view_layer_style(&self.builder, LAYER_RATSNEST));
        for (id, layer) in self.marker_layers.into_iter().zip(MARKER_LAYERS) {
            scene.set_layer_style(id, view_layer_style(&self.builder, layer));
        }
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
        self.style_view_layers(scene);
        self.draw_markers(scene);
    }

    /// `PCB_BASE_FRAME::SetDisplayOptions` with `m_FlipBoardView` changed: the scene and the ratsnest drawn mirrored.
    pub fn flip(&mut self, scene: &mut Scene, board: &Board, flipped: bool) {
        let view = ViewOptions { flipped, ..self.builder.view().clone() };
        let dim = scene.dim_normal;
        self.with(scene, |b, inputs| b.set_view(board, inputs, view));
        scene.dim_normal = dim;
        let (lo, hi) = self.extent;
        self.extent = (V2::new(-hi.x, lo.y), V2::new(-lo.x, hi.y));
        (self.ratsnest, self.marker_layers) = add_view_layers(&self.builder, scene);
        self.marker_shapes.clear();
        self.draw_ratsnest(scene);
        self.draw_markers(scene);
        scene.build_hit_index();
    }

    /// `FOOTPRINT::GetBoundingBox( include_text )` of footprint `f`, in scene coordinates.
    pub fn footprint_box(&self, f: usize, include_text: bool) -> Option<(V2, V2)> {
        let (body, all) = self.footprint_boxes[f];
        let b = if include_text { all } else { body }?;
        let side = self.side();
        let (a, c) = (side(V2::new(b.left(), b.top())), side(V2::new(b.right(), b.bottom())));
        Some((V2::new(a.x.min(c.x), a.y.min(c.y)), V2::new(a.x.max(c.x), a.y.max(c.y))))
    }

    pub fn step_layer_alpha(&mut self, scene: &mut Scene, layer: i32, up: bool) -> bool {
        let mut stepped = false;
        self.with(scene, |b, _| stepped = b.step_layer_alpha(layer, up));
        stepped
    }

    pub fn layer_color(&self, layer: i32) -> Color4d {
        self.builder.settings().layer_color(layer)
    }

    /// Whether the view shows the element layer `layer`, such as `LAYER_FOOTPRINTS_BK`.
    pub fn element_visible(&self, layer: i32) -> bool {
        self.builder.view().visibility.is_view_layer_visible(layer)
    }

    pub fn item_of(&self, handle: Handle) -> Option<ItemId> {
        self.builder.item_of(handle)
    }

    pub fn handles(&self, item: ItemId) -> &[Handle] {
        self.builder.handles(item)
    }

    /// What `of` gives for the smallest item, among those it gives a value for, whose primitives pass within `slop`.
    fn smallest_at<T>(&self, scene: &Scene, at: V2, slop: i32, of: impl Fn(ItemId) -> Option<T>) -> Option<T> {
        let mut items: Vec<ItemId> = scene.hit_test(at, slop).into_iter().filter_map(|(h, _)| self.builder.item_of(h)).collect();
        items.sort();
        items.dedup();
        items
            .into_iter()
            .filter_map(|item| {
                let (lo, hi) = box_of(scene, self.builder.handles(item))?;
                Some((i128::from(hi.x - lo.x) * i128::from(hi.y - lo.y), of(item)?))
            })
            .min_by_key(|&(area, _)| area)
            .map(|(_, value)| value)
    }

    /// The painted items that a selection of `id` lights.
    pub fn painted(&self, id: &Kiid) -> &[ItemId] {
        self.picks.get(id).map_or(&[], |(_, items)| items)
    }

    fn picked<'a>(&'a self, ids: &'a HashSet<Kiid>) -> impl Iterator<Item = ItemId> + 'a {
        ids.iter().filter_map(|id| self.picks.get(id)).flat_map(|(_, items)| items.iter().copied())
    }

    pub fn bounds(&self, scene: &Scene, ids: &HashSet<Kiid>) -> Option<(V2, V2)> {
        self.picked(ids).filter_map(|item| box_of(scene, self.builder.handles(item))).reduce(join)
    }

    /// The ids among `ids` that name items on the board, in board order.
    pub fn on_board(&self, ids: &HashSet<Kiid>) -> Vec<Kiid> {
        let mut found: Vec<(usize, Kiid)> = ids.iter().filter_map(|&id| Some((self.picks.get(&id)?.0, id))).collect();
        found.sort_unstable();
        found.into_iter().map(|(_, id)| id).collect()
    }

    /// The net under `at`: the net of the smallest pad, track, via, or zone whose primitives pass within `slop`.
    pub fn net_at(&self, scene: &Scene, board: &Board, at: V2, slop: i32) -> Option<i32> {
        self.smallest_at(scene, at, slop, |item| net_of(board, item).filter(|&n| n > 0))
    }

    /// The box around the items of net `code`.
    pub fn net_bounds(&self, scene: &Scene, board: &Board, code: i32) -> Option<(V2, V2)> {
        board_items(board).into_iter().filter(|&item| net_of(board, item) == Some(code)).filter_map(|item| box_of(scene, self.builder.handles(item))).reduce(join)
    }

    /// Selected items and the items of the highlighted net draw bright and the rest dims; with neither, everything draws
    /// as usual. The zones of the highlighted net keep their colour, so that a plane does not turn into a pale slab.
    pub fn emphasize(&mut self, scene: &mut Scene, board: &Board, selected: &HashSet<Kiid>, net: Option<i32>) {
        let mut lit: Vec<(ItemId, Emphasis)> = self.picked(selected).map(|item| (item, Emphasis::Highlight)).collect();
        if net.is_some() {
            let picked: HashSet<ItemId> = lit.iter().map(|&(item, _)| item).collect();
            let on_net = board_items(board).into_iter().filter(|item| !picked.contains(item) && net_of(board, *item) == net);
            lit.extend(on_net.map(|item| (item, if matches!(item, ItemId::Zone(_) | ItemId::FpZone(..)) { Emphasis::Keep } else { Emphasis::Highlight })));
        }
        let any = !lit.is_empty();
        let dark = std::mem::replace(&mut self.highlighted, lit);
        self.with(scene, |b, _| {
            for (item, _) in dark {
                b.set_emphasis(item, Emphasis::Normal);
            }
        });
        scene.dim_normal = any;
    }

    /// `PNS_KICAD_IFACE::HideItem`: the items of `ids` draw with no opacity, and the items that an earlier call hid draw
    /// again.
    pub fn hide(&mut self, scene: &mut Scene, ids: &[Kiid]) {
        let hidden: Vec<ItemId> = ids.iter().flat_map(|id| self.painted(id).to_vec()).collect();
        let shown = std::mem::replace(&mut self.hidden, hidden);
        self.with(scene, |b, _| {
            for item in shown {
                b.set_emphasis(item, Emphasis::Normal);
            }
        });
    }
}

/// The colour and visibility of a view layer that the app draws on the board scene: the ratsnest (the colour of a net
/// without its own) and the markers.
fn view_layer_style(builder: &BoardScene, layer: i32) -> LayerStyle {
    let c = builder.settings().layer_color(layer);
    let visible = builder.view().visibility.is_view_layer_visible(layer);
    LayerStyle { color: [c.r as f32, c.g as f32, c.b as f32], opacity: c.a as f32, visible }
}

/// The view layers that the app draws above the board items: the ratsnest, then `MARKER_LAYERS`.
fn add_view_layers(builder: &BoardScene, scene: &mut Scene) -> (LayerId, [LayerId; 3]) {
    let ratsnest = scene.add_layer(view_layer_style(builder, LAYER_RATSNEST));
    (ratsnest, MARKER_LAYERS.map(|layer| scene.add_layer(view_layer_style(builder, layer))))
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

/// The ids that select each painted item, its own and that of the footprint that owns it, in `on_board`'s order: the
/// footprints, drawings, tracks, zones and points, then the footprint children.
fn picks(board: &Board) -> HashMap<Kiid, (usize, Vec<ItemId>)> {
    let mut picks: HashMap<Kiid, (usize, Vec<ItemId>)> = HashMap::new();
    let mut add = |id: Kiid, item: Option<ItemId>| {
        let next = picks.len();
        picks.entry(id).or_insert_with(|| (next, Vec::new())).1.extend(item);
    };
    let footprints = board.footprints.iter().map(|f| f.uuid);
    let drawings = board.drawings.iter().map(Drawing::uuid);
    let tracks = board.tracks.iter().map(BoardTrack::uuid);
    let zones = board.zones.iter().map(|z| z.uuid);
    let points = board.points.iter().map(|p| p.uuid);
    for id in footprints.chain(drawings).chain(tracks).chain(zones).chain(points) {
        add(id, None);
    }
    for item in board_items(board) {
        let own = engine_item(item).map(|i| i.uuid(board));
        let by = owner(board, item);
        for id in by.into_iter().chain(own.filter(|&id| Some(id) != by)) {
            add(id, Some(item));
        }
    }
    picks
}

fn outline_box(board: &Board) -> Option<(V2, V2)> {
    board_outline_loops(board, board.design.max_error).into_iter().flatten().map(|p| (p, p)).reduce(join)
}

/// The board layers that the layer rows show.
pub fn visible_layers(rows: &[LayerRow]) -> Lset {
    Lset::of(&rows.iter().filter(|l| l.visible).map(|l| PcbLayerId(i32::from(l.id.0))).collect::<Vec<_>>())
}

