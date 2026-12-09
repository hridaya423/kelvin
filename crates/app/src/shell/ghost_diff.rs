use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::mpsc::{Receiver, channel};

use kelvin_engine::ax::{CheckArgs, CheckJob, Report, mm};
use kelvin_engine::core::{BatchError, Call, CommandError, Diff, Engine};
use kelvin_engine::geom::V2;
use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::item_bbox::{drawing_bbox, footprint_bbox, pad_bbox};
use kelvin_engine::pcb::layer::F_CU;
use kelvin_engine::pcb::track::BoardTrack;
use rune::{El, LineCap, Shape, canvas, el, row, text};

use super::tools::{board as board_tool, screen};
use super::{State, View};
use crate::theme::{motion, radius, size, space, text as ty};

const ARC_STEPS: usize = 16;
const CIRCLE_STEPS: usize = 20;
const DRC_MARGIN_NM: i32 = 1_000_000;
const OUTLINE: f32 = 1.5;
const ARROW_HEAD: f32 = 8.0;
const ARROW_GAP: f32 = 10.0;
const ARROW_HALO: f32 = 3.0;
const BADGE_EDGE: f32 = 8.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    Stroke { a: V2, b: V2, width: i32 },
    Disc { at: V2, radius: i32 },
    Area(Vec<V2>),
    Frame(Box2I),
    Body(Box2I),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub label: String,
    pub footprint: bool,
    pub anchor: V2,
    pub frame: Box2I,
    pub marks: Vec<Mark>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Drc {
    Checking,
    Delta { new: Vec<String>, cleared: Vec<String> },
    NotRun,
    Unavailable(String),
}

pub struct Ghost {
    pub revision: u64,
    pub added: Vec<Piece>,
    pub changed: Vec<(Piece, Piece)>,
    pub moved: Vec<(Piece, Piece)>,
    pub removed: Vec<Piece>,
    pub stale: Option<String>,
    pub drc: Drc,
    drc_answer: Option<Receiver<Drc>>,
}

fn arc_points(start: V2, mid: V2, end: V2) -> Vec<V2> {
    let (ax, ay, bx, by, cx, cy) = (f64::from(start.x), f64::from(start.y), f64::from(mid.x), f64::from(mid.y), f64::from(end.x), f64::from(end.y));
    let d = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
    if d.abs() < 1.0 {
        return vec![start, end];
    }
    let ux = ((ax * ax + ay * ay) * (by - cy) + (bx * bx + by * by) * (cy - ay) + (cx * cx + cy * cy) * (ay - by)) / d;
    let uy = ((ax * ax + ay * ay) * (cx - bx) + (bx * bx + by * by) * (ax - cx) + (cx * cx + cy * cy) * (bx - ax)) / d;
    let r = (ax - ux).hypot(ay - uy);
    let angle = |x: f64, y: f64| (y - uy).atan2(x - ux);
    let (a0, a1, am) = (angle(ax, ay), angle(cx, cy), angle(bx, by));
    let tau = std::f64::consts::TAU;
    let norm = |a: f64| a.rem_euclid(tau);
    let ccw_mid = norm(am - a0) < norm(a1 - a0);
    let sweep = if ccw_mid { norm(a1 - a0) } else { norm(a1 - a0) - tau };
    (0..=ARC_STEPS).map(|k| {
        let t = a0 + sweep * k as f64 / ARC_STEPS as f64;
        V2::new((ux + r * t.cos()).round() as i32, (uy + r * t.sin()).round() as i32)
    }).collect()
}

fn span(a: V2, b: V2) -> Box2I {
    let mut all = Box2I::default();
    all.compute(&[a, b]);
    all
}

