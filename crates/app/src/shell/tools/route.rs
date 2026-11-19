// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (ROUTER_TOOL::MainLoop and performRouting: a click starts a route,
// motion moves the head, a click fixes it, a double click or the finish key ends it, escape ends it with what is fixed)
// over the routing steps of the engine, and of pcbnew/router/router_preview_item.cpp (the preview of the head, its
// clearance and its vias).

use kelvin_engine::geom::V2;
use kelvin_engine::router::pns_kicad_iface::{Preview, PreviewItem, PreviewShape};
use rune::{Color, Drag, El, LineCap, Mods, Phase, Shape, canvas};
use serde_json::{Value, json};

use super::super::keymap::Action;
use super::super::{BOARD, State};
use super::super::model::LayerId;
use super::grid::{self, Anchor, Snapper};
use super::{Active, editor, screen, world};

/// `PNS::ROUTING_MODE` as the mode actions of the routing tool choose it.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Mode {
    MarkObstacles,
    Shove,
    #[default]
    Walkaround,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::MarkObstacles => "mark_obstacles",
            Mode::Shove => "shove",
            Mode::Walkaround => "walkaround",
        }
    }

    /// `ROUTER_TOOL::CycleRouterMode`: mark obstacles, shove, walkaround, and again.
    fn next(self) -> Mode {
        match self {
            Mode::MarkObstacles => Mode::Shove,
            Mode::Shove => Mode::Walkaround,
            Mode::Walkaround => Mode::MarkObstacles,
        }
    }
}

#[derive(Default)]
pub struct Route {
    snapper: Snapper,
    cursor: Option<(V2, Option<Anchor>)>,
    routing: bool,
    /// `m_startWithVia`: the via key was pressed before the route started.
    start_with_via: bool,
    preview: Preview,
}

impl Route {
    pub fn routing(&self) -> bool {
        self.routing
    }
}

/// `PCB_ACTIONS::routeSingleTrack`: pushes the routing tool on the board. Started by a key, it starts a route at the
/// pointer, as the event of a hotkey carries a position.
pub fn start(s: &mut State) {
    if !matches!(s.ui.view, super::super::View::Board) || s.engine.is_none() {
        return;
    }
    if !matches!(s.tools.active, Some(Active::Route(_))) {
        if s.tools.active.is_some() {
            return;
        }
        s.tools.select.cancel();
        s.tools.active = Some(Active::Route(Route::default()));
    }
    if route(s).is_some_and(|r| r.routing) {
        return;
    }
    if let Some(point) = s.ui.pointer {
        moved(s, point, Mods::default());
        begin(s);
    }
}

