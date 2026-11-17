use rune::{Color, Cursor, El, col, el, row, spacer, text};

use super::chrome::{face, glide, hovered, icon_button, surface};
use super::keymap::Action;
use super::model::{Severity, Violation, length};
use super::{List, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub fn severity_mark(severity: Severity, c: &Colors) -> El {
    match severity {
        Severity::Error => el().size(8.0, 8.0).radius(4.0).fill(c.error),
        Severity::Warning => el().size(7.0, 7.0).radius(1.5).fill(c.warning).rotate(std::f32::consts::FRAC_PI_4),
    }
}

fn violation_row(s: &State, v: &Violation, c: &Colors) -> El {
    let id = v.id;
    let selected = s.ui.selected_violation == Some(id);
    row().key(format!("violation{id}"))
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if selected { c.accent_wash } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut State| s.ui.selected_violation = if s.ui.selected_violation == Some(id) { None } else { Some(id) })
        .child(el().size(10.0, 10.0).center().child(severity_mark(v.severity, c)))
        .child(text(v.rule.clone()).font(ty::LABEL).color(c.ink).shrink())
        .child(spacer())
        .child(text(v.items.first().cloned().unwrap_or_default()).font(ty::LABEL).color(c.ink_muted).truncate().max_w(140.0))
}

fn detail(s: &State, v: &Violation, c: &Colors) -> El {
    let units = s.doc.cursor.units;
    let measure = match (v.measured, v.required) {
        (Some(m), Some(r)) => Some(
            row().gap(6.0)
                .items_center()
                .child(text(length(m, units).0).font(ty::FIGURE).color(c.error))
                .child(text(if m < r { "<" } else { ">" }).font(ty::LABEL).color(c.ink_muted))
                .child(text(length(r, units).0).font(ty::FIGURE).color(c.ink))
                .child(text(length(r, units).1).font(ty::LABEL).color(c.ink_muted)),
        ),
        _ => None,
    };
    col().key("violation-detail")
        .mx(4.0)
        .mb(4.0)
        .padding(10.0)
        .gap(8.0)
        .radius(radius::ROW)
        .fill(c.well)
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(text(v.message.clone()).font(ty::LABEL).color(c.ink).wrap())
        .children(measure)
}

fn header(s: &State, c: &Colors) -> El {
    let (errors, warnings) = (s.doc.errors(), s.doc.warnings());
    let count = |n: usize, severity: Severity| row().gap(6.0).items_center().child(severity_mark(severity, c)).child(text(n.to_string()).font(ty::FIGURE).color(c.ink));
    let ran = !s.doc.violations.is_empty();
    row().h(space::CONTROL)
        .pl(12.0)
        .pr(4.0)
        .gap(12.0)
        .items_center()
        .child(text("Checks").font(ty::LABEL_STRONG).color(c.ink))
        .children(ran.then(|| count(errors, Severity::Error)))
        .children(ran.then(|| count(warnings, Severity::Warning)))
        .child(spacer())
        .child(
            icon_button(c, "checks-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .help("Hide Checks")
                .help_keys(s.keymap.caps(Action::ToggleChecks))
                .on_press(|s: &mut State| s.run(Action::ToggleChecks)),
        )
}

pub fn view(s: &State) -> El {
    let c = &s.theme.c;
    let hover = hovered(s, List::Checks);
    let body = if s.doc.violations.is_empty() {
        col().px(12.0).pb(12.0).gap(4.0).child(text("No checks have run").font(ty::LABEL).color(c.ink)).child(
            text("Design rule and electrical rule checks are not in this build yet.").font(ty::LABEL).color(c.ink_muted).wrap(),
        )
    } else {
        let rows = s.doc.violations.iter().map(|v| violation_row(s, v, c)).collect();
        col().px(4.0).pb(4.0).child(glide(List::Checks, hover, space::ROW_H, rows, c))
    };
    let selected = s.ui.selected_violation.and_then(|id| s.doc.violations.iter().find(|v| v.id == id));
    surface(c)
        .key("checks")
        .w(super::inspector::WIDTH)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "checks-face").child(header(s, c)).child(body))
        .children(selected.map(|v| detail(s, v, c)))
}