fn hull(marks: &[Mark]) -> Option<Box2I> {
    let mut all: Option<Box2I> = None;
    let mut add = |b: Box2I| match &mut all {
        Some(held) => {
            held.merge(&b);
        }
        None => all = Some(b),
    };
    for mark in marks {
        match mark {
            Mark::Stroke { a, b, width } => add(span(*a, *b).inflated_by(width / 2)),
            Mark::Disc { at, radius } => add(span(*at, *at).inflated_by(*radius)),
            Mark::Area(points) => {
                for pair in points.windows(2) {
                    add(span(pair[0], pair[1]));
                }
            }
            Mark::Frame(b) | Mark::Body(b) => add(*b),
        }
    }
    all
}

pub fn pieces(board: &Board, ids: &HashSet<Kiid>) -> HashMap<Kiid, Piece> {
    let mut out = HashMap::new();
    let max_error = board.design.max_error;
    for footprint in board.footprints.iter().filter(|footprint| ids.contains(&footprint.uuid)) {
        let mut marks: Vec<Mark> = footprint.pads.iter().map(|pad| Mark::Frame(pad_bbox(pad, max_error))).collect();
        let body = footprint_bbox(board, footprint, false).unwrap_or_else(|| span(footprint.pos, footprint.pos));
        marks.push(Mark::Body(body));
        out.insert(footprint.uuid, Piece { label: footprint.reference().to_owned(), footprint: true, anchor: footprint.pos, frame: body, marks });
    }
    for track in board.tracks.iter().filter(|track| ids.contains(&track.uuid())) {
        let (marks, anchor) = match track {
            BoardTrack::Track(t) => {
                let points = t.mid.map_or_else(|| vec![t.start, t.end], |mid| arc_points(t.start, mid, t.end));
                (points.windows(2).map(|pair| Mark::Stroke { a: pair[0], b: pair[1], width: t.width }).collect::<Vec<_>>(), t.start)
            }
            BoardTrack::Via(v) => (vec![Mark::Disc { at: v.pos, radius: v.width(F_CU) / 2 }], v.pos),
        };
        let frame = hull(&marks).unwrap_or_default();
        out.insert(track.uuid(), Piece { label: board.net_name(track_net(track)).to_owned(), footprint: false, anchor, frame, marks });
    }
    for zone in board.zones.iter().filter(|zone| ids.contains(&zone.uuid)) {
        let marks: Vec<Mark> = zone.outline.first().map(|chain| vec![Mark::Area(chain.points.clone())]).unwrap_or_default();
        let frame = hull(&marks).unwrap_or_default();
        out.insert(zone.uuid, Piece { label: board.net_name(zone.net).to_owned(), footprint: false, anchor: frame.centre(), frame, marks });
    }
    for drawing in board.drawings.iter().filter(|drawing| ids.contains(&drawing.uuid())) {
        if let Some(frame) = drawing_bbox(board, None, drawing) {
            out.insert(drawing.uuid(), Piece { label: String::new(), footprint: false, anchor: frame.centre(), frame, marks: vec![Mark::Frame(frame)] });
        }
    }
    out
}

fn track_net(track: &BoardTrack) -> i32 {
    match track {
        BoardTrack::Track(t) => t.net,
        BoardTrack::Via(v) => v.net,
    }
}

fn ids_of(diff: &Diff, board_name: &str) -> (Vec<Kiid>, Vec<Kiid>, Vec<Kiid>) {
    let ids = |changes: &[kelvin_engine::core::ItemChange]| changes.iter().filter(|change| change.document == board_name).filter_map(|change| Kiid::parse(&change.id)).collect::<Vec<_>>();
    (ids(&diff.added), ids(&diff.modified), ids(&diff.removed))
}