/// The actions of the routing tool, as `ROUTER_TOOL::setTransitions` binds them to its steps, and the layer actions
/// that the tool takes over while a route is in progress (`onLayerCommand`). The via key is also the layer toggle key:
/// without a route in progress it toggles the layer, as the global action does.
pub fn action(s: &mut State, a: Action) -> bool {
    let routing = route(s).is_some_and(|r| r.routing);
    let (name, args) = match a {
        Action::RouteSingleTrack => {
            start(s);
            return true;
        }
        Action::RoutePlaceVia if !routing => {
            if let Some(r) = route(s) {
                r.start_with_via = true;
            }
            s.run(Action::LayerToggle);
            return true;
        }
        Action::RoutePlaceVia => ("route.place_via", json!({ "type": "through" })),
        Action::RoutePlaceBlindVia => ("route.place_via", json!({ "type": "blind" })),
        Action::RoutePlaceMicroVia => ("route.place_via", json!({ "type": "micro" })),
        Action::RouteSwitchPosture => ("route.flip_posture", json!({})),
        Action::RouteCornerNext => ("route.corner_mode", json!({ "mode": "next" })),
        Action::RouteCorner45 => ("route.corner_mode", json!({ "mode": "mitered_45" })),
        Action::RouteCorner90 => ("route.corner_mode", json!({ "mode": "mitered_90" })),
        Action::RouteCornerArc45 => ("route.corner_mode", json!({ "mode": "rounded_45" })),
        Action::RouteCornerArc90 => ("route.corner_mode", json!({ "mode": "rounded_90" })),
        Action::RouteUndoSegment => ("route.undo_segment", json!({})),
        Action::RouteAttemptFinish => ("route.attempt_finish", json!({})),
        Action::RouteContinueFromEnd => ("route.continue_from_end", json!({})),
        Action::RouteFinish => ("route.finish", json!({})),
        Action::RouteModeShove | Action::RouteModeWalkaround | Action::RouteModeHighlight | Action::RouteModeCycle => {
            let mode = match a {
                Action::RouteModeShove => Mode::Shove,
                Action::RouteModeWalkaround => Mode::Walkaround,
                Action::RouteModeHighlight => Mode::MarkObstacles,
                _ => s.tools.router_mode.next(),
            };
            s.tools.router_mode = mode;
            if !routing {
                return true;
            }
            ("route.set_mode", json!({ "mode": mode.name() }))
        }
        Action::LayerNext if routing => ("route.switch_layer", json!({ "direction": "next" })),
        Action::LayerPrev if routing => ("route.switch_layer", json!({ "direction": "prev" })),
        Action::LayerTop if routing => ("route.switch_layer", json!({ "layer": "F.Cu" })),
        Action::LayerBottom if routing => ("route.switch_layer", json!({ "layer": "B.Cu" })),
        Action::LayerToggle if routing => ("route.switch_layer", json!({ "direction": "toggle" })),
        _ => return false,
    };
    if route(s).is_some() {
        step(s, name, args);
    }
    true
}

fn route(s: &mut State) -> Option<&mut Route> {
    match &mut s.tools.active {
        Some(Active::Route(r)) => Some(r),
        _ => None,
    }
}

/// The cursor in the document's coordinates, as the engine takes a point.
fn at(s: &State, point: V2) -> Value {
    let p = editor(s).mirror(s, point);
    json!([p.x, p.y])
}

/// Runs a step of the session. A step that ends a route changes the board: the scene is built again, and the result
/// is the toast that every committed change gets.
fn step(s: &mut State, name: &str, args: Value) -> bool {
    let Some(engine) = s.engine.as_mut() else { return false };
    let result = engine.route_step(name, &args);
    let preview = engine.route_preview().unwrap_or_default();
    if let Some(pcb) = s.pcb.as_mut() {
        pcb.hide(&mut s.canvases[BOARD].scene, &preview.hidden);
    }
    match result {
        Ok(step) => {
            if let Some(row) = s.doc.layers.iter().find(|l| l.name == step.layer) {
                s.doc.active_layer = row.id;
            }
            if let Some(r) = route(s) {
                r.routing = step.routing;
                r.preview = preview;
            }
            if let Some(applied) = step.applied {
                let count = applied.diff.removed.len() + applied.diff.modified.len() + applied.diff.added.len();
                s.toast(applied.description, format!("{count} {} changed.", if count == 1 { "item" } else { "items" }), true);
                s.refresh(true);
            }
            if let Some(note) = step.note {
                s.toast("Routing", note, false);
            }
            true
        }
        Err(error) => {
            if let Some(r) = route(s) {
                r.preview = preview;
            }
            s.toast("Not routed", error.to_string(), false);
            false
        }
    }
}

/// `updateStartItem` and `performRouting` up to its loop: the route starts at the cursor on the active layer.
fn begin(s: &mut State) {
    let Some(&(cursor, _)) = route(s).and_then(|r| r.cursor.as_ref()) else { return };
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()) else { return };
    let via = route(s).is_some_and(|r| std::mem::take(&mut r.start_with_via));
    let mode = s.tools.router_mode.name();
    step(s, "route.start", json!({ "at": at(s, cursor), "layer": layer, "via": via, "mode": mode }));
}

