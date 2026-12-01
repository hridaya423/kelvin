// Port of KiCad 10.0.8 kicad/dialogs/dialog_destination_base.cpp (the layout of the constructor) in Kelvin's look.

use kelvin_engine::jobs::jobset::DestinationType;
use rune::{El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Checkbox, TextInput};

use super::DestinationDialog;
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::theme::{Colors, radius, space, text as ty};

const ROW_H: f32 = 28.0;
const LABEL_W: f32 = 130.0;

fn line(c: &Colors, label: &str, control: El) -> El {
    row().min_h(ROW_H + 8.0).px(20.0).gap(8.0).items_center().child(text(label.to_owned()).font(ty::LABEL).color(c.ink).w(LABEL_W)).child(control.grow(1.0).min_w(0.0))
}

fn form(s: &mut State) -> &mut DestinationDialog {
    s.destination_dialog.as_mut().expect("open")
}

fn jobs(p: &DestinationDialog, c: &Colors) -> El {
    let mut rows = col().key("destination-jobs").h(180.0).scroll(ScrollSpec { stick_bottom: false }).border(0.5, c.edge).radius(radius::ROW).px(8.0).py(4.0);
    for (at, (_, label, on)) in p.jobs.iter().enumerate() {
        rows = rows.child(row().min_h(ROW_H).items_center().child(Checkbox::new(*on).label(label.clone()).on_toggle(move |s: &mut State| s.destination_set(move |p| p.jobs[at].2 = !p.jobs[at].2)).build(&p.kit).key(format!("destination-job-{at}"))));
    }
    if p.jobs.is_empty() {
        rows = rows.child(row().min_h(ROW_H).items_center().child(text("This jobset has no job.").font(ty::LABEL).color(c.ink_muted)));
    }
    row().px(20.0).py(4.0).gap(8.0).child(text("Include jobs").font(ty::LABEL).color(c.ink).w(LABEL_W)).child(rows.grow(1.0).min_w(0.0))
}

pub fn view(s: &State, p: &DestinationDialog, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = 640.0_f32.min(window[0] - 2.0 * space::EDGE);
    let title = p.title();
    let head = row().h(48.0).px(20.0).gap(16.0).items_center().child(text(title.clone()).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let description = TextInput::new(&p.description).width(None).label("Description").text_style(ty::LABEL).height(ROW_H + 4.0).on_edit(|s: &mut State| &mut form(s).description).build(&p.kit).key("destination-description");
    let browse = Button::new("Browse...").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press_tx(|s: &mut State, tx| s.destination_browse(tx)).build(&p.kit).key("destination-browse");
    let path = TextInput::new(&p.path).width(None).label("Destination path").text_style(ty::LABEL).height(ROW_H + 4.0).on_edit(|s: &mut State| &mut form(s).path).build(&p.kit).key("destination-path");
    let archive = (p.destination.destination_type == DestinationType::Archive).then(|| line(c, "Format", text("Zip").font(ty::LABEL).color(c.ink_muted)));
    let relative = p.relative.is_some().then(|| {
        let yes = Button::new("Yes").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.destination_use_relative(true)).build(&p.kit).key("destination-relative-yes");
        let no = Button::new("No").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.destination_use_relative(false)).build(&p.kit).key("destination-relative-no");
        row().key("destination-relative").px(20.0).py(4.0).gap(8.0).items_center().child(text("Use a path relative to the project folder?").font(ty::LABEL).color(c.ink)).child(spacer()).child(no).child(yes)
    });
    let error = p.error.clone().map(|message| row().px(20.0).py(4.0).child(text(message).font(ty::LABEL).color(c.error).wrap()));
    let cancel = Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.destination_close()).build(&p.kit).key("destination-cancel");
    let ok = Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.destination_ok()).build(&p.kit).key("destination-ok");
    let sheet = col()
        .key("destination")
        .w(w)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(title)
        .child(head)
        .child(line(c, "Description", description))
        .children(archive)
        .child(line(c, "Destination path", row().gap(8.0).items_center().child(path.grow(1.0).min_w(0.0)).child(browse)))
        .children(relative)
        .child(jobs(p, c))
        .children(error)
        .child(row().h(56.0).px(20.0).gap(8.0).items_center().child(spacer()).child(cancel).child(ok));
    el().key("destination-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.destination_close();
        })
        .center()
        .child(sheet)
}
