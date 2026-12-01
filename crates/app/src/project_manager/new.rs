// Port of KiCad 10.0.8 kicad/dialogs/dialog_template_selector.cpp and kicad/tools/kicad_manager_control.cpp
// (NewProject).

use std::path::{Path, PathBuf};

use kelvin_engine::core::project_op;
use kelvin_engine::project::create::{new_project_file, overwritten_files};
use kelvin_engine::project::env_vars::Environment;
use kelvin_engine::project::template::TemplateFolders;
use rune::{Cursor, El, TextEdit, col, el, icon, row, spacer, text, text_input};
use rune_kit::glyphs;
use serde_json::json;

use super::{Pane, Prompt, default_folder};
use crate::shell::State;
use crate::shell::chrome::face;
use crate::theme::{Colors, motion, radius, space, text as ty};

pub fn load_templates(s: &mut State) {
    s.manager.template_folders = TemplateFolders::resolve(&Environment::from_process());
    super::template_list::load(s);
    if s.manager.folder.text.is_empty() {
        s.manager.folder = TextEdit::new(default_folder(s).display().to_string());
    }
    s.manager.form_error = None;
}

pub(super) fn missing(s: &State) -> Option<&'static str> {
    match (s.manager.name.text.trim().is_empty(), s.manager.folder.text.trim().is_empty()) {
        (true, true) => Some("Enter a project name and choose a folder."),
        (true, false) => Some("Enter a project name."),
        (false, true) => Some("Choose a folder."),
        (false, false) => None,
    }
}

fn chosen_file(s: &State) -> Option<PathBuf> {
    let name = s.manager.name.text.trim();
    let folder = s.manager.folder.text.trim();
    if name.is_empty() || folder.is_empty() {
        return None;
    }
    Some(new_project_file(&Path::new(folder).join(name), s.manager.new_folder))
}

pub fn create(s: &mut State, overwrite: bool) {
    let Some(template) = s.manager.template.and_then(|i| s.manager.templates.get(i)).cloned() else {
        s.manager.form_error = Some("Choose a template.".into());
        return;
    };
    let Some(file) = chosen_file(s) else { return };
    let existing = overwritten_files(&template, &file);
    if !existing.is_empty() && !overwrite {
        let files = existing.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
        s.manager.prompt = Some(Prompt::Overwrite { project: file, files });
        return;
    }
    let args = json!({ "template": template.base_path, "path": file, "create_folder": false, "overwrite": true });
    match project_op("project.from_template", &args) {
        Ok(_) => {
            super::template_list::remember(s, &template.base_path);
            s.manager.prompt = None;
            s.manager.form_error = None;
            s.manager.name = TextEdit::new("");
            super::open(s, &file, false);
        }
        Err(error) => s.manager.form_error = Some(error.to_string()),
    }
}

fn details(s: &State, c: &Colors) -> El {
    let Some(t) = s.manager.template.and_then(|i| s.manager.templates.get(i)) else {
        return col().child(text("No templates were found.").font(ty::BODY).color(c.ink_muted));
    };
    let description = if t.description.is_empty() { "This template has no description.".to_owned() } else { t.description.clone() };
    col().gap(6.0)
        .child(text(t.title.clone()).font(ty::BODY_STRONG).color(c.ink))
        .child(text(description).font(ty::LABEL).color(c.ink_muted).wrap())
        .child(text(t.base_path.display().to_string()).font(ty::MICRO).color(c.ink_muted).truncate())
}

pub(super) fn field(label: &str, input: El, c: &Colors) -> El {
    col().gap(6.0).child(text(label.to_owned()).font(ty::LABEL).color(c.ink_muted)).child(input)
}

pub(super) fn well(c: &Colors) -> El {
    row().h(space::CONTROL).px(10.0).items_center().radius(radius::ROW).fill(c.well).border(0.5, c.edge).focus_within_ring(1.0, -1.0, c.accent)
}

