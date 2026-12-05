use kelvin_engine::geom::V2;
use kelvin_plugins::preview::{Preview, Severity, Shape as Drawn, Tone};
use kelvin_plugins::Failure;
use rune::{Color, Cursor, El, LineCap, Shape, canvas, col, el, row, text};

use super::super::tools::{self, editor, screen};
use super::super::{State, View};
use crate::theme::{Colors, radius, space, text as ty};

const SETTLE: f64 = 0.15;
const PROBLEMS: usize = 4;

#[derive(Default)]
pub struct Looking {
    asked: String,
    since: f64,
    pending: bool,
    pub shown: Option<Result<Preview, Failure>>,
}

impl State {
    pub(super) fn step_preview(&mut self) -> bool {
        let Some(asked) = self.preview_question() else { return false };
        let now = self.ui.now;
        let Some(panel) = self.native.panel.as_mut() else { return false };
        if panel.looking.asked != asked {
            panel.looking.asked = asked;
            panel.looking.since = now;
            panel.looking.pending = true;
        }
        if !panel.looking.pending {
            return false;
        }
        if now - panel.looking.since >= SETTLE {
            self.preview_now();
        }
        if let Some(wake) = &self.waker {
            wake();
        }
        true
    }

    fn preview_question(&self) -> Option<String> {
        if self.native.running() || self.agents.pending.is_some() || tools::any_active(self) {
            return None;
        }
        let panel = self.native.panel.as_ref()?;
        self.native.plugin(&panel.id)?.preview.as_ref()?;
        let revision = self.engine.as_ref()?.revision();
        let values = serde_json::Value::Object(self.plugin_values(panel));
        Some(format!("{} {revision} {values} {:?}", panel.id, self.selected_references()))
    }

    pub(super) fn preview_now(&mut self) {
        let Some(panel) = &self.native.panel else { return };
        let Some(plugin) = self.native.plugin(&panel.id).cloned() else { return };
        let values = self.plugin_values(panel);
        let selection = self.selected_references();
        let Some(engine) = self.engine.as_mut() else { return };
        let found = self.native.runner.preview(engine, &plugin, &values, &selection);
        if let Some(panel) = self.native.panel.as_mut() {
            panel.looking.pending = false;
            panel.looking.shown = Some(found);
        }
    }

    fn shown_preview(&self) -> Option<&Preview> {
        if self.agents.pending.is_some() {
            return None;
        }
        self.native.panel.as_ref()?.looking.shown.as_ref()?.as_ref().ok()
    }

    pub(super) fn show_whole_preview(&mut self) {
        let Some([left, top, right, bottom]) = self.shown_preview().and_then(Preview::bounds) else { return };
        let narrow = |value: i64| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        self.set_view(View::Board);
        self.zoom_to_area(V2::new(narrow(left), narrow(top)), V2::new(narrow(right), narrow(bottom)));
    }
}

struct Ink {
    line: Color,
    fill: Color,
    width: f32,
}

fn ink(tone: Tone, c: &Colors) -> Ink {
    match tone {
        Tone::Add => Ink { line: c.accent, fill: c.accent.alpha(0.85), width: 1.0 },
        Tone::Halo => Ink { line: c.accent.alpha(0.35), fill: c.accent.alpha(0.08), width: 1.0 },
        Tone::Blocked => Ink { line: c.error, fill: c.error.alpha(0.25), width: 1.25 },
        Tone::Outline => Ink { line: c.accent.alpha(0.55), fill: c.accent.alpha(0.06), width: 1.0 },
        Tone::Cut => Ink { line: c.accent, fill: c.accent.alpha(0.1), width: 1.5 },
        Tone::Tab => Ink { line: c.warning, fill: c.warning.alpha(0.35), width: 1.0 },
        Tone::Drill => Ink { line: c.warning, fill: c.ground, width: 1.0 },
        Tone::Mark => Ink { line: c.guide, fill: c.guide.alpha(0.8), width: 1.25 },
    }
}

