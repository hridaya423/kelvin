// Port of KiCad 10.0.8 eeschema/dialogs/dialog_remote_symbol_config.cpp (the layout of the constructor) in Kelvin's look.

use rune::{Cursor, El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, RadioGroup, RadioItem, TextInput};

use super::{RemoteSymbols, TITLE};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 600.0;
const ROW_H: f32 = 28.0;
const LABEL_W: f32 = 132.0;
const LIST_H: f32 = 132.0;

fn dialog(s: &mut State) -> &mut RemoteSymbols {
    s.remote_symbols.as_mut().expect("open")
}

fn field(c: &Colors, label: &str, control: El) -> El {
    row().min_h(ROW_H + 8.0).px(20.0).gap(8.0).items_center().child(text(label.to_owned()).font(ty::LABEL).color(c.ink).w(LABEL_W)).child(control.grow(1.0).min_w(0.0))
}

fn input(p: &RemoteSymbols, edit: &rune::TextEdit, label: &'static str, key: &'static str, on_edit: fn(&mut State) -> &mut rune::TextEdit) -> El {
    TextInput::new(edit).width(None).label(label).text_style(ty::LABEL).height(ROW_H + 4.0).on_edit(on_edit).build(&p.kit).key(key)
}

fn providers(p: &RemoteSymbols, c: &Colors) -> El {
    let mut rows = col().key("remote-provider-rows").h(LIST_H).scroll(ScrollSpec { stick_bottom: false }).border(0.5, c.edge).radius(radius::ROW);
    for at in 0..p.settings.providers.len() {
        let selected = p.selected == Some(at);
        rows = rows.child(
            row().key(format!("remote-provider-{at}"))
                .h(ROW_H)
                .px(10.0)
                .items_center()
                .fill(if selected { c.accent.alpha(0.16) } else { c.well.alpha(0.0) })
                .hover(c.hover)
                .cursor(Cursor::Pointer)
                .role("option")
                .on_press(move |s: &mut State| s.remote_symbols_select(at))
                .child(text(p.label_of(at)).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).truncate()),
        );
    }
    if p.settings.providers.is_empty() {
        rows = rows.child(row().px(12.0).py(12.0).child(text("No providers.").font(ty::LABEL).color(c.ink_muted)));
    }
    let chosen = p.selected.is_some();
    let side = |label: &'static str, key: &'static str, enabled: bool, on: fn(&mut State)| Button::new(label).variant(ButtonVariant::Outline).control_size(ControlSize::Small).disabled(!enabled).on_press(on).build(&p.kit).key(key);
    let buttons = col()
        .w(148.0)
        .gap(4.0)
        .child(side("Add / Update", "remote-add", true, |s| s.remote_symbols_add()))
        .child(side("Remove", "remote-remove", chosen, |s| s.remote_symbols_remove()))
        .child(side(if p.refreshing { "Refreshing..." } else { "Refresh Metadata" }, "remote-refresh", chosen && !p.refreshing, |s| s.remote_symbols_refresh()))
        .child(side("Sign Out", "remote-sign-out", chosen, |s| s.remote_symbols_sign_out()));
    row().px(20.0).py(8.0).gap(8.0).child(rows.grow(1.0).min_w(0.0)).child(buttons)
}

fn static_text(c: &Colors, value: String) -> El {
    text(value).font(ty::LABEL).color(c.ink_muted).truncate()
}

pub fn view(s: &State, p: &RemoteSymbols, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let title = row().h(48.0).px(20.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let intro = row().px(20.0).pb(4.0).child(text("Configure remote symbol providers and where downloaded libraries are stored.").font(ty::LABEL).color(c.ink_muted).wrap());
    let url = field(c, "Metadata URL:", input(p, &p.url, "Metadata URL", "remote-url", |s| &mut dialog(s).url));
    let name = field(c, "Display name:", input(p, &p.name, "Display name", "remote-name", |s| &mut dialog(s).name));
    let account = field(c, "Last account:", static_text(c, p.account()));
    let status = field(c, "Auth status:", static_text(c, p.auth_status()));
    let browse = Button::new("Browse...").variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press_tx(|s: &mut State, tx| s.remote_symbols_browse(tx)).build(&p.kit).key("remote-browse");
    let destination = field(c, "Destination directory:", row().gap(8.0).items_center().child(input(p, &p.destination, "Destination directory", "remote-destination", |s| &mut dialog(s).destination).grow(1.0).min_w(0.0)).child(browse));
    let prefix = field(c, "Library prefix:", input(p, &p.prefix, "Library prefix", "remote-prefix", |s| &mut dialog(s).prefix));
    let hint = row().px(20.0).pl(20.0 + LABEL_W + 8.0).pb(8.0).child(text(p.prefix_hint()).font(ty::MICRO).color(c.ink_muted).wrap());
    let table = RadioGroup::new()
        .item(RadioItem::new("Project library table", !p.global).on_select(|s: &mut State| s.remote_symbols_global(false)))
        .item(RadioItem::new("Global library table", p.global).on_select(|s: &mut State| s.remote_symbols_global(true)))
        .build(&p.kit);
    let tables = field(c, "Add libraries to:", table).py(4.0);
    let reset = Button::new("Reset to Defaults").variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press(|s: &mut State| s.remote_symbols_reset()).build(&p.kit).key("remote-reset");
    let notice = p.notice.clone().map(|(message, error)| row().px(20.0).py(4.0).child(text(message).font(ty::LABEL).color(if error { c.error } else { c.ink_muted }).wrap()));
    let cancel = Button::new("Cancel").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.close_remote_symbols()).build(&p.kit).key("remote-cancel");
    let ok = Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.remote_symbols_ok()).build(&p.kit).key("remote-ok");
    let sheet = col()
        .key("remote-symbols")
        .w(w)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(intro)
        .child(group_label(c, "Providers").px(20.0))
        .child(providers(p, c))
        .child(url)
        .child(name)
        .child(account)
        .child(status)
        .child(group_label(c, "Libraries").px(20.0))
        .child(destination)
        .child(prefix)
        .child(hint)
        .child(tables)
        .child(row().px(20.0).py(4.0).child(reset))
        .children(notice)
        .child(row().h(56.0).px(20.0).gap(8.0).items_center().child(spacer()).child(cancel).child(ok));
    el().key("remote-symbols-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_remote_symbols();
        })
        .center()
        .child(sheet)
}
