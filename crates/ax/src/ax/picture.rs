use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use kelvin_engine::ax::{AxError, CheckArgs, CheckJob, Checked, Fault, Hint, Report, Violation, mm, sch_mm};
use kelvin_engine::core::Engine;
use kelvin_engine::font::{Glyph, Metrics, TextAttributes, get_font};
use kelvin_engine::geom::V2;
use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::connectivity::ConnectivityData;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::item_bbox::{drawing_bbox, track_bbox};
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::project::read_drawing_sheet;
use kelvin_render::pcb::{BoardScene, Inputs, ItemId, Palette, ViewOptions, flash_reads_connectivity};
use kelvin_render::sch::{Connectivity, SchRenderSettings, SchematicSettings, SheetContext, SheetScene, build_sheet_scene, sheet_nets};
use kelvin_render::{Camera, Emphasis, Handle, Headless, LayerId, LayerStyle, Scene, Shape};
use serde::{Deserialize, Serialize};

const DEFAULT_SIZE: u32 = 800;
const MAX_SIZE: u32 = 1000;
const MARGIN: f64 = 0.15;
const MIN_SPAN_MM: f64 = 4.0;
const SPOT_SPAN_MM: f64 = 6.0;
const LABEL_PX: f64 = 16.0;
const MARK_NUMBERS: usize = 3;
const MAX_LABELS: usize = 400;
const SCH_IU_PER_MM: f64 = 10_000.0;
const PATCH_ZOOM: f64 = 1e-5;

#[derive(Default)]
pub struct Views {
    gpu: Option<Headless>,
    board: Option<BoardView>,
    sheet: Option<SheetView>,
}

struct BoardView {
    revision: u64,
    board: Arc<Board>,
    inputs: Inputs,
    scene: BoardScene,
    overlay: Overlay,
}

struct SheetView {
    revision: u64,
    index: usize,
    built: SheetScene,
    overlay: Overlay,
}

#[derive(Clone, Copy)]
struct Overlay {
    halo: LayerId,
    marks: LayerId,
    ratsnest: LayerId,
    labels: LayerId,
}

