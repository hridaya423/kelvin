use std::path::{Path, PathBuf};

use kelvin_plugins::{ParamKind, Runtime, Scope};
use rune::{Color, Cursor, El, FileDialogOptions, Key, KeyEvent, ScrollSpec, Tx, col, el, row, spacer, text, text_input};
use rune_kit::glyphs;

use super::super::chrome::{self, Weight, surface};
use super::super::keymap::Action;
use super::super::{State, inspector};
use super::params::Field;
use crate::project_manager::files;
use crate::theme::{Colors, motion, radius, space, text as ty};

const NAME_W: f32 = 112.0;
const UNIT_W: f32 = 20.0;
const RUN: &str = "plugin-run";
const WRITTEN: usize = 5;
const SEGMENT_PAD: f32 = 8.0;
const SEGMENT_GAP: f32 = 2.0;
const SEGMENT_CHARACTER: f32 = 6.5;
const OUTCOME_H: f32 = 280.0;
const ASSEMBLY: &str = "ibom";

fn field_key(at: usize) -> String {
    format!("plugin-field{at}")
}

impl State {
    pub fn open_plugin(&mut self, id: &str, tx: &mut Tx) {
        if id == ASSEMBLY && self.native.plugin(id).is_some_and(|plugin| plugin.scope == Scope::BuiltIn) {
            self.open_assembly(tx);
            return;
        }
        self.open_plugin_form(id, tx);
    }

    pub(super) fn open_plugin_form(&mut self, id: &str, tx: &mut Tx) {
        self.native.watch.iter().for_each(super::watch::Watch::wake);
        self.close_assembly();
        let panel = super::Panel::of(&self.native, id, self.native.panel.as_ref().filter(|panel| panel.id == id));
        let first = panel.fields.iter().position(|field| field.param.kind != ParamKind::Bool).or_else(|| (!panel.fields.is_empty()).then_some(0));
        let direct = panel.fields.is_empty() && panel.said.is_none();
        self.native.panel = Some(panel);
        self.ui.panels = true;
        match first {
            Some(at) => tx.focus_when_shown(field_key(at), true),
            None => tx.focus_when_shown(RUN, true),
        }
        if direct {
            self.run_panel_plugin();
        }
    }

    pub(super) fn close_plugin(&mut self) {
        self.cancel_plugin_run();
        self.native.panel = None;
    }

    fn pick_suggestion(&mut self, at: usize, chosen: String) {
        let Some(panel) = self.native.panel.as_mut() else { return };
        if let Some(field) = panel.fields.get_mut(at) {
            field.text = rune::TextEdit::new(chosen);
        }
        panel.listing = None;
    }

    fn flip_field(&mut self, at: usize) {
        if let Some(field) = self.native.panel.as_mut().and_then(|panel| panel.fields.get_mut(at)) {
            field.on = !field.on;
        }
    }

    fn choose_field(&mut self, at: usize, step: Option<isize>, choice: Option<String>) {
        let Some(field) = self.native.panel.as_mut().and_then(|panel| panel.fields.get_mut(at)) else { return };
        let choices = &field.param.choices;
        let next = choice.or_else(|| {
            let now = choices.iter().position(|choice| *choice == field.text.text)? as isize;
            choices.get((now + step?).rem_euclid(choices.len() as isize) as usize).cloned()
        });
        if let Some(next) = next {
            field.text = rune::TextEdit::new(next);
        }
    }

    fn browse_field(&mut self, at: usize, tx: &mut Tx) {
        let Some(panel) = self.native.panel.as_ref() else { return };
        let Some(field) = panel.fields.get(at) else { return };
        let plugin = panel.id.clone();
        let name = field.param.name.clone();
        let directory = self.engine.as_ref().map(|engine| engine.design().dir.clone()).filter(|dir| !dir.as_os_str().is_empty());
        let mut options = FileDialogOptions { title: field.param.title(), directory, ..FileDialogOptions::default() };
        if !field.param.extensions.is_empty() {
            let extensions: Vec<&str> = field.param.extensions.iter().map(String::as_str).collect();
            options = options.filter(field.param.title(), &extensions);
        }
        tx.open_file(options, move |s: &mut State, result: rune::FileDialogResult, _: &mut Tx| {
            if let Ok(Some(chosen)) = result {
                s.fill_field(&plugin, &name, &chosen);
            }
        });
    }

    fn fill_field(&mut self, plugin: &str, name: &str, chosen: &Path) {
        let Some(panel) = self.native.panel.as_mut().filter(|panel| panel.id == plugin) else { return };
        if let Some(field) = panel.fields.iter_mut().find(|field| field.param.name == name) {
            field.text = rune::TextEdit::new(chosen.display().to_string());
            panel.said = None;
        }
    }