pub fn compose(diff: &Diff, board_name: &str, before: &HashMap<Kiid, Piece>, after: &HashMap<Kiid, Piece>, revision: u64) -> Ghost {
    let (added, modified, removed) = ids_of(diff, board_name);
    let mut ghost = Ghost { revision, added: Vec::new(), changed: Vec::new(), moved: Vec::new(), removed: Vec::new(), stale: None, drc: Drc::NotRun, drc_answer: None };
    ghost.added = added.iter().filter_map(|id| after.get(id).cloned()).collect();
    ghost.removed = removed.iter().filter_map(|id| before.get(id).cloned()).collect();
    for id in &modified {
        let (Some(was), Some(now)) = (before.get(id), after.get(id)) else { continue };
        if was.marks == now.marks {
            continue;
        }
        if was.footprint && was.anchor != now.anchor {
            ghost.moved.push((was.clone(), now.clone()));
        } else {
            ghost.changed.push((was.clone(), now.clone()));
        }
    }
    ghost
}

impl Ghost {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.changed.is_empty() && self.moved.is_empty() && self.removed.is_empty()
    }

    pub fn bounds(&self) -> Option<Box2I> {
        let frames = self.added.iter().chain(&self.removed).chain(self.changed.iter().chain(&self.moved).flat_map(|(was, now)| [was, now])).map(|piece| piece.frame);
        frames.reduce(|mut all, frame| {
            all.merge(&frame);
            all
        })
    }

    pub fn stale_at(self, revision: u64, stale: Option<String>) -> Ghost {
        Ghost { revision, stale, drc: Drc::NotRun, drc_answer: None, ..self }
    }

    pub fn take_drc(&mut self) -> bool {
        let Some(answer) = self.drc_answer.as_ref().and_then(|answer| answer.try_recv().ok()) else { return false };
        self.drc = answer;
        self.drc_answer = None;
        true
    }

    pub fn words(&self) -> Option<String> {
        match &self.drc {
            Drc::Checking => Some("DRC near the change: checking".to_owned()),
            Drc::Delta { new, cleared } if new.is_empty() && cleared.is_empty() => Some("DRC near the change: no new violations".to_owned()),
            Drc::Delta { new, cleared } => Some(format!("DRC near the change: {} new, {} cleared", new.len(), cleared.len())),
            Drc::Unavailable(cause) => Some(format!("DRC near the change did not run: {cause}")),
            Drc::NotRun => None,
        }
    }
}

fn identities(report: &Report) -> BTreeSet<String> {
    report.rules.iter().flat_map(|group| group.violations.iter().map(move |spot| format!("{}: {}", group.rule, spot.items))).collect()
}

fn area_args(bounds: Box2I) -> CheckArgs {
    let wide = bounds.inflated_by(DRC_MARGIN_NM);
    let (lo, hi) = (wide.origin(), wide.end());
    CheckArgs { area: Some([mm(lo.x.into()), mm(lo.y.into()), mm(hi.x.into()), mm(hi.y.into())]), per_rule: Some(usize::MAX), ..CheckArgs::default() }
}

fn same_place<'a>(resolved: &serde_json::Value, asked: &'a serde_json::Value, id: &str) -> Option<&'a serde_json::Value> {
    match (resolved, asked) {
        (serde_json::Value::String(text), _) if text == id => Some(asked),
        (serde_json::Value::Array(resolved), serde_json::Value::Array(asked)) => resolved.iter().zip(asked).find_map(|(resolved, asked)| same_place(resolved, asked, id)),
        (serde_json::Value::Object(resolved), serde_json::Value::Object(asked)) => resolved.iter().find_map(|(key, resolved)| asked.get(key).and_then(|asked| same_place(resolved, asked, id))),
        _ => None,
    }
}

impl State {
    pub fn proposal_stale(&self) -> bool {
        self.doc.agent.proposal.is_some() && self.agents.ghost.as_ref().is_some_and(|ghost| ghost.stale.is_some())
    }
}

pub fn stale_words(error: &BatchError, calls: &[Call], asked: &[Call]) -> String {
    let named = |id: &Kiid| {
        let (resolved, asked) = (calls.get(error.index)?, asked.get(error.index)?);
        let id = id.to_string();
        same_place(&resolved.args, &asked.args, &id)?.as_str().filter(|name| *name != id).map(str::to_owned)
    };
    match &error.error {
        CommandError::UnknownItem(id) => format!("{} no longer exists", named(id).unwrap_or_else(|| "an item it changes".to_owned())),
        other => format!("{}: {other}", error.command),
    }
}

