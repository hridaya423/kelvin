// Port of KiCad 10.0.8 eeschema/dialogs/dialog_remote_symbol_config.cpp (the controls of the constructor), arranged for the task: add a provider by its address, act on the row of a provider, say where the libraries go.

use rune::{Cursor, El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, SegmentedControl, TextInput};

use super::{RemoteSymbols, TITLE, signed_in, status_of, title_of};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 580.0;
const ROW_H: f32 = 28.0;
const LABEL_W: f32 = 120.0;
const LIST_H: f32 = 300.0;
const ROW_H_LIST: f32 = ROW_H + 16.0;
const OPEN_EXTRA: f32 = 74.0;

fn dialog(s: &mut State) -> &mut RemoteSymbols {
    s.remote_symbols.as_mut().expect("open")
}

fn line(c: &Colors, label: &str, control: El) -> El {
    row().min_h(ROW_H + 8.0).px(20.0).gap(8.0).items_center().child(text(label.to_owned()).font(ty::LABEL).color(c.ink).w(LABEL_W)).child(control.grow(1.0).min_w(0.0))
}

fn message(c: &Colors, error: Option<&str>, hint: &str) -> El {
    let (value, color) = error.map_or((hint, c.ink_muted), |error| (error, c.error));
    row().px(20.0).pl(20.0 + LABEL_W + 8.0).pb(4.0).child(text(value.to_owned()).font(ty::MICRO).color(color).wrap())
}

fn small(p: &RemoteSymbols, label: &'static str, key: &'static str, enabled: bool, on: fn(&mut State)) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(!enabled).on_press(on).build(&p.kit).key(key)
}

fn provider_row(p: &RemoteSymbols, c: &Colors, at: usize) -> El {
    let entry = &p.settings.providers[at];
    let selected = p.selected == Some(at);
    let status = status_of(entry);
    let head = row()
        .key(format!("remote-provider-{at}"))
        .min_h(ROW_H + 16.0)
        .px(20.0)
        .gap(12.0)
        .items_center()
        .fill(if selected { c.accent.alpha(0.12) } else { c.well.alpha(0.0) })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .role("option")
        .label(title_of(entry))
        .on_press(move |s: &mut State| s.remote_symbols_select(at))
        .child(col().grow(1.0).min_w(0.0).child(text(title_of(entry)).font(ty::LABEL_STRONG).color(c.ink).truncate()).child(text(entry.metadata_url.clone()).font(ty::MICRO).color(c.ink_muted).truncate()))
        .child(text(status).font(ty::LABEL).color(if signed_in(entry) { c.ink } else { c.ink_muted }).truncate());
    if !selected {
        return head;
    }
    let name = TextInput::new(&p.name)
        .width(None)
        .label("Name")
        .placeholder("Name shown in the list")
        .text_style(ty::LABEL)
        .height(ROW_H + 4.0)
        .on_edit(|s: &mut State| &mut dialog(s).name)
        .on_change(|s: &mut State, _| s.remote_symbols_name_edited())
        .build(&p.kit)
        .key("remote-name");
    let notice = p.row_notice.clone().map(|(value, error)| row().px(20.0).pb(6.0).child(text(value).font(ty::LABEL).color(if error { c.error } else { c.ink_muted }).wrap()));
    let actions = row()
        .px(20.0)
        .pb(10.0)
        .gap(8.0)
        .items_center()
        .child(small(p, if p.refreshing { "Refreshing..." } else { "Refresh details" }, "remote-refresh", !p.busy(), |s| s.remote_symbols_refresh()))
        .child(if signed_in(entry) {
            small(p, "Sign out", "remote-sign-out", true, |s| s.remote_symbols_sign_out())
        } else {
            small(p, if p.signing_in { "Signing in..." } else { "Sign in" }, "remote-sign-in", !p.busy(), |s| s.remote_symbols_sign_in())
        })
        .child(spacer())
        .child(small(p, "Remove provider", "remote-remove", true, |s| s.remote_symbols_remove()));
    let named = row().px(20.0).pb(8.0).gap(8.0).items_center().child(text("Name").font(ty::LABEL).color(c.ink_muted).w(48.0)).child(name.grow(1.0).min_w(0.0));
    col().fill(c.accent.alpha(0.06)).child(head).child(named).children(notice).child(actions)
}

