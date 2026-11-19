// Port of KiCad 10.0.8 eeschema/dialogs/panel_setup_pinmap.cpp, with the CommentERC_H and CommentERC_V labels of
// eeschema/erc/erc.cpp.

use rune::{Cursor, El, col, el, row, spacer, text};
use serde_json::{Value, json};

use super::{Body, body_mut};
use crate::shell::State;
use crate::theme::{Colors, radius, text as ty};

const PIN_TYPES: usize = 12;
/// The No Connection type has its own check, so the map shows the other eleven.
const SHOWN: usize = PIN_TYPES - 1;
const LABELS: [&str; SHOWN] = [
    "Input Pin",
    "Output Pin",
    "Bidirectional Pin",
    "Tri-State Pin",
    "Passive Pin",
    "Free Pin",
    "Unspecified Pin",
    "Power Input Pin",
    "Power Output Pin",
    "Open Collector",
    "Open Emitter",
];
const LABEL_W: f32 = 120.0;
const CELL: f32 = 26.0;
const GAP: f32 = 2.0;
const LABEL_GAP: f32 = 8.0;

pub struct Draft {
    map: [[u8; PIN_TYPES]; PIN_TYPES],
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::PinMap(d) => d,
        _ => unreachable!("the current page is Pin Conflicts Map"),
    }
}

/// `setDRCMatrixButtonState`: an unconnected level keeps the picture of no error.
fn mark(level: u8, c: &Colors) -> El {
    match level {
        2 => el().size(8.0, 8.0).radius(4.0).fill(c.error),
        1 => el().size(7.0, 7.0).radius(1.5).fill(c.warning).rotate(std::f32::consts::FRAC_PI_4),
        _ => el().size(6.0, 6.0).radius(3.0).border(1.0, c.ink_muted),
    }
}

fn meaning(level: u8) -> &'static str {
    match level {
        2 => "Generate error",
        1 => "Generate warning",
        _ => "No error or warning",
    }
}

impl Draft {
    pub fn load(value: &Value) -> Draft {
        let mut map = [[0; PIN_TYPES]; PIN_TYPES];
        for (i, row) in value["pin_map"].as_array().into_iter().flatten().take(PIN_TYPES).enumerate() {
            for (j, level) in row.as_array().into_iter().flatten().take(PIN_TYPES).enumerate() {
                map[i][j] = level.as_u64().unwrap_or(0) as u8;
            }
        }
        Draft { map }
    }

    /// `changeErrorLevel`: the next level of no error, warning and error, on the cell and its mirror.
    pub fn cycle(&mut self, ii: usize, jj: usize) {
        let next = (self.map[ii][jj] + 1) % 3;
        self.map[ii][jj] = next;
        self.map[jj][ii] = next;
    }

    pub fn args(&self) -> Value {
        json!({ "pin_map": self.map })
    }

    pub fn view(&self, s: &State) -> El {
        let c = &s.theme.c;
        let header = |column: usize| {
            col()
                .pl(CELL / 2.0 - 0.5)
                .h(CELL)
                .justify_end()
                .gap(1.0)
                .child(text(LABELS[column]).font(ty::MICRO).color(c.ink_muted))
                .child(el().w(1.0).h(6.0).fill(c.edge))
        };
        let rows = (0..SHOWN).map(|ii| {
            let cells = (0..=ii).map(move |jj| {
                let level = self.map[ii][jj];
                el().key(format!("pinmap-{ii}-{jj}"))
                    .size(CELL, CELL)
                    .center()
                    .radius(radius::ROW)
                    .hover(c.hover)
                    .press(c.active)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(format!("{} to {}: {}", LABELS[ii], LABELS[jj], meaning(level)))
                    .on_press(move |s: &mut State| draft(s).cycle(ii, jj))
                    .child(mark(level, c))
            });
            row()
                .gap(GAP)
                .items_center()
                .child(row().w(LABEL_W).mr(LABEL_GAP - GAP).child(spacer()).child(text(LABELS[ii]).font(ty::LABEL).color(c.ink)))
                .children(cells)
                .children((ii + 1 < SHOWN).then(|| header(ii + 1)))
        });
        let legend = [2, 1, 0].map(|level| row().gap(6.0).items_center().child(mark(level, c)).child(text(meaning(level)).font(ty::LABEL).color(c.ink_muted)));
        col()
            .gap(GAP)
            .child(row().child(el().w(LABEL_W + LABEL_GAP).h(CELL)).child(header(0)))
            .children(rows)
            .child(row().pt(16.0).pl(LABEL_W + LABEL_GAP + CELL / 2.0 - 4.0).gap(20.0).children(legend))
    }
}
