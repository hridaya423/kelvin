// Port of KiCad 10.0.8 kicad/dialogs/dialog_copyfiles_job_settings_base.cpp and dialog_executecommand_job_settings_base.cpp (the layout of the constructors) in Kelvin's look.

use rune::{Cursor, El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, TextArea, TextInput};

use super::{JobSettings, Kind, RUNTIME_VALUE};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, radius, space, text as ty};

const ROW_H: f32 = 28.0;
const LABEL_W: f32 = 110.0;

fn line(c: &Colors, label: &str, control: El) -> El {
    row().min_h(ROW_H + 8.0).px(20.0).gap(8.0).items_center().child(text(label.to_owned()).font(ty::LABEL).color(c.ink).w(LABEL_W)).child(control.grow(1.0).min_w(0.0))
}

fn check(p: &JobSettings, label: &'static str, key: &'static str, on: bool, toggle: fn(&mut JobSettings)) -> El {
    row().px(20.0).min_h(ROW_H + 2.0).items_center().child(Checkbox::new(on).label(label).on_toggle(move |s: &mut State| s.job_settings_set(toggle)).build(&p.kit).key(key))
}

fn input(p: &JobSettings, label: &'static str, key: &'static str, edit: &rune::TextEdit, on_edit: fn(&mut State) -> &mut rune::TextEdit, disabled: bool) -> El {
    TextInput::new(edit).width(None).label(label).text_style(ty::LABEL).height(ROW_H + 4.0).disabled(disabled).on_edit(on_edit).build(&p.kit).key(key)
}

fn form(s: &mut State) -> &mut JobSettings {
    s.job_settings.as_mut().expect("open")
}

fn variables(p: &JobSettings, c: &Colors) -> El {
    let mut rows = col().key("job-variables").h(220.0).scroll(ScrollSpec { stick_bottom: false }).border(0.5, c.edge).radius(radius::ROW);
    rows = rows.child(row().h(ROW_H).px(10.0).gap(8.0).items_center().child(text("Name").font(ty::MICRO).color(c.ink_muted).w(240.0)).child(text("Value").font(ty::MICRO).color(c.ink_muted)));
    for (at, (name, value)) in p.variables.iter().enumerate() {
        let runtime = value == RUNTIME_VALUE;
        rows = rows.child(
            row().key(format!("job-variable-{at}"))
                .h(ROW_H)
                .px(10.0)
                .gap(8.0)
                .items_center()
                .hover(c.hover)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| s.job_settings_use_variable(at))
                .child(text(name.clone()).font(ty::LABEL).color(c.ink).w(240.0).truncate())
                .child(text(value.clone()).font(if runtime { ty::MICRO } else { ty::LABEL }).color(c.ink_muted).grow(1.0).min_w(0.0).truncate()),
        );
    }
    col().px(20.0).pb(4.0).gap(4.0).child(text("Available text variables").font(ty::LABEL).color(c.ink)).child(rows)
}

fn copy_files(p: &JobSettings, c: &Colors) -> Vec<El> {
    vec![
        line(c, "Source", input(p, "Source", "job-source", &p.source, |s| &mut form(s).source, false)),
        line(c, "Destination", input(p, "Destination", "job-dest", &p.dest, |s| &mut form(s).dest, false)),
        check(p, "Generate error if no files copied", "job-generate-error", p.generate_error, |p| p.generate_error = !p.generate_error),
        check(p, "Overwrite files in destination", "job-overwrite", p.overwrite, |p| p.overwrite = !p.overwrite),
    ]
}

fn execute(p: &JobSettings, c: &Colors) -> Vec<El> {
    let command = TextArea::new(&p.command)
        .width(None)
        .label("Command")
        .rows(4)
        .on_edit(|s: &mut State| &mut form(s).command)
        .on_change(|s: &mut State, _| s.job_settings_command_changed())
        .build(&p.kit)
        .key("job-command");
    let output = TextInput::new(&p.output)
        .width(None)
        .label("Output path")
        .text_style(ty::LABEL)
        .height(ROW_H + 4.0)
        .disabled(!p.record_output)
        .on_edit(|s: &mut State| &mut form(s).output)
        .on_change(|s: &mut State, _| s.job_settings_set(|p| p.output_focused = true))
        .build(&p.kit)
        .key("job-output");
    let completions = super::completions(&p.command, &p.names);
    let completion_row = (!completions.is_empty()).then(|| {
        row().px(20.0).pl(20.0 + LABEL_W + 8.0).gap(4.0).flex_wrap().children(completions.into_iter().enumerate().map(|(at, (name, start))| {
            let label = name.clone();
            Button::new(label).variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press(move |s: &mut State| s.job_settings_complete(start, &name)).build(&p.kit).key(format!("job-complete-{at}"))
        }))
    });
    let mut rows = vec![
        row().px(20.0).py(4.0).gap(8.0).child(text("Command").font(ty::LABEL).color(c.ink).w(LABEL_W)).child(command.grow(1.0).min_w(0.0)),
        line(c, "Output path", output),
        check(p, "Record output messages", "job-record", p.record_output, |p| p.record_output = !p.record_output),
        check(p, "Ignore non-zero exit code", "job-ignore", p.ignore_exit_code, |p| p.ignore_exit_code = !p.ignore_exit_code),
        group_label(c, "Variables").px(20.0),
        variables(p, c),
    ];
    rows.splice(1..1, completion_row);
    rows
}

pub fn view(s: &State, p: &JobSettings, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = (if p.kind == Kind::Execute { 760.0_f32 } else { 560.0 }).min(window[0] - 2.0 * space::EDGE);
    let title = row().h(48.0).px(20.0).gap(16.0).items_center().child(text(p.kind.title()).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let body = if p.kind == Kind::Execute { execute(p, c) } else { copy_files(p, c) };
    let error = p.error.clone().map(|message| row().px(20.0).py(4.0).child(text(message).font(ty::LABEL).color(c.error).wrap()));
    let cancel = Button::new("Cancel").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.job_settings_close()).build(&p.kit).key("job-cancel");
    let ok = Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.job_settings_ok()).build(&p.kit).key("job-ok");
    let sheet = col()
        .key("job-settings")
        .w(w)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(p.kind.title())
        .child(title)
        .children(body)
        .children(error)
        .child(row().h(56.0).px(20.0).gap(8.0).items_center().child(spacer()).child(cancel).child(ok));
    el().key("job-settings-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.job_settings_close();
        })
        .center()
        .child(sheet)
}