fn providers(p: &RemoteSymbols, c: &Colors) -> El {
    let open = p.selected.is_some() as usize;
    let height = (p.settings.providers.len().max(1) as f32 * ROW_H_LIST + open as f32 * (OPEN_EXTRA + if p.row_notice.is_some() { 26.0 } else { 0.0 })).clamp(96.0, LIST_H);
    let mut list = col().key("remote-provider-rows").h(height).scroll(ScrollSpec { stick_bottom: false }).border_sides([0.5, 0.0, 0.5, 0.0], c.rule);
    for at in 0..p.settings.providers.len() {
        list = list.child(provider_row(p, c, at));
    }
    if p.settings.providers.is_empty() {
        list = list.child(col().px(20.0).py(16.0).gap(4.0).child(text("No providers yet").font(ty::LABEL_STRONG).color(c.ink)).child(text("Add a provider with the address it publishes, below.").font(ty::LABEL).color(c.ink_muted).wrap()));
    }
    list
}

fn adding(p: &RemoteSymbols, c: &Colors) -> El {
    let address = TextInput::new(&p.address)
        .width(None)
        .label("Provider address")
        .placeholder("Provider address, for example https://parts.example.com")
        .text_style(ty::LABEL)
        .height(ROW_H + 4.0)
        .on_edit(|s: &mut State| &mut dialog(s).address)
        .on_submit(|s: &mut State, _| s.remote_symbols_add())
        .build(&p.kit)
        .key("remote-address");
    let add = Button::new("Add provider").variant(ButtonVariant::Submit).control_size(ControlSize::Regular).disabled(p.address.text.trim().is_empty()).on_press(|s: &mut State| s.remote_symbols_add()).build(&p.kit).key("remote-add");
    let error = p.address_error.clone().map(|value| row().px(20.0).pb(4.0).child(text(value).font(ty::MICRO).color(c.error)));
    col().child(row().px(20.0).py(8.0).gap(8.0).items_center().child(address.grow(1.0).min_w(0.0)).child(add)).children(error)
}

fn libraries(p: &RemoteSymbols, c: &Colors) -> El {
    let browse = Button::new("Browse...").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press_tx(|s: &mut State, tx| s.remote_symbols_browse(tx)).build(&p.kit).key("remote-browse");
    let folder = TextInput::new(&p.destination).width(None).label("Folder").text_style(ty::LABEL).height(ROW_H + 4.0).invalid(p.destination_error.is_some()).on_edit(|s: &mut State| &mut dialog(s).destination).build(&p.kit).key("remote-destination");
    let prefix = TextInput::new(&p.prefix).width(None).label("Library prefix").text_style(ty::LABEL).height(ROW_H + 4.0).invalid(p.prefix_error.is_some()).on_edit(|s: &mut State| &mut dialog(s).prefix).build(&p.kit).key("remote-prefix");
    let table = SegmentedControl::new(&["This project", "All projects"], Some(usize::from(p.global))).label("Add libraries to").width(Some(260.0)).on_pick(|s: &mut State, at, _| s.remote_symbols_global(at == 1)).build(&p.kit).key("remote-table");
    col().child(line(c, "Folder", row().gap(8.0).items_center().child(folder.grow(1.0).min_w(0.0)).child(browse)))
        .children(p.destination_error.as_deref().map(|error| message(c, Some(error), "")))
        .child(line(c, "Library prefix", prefix))
        .child(message(c, p.prefix_error.as_deref(), &p.prefix_hint()))
        .child(line(c, "Add libraries to", row().child(table)))
}

pub fn view(s: &State, p: &RemoteSymbols, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let title = row().h(48.0).px(20.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let reset = small(p, "Reset folder and prefix", "remote-reset", true, |s| s.remote_symbols_reset());
    let cancel = Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_remote_symbols()).build(&p.kit).key("remote-cancel");
    let save = Button::new("Save").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.remote_symbols_ok()).build(&p.kit).key("remote-save");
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
        .child(group_label(c, "Providers").px(12.0))
        .child(providers(p, c))
        .child(adding(p, c))
        .child(group_label(c, "Downloaded libraries").px(12.0))
        .child(libraries(p, c))
        .child(row().h(56.0).px(20.0).gap(8.0).items_center().child(reset).child(spacer()).child(cancel).child(save));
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