pub(in crate::shell) fn overlay(s: &State) -> Vec<El> {
    if s.ui.view != View::Board {
        return Vec::new();
    }
    let Some(preview) = s.shown_preview() else { return Vec::new() };
    let c = &s.theme.c;
    let place = |[x, y]: [i64; 2]| {
        let narrow = |value: i64| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        screen(s, editor(s).mirror(s, V2::new(narrow(x), narrow(y))))
    };
    let mut shape = Shape::new();
    let mut labels = Vec::new();
    for drawn in &preview.shapes {
        match drawn {
            Drawn::Circle { at, radius, tone, fill } => {
                let centre = place(*at);
                let edge = place([at[0] + radius, at[1]]);
                let reach = (edge[0] - centre[0]).hypot(edge[1] - centre[1]).max(1.0);
                let sides = (reach as usize).clamp(8, 48);
                let ring: Vec<[f32; 2]> = (0..sides)
                    .map(|side| {
                        let angle = side as f32 / sides as f32 * std::f32::consts::TAU;
                        [centre[0] + reach * angle.cos(), centre[1] + reach * angle.sin()]
                    })
                    .collect();
                let ink = ink(*tone, c);
                if *fill {
                    shape = shape.fill(ring.clone(), ink.fill);
                }
                shape = shape.stroke_with(ring, true, ink.width, LineCap::Round, ink.line);
            }
            Drawn::Path { points, tone, closed, fill, width } => {
                let line: Vec<[f32; 2]> = points.iter().map(|&point| place(point)).collect();
                let ink = ink(*tone, c);
                if *fill {
                    shape = shape.fill(line.clone(), ink.fill);
                }
                let thick = points.first().map_or(0.0, |&[x, y]| {
                    let (a, b) = (place([x, y]), place([x + width, y]));
                    (b[0] - a[0]).hypot(b[1] - a[1])
                });
                shape = shape.stroke_with(line, *closed, thick.max(ink.width), LineCap::Round, ink.line);
            }
            Drawn::Label { at, text: words, tone } => {
                let [x, y] = place(*at);
                let ink = ink(*tone, c);
                labels.push(
                    row()
                        .key(format!("preview-label{}", labels.len()))
                        .pin(Some(x - 20.0), Some(y - 9.0), None, None)
                        .w(40.0)
                        .h(18.0)
                        .justify_center()
                        .items_center()
                        .radius(radius::TIP)
                        .fill(c.panel.alpha(0.85))
                        .child(text(words.clone()).font(ty::FIGURE).color(ink.line.alpha(1.0))),
                );
            }
        }
    }
    let mut layers = vec![canvas(shape).key("plugin-preview").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))];
    layers.push(el().key("plugin-preview-labels").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).children(labels));
    layers
}

fn line(words: String, ink: Color, font: rune::TextStyle) -> El {
    row().child(text(words).font(font).color(ink).wrap().grow(1.0).min_w(0.0))
}

pub(super) fn block(s: &State, c: &Colors) -> Option<El> {
    let panel = s.native.panel.as_ref()?;
    s.native.plugin(&panel.id)?.preview.as_ref()?;
    if s.agents.pending.is_some() {
        return None;
    }
    let block = col().key("plugin-preview-block").px(12.0).py(8.0).gap(4.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule);
    let preview = match &panel.looking.shown {
        None => return Some(block.child(line("Reading the board…".into(), c.ink_muted, ty::LABEL))),
        Some(Err(failure)) => {
            return Some(block.role("alert").child(line("No preview".into(), c.error, ty::LABEL_STRONG)).child(line(failure.cause.split("\n  at line:").next().unwrap_or_default().to_string(), c.ink, ty::LABEL)));
        }
        Some(Ok(preview)) => preview,
    };
    let facts = preview.facts.iter().enumerate().map(|(index, fact)| line(fact.clone(), if index == 0 { c.ink } else { c.ink_muted }, ty::LABEL));
    let problems = preview.problems.iter().take(PROBLEMS).map(|problem| {
        let (mark, ink) = if problem.level == Severity::Error { ("Fails", c.error) } else { ("Check", c.warning) };
        row()
            .gap(8.0)
            .items_start()
            .child(text(mark).font(ty::LABEL_STRONG).color(ink).w(34.0))
            .child(text(problem.text.clone()).font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0))
    });
    let more = preview.problems.len().saturating_sub(PROBLEMS);
    let show = (!preview.shapes.is_empty()).then(|| {
        row().pt(4.0).child(
            row()
                .key("plugin-preview-show")
                .h(space::ROW_H)
                .px(space::ROW_PAD)
                .items_center()
                .radius(radius::ROW)
                .cursor(Cursor::Pointer)
                .hover(c.hover)
                .press(c.pressed)
                .focusable(true)
                .role("button")
                .on_press(|s: &mut State| s.show_whole_preview())
                .child(text("Show all on the board").font(ty::LABEL).color(c.accent)),
        )
    });
    Some(block.children(facts).children(problems).children((more > 0).then(|| line(format!("and {more} more"), c.ink_muted, ty::LABEL))).children(show))
}