/// The pointer over the canvas: the cursor snaps, and the head follows it.
pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let mut snapper = route(s).map(|r| r.snapper).unwrap_or_default();
    let (cursor, anchor) = grid::best_snap(s, world(s, point), mods, &mut snapper, &|_| true);
    let Some(r) = route(s) else { return false };
    r.snapper = snapper;
    r.cursor = Some((cursor, anchor));
    if r.routing {
        step(s, "route.move", json!({ "at": at(s, cursor) }));
    }
    true
}

/// A click starts a route, or fixes the head; the second click of a double click ends the route.
pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    match d.phase {
        Phase::Down => {}
        Phase::Move => {
            moved(s, [d.x, d.y], mods);
        }
        Phase::Up if d.cancelled() => {}
        Phase::Up => {
            moved(s, [d.x, d.y], mods);
            let Some(r) = route(s) else { return };
            let Some(&(cursor, _)) = r.cursor.as_ref() else { return };
            if !r.routing {
                begin(s);
            } else if d.clicks >= 2 {
                step(s, "route.finish", json!({}));
            } else {
                step(s, "route.fix", json!({ "at": at(s, cursor) }));
            }
        }
    }
}

/// Escape: a route in progress ends with the part that is fixed, else the tool ends.
pub fn cancel(s: &mut State) {
    if route(s).is_some_and(|r| r.routing) {
        step(s, "route.cancel", json!({}));
    } else {
        s.tools.active = None;
    }
}

fn color(s: &State, item: &PreviewItem, alpha: f32) -> Color {
    if item.collision {
        return s.theme.c.error;
    }
    let c = match item.shape {
        PreviewShape::Via { .. } => s.theme.c.ink_muted,
        PreviewShape::Chain { .. } => s.layer_color(LayerId(item.layer.0 as u8)),
    };
    Color { a: alpha, ..c }
}

fn circle(center: [f32; 2], radius: f32) -> Vec<[f32; 2]> {
    (0..32)
        .map(|k| {
            let a = k as f32 / 32.0 * std::f32::consts::TAU;
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        })
        .collect()
}

/// The preview items as `ROUTER_PREVIEW_ITEM::ViewDraw` draws them: the clearance first, then the item, in the colour
/// of its layer at 0.8 opacity. A via is a disc with its drill; an item in collision draws in green with its clearance.
pub fn overlay(s: &State, r: &Route) -> Vec<El> {
    let c = &s.theme.c;
    let scale = super::canvas(s).points_per_nm as f32;
    let to_screen = |p: V2| screen(s, editor(s).mirror(s, p));
    let mut out = Vec::new();
    if let Some((_, Some(anchor))) = r.cursor {
        out.push(grid::marker(s, anchor));
    }
    for (k, item) in r.preview.items.iter().enumerate() {
        let shows_clearance = item.clearance > 0;
        match &item.shape {
            PreviewShape::Chain { points, width } => {
                let points: Vec<[f32; 2]> = points.iter().map(|&p| to_screen(p)).collect();
                let mut shape = Shape::new();
                if shows_clearance {
                    shape = shape.stroke(points.clone(), (*width + 2 * item.clearance) as f32 * scale, color(s, item, 0.2));
                }
                shape = shape.stroke_with(points, false, (*width as f32 * scale).max(1.0), LineCap::Round, color(s, item, 0.8));
                out.push(canvas(shape).key(format!("route{k}")).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
            }
            PreviewShape::Via { center, diameter, drill } => {
                let p = to_screen(*center);
                let mut shape = Shape::new();
                if shows_clearance {
                    shape = shape.fill(circle(p, (*diameter / 2 + item.clearance) as f32 * scale), color(s, item, 0.2));
                }
                shape = shape.fill(circle(p, *diameter as f32 / 2.0 * scale), color(s, item, 0.8));
                shape = shape.fill(circle(p, *drill as f32 / 2.0 * scale), c.ground);
                out.push(canvas(shape).key(format!("route{k}")).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
            }
        }
    }
    out
}