impl Overlay {
    fn add(scene: &mut Scene) -> Overlay {
        let mut layer = |color: [f32; 3], opacity: f32| scene.add_layer(LayerStyle { color, opacity, visible: true });
        Overlay { halo: layer([0.0, 0.0, 0.0], 0.85), marks: layer([1.0, 0.18, 0.12], 1.0), ratsnest: layer([0.85, 0.85, 0.85], 0.9), labels: layer([1.0, 0.92, 0.2], 1.0) }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderArgs {
    #[serde(default)]
    view: Option<View>,
    #[serde(default)]
    focus: Option<String>,
    #[serde(default)]
    violation: Option<usize>,
    #[serde(default, rename = "box")]
    area: Option<[f64; 4]>,
    #[serde(default)]
    sheet: Option<String>,
    #[serde(default)]
    annotate: Vec<Annotation>,
    #[serde(default)]
    size: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Board,
    Schematic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Annotation {
    Refs,
    Nets,
    Drc,
    Ratsnest,
    Pads,
}

#[derive(Debug, Serialize)]
pub struct Picture {
    pub view: View,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    pub box_mm: [f64; 4],
    pub size: [u32; 2],
    pub revision: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drawn: Vec<String>,
}

pub enum Drawing {
    Done(Picture, Vec<u8>),
    Board(Box<BoardDraw>),
}

impl Drawing {
    pub fn finish(self, views: &mut Views) -> Result<(Picture, Vec<u8>), AxError> {
        match self {
            Drawing::Done(picture, png) => Ok((picture, png)),
            Drawing::Board(draw) => draw.run(views),
        }
    }
}

pub struct BoardDraw {
    revision: u64,
    board: Arc<Board>,
    inputs: Option<Inputs>,
    frame: Box2I,
    size: u32,
    lit: Vec<(ItemId, Emphasis)>,
    layers: Vec<Annotated>,
    mark: Option<(String, V2)>,
}

enum Annotated {
    Labels(Vec<(String, V2)>, String),
    Lines(Vec<(V2, V2)>, String),
    Drc(Spots),
}

enum Spots {
    Held(Arc<Report>),
    Numbered(CheckJob),
    Aside(CheckJob),
}

pub fn start(engine: &Engine, views: &mut Views, args: RenderArgs) -> Result<Drawing, AxError> {
    let size = args.size.unwrap_or(DEFAULT_SIZE).min(MAX_SIZE);
    if size < 64 {
        return Err(AxError::argument("size", format!("{size} is under 64"), "leave it out for 800 pixels"));
    }
    let design = engine.design();
    let spot = args.violation.map(|n| engine.ax().violation(n)).transpose()?;
    let names = engine.ax();
    let symbol = args.focus.as_deref().filter(|name| names.names().is_symbol(name) && !names.names().is_part(name) && !names.names().is_net(name));
    let view = match (args.view, &spot, symbol) {
        (Some(view), _, _) => view,
        (None, Some(Violation { check: Checked::Erc, .. }), _) | (None, None, Some(_)) => View::Schematic,
        (None, ..) if design.board.is_none() => View::Schematic,
        (None, ..) => View::Board,
    };
    if args.sheet.is_some() && view == View::Board {
        return Err(AxError::argument("sheet", "sheet picks a schematic page", "pass view: schematic with it"));
    }
    if let Some(violation) = &spot
        && (violation.check == Checked::Erc) != (view == View::Schematic)
    {
        return Err(AxError::argument("view", "the violation belongs to the other view", "leave view out to draw the violation where it is"));
    }
    match view {
        View::Board => Ok(Drawing::Board(Box::new(board_draw(engine, views, &args, spot, size)?))),
        View::Schematic => render_sheet(engine, views, &args, spot, size).map(|(picture, png)| Drawing::Done(picture, png)),
    }
}

fn board_draw(engine: &Engine, views: &Views, args: &RenderArgs, spot: Option<Violation>, size: u32) -> Result<BoardDraw, AxError> {
    let (_, shared) = engine.design().board.as_ref().ok_or_else(AxError::no_board)?;
    let board: &Board = shared;
    let ax = engine.ax();
    let names = ax.names();
    let mut lit: Vec<(ItemId, Emphasis)> = Vec::new();
    if args.focus.is_some() && args.violation.is_some() {
        return Err(AxError::argument("focus", "focus and violation each pick the frame", "pass one of them"));
    }
    let mut frame = match (&args.focus, &spot, args.area.filter(|_| args.focus.is_none())) {
        (Some(name), None, None) if names.is_part(name) && !names.is_net(name) => {
            let index = names.part(name)? as usize;
            lit.push((ItemId::Footprint(index), Emphasis::Highlight));
            names.part_boxes(board)[index]
        }
        (Some(name), None, None) if names.is_net(name) => {
            let code = names.net(name)?;
            lit = net_items(board, code);
            ax.net_box(name)?
        }
        (Some(name), None, None) if !names.is_symbol(name) || names.is_part(name) || name.contains('.') || name.starts_with("id:") => {
            let mut frame: Option<Box2I> = None;
            for item in ax.board_items_named(name)? {
                if let Some(lit_item) = scene_item(item) {
                    lit.push((lit_item, Emphasis::Highlight));
                }
                if let Some(bbox) = ax.item_box(item) {
                    frame = Some(frame.map_or(bbox, |mut frame| *frame.merge(&bbox)));
                }
            }
            frame.ok_or_else(|| AxError::new(Fault::Refused, Some(name), "the item has no place on the board", "render the whole board instead"))?
        }
        (Some(name), None, None) => return Err(unknown(name, names.is_symbol(name))),
        (None, Some(violation), None) => {
            let mut frame = around(violation.at, SPOT_SPAN_MM * 1e6);
            frame.merge(&violation.frame);
            frame
        }
        (None, None, Some(area)) => mm_box(area, 1e6),
        (None, None, None) => ax.outline().or_else(|| content_box(board, names)).ok_or_else(|| AxError::new(Fault::Refused, None, "the board draws nothing", "open a board with an outline or items"))?,
        _ => return Err(AxError::argument("violation", "violation and box each pick the frame", "pass one of them")),
    };
    if let Some(area) = args.area {
        frame = mm_box(area, 1e6);
    }
    if args.focus.is_some()
        && args.annotate.contains(&Annotation::Drc)
        && let Some(report) = ax.last_check().filter(|report| report.check == Checked::Drc)
    {
        let focus = frame;
        for spot in report.spots.iter().filter(|spot| focus.contains(spot.at)) {
            frame.merge(&spot.frame);
        }
    }
    pad_frame(&mut frame, 1e6);
    let revision = engine.revision();
    let fresh = views.board.as_ref().is_some_and(|view| view.revision == revision);
    let mut layers = Vec::new();
    for annotation in &args.annotate {
        layers.push(match annotation {
            Annotation::Refs => {
                let boxes = names.part_boxes(board);
                let mut parts: Vec<usize> = (0..board.footprints.len()).filter(|&k| boxes[k].intersects(&frame)).collect();
                parts.sort_by_key(|&k| std::cmp::Reverse(boxes[k].width() * boxes[k].height()));
                parts.truncate(MAX_LABELS);
                let labels: Vec<(String, V2)> = parts.iter().map(|&k| (board.footprints[k].reference().to_owned(), boxes[k].centre())).collect();
                let said = format!("refs: {}", labels.len());
                Annotated::Labels(labels, said)
            }
            Annotation::Nets => {
                let labels: Vec<(String, V2)> = net_anchors(board, frame).into_iter().map(|(code, at)| (board.net_name(code).to_owned(), at)).collect();
                let said = format!("nets: {}", labels.len());
                Annotated::Labels(labels, said)
            }
            Annotation::Pads => {
                let pads = board.footprints.iter().flat_map(|footprint| footprint.pads.iter().map(move |pad| (footprint, pad)));
                let labels: Vec<(String, V2)> = pads
                    .filter(|(_, pad)| frame.contains(pad.pos) && pad.net > 0)
                    .take(MAX_LABELS)
                    .map(|(footprint, pad)| (format!("{}.{} {}", footprint.reference(), pad.number, board.net_name(pad.net)), pad.pos))
                    .collect();
                let said = format!("pads: {}", labels.len());
                Annotated::Labels(labels, said)
            }
            Annotation::Ratsnest => {
                let lines: Vec<(V2, V2)> = ratsnest(engine, board).into_iter().filter(|&(a, b)| frame.intersects_segment(a, b)).collect();
                let said = format!("ratsnest: {} lines", lines.len());
                Annotated::Lines(lines, said)
            }
            Annotation::Drc => Annotated::Drc(drc_spots(engine, frame)?),
        });
    }
    Ok(BoardDraw {
        revision,
        board: shared.clone(),
        inputs: (!fresh).then(|| inputs_of(engine, board)),
        frame,
        size,
        lit,
        layers,
        mark: spot.map(|violation| (violation.n.to_string(), violation.at)),
    })
}

impl BoardDraw {
    fn run(self, views: &mut Views) -> Result<(Picture, Vec<u8>), AxError> {
        let BoardDraw { revision, board, inputs, frame, size, lit, layers, mark: spot } = self;
        if let Some(inputs) = inputs {
            views.board = Some(board_view(board, inputs, revision, views.board.take()));
        }
        let gpu = gpu(&mut views.gpu)?;
        let view = views.board.as_mut().expect("a board view at this revision is held");
        let (px, camera, pixels) = camera(frame, size);
        view.scene.set_zoom(camera.pixels_per_nm);
        let overlay = view.overlay;
        let scene = &mut view.scene;
        let mut added: Vec<Handle> = Vec::new();
        let mut drawn = Vec::new();
        if !lit.is_empty() {
            for &(item, emphasis) in &lit {
                scene.set_emphasis(item, emphasis);
            }
            scene.scene.dim_normal = true;
        }
        for layer in layers {
            match layer {
                Annotated::Labels(labels, said) => {
                    for (text, at) in &labels {
                        label(&mut scene.scene, overlay, &mut added, text, *at, px);
                    }
                    drawn.push(said);
                }
                Annotated::Lines(lines, said) => {
                    for (a, b) in lines {
                        added.push(scene.scene.insert(overlay.ratsnest, &Shape::Segment { a, b, width: px(1.5) }));
                    }
                    drawn.push(said);
                }
                Annotated::Drc(spots) => {
                    let (report, numbered, source) = match spots {
                        Spots::Held(report) => {
                            let source = format!("the check at revision {}", report.revision);
                            (report, true, source)
                        }
                        Spots::Numbered(job) => (Arc::new(job.run()), true, "a new DRC of this frame; violation numbers now follow it".to_owned()),
                        Spots::Aside(job) => (Arc::new(job.run_aside()), false, "a DRC of this frame, unnumbered: the numbers of the last check belong to its ERC".to_owned()),
                    };
                    let shown: Vec<(usize, V2)> = report.spots.iter().enumerate().map(|(k, spot)| (k + 1, spot.at)).filter(|&(_, at)| frame.contains(at)).collect();
                    for &(_, at) in &shown {
                        ring(&mut scene.scene, overlay, &mut added, at, px);
                    }
                    if numbered {
                        for (numbers, at) in clustered(&shown, px(80.0), px(40.0)) {
                            label(&mut scene.scene, overlay, &mut added, &numbers, beside(at, px), px);
                        }
                    }
                    drawn.push(format!("drc: {} violations from {source}", shown.len()));
                }
            }
        }
        if let Some((text, at)) = spot {
            mark(&mut scene.scene, overlay, &mut added, &text, at, px);
        }
        for &handle in &added {
            scene.scene.set_emphasis(handle, Emphasis::Keep);
        }
        let png = gpu.png(&mut scene.scene, &camera, pixels);
        for handle in added {
            scene.scene.remove(handle);
        }
        if !lit.is_empty() {
            scene.scene.clear_emphasis();
        }
        let picture = Picture { view: View::Board, sheet: None, box_mm: box_mm(frame, 1e6), size: [pixels.0, pixels.1], revision, drawn };
        Ok((picture, png))
    }
}

fn gpu(held: &mut Option<Headless>) -> Result<&mut Headless, AxError> {
    if held.is_none() {
        let made = Headless::new().map_err(|failure| AxError::new(Fault::Refused, None, format!("no GPU device for rendering: {failure}"), "run kelvin where Metal, Vulkan or DirectX 12 is available"))?;
        *held = Some(made);
    }
    Ok(held.as_mut().expect("the device was just made"))
}

fn unknown(name: &str, symbol: bool) -> AxError {
    if symbol {
        return AxError::argument("focus", format!("{name} is a symbol without a footprint on the board"), "pass view: schematic to see the symbol");
    }
    AxError::new(Fault::NotFound, Some(name), "no part, pad or net has this name", "find lists the parts and the nets").then(Hint::new("find", "the parts").arg("kind", "part")).then(Hint::new("find", "the nets").arg("kind", "net"))
}

fn content_box(board: &Board, names: &kelvin_engine::ax::Names) -> Option<Box2I> {
    let boxes = names.whole_boxes(board).iter().copied().chain(board.tracks.iter().map(|track| track_bbox(board, track))).chain(board.drawings.iter().filter_map(|drawing| drawing_bbox(board, None, drawing)));
    boxes.reduce(|mut hull, bbox| *hull.merge(&bbox))
}

fn scene_item(item: kelvin_engine::pcb::expr::item::ItemId) -> Option<ItemId> {
    use kelvin_engine::pcb::expr::item::ItemId as Engine;
    Some(match item {
        Engine::Footprint(f) => ItemId::Footprint(f as usize),
        Engine::Pad { footprint, pad } => ItemId::FpPad(footprint as usize, pad as usize),
        Engine::Track(t) => ItemId::Track(t as usize),
        Engine::Zone(z) => ItemId::Zone(z as usize),
        Engine::Drawing(d) => ItemId::Drawing(d as usize),
        Engine::Field { footprint, field } => ItemId::FpField(footprint as usize, field as usize),
        Engine::FpDrawing { footprint, drawing } => ItemId::FpDrawing(footprint as usize, drawing as usize),
        _ => return None,
    })
}

fn inputs_of(engine: &Engine, board: &Board) -> Inputs {
    match engine.design().connectivity() {
        Some(connectivity) => Inputs::from_connectivity(board, connectivity),
        None => {
            let mut connected = board.clone();
            let connectivity = ConnectivityData::build(&mut connected);
            Inputs::from_connectivity(&connected, &connectivity)
        }
    }
}

fn view_options() -> ViewOptions {
    ViewOptions { palette: Palette::KiCad, ..ViewOptions::default() }
}

fn board_view(board: Arc<Board>, inputs: Inputs, revision: u64, held: Option<BoardView>) -> BoardView {
    if let Some(held) = held
        && let Some(changed) = changed_items(&held.board, &board)
    {
        let BoardView { board: old, inputs: before, scene, overlay, .. } = held;
        if let Ok(mut scene) = scene.patched(&old, &board, &inputs, view_options(), PATCH_ZOOM, &changed) {
            let flipped: HashSet<Kiid> = inputs.unconnected.symmetric_difference(&before.unconnected).map(|&(uuid, _)| uuid).collect();
            let changed: HashSet<Kiid> = changed.into_iter().collect();
            let stale: Vec<ItemId> = flashed_items(&board).filter(|&(item, uuid)| flipped.contains(&uuid) && !changed.contains(&uuid) && flash_reads_connectivity(&board, item)).map(|(item, _)| item).collect();
            scene.update_items(&board, &inputs, &stale);
            return BoardView { revision, board, inputs, scene, overlay };
        }
    }
    let mut scene = BoardScene::build(&board, &inputs, view_options(), PATCH_ZOOM);
    let overlay = Overlay::add(&mut scene.scene);
    BoardView { revision, board, inputs, scene, overlay }
}

fn flashed_items(board: &Board) -> impl Iterator<Item = (ItemId, Kiid)> + '_ {
    let vias = board.tracks.iter().enumerate().filter_map(|(t, track)| match track {
        BoardTrack::Via(via) => Some((ItemId::Track(t), via.uuid)),
        BoardTrack::Track(_) => None,
    });
    let pads = board.footprints.iter().enumerate().flat_map(|(f, footprint)| footprint.pads.iter().enumerate().map(move |(p, pad)| (ItemId::FpPad(f, p), pad.uuid)));
    vias.chain(pads)
}

fn changed_items(old: &Board, new: &Board) -> Option<Vec<Kiid>> {
    if (&old.layers, old.enabled_layers, old.copper_layer_count, &old.nets, &old.design) != (&new.layers, new.enabled_layers, new.copper_layer_count, &new.nets, &new.design) {
        return None;
    }
    let held: HashMap<Kiid, &Footprint> = old.footprints.iter().map(|footprint| (footprint.uuid, &**footprint)).collect();
    let mut changed: Vec<Kiid> = new.footprints.iter().filter(|footprint| held.get(&footprint.uuid).is_none_or(|was| !std::ptr::eq(*was, &***footprint) && **was != ***footprint)).map(|footprint| footprint.uuid).collect();
    let kept: HashSet<Kiid> = new.footprints.iter().map(|footprint| footprint.uuid).collect();
    changed.extend(old.footprints.iter().map(|footprint| footprint.uuid).filter(|uuid| !kept.contains(uuid)));
    changed.extend(changed_in(&old.tracks, &new.tracks, BoardTrack::uuid));
    changed.extend(changed_in(&old.drawings, &new.drawings, |drawing| drawing.uuid()));
    changed.extend(changed_in(&old.zones, &new.zones, |zone| zone.uuid));
    changed.extend(changed_in(&old.points, &new.points, |point| point.uuid));
    Some(changed)
}

fn changed_in<T: PartialEq>(old: &[T], new: &[T], uuid: impl Fn(&T) -> Kiid) -> Vec<Kiid> {
    if std::ptr::eq(old, new) {
        return Vec::new();
    }
    let held: HashMap<Kiid, &T> = old.iter().map(|item| (uuid(item), item)).collect();
    let kept: HashSet<Kiid> = new.iter().map(&uuid).collect();
    let mut changed: Vec<Kiid> = new.iter().filter(|item| held.get(&uuid(item)).is_none_or(|was| *was != *item)).map(&uuid).collect();
    changed.extend(old.iter().map(&uuid).filter(|id| !kept.contains(id)));
    changed
}

fn net_items(board: &Board, code: i32) -> Vec<(ItemId, Emphasis)> {
    let mut items: Vec<(ItemId, Emphasis)> = Vec::new();
    for (f, footprint) in board.footprints.iter().enumerate() {
        items.extend(footprint.pads.iter().enumerate().filter(|(_, pad)| pad.net == code).map(|(p, _)| (ItemId::FpPad(f, p), Emphasis::Highlight)));
    }
    for (t, track) in board.tracks.iter().enumerate() {
        let net = match track {
            BoardTrack::Track(segment) => segment.net,
            BoardTrack::Via(via) => via.net,
        };
        if net == code {
            items.push((ItemId::Track(t), Emphasis::Highlight));
        }
    }
    items.extend(board.zones.iter().enumerate().filter(|(_, zone)| zone.net == code).map(|(z, _)| (ItemId::Zone(z), Emphasis::Keep)));
    items
}

fn net_anchors(board: &Board, frame: Box2I) -> Vec<(i32, V2)> {
    let mut best: Vec<Option<(i64, V2)>> = vec![None; board.nets.len()];
    let mut offer = |code: i32, weight: i64, at: V2| {
        let named = usize::try_from(code).ok().filter(|&code| code > 0 && !board.net_name(code as i32).starts_with("unconnected-"));
        if let Some(slot) = named.and_then(|code| best.get_mut(code)) {
            if slot.is_none_or(|(held, _)| weight > held) {
                *slot = Some((weight, at));
            }
        }
    };
    for track in board.tracks.iter() {
        if let BoardTrack::Track(segment) = track {
            let middle = V2::new(((i64::from(segment.start.x) + i64::from(segment.end.x)) / 2) as i32, ((i64::from(segment.start.y) + i64::from(segment.end.y)) / 2) as i32);
            if frame.contains(middle) {
                let (dx, dy) = (i64::from(segment.end.x - segment.start.x), i64::from(segment.end.y - segment.start.y));
                offer(segment.net, 1 + dx.abs() + dy.abs(), middle);
            }
        }
    }
    for pad in board.footprints.iter().flat_map(|footprint| &footprint.pads) {
        if frame.contains(pad.pos) {
            offer(pad.net, 0, pad.pos);
        }
    }
    let mut anchors: Vec<(i32, V2)> = best.into_iter().enumerate().filter_map(|(code, held)| held.map(|(_, at)| (code as i32, at))).collect();
    anchors.truncate(MAX_LABELS);
    anchors
}

fn ratsnest(engine: &Engine, board: &Board) -> Vec<(V2, V2)> {
    let edges = match engine.design().connectivity() {
        Some(connectivity) => connectivity.unconnected_edges(),
        None => ConnectivityData::build(&mut board.clone()).unconnected_edges(),
    };
    edges.into_iter().filter(|edge| edge.visible).map(|edge| (edge.source_pos, edge.target_pos)).collect()
}

fn drc_spots(engine: &Engine, frame: Box2I) -> Result<Spots, AxError> {
    let ax = engine.ax();
    let args = CheckArgs { area: Some(box_mm(frame, 1e6)), per_rule: Some(0), ..CheckArgs::default() };
    Ok(match ax.last_check() {
        Some(report) if report.check == Checked::Drc => Spots::Held(report),
        Some(_) => Spots::Aside(ax.check(&args)?),
        None => Spots::Numbered(ax.check(&args)?),
    })
}

fn render_sheet(engine: &Engine, views: &mut Views, args: &RenderArgs, spot: Option<Violation>, size: u32) -> Result<(Picture, Vec<u8>), AxError> {
    let schematic = engine.design().schematic.as_ref().ok_or_else(AxError::no_schematic)?;
    if !args.annotate.is_empty() {
        return Err(AxError::argument("annotate", "annotations draw on the board", "leave annotate out for a schematic sheet"));
    }
    let ax = engine.ax();
    let symbol = match args.focus.as_deref() {
        Some(name) => Some(ax.names().symbols(name)?.first().expect("a known reference has a symbol")),
        None => None,
    };
    let page = args.sheet.as_deref();
    let index = match (page, symbol, spot) {
        (Some(page), ..) => schematic.hierarchy.iter().position(|path| path.page_number == page).ok_or_else(|| {
            let pages: Vec<&str> = schematic.hierarchy.iter().map(|path| path.page_number.as_str()).collect();
            AxError::argument("sheet", format!("no sheet has page number {page}"), format!("the pages are {}", pages.join(", ")))
        })?,
        (None, Some(symbol), _) => symbol.sheet,
        (None, None, Some(Violation { sheet: Some(sheet), .. })) => sheet,
        _ => 0,
    };
    let revision = engine.revision();
    if views.sheet.as_ref().is_none_or(|view| view.revision != revision || view.index != index) {
        let mut built = sheet_scene(engine, index);
        let overlay = Overlay::add(&mut built.scene);
        views.sheet = Some(SheetView { revision, index, built, overlay });
    }
    let gpu = gpu(&mut views.gpu)?;
    let view = views.sheet.as_mut().expect("the sheet view was just built");
    let mut lit: Vec<Handle> = Vec::new();
    let mut frame = match (symbol, spot, args.area.filter(|_| args.focus.is_none())) {
        (Some(symbol), None, None) => {
            if symbol.sheet != index {
                return Err(AxError::argument("sheet", format!("{} is on another sheet", args.focus.as_deref().unwrap_or_default()), "leave sheet out to go to the symbol"));
            }
            lit = view.built.items.iter().filter(|item| item.uuid == symbol.uuid).flat_map(|item| item.handles.iter().copied()).collect();
            lit.iter().filter_map(|&handle| view.built.scene.bounds(handle)).map(|(lo, hi)| Box2I::by_corners(lo, hi)).reduce(|mut a, b| *a.merge(&b)).ok_or_else(|| {
                AxError::new(Fault::Refused, args.focus.as_deref(), "the symbol draws nothing on its sheet", "render the whole sheet instead")
            })?
        }
        (None, Some(violation), None) => around(violation.at, SPOT_SPAN_MM * SCH_IU_PER_MM),
        (None, None, Some(area)) => mm_box(area, SCH_IU_PER_MM),
        (None, None, None) => Box2I::by_corners(V2::ZERO, view.built.page_size),
        _ => return Err(AxError::argument("violation", "violation, focus and box each pick the frame", "pass one of them")),
    };
    if let Some(area) = args.area {
        frame = mm_box(area, SCH_IU_PER_MM);
    }
    pad_frame(&mut frame, SCH_IU_PER_MM);
    let (px, camera, pixels) = camera(frame, size);
    let mut added = Vec::new();
    for &handle in &lit {
        view.built.scene.set_emphasis(handle, Emphasis::Highlight);
    }
    view.built.scene.dim_normal = !lit.is_empty();
    if let Some(violation) = spot {
        mark(&mut view.built.scene, view.overlay, &mut added, &violation.n.to_string(), violation.at, px);
    }
    for &handle in &added {
        view.built.scene.set_emphasis(handle, Emphasis::Keep);
    }
    let png = gpu.png(&mut view.built.scene, &camera, pixels);
    for handle in added {
        view.built.scene.remove(handle);
    }
    if !lit.is_empty() {
        view.built.scene.clear_emphasis();
    }
    let sheet = Some(schematic.hierarchy[index].page_number.clone());
    Ok((Picture { view: View::Schematic, sheet, box_mm: box_mm(frame, SCH_IU_PER_MM), size: [pixels.0, pixels.1], revision, drawn: Vec::new() }, png))
}

fn sheet_scene(engine: &Engine, index: usize) -> SheetScene {
    let schematic = engine.design().schematic.as_ref().expect("the caller checked the schematic");
    let project = engine.project.as_ref();
    let settings = project.map_or_else(SchematicSettings::default, |p| SchematicSettings::from_project(&p.file));
    let mut context = SheetContext::new(schematic, index, &settings.text_vars);
    context.drawing_sheet = read_drawing_sheet(project.and_then(|p| p.schematic_drawing_sheet_file.as_deref())).unwrap_or_else(|_| DrawingSheet::default_sheet());
    let mut connectivity = Connectivity::defaults(&settings);
    if let Some(nets) = sheet_nets(schematic, project.map(|p| &p.file), &settings).get(index) {
        nets.apply(&mut connectivity);
    }
    build_sheet_scene(&context, &SchRenderSettings::editor(&settings), &settings, &connectivity)
}

fn around(at: V2, span: f64) -> Box2I {
    let half = (span / 2.0) as i32;
    Box2I::by_corners(V2::new(at.x - half, at.y - half), V2::new(at.x + half, at.y + half))
}

fn mm_box([x1, y1, x2, y2]: [f64; 4], per_mm: f64) -> Box2I {
    let iu = |v: f64| (v * per_mm).round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
    Box2I::by_corners(V2::new(iu(x1), iu(y1)), V2::new(iu(x2), iu(y2)))
}

fn box_mm(frame: Box2I, per_mm: f64) -> [f64; 4] {
    let mm = |v: i32| if per_mm == 1e6 { mm(i64::from(v)) } else { sch_mm(i64::from(v)) };
    [mm(frame.left()), mm(frame.top()), mm(frame.right()), mm(frame.bottom())]
}

fn pad_frame(frame: &mut Box2I, per_mm: f64) {
    let least = MIN_SPAN_MM * per_mm;
    let grow = |span: i64| ((span as f64 * MARGIN).max((least - span as f64).max(0.0) / 2.0)) as i32;
    let (dx, dy) = (grow(frame.width()), grow(frame.height()));
    frame.inflate(dx, dy);
}

fn camera(frame: Box2I, size: u32) -> (impl Fn(f64) -> i32 + Copy, Camera, (u32, u32)) {
    let (width, height) = (frame.width().max(1) as f64, frame.height().max(1) as f64);
    let pixels_per_nm = f64::from(size) / width.max(height);
    let pixels = ((width * pixels_per_nm).round().max(1.0) as u32, (height * pixels_per_nm).round().max(1.0) as u32);
    let centre = frame.centre();
    let camera = Camera { center: [f64::from(centre.x), f64::from(centre.y)], pixels_per_nm };
    (move |px: f64| (px / pixels_per_nm).round() as i32, camera, pixels)
}

fn clustered(spots: &[(usize, V2)], wide: i32, tall: i32) -> Vec<(String, V2)> {
    let mut clusters: Vec<(Vec<usize>, V2)> = Vec::new();
    for &(n, at) in spots {
        match clusters.iter_mut().find(|(_, first)| (first.x - at.x).abs() <= wide && (first.y - at.y).abs() <= tall) {
            Some((numbers, _)) => numbers.push(n),
            None => clusters.push((vec![n], at)),
        }
    }
    clusters
        .into_iter()
        .map(|(numbers, at)| {
            let mut text = numbers.iter().take(MARK_NUMBERS).map(usize::to_string).collect::<Vec<_>>().join(",");
            if numbers.len() > MARK_NUMBERS {
                text.push_str(&format!(" +{}", numbers.len() - MARK_NUMBERS));
            }
            (text, at)
        })
        .collect()
}

fn mark(scene: &mut Scene, overlay: Overlay, added: &mut Vec<Handle>, text: &str, at: V2, px: impl Fn(f64) -> i32 + Copy) {
    ring(scene, overlay, added, at, px);
    label(scene, overlay, added, text, beside(at, px), px);
}

fn ring(scene: &mut Scene, overlay: Overlay, added: &mut Vec<Handle>, at: V2, px: impl Fn(f64) -> i32 + Copy) {
    added.push(scene.insert(overlay.halo, &Shape::Ring { center: at, radius: px(16.0), width: px(6.0) }));
    added.push(scene.insert(overlay.marks, &Shape::Ring { center: at, radius: px(16.0), width: px(3.0) }));
}

fn beside(at: V2, px: impl Fn(f64) -> i32) -> V2 {
    V2::new(at.x + px(28.0), at.y - px(18.0))
}

fn label(scene: &mut Scene, overlay: Overlay, added: &mut Vec<Handle>, text: &str, at: V2, px: impl Fn(f64) -> i32 + Copy) {
    let height = px(LABEL_PX);
    let attrs = TextAttributes { size: V2::new(height, height), stroke_width: (height / 7).max(1), ..TextAttributes::default() };
    let glyphs = get_font("", false, false, &[]).draw(text, at, V2::ZERO, &attrs, &Metrics::DEFAULT);
    for glyph in glyphs {
        let Glyph::Stroke(glyph) = glyph else { continue };
        for stroke in glyph.strokes {
            let mut points: Vec<V2> = stroke.iter().map(|p| V2::new(p.x.round() as i32, p.y.round() as i32)).collect();
            if points.len() == 1 {
                points.push(points[0]);
            }
            added.push(scene.insert(overlay.halo, &Shape::Polyline { points: points.clone(), width: attrs.stroke_width * 3 }));
            added.push(scene.insert(overlay.labels, &Shape::Polyline { points, width: attrs.stroke_width }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_keeps_a_margin_and_a_least_span() {
        let mut frame = Box2I::by_corners(V2::new(0, 0), V2::new(1_000_000, 1_000_000));
        pad_frame(&mut frame, 1e6);
        assert_eq!((frame.width(), frame.height()), (4_000_000, 4_000_000));
        let mut wide = Box2I::by_corners(V2::new(0, 0), V2::new(100_000_000, 10_000_000));
        pad_frame(&mut wide, 1e6);
        assert_eq!((wide.left(), wide.width(), wide.height()), (-15_000_000, 130_000_000, 13_000_000));
        let (_, _, pixels) = camera(wide, 1000);
        assert_eq!(pixels, (1000, 100));
    }

    #[test]
    fn close_markers_share_one_label() {
        let spots = [(1, V2::new(0, 0)), (2, V2::new(500, 0)), (3, V2::new(10_000, 0)), (4, V2::new(0, 900)), (5, V2::new(100, 100)), (6, V2::new(200, 200))];
        assert_eq!(clustered(&spots, 1000, 1000), [("1,2,4 +2".to_owned(), V2::new(0, 0)), ("3".to_owned(), V2::new(10_000, 0))]);
        assert_eq!(clustered(&spots, 10_000, 500).len(), 2);
    }
}
