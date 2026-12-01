// Port of KiCad 10.0.8 eeschema/dialogs/dialog_database_lib_settings_base.cpp: the Connection, Libraries and Caching groups in Kelvin's look.

use rune::{El, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize};

use super::{DatabaseSettingsDialog, TITLE};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 560.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const LABEL_W: f32 = 130.0;

fn line(c: &Colors, label: &'static str, value: String, enabled: bool) -> El {
    let ink = if enabled { c.ink } else { c.ink_muted };
    row().gap(12.0).px(16.0).min_h(26.0).items_center().child(text(label).font(ty::LABEL).color(c.ink_muted).w(LABEL_W)).child(text(value).font(ty::LABEL).color(ink).truncate().grow(1.0).min_w(0.0))
}

pub fn view(s: &State, d: &DatabaseSettingsDialog, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let by_string = d.uses_connection_string();
    let secret = "*".repeat(d.source.password.chars().count());
    let connection = col()
        .gap(2.0)
        .child(group_label(c, "Connection"))
        .child(line(c, "Use", if by_string { "Connection string" } else { "DSN" }.to_owned(), true))
        .child(line(c, "DSN", d.source.dsn.clone(), !by_string))
        .child(line(c, "Username", d.source.username.clone(), !by_string))
        .child(line(c, "Password", secret, !by_string))
        .child(line(c, "Connection string", d.source.connection_string.clone(), by_string))
        .child(
            row().gap(12.0)
                .px(16.0)
                .py(4.0)
                .items_center()
                .child(Button::new("Test").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.database_settings_test()).build(&d.kit).key("database-test"))
                .child(text(d.load_error.clone().unwrap_or_else(|| d.connection_status.clone())).font(ty::LABEL).color(if d.load_error.is_some() { c.error } else { c.ink_muted }).wrap().min_w(0.0).shrink().key("database-connection-status")),
        );
    let libraries = col().gap(2.0).child(group_label(c, "Libraries")).child(
        row().gap(12.0)
            .px(16.0)
            .py(4.0)
            .items_center()
            .child(Button::new("Reload Configuration").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.database_settings_reload()).build(&d.kit).key("database-reload"))
            .child(text(d.libraries_status.clone()).font(ty::LABEL).color(c.ink_muted).key("database-libraries-status")),
    );
    let caching = col().gap(2.0).child(group_label(c, "Caching")).child(line(c, "Cache size", d.cache.max_size.to_string(), true)).child(line(c, "Cache timeout", format!("{} seconds", d.cache.max_age), true));
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let footer = row()
        .h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(d.path.display().to_string()).font(ty::LABEL).color(c.ink_muted).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Close").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_database_settings()).build(&d.kit).key("database-close"));
    let sheet = col()
        .key("database-settings")
        .w(w)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(col().gap(12.0).pb(12.0).child(connection).child(libraries).child(caching))
        .child(footer);
    el().key("database-settings-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_database_settings();
        })
        .center()
        .child(sheet)
}