pub fn of_calls(engine: &mut Engine, calls: &[Call], asked: &[Call], waker: Option<rune::Waker>) -> Option<Ghost> {
    let board_name = engine.design().board.as_ref().map(|_| engine.design().name(kelvin_engine::core::DocId::Board))?;
    let (diff, after) = match engine.preview_batch_with(calls, |design, diff| {
        let ids: HashSet<Kiid> = diff.added.iter().chain(&diff.modified).filter_map(|change| Kiid::parse(&change.id)).collect();
        design.board.as_ref().map(|(_, board)| pieces(board, &ids)).unwrap_or_default()
    }) {
        Ok(previewed) => previewed,
        Err(error) => {
            let mut ghost = compose(&Diff::default(), &board_name, &HashMap::new(), &HashMap::new(), engine.revision());
            ghost.stale = Some(stale_words(&error, calls, asked));
            return Some(ghost);
        }
    };
    let gone: HashSet<Kiid> = diff.removed.iter().chain(&diff.modified).filter_map(|change| Kiid::parse(&change.id)).collect();
    let before = engine.design().board.as_ref().map(|(_, board)| pieces(board, &gone)).unwrap_or_default();
    let mut ghost = compose(&diff, &board_name, &before, &after, engine.revision());
    match ghost.bounds() {
        Some(bounds) => {
            let jobs = drc_jobs(engine, calls, bounds);
            match jobs {
                Ok((was, now)) => {
                    let (send, answer) = channel();
                    match std::thread::Builder::new().name("kelvin-ghost-drc".into()).spawn(move || {
                        let (was, now) = (identities(&was.run_aside()), identities(&now.run_aside()));
                        let new = now.difference(&was).cloned().collect();
                        let cleared = was.difference(&now).cloned().collect();
                        let _ = send.send(Drc::Delta { new, cleared });
                        if let Some(wake) = waker {
                            wake();
                        }
                    }) {
                        Ok(_) => {
                            ghost.drc = Drc::Checking;
                            ghost.drc_answer = Some(answer);
                        }
                        Err(error) => ghost.drc = Drc::Unavailable(format!("the checking thread did not start: {error}")),
                    }
                }
                Err(cause) => ghost.drc = Drc::Unavailable(cause),
            }
        }
        None => {}
    }
    Some(ghost)
}

fn drc_jobs(engine: &mut Engine, calls: &[Call], bounds: Box2I) -> Result<(CheckJob, CheckJob), String> {
    let args = area_args(bounds);
    let before = engine.ax().check(&args).map_err(|error| error.cause)?;
    let mut draft = engine.begin_draft().map_err(|_| "a script holds the design".to_owned())?;
    let after = match engine.extend_draft(&mut draft, calls) {
        Ok(_) => engine.ax().check(&args).map_err(|error| error.cause),
        Err(error) => Err(error.to_string()),
    };
    engine.abort_draft(draft);
    Ok((before, after?))
}

fn unplaced_top() -> f32 {
    let below_strip = space::TOOL_STRIP_TOP + space::CONTROL + space::STRIP_GAP;
    rune::memo::layout("proposal").map_or(below_strip, |[_, y, _, h]| (y + h + space::BUTTON_GAP).max(below_strip))
}

fn to_screen(s: &State, at: V2) -> [f32; 2] {
    screen(s, board_tool::mirror(s, at))
}

fn frame_points(s: &State, b: &Box2I) -> Vec<[f32; 2]> {
    let (lo, hi) = (b.origin(), b.end());
    [lo, V2::new(hi.x, lo.y), hi, V2::new(lo.x, hi.y)].iter().map(|&p| to_screen(s, p)).collect()
}

