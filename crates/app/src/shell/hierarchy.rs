use rune::{Color, Cursor, El, ScrollSpec, col, icon, row, spacer, text};

use super::palette::menu::{Menu, Pick, Row};
use super::chrome::{caps, face, glide, hovered, icon_button, pill, surface, weighted};
use super::keymap::Action;
use super::sheets::{SheetEntry, Sheets};
use super::{List, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const WIDTH: f32 = 240.0;
const INDENT: f32 = 12.0;
const VISIBLE_ROWS: f32 = 14.0;

pub(super) fn row_menu(s: &mut State, path: &str, at: [f32; 2]) {
    let has_board = s.engine.as_ref().is_some_and(|engine| engine.design().board.is_some());
    let row = Row::Item {
        label: "Select on Board".to_owned(),
        keys: Vec::new(),
        pick: Pick::SelectSheetOnBoard(path.to_owned()),
        disabled: (!has_board).then_some("The project has no board"),
        checked: None,
    };
    s.palette.menu = Some(Menu { at, rows: vec![row], open: None, open_sub: None, clear: None, anchor: None });
}

fn sheet_row(entry: &SheetEntry, index: usize, current: bool, c: &Colors) -> El {
    row().key(format!("sheet{index}"))
        .h(space::ROW_H)
        .pl(8.0 + INDENT * entry.depth.min(6) as f32)
        .pr(space::ROW_PAD)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if current { c.accent_wash } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .help(entry.path.clone())
        .on_press(move |s: &mut State| s.go_to_sheet(index))
        .on_secondary_press({
            let path = entry.path.clone();
            move |s: &mut State, at, _| row_menu(s, &path, [at.x, at.y])
        })
        .child(weighted(&entry.name, ty::LABEL, ty::LABEL_STRONG, current, if current { c.ink } else { c.ink_muted }).grow(1.0).min_w(0.0))
        .child(text(entry.page.clone()).font(ty::FIGURE).color(c.ink_muted))
}

fn header(s: &State, sheets: &Sheets, c: &Colors) -> El {
    let nav = |key: &str, glyph, enabled: bool, action: Action| {
        icon_button(c, key.into(), glyph, space::ROW_H, false)
            .opacity(if enabled { 1.0 } else { 0.4 })
            .help(s.keymap.binding(action).name.clone())
            .help_keys(s.keymap.caps(action))
            .on_press(move |s: &mut State| s.run(action))
    };
    row().h(space::CONTROL)
        .pl(12.0)
        .pr(4.0)
        .gap(2.0)
        .items_center()
        .child(text("Sheets").font(ty::LABEL_STRONG).color(c.ink))
        .child(text(sheets.entries.len().to_string()).font(ty::FIGURE).color(c.ink_muted).ml(6.0))
        .child(spacer())
        .child(nav("sheet-back", &icons::BACK, !sheets.back.is_empty(), Action::SheetBack))
        .child(nav("sheet-forward", &icons::FORWARD, !sheets.forward.is_empty(), Action::SheetForward))
        .child(
            icon_button(c, "hierarchy-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .help("Hide Sheets")
                .help_keys(s.keymap.caps(Action::ToggleHierarchy))
                .on_press(|s: &mut State| s.run(Action::ToggleHierarchy)),
        )
}

pub fn view(s: &State, sheets: &Sheets) -> El {
    let c = &s.theme.c;
    let hover = hovered(s, List::Sheets);
    let rows: Vec<El> = sheets.entries.iter().enumerate().map(|(i, e)| sheet_row(e, i, i == sheets.current, c)).collect();
    let list = col().px(4.0).pb(4.0).child(glide(List::Sheets, hover, space::ROW_H, rows.len(), rows, c));
    let list = if sheets.entries.len() as f32 > VISIBLE_ROWS { list.max_h(space::ROW_H * VISIBLE_ROWS).scroll(ScrollSpec { stick_bottom: false }) } else { list };
    surface(c)
        .key("hierarchy")
        .w(WIDTH)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "hierarchy-face").child(header(s, sheets, c)).child(list))
}

pub fn collapsed(s: &State, sheets: &Sheets) -> El {
    let c = &s.theme.c;
    let entry = &sheets.entries[sheets.current];
    pill(c)
        .key("hierarchy")
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .px(12.0)
        .cursor(Cursor::Pointer)
        .help("Show Sheets")
        .help_keys(s.keymap.caps(Action::ToggleHierarchy))
        .on_press(|s: &mut State| s.run(Action::ToggleHierarchy))
        .child(
            face(row(), "hierarchy-pill-face")
                .gap(8.0)
                .items_center()
                .child(icon(&icons::SHEETS, 16.0).color(c.ink_muted))
                .child(text(entry.name.clone()).font(ty::LABEL_STRONG).color(c.ink).truncate().max_w(WIDTH))
                .child(text(entry.page.clone()).font(ty::FIGURE).color(c.ink_muted))
                .child(caps(c, &s.keymap.caps(Action::ToggleHierarchy))),
        )
}