pub(super) fn checkbox(on: bool, label: &str, c: &Colors) -> El {
    let mark = el().size(16.0, 16.0).center().radius(radius::KEYCAP).border(1.0, if on { c.accent } else { c.edge }).fill(if on { c.accent } else { rune::Color::TRANSPARENT }).motion(motion::FAST);
    row().key("new-folder")
        .gap(8.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .role("checkbox")
        .label(label.to_owned())
        .on_press(|s: &mut State| s.manager.new_folder = !s.manager.new_folder)
        .child(mark.children(on.then(|| icon(&glyphs::CHECK_SMALL, 12.0).color(c.accent_ink))))
        .child(text(label.to_owned()).font(ty::LABEL).color(c.ink))
}

pub fn button(key: &str, label: &str, primary: bool, c: &Colors) -> El {
    row().key(key.to_owned())
        .h(space::CONTROL - 4.0)
        .px(14.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if primary { c.accent } else { c.ink.alpha(0.05) })
        .hover(if primary { c.accent.alpha(0.9) } else { c.hover })
        .press(if primary { c.accent.alpha(0.8) } else { c.active })
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_owned())
        .motion(motion::FAST)
        .child(text(label.to_owned()).font(ty::LABEL_STRONG).color(if primary { c.accent_ink } else { c.ink }))
}

fn create_button(ready: bool, c: &Colors) -> El {
    if ready {
        return button("create-project", "Create", true, c).on_press(|s: &mut State| create(s, false));
    }
    row().key("create-project")
        .h(space::CONTROL - 4.0)
        .px(14.0)
        .items_center()
        .radius(radius::ROW)
        .fill(c.ink.alpha(0.05))
        .role("button")
        .label("Create")
        .disabled(true)
        .child(text("Create").font(ty::LABEL_STRONG).color(c.ink_muted))
}

fn location(s: &State, c: &Colors) -> El {
    let shown = missing(s).map_or_else(|| chosen_file(s).map(|f| f.display().to_string()).unwrap_or_default(), str::to_owned);
    text(shown).font(ty::MICRO).color(c.ink_muted).truncate()
}

pub fn pane(s: &State, height: f32) -> El {
    let c = &s.theme.c;
    let name = text_input(&s.manager.name, ty::BODY)
        .key("project-name")
        .label("Project name")
        .single_line()
        .autofocus()
        .grow(1.0)
        .placeholder("Name, for example my-board", c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(|s: &mut State| &mut s.manager.name)
        .on_input_change(|s: &mut State, _| s.manager.form_error = None)
        .on_input_key(|s: &mut State, ev, _| {
            let enter = ev.key == rune::Key::Enter;
            if enter {
                create(s, false);
            }
            enter
        });
    let folder = text_input(&s.manager.folder, ty::BODY)
        .key("project-folder")
        .label("Folder")
        .single_line()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .caret(c.accent, c.accent_wash)
        .on_edit(|s: &mut State| &mut s.manager.folder);
    let browse = button("browse-folder", "Browse\u{2026}", false, c).on_press(|s: &mut State| super::ask_folder(s));
    let error = s.manager.form_error.clone().map(|e| text(e).font(ty::LABEL).color(c.error).wrap());
    let form = col()
        .key("new-form")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .padding(20.0)
        .gap(16.0)
        .child(details(s, c))
        .child(el().h(0.5).fill(c.rule))
        .child(field("Project name", well(c).child(name), c))
        .child(field("Folder", row().gap(8.0).child(well(c).grow(1.0).shrink().min_w(0.0).child(folder)).child(browse), c))
        .child(checkbox(s.manager.new_folder, "Create a new folder for the project", c))
        .children(error)
        .child(
            row().gap(12.0)
                .items_center()
                .child(location(s, c).shrink().min_w(0.0))
                .child(spacer())
                .child(create_button(missing(s).is_none(), c)),
        );
    face(row(), "pane-new").key("pane-new").h(height).child(super::template_list::column(s)).child(form)
}

pub fn select_template(s: &mut State, title: &str) {
    s.manager.pane = Pane::New;
    s.manager.template = s.manager.templates.iter().position(|t| t.title == title).or(s.manager.template);
}