fn outline(mut shape: Shape, points: &[[f32; 2]], color: rune::Color) -> Shape {
    for (k, &a) in points.iter().enumerate() {
        shape = shape.line(a, points[(k + 1) % points.len()], OUTLINE, LineCap::Butt, color);
    }
    shape
}

fn draw(s: &State, mut shape: Shape, piece: &Piece, fill: rune::Color, edge: rune::Color) -> Shape {
    let scale = s.canvases[super::BOARD].points_per_nm as f32;
    for mark in &piece.marks {
        shape = match mark {
            Mark::Stroke { a, b, width } => shape.line(to_screen(s, *a), to_screen(s, *b), (*width as f32 * scale).max(OUTLINE), LineCap::Round, fill),
            Mark::Disc { at, radius } => {
                let centre = to_screen(s, *at);
                let r = (*radius as f32 * scale).max(OUTLINE);
                let points: Vec<[f32; 2]> = (0..CIRCLE_STEPS).map(|k| {
                    let t = std::f32::consts::TAU * k as f32 / CIRCLE_STEPS as f32;
                    [centre[0] + r * t.cos(), centre[1] + r * t.sin()]
                }).collect();
                outline(shape.fill(points.clone(), fill), &points, edge)
            }
            Mark::Area(points) => {
                let points: Vec<[f32; 2]> = points.iter().map(|&p| to_screen(s, p)).collect();
                outline(shape.fill(points.clone(), fill), &points, edge)
            }
            Mark::Frame(b) => {
                let points = frame_points(s, b);
                outline(shape.fill(points.clone(), fill), &points, edge)
            }
            Mark::Body(b) => outline(shape, &frame_points(s, b), edge),
        };
    }
    shape
}

fn struck(s: &State, mut shape: Shape, piece: &Piece, color: rune::Color) -> Shape {
    let points = frame_points(s, &piece.frame);
    shape = shape.line(points[0], points[2], OUTLINE, LineCap::Round, color);
    shape.line(points[1], points[3], OUTLINE, LineCap::Round, color)
}

fn arrow(mut shape: Shape, from: [f32; 2], to: [f32; 2], width: f32, color: rune::Color) -> Shape {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx.hypot(dy);
    if length < ARROW_HEAD {
        return shape;
    }
    let (ux, uy) = (dx / length, dy / length);
    shape = shape.line(from, to, width, LineCap::Round, color);
    for side in [-1.0f32, 1.0] {
        let wing = [to[0] - ARROW_HEAD * (ux + 0.5 * side * uy), to[1] - ARROW_HEAD * (uy - 0.5 * side * ux)];
        shape = shape.line(to, wing, width, LineCap::Round, color);
    }
    shape
}

fn move_arrow(s: &State, shape: Shape, was: &Piece, now: &Piece, halo: rune::Color, color: rune::Color) -> Shape {
    let (from, to) = (to_screen(s, was.anchor), to_screen(s, now.anchor));
    let below = frame_points(s, &was.frame).iter().chain(&frame_points(s, &now.frame)).map(|p| p[1]).fold(f32::MIN, f32::max);
    let shift = below + ARROW_GAP - from[1].min(to[1]);
    let (from, to) = ([from[0], from[1] + shift], [to[0], to[1] + shift]);
    let shape = arrow(shape, from, to, OUTLINE + 2.0 * ARROW_HALO, halo);
    arrow(shape, from, to, OUTLINE + 0.5, color)
}