    fn trust_and_run(&mut self) {
        let Some(dir) = self.native.panel.as_ref().and_then(|panel| self.native.plugin(&panel.id)).map(|plugin| plugin.dir.clone()) else { return };
        match kelvin_plugins::trust(&dir) {
            Ok(()) => self.run_panel_plugin(),
            Err(failure) => self.toast("Not trusted", failure.to_string(), false),
        }
    }
}

fn input_key(s: &mut State, at: usize, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.agents.pending.is_some()
        && let Some(answer) = s.keymap.actions(ev, tx, s.area()).into_iter().find(|action| matches!(action, Action::AcceptProposal | Action::RejectProposal))
    {
        s.run(answer);
        return true;
    }
    let suggested = s.plugin_suggestions(at);
    let running = s.native.running();
    let Some(panel) = s.native.panel.as_mut() else { return false };
    let listed = panel.listing == Some(at) && !suggested.is_empty();
    match ev.key {
        Key::Enter if listed && !ev.mods.cmd => {
            let chosen = suggested[panel.pick.min(suggested.len() - 1)].clone();
            s.pick_suggestion(at, chosen);
        }
        Key::Enter if !ev.mods.cmd => s.run_panel_plugin(),
        Key::Escape if listed => panel.listing = None,
        Key::Escape if running => s.cancel_plugin_run(),
        Key::Escape => {
            s.close_plugin();
            tx.focus("canvas0", false);
        }
        Key::Down if listed => panel.pick = (panel.pick + 1).min(suggested.len() - 1),
        Key::Up if listed => panel.pick = panel.pick.saturating_sub(1),
        Key::Up | Key::Down => {
            let field = &mut panel.fields[at];
            if matches!(field.param.kind, ParamKind::Net | ParamKind::Layer) {
                panel.listing = Some(at);
                panel.pick = 0;
                return true;
            }
            let Some(next) = super::super::number_step::step_field(&field.text.text, None, ev.key == Key::Up, ev.mods.shift) else { return false };
            field.text = rune::TextEdit::new(next);
        }
        Key::Tab => {
            panel.listing = None;
            return false;
        }
        _ => return false,
    }
    true
}

fn control_key(s: &mut State, at: usize, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let toggle = s.native.panel.as_ref().and_then(|panel| panel.fields.get(at)).is_some_and(|field| field.param.kind == ParamKind::Bool);
    match &ev.key {
        Key::Text(t) if t == " " && toggle => s.flip_field(at),
        Key::Text(t) if t == " " => s.choose_field(at, Some(1), None),
        Key::Left if !toggle => s.choose_field(at, Some(-1), None),
        Key::Right if !toggle => s.choose_field(at, Some(1), None),
        Key::Enter if !ev.mods.cmd => s.run_panel_plugin(),
        Key::Escape => {
            s.close_plugin();
            tx.focus("canvas0", false);
        }
        _ => return false,
    }
    true
}

fn input(at: usize, field: &Field, c: &Colors) -> El {
    let placeholder: &str = match field.param.kind {
        ParamKind::Ref => "Selection",
        ParamKind::Net => "Net name",
        ParamKind::Layer => "Layer name",
        _ => &field.param.zero,
    };
    let figure = matches!(field.param.kind, ParamKind::LengthMm | ParamKind::Int);
    let input = text_input(&field.text, if figure { ty::FIGURE } else { ty::MONO })
        .color(c.ink)
        .placeholder(placeholder, c.ink_muted)
        .key(field_key(at))
        .label(field.param.title())
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .px(space::ROW_PAD)
        .py(3.0)
        .radius(radius::TIP)
        .fill(c.well)
        .border(0.5, c.edge)
        .caret(c.accent, c.accent_wash)
        .on_edit(move |s: &mut State| &mut s.native.panel.as_mut().expect("the field is shown").fields[at].text)
        .on_input_change(move |s: &mut State, _| {
            if let Some(panel) = s.native.panel.as_mut() {
                panel.listing = Some(at);
                panel.pick = 0;
                panel.said = None;
            }
        })
        .on_input_key(move |s: &mut State, ev, tx| input_key(s, at, ev, tx));
    described(input, &field.param.description)
}

fn described(e: El, description: &str) -> El {
    if description.is_empty() { e } else { e.help(description.to_string()) }
}

