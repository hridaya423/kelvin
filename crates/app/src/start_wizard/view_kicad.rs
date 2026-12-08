use kelvin_engine::project::start_wizard::{LibrariesMode, SourceContents, source_name};
use rune::{Cursor, El, col, row, text};
use rune_kit::TextInput;

use super::StartWizard;
use super::view::{Weight, button, note, panel, radio_mark, section, tick};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::shell::keymap::Action;
use crate::theme::{Colors, motion, step, stroke, text as ty};

const ROW_H: f32 = 64.0;
const FIELD_H: f32 = 32.0;

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn brings(contents: &SourceContents) -> String {
    let mut parts = Vec::new();
    match contents.own_symbol_libraries + contents.own_footprint_libraries {
        0 if contents.standard_libraries => parts.push("the standard libraries".to_owned()),
        0 => {}
        _ => {
            parts.push(count(contents.own_symbol_libraries, "symbol library").replace("librarys", "libraries"));
            parts.push(count(contents.own_footprint_libraries, "footprint library").replace("librarys", "libraries"));
        }
    }
    if !contents.recent_projects.is_empty() {
        parts.push(count(contents.recent_projects.len(), "recent project"));
    }
    if parts.is_empty() { "Preferences and colour themes".to_owned() } else { format!("Preferences, {}", parts.join(", ")) }
}

struct Option_ {
    key: String,
    title: String,
    lines: Vec<(String, bool)>,
    on: bool,
    enabled: bool,
    first: bool,
}

fn option_row(c: &Colors, option: Option_) -> El {
    let lines = option.lines.into_iter().map(|(line, mono)| text(line).font(if mono { ty::MONO } else { ty::LABEL }).color(c.ink_muted).truncate_middle());
    let face = row()
        .key(option.key)
        .min_h(ROW_H)
        .px(step::S4)
        .py(step::S3)
        .gap(step::S3)
        .items_center()
        .role("radio")
        .label(option.title.clone())
        .checked(option.on)
        .focus_ring(2.0, -2.0, c.accent)
        .child(radio_mark(c, option.on))
        .child(col().gap(step::HALF).grow(1.0).min_w(0.0).child(text(option.title).font(ty::BODY_STRONG).color(c.ink)).children(lines));
    let face = if option.first { face } else { face.border_sides([stroke::HAIRLINE, 0.0, 0.0, 0.0], c.rule) };
    let face = if option.on { face.fill(c.active) } else { face };
    if option.enabled { face.hover(c.hover).press(c.pressed).motion(motion::FAST).cursor(Cursor::Pointer) } else { face.group_opacity(motion::DISABLED_OPACITY, motion::DISABLED_OPACITY).disabled(true) }
}

fn sources(p: &StartWizard, c: &Colors) -> El {
    let mut list = panel(c).role("radiogroup").label("Settings");
    for (at, path) in p.found.iter().enumerate().take(3) {
        let on = p.import_settings && p.source() == Some(path.as_path());
        let contents = p.contents.get(at).cloned().unwrap_or_default();
        let option = Option_ { key: format!("wizard-found-{at}"), title: format!("{} settings", source_name(path)), lines: vec![(p.shown(path), true), (brings(&contents), false)], on, enabled: p.needs_settings, first: at == 0 };
        list = list.child(option_row(c, option).on_press(move |s: &mut State| s.start_wizard_use_found(at)));
    }
    let typed = p.import_settings && p.source().is_none();
    if typed {
        let option = Option_ { key: "wizard-typed".into(), title: p.previous_version_label(), lines: Vec::new(), on: true, enabled: true, first: p.found.is_empty() };
        list = list.child(option_row(c, option));
    }
    let defaults = Option_ { key: "wizard-defaults".into(), title: "Start fresh".into(), lines: vec![("Kelvin's default preferences".into(), false)], on: !p.import_settings, enabled: p.needs_settings, first: p.found.is_empty() && !typed };
    list = list.child(option_row(c, defaults).on_press(|s: &mut State| s.start_wizard_import(false)));
    let path = typed.then(|| {
        TextInput::new(&p.path)
            .width(None)
            .label("Settings folder")
            .text_style(ty::MONO)
            .height(FIELD_H)
            .invalid(!p.path_is_valid())
            .on_edit(|s: &mut State| super::path_edit(s))
            .build(&p.kit)
            .key("wizard-path")
    });
    let error = (typed && !p.path_is_valid()).then(|| text("This folder holds no KiCad or Kelvin settings.").font(ty::LABEL).color(c.error));
    let other = button(c, "wizard-other", "Choose another folder\u{2026}", Weight::Quiet, p.needs_settings).ml(-step::S4).on_press_tx(|s: &mut State, tx| s.start_wizard_browse(tx));
    col().gap(step::S3)
        .child(section(c, "Settings"))
        .child(list)
        .children(path)
        .children(error)
        .child(row().child(other))
}