fn sheet_overlay(s: &State) -> Vec<El> {
    let Some(pending) = s.agents.pending.as_ref().filter(|_| s.ui.view == View::Schematic) else { return Vec::new() };
    let (Some(Some(was)), Some(now)) = (pending.was, pending.bounds) else { return Vec::new() };
    let c = &s.theme.c;
    let corners = |(lo, hi): (V2, V2)| [lo, V2::new(hi.x, lo.y), hi, V2::new(lo.x, hi.y)].map(|p| screen(s, p));
    let centre = |(lo, hi): (V2, V2)| V2::new(lo.x / 2 + hi.x / 2, lo.y / 2 + hi.y / 2);
    let (from, to) = (centre(was), centre(now));
    if from == to {
        return Vec::new();
    }
    let (was_points, now_points) = (corners(was), corners(now));
    let mut shape = outline(Shape::new().fill(was_points.to_vec(), c.ink.alpha(0.06)), &was_points, c.ink_muted.alpha(0.7));
    let below = was_points.iter().chain(&now_points).map(|p| p[1]).fold(f32::MIN, f32::max) + ARROW_GAP;
    let (a, b) = (screen(s, from), screen(s, to));
    let shift = below - a[1].min(b[1]);
    let (a, b) = ([a[0], a[1] + shift], [b[0], b[1] + shift]);
    shape = arrow(shape, a, b, OUTLINE + 2.0 * ARROW_HALO, c.panel);
    shape = arrow(shape, a, b, OUTLINE + 0.5, c.accent);
    let moved = mm(i64::from(to.x - from.x) * i64::from(super::SCH_IU_NM)).hypot(mm(i64::from(to.y - from.y) * i64::from(super::SCH_IU_NM)));
    let label = pending.asked.first().and_then(|call| call.args.get("ids")).and_then(|ids| ids.as_array()).and_then(|ids| ids.first()).and_then(|id| id.as_str()).filter(|id| Kiid::parse(id).is_none()).unwrap_or("moved").to_owned();
    let at = [a[0].max(b[0]), b[1]];
    vec![
        canvas(shape).key("ghost-sheet").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).transition(motion::at_once()),
        el().key("ghost-sheet-move")
            .pin(Some(at[0].round() + 4.0), Some(at[1].round() + 4.0), None, None)
            .px(4.0)
            .radius(radius::KEYCAP)
            .fill(c.accent)
            .transition(motion::at_once())
            .child(text(format!("{label} {moved:.2} mm")).font(ty::MICRO).color(c.accent_ink)),
    ]
}