fn segments(at: usize, field: &Field, c: &Colors) -> El {
    let parts = field.param.choices.iter().enumerate().map(|(index, choice)| {
        let on = *choice == field.text.text;
        let pick = choice.clone();
        row().key(format!("plugin-choice{at}-{index}"))
            .h(22.0)
            .px(SEGMENT_PAD)
            .items_center()
            .radius(radius::TIP)
            .fill(if on { c.active } else { Color::TRANSPARENT })
            .hover(c.hover)
            .press(c.pressed)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut State| s.choose_field(at, None, Some(pick.clone())))
            .child(text(choice.clone()).font(ty::LABEL).color(if on { c.ink } else { c.ink_muted }))
    });
    row().key(field_key(at))
        .grow(1.0)
        .min_w(0.0)
        .flex_wrap()
        .gap(SEGMENT_GAP)
        .radius(radius::TIP)
        .focusable(true)
        .role("radiogroup")
        .label(format!("{}: {}", field.param.title(), field.text.text))
        .on_key(move |s: &mut State, ev, tx| control_key(s, at, ev, tx))
        .children(parts)
}

fn fits_beside(choices: &[String]) -> bool {
    let room = inspector::WIDTH - NAME_W - 4.0 * space::ROW_PAD;
    choices.iter().map(|choice| choice.chars().count() as f32 * SEGMENT_CHARACTER + 2.0 * SEGMENT_PAD + SEGMENT_GAP).sum::<f32>() <= room
}

fn field_row(at: usize, field: &Field, c: &Colors) -> El {
    let name = field.param.title();
    let label = |width: f32| text(name.clone()).font(ty::LABEL).color(c.ink_muted).w(width).shrink().max_lines(1).truncate().help_when_truncated(name.clone());
    let base = row().min_h(space::ROW_H).px(space::ROW_PAD).py(2.0).gap(8.0).items_center().radius(radius::ROW);
    match field.param.kind {
        ParamKind::Bool => described(base, &field.param.description)
            .key(field_key(at))
            .cursor(Cursor::Pointer)
            .hover(c.hover)
            .press(c.pressed)
            .focusable(true)
            .role("switch")
            .label(format!("{name}: {}", if field.on { "on" } else { "off" }))
            .on_press(move |s: &mut State| s.flip_field(at))
            .on_key(move |s: &mut State, ev, tx| control_key(s, at, ev, tx))
            .child(label(0.0).grow(1.0))
            .child(inspector::switch(Some(field.on), c)),
        ParamKind::Choice if fits_beside(&field.param.choices) => base.child(label(NAME_W)).child(segments(at, field, c).justify_end()),
        ParamKind::Choice => col().px(space::ROW_PAD).py(4.0).gap(4.0).child(row().child(label(0.0).grow(1.0))).child(row().ml(-SEGMENT_PAD).child(segments(at, field, c))),
        kind => {
            let unit = matches!(kind, ParamKind::LengthMm | ParamKind::Int).then(|| text(if kind == ParamKind::LengthMm { "mm" } else { "" }).font(ty::LABEL).color(c.ink_muted).w(UNIT_W));
            let browse = (kind == ParamKind::File).then(|| {
                chrome::icon_button(c, format!("plugin-browse{at}"), &glyphs::FOLDER, space::ROW_H, false)
                    .focusable(true)
                    .role("button")
                    .label(format!("Choose the {}", name.to_lowercase()))
                    .help("Choose a file")
                    .on_press_tx(move |s: &mut State, tx| s.browse_field(at, tx))
            });
            base.child(label(NAME_W)).child(input(at, field, c)).children(unit).children(browse)
        }
    }
}

fn selection_hint(s: &State, field: &Field, c: &Colors) -> Option<El> {
    if field.param.kind != ParamKind::Ref || !field.text.text.trim().is_empty() {
        return None;
    }
    let refs = s.selected_references();
    let said = match refs.len() {
        0 => "Select parts, or type references such as R1,C*".to_string(),
        count if count <= 4 => format!("Selected: {}", refs.join(", ")),
        count => format!("Selected: {}, and {} more", refs[..3].join(", "), count - 3),
    };
    Some(row().pl(space::ROW_PAD + NAME_W + 8.0).pr(space::ROW_PAD).pb(4.0).child(text(said).font(ty::MICRO).color(c.ink_muted).wrap().grow(1.0).min_w(0.0)))
}

