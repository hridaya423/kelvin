// Port of KiCad 10.0.8 pagelayout_editor, the design tree (DESIGN_TREE_FRAME): the layout row, then one row per data item with its type, repeat count, comment and
// text. The rows are virtual, because a sheet holds hundreds of items.

use kelvin_engine::core::Engine;
use rune::{Color, Cursor, El, GrowthSpec, ScrollSpec, col, el, row, spacer, text};
use serde_json::json;

use crate::shell::chrome::{face, icon_button, surface};
use crate::shell::{Action, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const WIDTH: f32 = 360.0;
const TYPE_W: f32 = 84.0;
const COUNT_W: f32 = 40.0;
const COMMENT_W: f32 = 96.0;
const VISIBLE_ROWS: f32 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct TreeRow {
    pub index: Option<usize>,
    pub kind: String,
    pub count: String,
    pub comment: String,
    pub text: String,
}

pub fn rows(engine: &Engine) -> Vec<TreeRow> {
    let tree = engine.query("ds_items", &json!({})).expect("the drawing sheet document answers ds_items");
    let text = |row: &serde_json::Value, name: &str| row[name].as_str().unwrap_or_default().to_owned();
    tree["rows"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| TreeRow {
                    index: row["index"].as_u64().map(|i| i as usize),
                    kind: text(row, "type"),
                    count: text(row, "count"),
                    comment: text(row, "comment"),
                    text: text(row, "text"),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn cell(content: &str, width: Option<f32>, color: Color, font: rune::TextStyle) -> El {
    let t = text(content.to_owned()).font(font).color(color).truncate().help_when_truncated(content.to_owned());
    match width {
        Some(w) => el().w(w).child(t),
        None => el().grow(1.0).min_w(0.0).child(t),
    }
}

fn header(c: &Colors) -> El {
    let label = |t: &str, w: Option<f32>| cell(t, w, c.ink_muted, ty::MICRO);
    row().h(space::ROW_H).px(space::ROW_PAD).gap(8.0).items_center().child(label("Type", Some(TYPE_W))).child(label("Count", Some(COUNT_W))).child(label("Comment", Some(COMMENT_W))).child(label("Text", None))
}

fn tree_row(s: &State, i: usize) -> El {
    let c = &s.theme.c;
    let ed = s.ds.as_ref().expect("the tree shows in the editor");
    let r = &ed.tree[i];
    let selected = r.index.is_some_and(|index| ed.selected.contains(&index));
    let index = r.index;
    row().key(format!("ds-row-{i}"))
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if selected { c.accent_wash } else { Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .on_press_tx(move |s: &mut State, tx| {
            let additive = tx.mods().shift;
            match index {
                Some(index) => super::pick(s, index, additive),
                None => super::show_page(s),
            }
        })
        .child(cell(&r.kind, Some(TYPE_W), c.ink, if selected { ty::LABEL_STRONG } else { ty::LABEL }))
        .child(cell(&r.count, Some(COUNT_W), c.ink_muted, ty::FIGURE))
        .child(cell(&r.comment, Some(COMMENT_W), c.ink_muted, ty::LABEL))
        .child(cell(&r.text, None, c.ink_muted, ty::LABEL))
}

fn title(s: &State, count: usize, c: &Colors) -> El {
    row().h(space::CONTROL)
        .pl(12.0)
        .pr(4.0)
        .gap(2.0)
        .items_center()
        .child(text("Design tree").font(ty::LABEL_STRONG).color(c.ink))
        .child(text(count.to_string()).font(ty::FIGURE).color(c.ink_muted).ml(6.0))
        .child(spacer())
        .child(
            icon_button(c, "ds-tree-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .help("Hide the design tree")
                .help_keys(s.keymap.caps(Action::DsInspector))
                .on_press(|s: &mut State| s.run(Action::DsInspector)),
        )
}

pub fn view(s: &State, room: f32) -> Option<El> {
    let ed = s.ds.as_ref()?;
    let c = &s.theme.c;
    if !ed.tree_open {
        return Some(super::panel::collapsed(s, "ds-tree-pill", &icons::SHEETS, "Design tree".into(), Action::DsInspector));
    }
    let count = ed.tree.len();
    let chrome = space::CONTROL + space::ROW_H + 8.0;
    let most = (room - chrome).min(space::ROW_H * VISIBLE_ROWS).max(space::ROW_H * 3.0);
    let list = col().key("ds-tree-list").px(4.0).pb(4.0).max_h(most).scroll(ScrollSpec { stick_bottom: false }).child(
        col().key("ds-tree-rows").w_full().growth(GrowthSpec::default()).virtual_rows(
            count,
            space::ROW_H,
            |_: &State, i| format!("ds-tree-{i}").into(),
            tree_row,
        ),
    );
    Some(surface(c).key("ds-tree").w(WIDTH).clip_rounded(radius::PANEL).motion(motion::MODERATE).child(
        face(col(), "ds-tree-face").child(title(s, count.saturating_sub(1), c)).child(header(c).px(12.0)).child(list),
    ))
}