pub fn overlay(s: &State) -> Vec<El> {
    if s.ui.view == View::Schematic {
        return sheet_overlay(s);
    }
    let Some(ghost) = s.agents.ghost.as_ref().filter(|_| s.ui.view == View::Board && s.agents.pending.is_some()) else { return Vec::new() };
    let c = &s.theme.c;
    let (add_fill, add_edge) = (c.accent.alpha(0.28), c.accent);
    let (cut_fill, cut_edge) = (c.error.alpha(0.12), c.error);
    let was_fill = c.ink.alpha(0.06);
    let was_edge = c.ink_muted.alpha(0.7);
    let mut shape = Shape::new();
    for piece in &ghost.removed {
        shape = draw(s, shape, piece, cut_fill, cut_edge);
        shape = struck(s, shape, piece, cut_edge);
    }
    for (was, now) in &ghost.changed {
        shape = draw(s, shape, was, was_fill, was_edge);
        shape = draw(s, shape, now, add_fill, add_edge);
    }
    for (was, now) in &ghost.moved {
        shape = draw(s, shape, was, was_fill, was_edge);
        shape = draw(s, shape, now, add_fill, add_edge);
        shape = move_arrow(s, shape, was, now, c.panel, add_edge);
    }
    for piece in &ghost.added {
        shape = draw(s, shape, piece, add_fill, add_edge);
    }
    let mut out = vec![canvas(shape).key("ghost-diff").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).transition(motion::at_once())];
    for (k, (was, now)) in ghost.moved.iter().enumerate() {
        let at = to_screen(s, now.frame.end());
        let moved = mm(i64::from(now.anchor.x - was.anchor.x)).hypot(mm(i64::from(now.anchor.y - was.anchor.y)));
        out.push(
            el().key(format!("ghost-move-{k}"))
                .pin(Some(at[0].round() + 4.0), Some(at[1].round() + 4.0), None, None)
                .px(4.0)
                .radius(radius::KEYCAP)
                .fill(c.accent)
                .transition(motion::at_once())
                .child(text(format!("{} {:.2} mm", now.label, moved)).font(ty::MICRO).color(c.accent_ink)),
        );
    }
    if let Some(words) = ghost.stale.clone().map(|cause| format!("No longer applies: {cause}")).or_else(|| ghost.words()) {
        let bad = ghost.stale.is_some() || matches!(&ghost.drc, Drc::Delta { new, .. } if !new.is_empty());
        let banner = super::chrome::lifted(
            row().key("ghost-drc")
                .h(space::ROW_H)
                .max_w(size::POPOVER_W)
                .min_w(0.0)
                .px(space::ROW_PAD)
                .gap(6.0)
                .items_center()
                .radius(radius::KEYCAP)
                .fill(c.panel)
                .border(if bad { 1.0 } else { 0.5 }, if bad { c.error } else { c.edge })
                .transition(motion::at_once())
                .role("status")
                .label(words.clone())
                .help(words.clone())
                .child(el().size(size::DOT, size::DOT).radius(radius::FULL).fill(if bad { c.error } else { c.accent }))
                .child(text(words).font(ty::LABEL).color(c.ink).truncate().min_w(0.0)),
            c,
        );
        out.push(match ghost.bounds() {
            Some(bounds) => {
                let (a, b) = (to_screen(s, bounds.origin()), to_screen(s, bounds.end()));
                let corner = [a[0].min(b[0]), a[1].min(b[1])];
                banner.pin(Some(corner[0].round().max(BADGE_EDGE)), Some((corner[1] - space::ROW_H - space::STRIP_GAP).round().max(BADGE_EDGE)), None, None)
            }
            None => row()
                .key("ghost-drc-row")
                .pin(Some(space::EDGE), Some(unplaced_top()), Some(space::EDGE), None)
                .justify_center()
                .transition(motion::at_once())
                .child(banner),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::shell::layout_tests::runtime;
    use crate::shell::{State, open};

    #[test]
    fn a_proposal_that_went_stale_before_it_was_drawn_still_says_why() {
        let mut rt = runtime(1440.0, 900.0);
        rt.update(|s: &mut State, _| {
            let path = crate::test_ref::demo_for("ghost-stale", "pic_programmer/pic_programmer.kicad_pro");
            s.install(open::open(Path::new(path), s.look(), None).unwrap());
            s.manager.shown = false;
            crate::shell::agentbar::scenes::stale_before_the_ghost(s);
        });
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let ghost = rt.state.agents.ghost.as_ref().expect("the stale ghost");
        assert!(ghost.stale.is_some() && ghost.bounds().is_none());
        let said = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("ghost-drc")).expect("the banner is on screen");
        assert_eq!(said.label.as_deref(), Some("No longer applies: U2 no longer exists"));
        let [x, y, width, height] = said.rect;
        assert!(width > 0.0 && height > 0.0 && x >= 0.0 && x + width <= 1440.0 && y + height <= 900.0, "{:?}", said.rect);
        let button = |key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key));
        assert_eq!(button("reject").expect("the card has one button").label.as_deref(), Some("Dismiss"));
        assert!(button("accept").is_none(), "a stale proposal offers no Accept");
        rt.update(|s: &mut State, _| s.run(crate::shell::keymap::Action::AcceptProposal));
        assert!(rt.state.doc.agent.proposal.is_some(), "the accept key does not settle a stale proposal");
        assert!(rt.state.ui.toasts.iter().any(|toast| toast.title == "This proposal no longer applies"));
        rt.update(|s: &mut State, _| s.run(crate::shell::keymap::Action::RejectProposal));
        assert!(rt.state.doc.agent.proposal.is_none());
    }
}
