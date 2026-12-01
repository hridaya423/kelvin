use rune::{El, TextEdit, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, IconButton, IconButtonVariant, Kit, Progress, RadioItem, SegmentedControl, State as Look, Switch, TextInput, glyphs};

use super::State;
use crate::theme::{Colors, radius, space, text as ty};

const COLUMNS: [&str; 8] = ["Rest", "Hover", "Pressed", "Focus", "Selected", "Disabled", "Busy", "Error"];
const ROWS: [&str; 10] = ["Primary", "Secondary", "Quiet", "Danger", "Icon button", "Checkbox", "Switch", "Radio", "Text field", "Segment and progress"];
const CELL_W: f32 = 132.0;
const CELL_H: f32 = 38.0;
const LABEL_W: f32 = 150.0;

fn look(column: usize) -> Option<Look> {
    match column {
        0 | 4 | 6 | 7 => Some(Look::Rest),
        1 => Some(Look::Hover),
        2 => Some(Look::Pressed),
        3 => Some(Look::Focus),
        _ => Some(Look::Disabled),
    }
}

fn button(k: &Kit, variant: ButtonVariant, column: usize) -> Option<El> {
    match column {
        4 | 7 => None,
        6 => Some(Button::new("Working").variant(ButtonVariant::Loading).build(k)),
        _ => Some(Button::new("Label").variant(variant).state(look(column)?).build(k)),
    }
}

fn cell(k: &Kit, row: usize, column: usize) -> Option<El> {
    let edit = TextEdit::new("1.27");
    match row {
        0 => button(k, ButtonVariant::Submit, column),
        1 => button(k, ButtonVariant::Neutral, column),
        2 => button(k, ButtonVariant::Ghost, column),
        3 => button(k, ButtonVariant::Danger, column),
        4 if matches!(column, 4 | 6 | 7) => None,
        4 => Some(IconButton::new(&glyphs::CHEVRON_DOWN).variant(IconButtonVariant::Ghost).label("Icon").state(look(column)?).build(k)),
        5 if matches!(column, 6 | 7) => None,
        5 => Some(Checkbox::new(column == 4).label("Label").state(look(column)?).build(k)),
        6 if matches!(column, 6 | 7) => None,
        6 => Some(Switch::new(column == 4).label("Label").state(look(column)?).build(k)),
        7 if matches!(column, 6 | 7) => None,
        7 => Some(RadioItem::new("Label", column == 4).state(look(column)?).build(k)),
        8 if matches!(column, 2 | 4 | 6) => None,
        8 => Some(TextInput::new(&edit).width(Some(CELL_W - 12.0)).state(look(column)?).invalid(column == 7).build(k)),
        _ => match column {
            0 => Some(SegmentedControl::new(&["A", "B"], Some(0)).width(Some(CELL_W - 12.0)).build(k)),
            1 => Some(SegmentedControl::new(&["A", "B"], Some(0)).width(Some(CELL_W - 12.0)).segment_state(1, Look::Hover).build(k)),
            3 => Some(SegmentedControl::new(&["A", "B"], Some(0)).width(Some(CELL_W - 12.0)).segment_state(1, Look::Focus).build(k)),
            5 => Some(SegmentedControl::new(&["A", "B"], Some(0)).width(Some(CELL_W - 12.0)).segment_state(1, Look::Disabled).build(k)),
            6 => Some(Progress::new(Some(0.6)).build(k).w(CELL_W - 12.0)),
            _ => None,
        },
    }
}

fn header(c: &Colors) -> El {
    row().h(space::ROW_H).items_center().child(el().w(LABEL_W)).children(COLUMNS.iter().map(|name| el().w(CELL_W).px(6.0).child(text(*name).font(ty::LABEL_STRONG).color(c.ink_muted))))
}

pub fn view(s: &State) -> El {
    let c = &s.theme.c;
    let k = &s.theme.kit;
    let rows = ROWS.iter().enumerate().map(|(r, name)| {
        row().h(CELL_H).items_center().child(el().w(LABEL_W).child(text(*name).font(ty::LABEL).color(c.ink))).children((0..COLUMNS.len()).map(|column| {
            let content = cell(k, r, column).unwrap_or_else(|| text("\u{b7}").font(ty::LABEL).color(c.ink_muted).a11y_hidden());
            el().w(CELL_W).px(6.0).items_center().child(content)
        }))
    });
    el().key("control-states")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.ground)
        .center()
        .child(col().px(24.0).py(16.0).fill(c.panel).radius(radius::PANEL).child(header(c)).children(rows))
}
