use kelvin_engine::core::{VcsProject, vcs_call};
use rune::TextEdit;
use serde_json::{Value, json};

use super::Section;
use crate::shell::State;

fn prepare(s: &mut State, name: &str, args: Value) {
    if let Some(project) = s.engine.as_ref().map(VcsProject::of)
        && let Err(error) = vcs_call(Some(&project), name, &args)
    {
        eprintln!("kelvin: scene set-up {name}: {error}");
    }
    s.vcs_refresh();
}

fn open(s: &mut State, section: Section) {
    prepare(s, "vcs.history_snapshot", json!({ "title": "Manual snapshot" }));
    s.vcs_open_section(section);
}

pub fn changes(s: &mut State) {
    open(s, Section::Changes);
}

pub fn ready(s: &mut State) {
    open(s, Section::Changes);
    let paths: Vec<String> = s.vcs.info.iter().flat_map(|info| &info.changes).map(|change| change.path.clone()).collect();
    s.vcs.toggled = paths.into_iter().map(|path| (path, true)).collect();
    s.vcs.message = TextEdit::new("Move the programming header to the board edge");
}

pub fn clean(s: &mut State) {
    let paths: Vec<String> = s.vcs.info.iter().flat_map(|info| &info.changes).map(|change| change.path.clone()).collect();
    prepare(s, "vcs.commit", json!({ "paths": paths, "message": "Route the programming header" }));
    open(s, Section::Changes);
}

pub fn amend(s: &mut State) {
    open(s, Section::Changes);
    s.vcs_set_amend(true);
}

pub fn branches(s: &mut State) {
    open(s, Section::Branches);
}

pub fn remote(s: &mut State) {
    open(s, Section::Remote);
}

pub fn none(s: &mut State) {
    prepare(s, "vcs.remove", json!({ "delete_history": true }));
    s.vcs.open = true;
}

pub fn error(s: &mut State) {
    open(s, Section::Changes);
    s.vcs_run("vcs.push", json!({}), "Pushing");
}

pub fn dirty(s: &mut State) {
    open(s, Section::Changes);
    s.doc.dirty = true;
}