fn libraries(p: &StartWizard, c: &Colors) -> El {
    if p.missing.is_empty() {
        return col().gap(step::S3).child(section(c, "Libraries")).child(panel(c).px(step::S4).py(step::S4).child(note(c, "Your symbol and footprint library tables are already set up. Kelvin keeps them.")));
    }
    let mode = p.libraries_mode();
    let import_note = if p.can_import_libraries() { "Every library you added in KiCad stays available" } else { "Bring in settings to use this" };
    let choices = [
        (LibrariesMode::Import, "wizard-libraries-import", "My KiCad library tables", import_note, p.can_import_libraries()),
        (LibrariesMode::UseDefaults, "wizard-libraries-standard", "The standard KiCad libraries", "Symbols and footprints that ship with KiCad", true),
        (LibrariesMode::CreateBlank, "wizard-libraries-none", "No libraries yet", "Add your own later in Preferences", true),
    ];
    let mut list = panel(c).role("radiogroup").label("Libraries");
    for (at, (choice, key, title, about, enabled)) in choices.into_iter().enumerate() {
        let option = Option_ { key: key.into(), title: title.into(), lines: vec![(about.into(), false)], on: mode == choice, enabled, first: at == 0 };
        let face = option_row(c, option);
        list = list.child(if enabled { face.on_press(move |s: &mut State| s.start_wizard_libraries(choice)) } else { face });
    }
    let migrate = (mode == LibrariesMode::Import).then(|| {
        let toggle = tick(c, "wizard-migrate".into(), "Update built-in libraries to KiCad 10".into(), p.migrate_built_in).on_press(|s: &mut State| s.start_wizard_toggle_migrate());
        row().gap(step::S2).items_center().child(toggle).child(text("Update built-in libraries to KiCad 10 (recommended)").font(ty::LABEL).color(c.ink))
    });
    let warning = p.stock_tables_missing().then(|| note(c, "The standard library tables were not found. Kelvin was installed without the KiCad libraries; install them to use them.").color(c.error));
    col().gap(step::S3).child(section(c, "Symbol and footprint libraries")).child(list).children(migrate).children(warning)
}

fn same(s: &State, c: &Colors, width: f32) -> El {
    let column = (width - 2.0 * step::S6) / 3.0;
    let fact = |title: &'static str, words: &'static str, keys: Option<El>| col().w(column).gap(step::S1).child(row().gap(step::S2).items_center().child(text(title).font(ty::BODY_STRONG).color(c.ink)).children(keys)).child(note(c, words));
    row().pt(step::S5)
        .gap(step::S6)
        .items_start()
        .border_sides([stroke::HAIRLINE, 0.0, 0.0, 0.0], c.rule)
        .child(fact("The same files", "Kelvin reads and writes your .kicad_pro, .kicad_sch and .kicad_pcb. Nothing is converted.", None))
        .child(fact("KiCad keys too", "Kelvin has its own keys and KiCad's set built in. Switch between them at any time.", Some(caps(c, &s.keymap.caps(Action::SwitchKeymap)))))
        .child(fact("KiCad stays", "Keep it installed. Open the same project in either one, one at a time.", None))
}

pub fn view(s: &State, p: &StartWizard, c: &Colors, width: f32) -> El {
    let column = (width - step::S6) / 2.0;
    let installed = p.installed.as_ref().map(|place| note(c, format!("KiCad is installed at {}. Both programs can open the same projects.", p.shown(place))));
    col().gap(step::S6)
        .child(row().gap(step::S6).items_start().child(sources(p, c).w(column)).child(libraries(p, c).w(column)))
        .children(installed)
        .child(same(s, c, width))
}