fn suggestions(s: &State, at: usize, c: &Colors) -> Option<El> {
    let panel = s.native.panel.as_ref()?;
    if panel.listing != Some(at) {
        return None;
    }
    let found = s.plugin_suggestions(at);
    if found.is_empty() {
        return None;
    }
    let pick = panel.pick.min(found.len() - 1);
    let rows = found.into_iter().enumerate().map(|(index, name)| {
        let chosen = name.clone();
        row().key(format!("plugin-suggest{index}"))
            .h(24.0)
            .px(space::ROW_PAD)
            .items_center()
            .radius(radius::TIP)
            .fill(if index == pick { c.active } else { Color::TRANSPARENT })
            .hover(c.hover)
            .press(c.pressed)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut State| s.pick_suggestion(at, chosen.clone()))
            .child(text(name).font(ty::MONO).color(c.ink).truncate())
    });
    Some(col().ml(space::ROW_PAD + NAME_W + 8.0).mr(space::ROW_PAD).mb(4.0).padding(2.0).radius(radius::ROW).fill(c.well).children(rows))
}

fn report(s: &State, c: &Colors) -> Option<El> {
    if s.agents.pending.as_ref().is_some_and(|pending| pending.session == 0) {
        return None;
    }
    let panel = s.native.panel.as_ref()?;
    let said = panel.said.as_ref()?;
    let block = col().px(12.0).py(8.0).gap(4.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule);
    let line = |words: String, ink: Color, font: rune::TextStyle| row().child(text(words).font(font).color(ink).wrap().grow(1.0).min_w(0.0));
    if said.cancelled {
        return Some(block.child(line("Stopped. The design is as it was.".into(), c.ink_muted, ty::LABEL)));
    }
    let Some(failure) = &said.failure else {
        if said.summary.is_empty() && said.lines.is_empty() && said.files.is_empty() {
            return Some(block.child(line("The run finished with no changes.".into(), c.ink_muted, ty::LABEL)));
        }
        let picture = said.picture.as_ref().map(|picture| row().key("plugin-picture").pb(4.0).child(el().w_full().radius(radius::TIP).border(0.5, c.edge).pixels(picture).role("img").label("The result of the run")));
        return Some(block.children(said.summary.iter().map(|words| line(words.clone(), c.ink, ty::LABEL))).children(said.lines.iter().map(|words| line(words.clone(), c.ink_muted, ty::MONO))).children(written(&said.files, c)).children(picture));
    };
    let untrusted = failure.error == "plugin not trusted";
    let mut letters = failure.error.chars();
    let error: String = letters.next().map(char::to_uppercase).into_iter().flatten().chain(letters).collect();
    let field = panel.fields.iter().find(|field| field.param.name == failure.target);
    let target = field.map_or_else(|| failure.target.clone(), |field| field.param.title());
    let title = if target.is_empty() { error } else { format!("{error} \u{b7} {target}") };
    let hinted_by_field = field.is_some_and(|field| field.param.kind == ParamKind::Ref && field.text.text.trim().is_empty() && s.selected_references().is_empty());
    let hint = match (untrusted, hinted_by_field) {
        (true, _) => "Read the script first. A trusted Python plugin can do anything you can.".to_string(),
        (false, true) => String::new(),
        (false, false) => failure.hint.clone(),
    };
    let trust = untrusted.then(|| row().pt(4.0).child(chrome::button(&s.theme.kit, "plugin-trust", "Trust and run", Weight::Secondary).on_press(|s: &mut State| s.trust_and_run())));
    Some(
        block
            .role("alert")
            .child(line(title, c.error, ty::LABEL_STRONG))
            .child(line(failure.cause.split("\n  at line:").next().unwrap_or_default().to_string(), c.ink, ty::MONO))
            .children((!hint.is_empty()).then(|| line(hint, c.ink_muted, ty::LABEL)))
            .children(trust),
    )
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

fn link(key: String, words: String, target: PathBuf, c: &Colors) -> El {
    row()
        .key(key)
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .press(c.pressed)
        .focusable(true)
        .role("button")
        .help(target.display().to_string())
        .on_press(move |_: &mut State| files::launch(&target))
        .child(text(words).font(ty::LABEL).color(c.accent).truncate())
}

fn written(found: &[PathBuf], c: &Colors) -> Option<El> {
    let folder = found.first()?.parent()?.to_path_buf();
    let names = found.iter().take(WRITTEN).map(|path| row().child(text(file_name(path)).font(ty::MONO).color(c.ink).truncate()));
    let more = found.len().saturating_sub(WRITTEN);
    let openable = found.iter().find(|path| path.extension().is_some_and(|extension| extension == "html")).or_else(|| found.iter().find(|path| path.extension().is_some_and(|extension| extension == "png")));
    let open = openable.map(|path| link("plugin-open-file".into(), format!("Open {}", file_name(path)), path.clone(), c));
    Some(
        col().key("plugin-written")
            .gap(2.0)
            .pt(4.0)
            .child(row().child(text(if found.len() == 1 { "Wrote 1 file".to_string() } else { format!("Wrote {} files", found.len()) }).font(ty::LABEL_STRONG).color(c.ink)))
            .children(names)
            .children((more > 0).then(|| row().child(text(format!("and {more} more")).font(ty::LABEL).color(c.ink_muted))))
            .child(col().pt(4.0).ml(-space::ROW_PAD).items_start().children(open).child(link("plugin-open-folder".into(), "Open folder".into(), folder, c))),
    )
}

fn footer(s: &State, known: bool, c: &Colors) -> El {
    let foot = row().px(8.0).py(8.0).gap(8.0).items_center().border_sides([0.5, 0.0, 0.0, 0.0], c.rule);
    let status = |words: String| row().pl(4.0).child(text(words).font(ty::FIGURE).color(c.ink_muted));
    if let Some(elapsed) = s.plugin_elapsed() {
        let cancel = chrome::button_caps(&s.theme.kit, c, RUN, "Cancel", vec!["Esc".into()], Weight::Secondary).on_press(|s: &mut State| s.cancel_plugin_run());
        return foot.child(status(format!("Running {elapsed:.1} s"))).child(spacer()).child(cancel);
    }
    let waiting = s.agents.pending.is_some();
    let run = chrome::button_caps_if(&s.theme.kit, c, RUN, "Run", vec!["Enter".into()], Weight::Primary, known && !waiting).on_press(|s: &mut State| s.run_panel_plugin());
    foot.children(waiting.then(|| status("Review the proposal first".into()))).child(spacer()).child(run)
}

pub(in crate::shell) fn view(s: &State) -> Option<El> {
    let panel = s.native.panel.as_ref()?;
    let c = &s.theme.c;
    let plugin = s.native.plugin(&panel.id);
    let (name, kind, description) = match plugin {
        Some(plugin) => {
            let language = if plugin.manifest.runtime == Runtime::Python { "Python" } else { "JavaScript" };
            let kind = match plugin.scope {
                Scope::BuiltIn => "Built into Kelvin".to_string(),
                Scope::Project => format!("Project plugin \u{b7} {language}"),
                Scope::User => format!("User plugin \u{b7} {language}"),
            };
            (plugin.manifest.name.clone(), kind, plugin.manifest.description.clone())
        }
        None => (panel.id.clone(), "Plugin".to_string(), String::new()),
    };
    let head = row().h(space::CONTROL + 8.0)
        .pl(12.0)
        .pr(4.0)
        .gap(8.0)
        .items_center()
        .child(
            col().min_w(0.0)
                .shrink()
                .child(text(name.clone()).font(ty::BODY_STRONG).color(c.ink).truncate())
                .child(text(kind).font(ty::LABEL).color(c.ink_muted).truncate()),
        )
        .child(spacer())
        .child(
            chrome::icon_button(c, "plugin-close".into(), &glyphs::CLOSE, space::ROW_H, false)
                .focusable(true)
                .role("button")
                .label("Close plugin")
                .help("Close plugin")
                .on_press(|s: &mut State| s.close_plugin()),
        );
    let about = (!description.is_empty()).then(|| row().px(12.0).pb(8.0).child(text(description).font(ty::LABEL).color(c.ink_muted).wrap().max_lines(3).grow(1.0).min_w(0.0)));
    let fields = (!panel.fields.is_empty()).then(|| {
        col().px(4.0)
            .py(4.0)
            .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
            .children(panel.fields.iter().enumerate().map(|(at, field)| col().key(format!("plugin-row{at}")).child(field_row(at, field, c)).children(selection_hint(s, field, c)).children(suggestions(s, at, c))))
    });
    let body = col()
        .key("plugin-body")
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(24.0)
        .children(about)
        .children(fields);
    let outcome = report(s, c)
        .or_else(|| super::preview::block(s, c))
        .map(|outcome| col().key("plugin-outcome").max_h(OUTCOME_H).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).child(outcome));
    Some(
        surface(c)
            .key("plugin")
            .w(inspector::WIDTH)
            .shrink()
            .min_h(0.0)
            .clip_rounded(radius::PANEL)
            .transition(motion::fade(motion::MODERATE, motion::MODERATE_EXIT))
            .role("region")
            .label(format!("Plugin {name}"))
            .child(head)
            .child(body)
            .children(outcome)
            .child(footer(s, plugin.is_some(), c)),
    )
}
