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

pub fn branches_chosen(s: &mut State) {
    open(s, Section::Branches);
    let other = s.vcs.info.iter().flat_map(|info| &info.all_branches).find(|branch| branch.name != s.vcs.new_branch.text).map(|branch| branch.name.clone());
    if let Some(name) = other {
        s.vcs.new_branch = TextEdit::new(name);
    }
}

pub fn history_selected(s: &mut State) {
    open(s, Section::Changes);
    s.vcs.selected_snapshot = s.vcs.info.iter().flat_map(|info| &info.snapshots).next().map(|snapshot| snapshot.hash.clone());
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

fn typed_remote(s: &mut State, address: &str, user: &str) {
    open(s, Section::Remote);
    s.vcs.remote_url = TextEdit::new(address);
    s.vcs.remote_user = TextEdit::new(user);
    s.vcs.remote_kind = None;
    s.vcs_check_key();
}

pub fn remote_https(s: &mut State) {
    typed_remote(s, "https://git.example.com/team/programmer-board.git", "ada");
    s.vcs.remote_password = TextEdit::new("ghp_example_token");
}

pub fn remote_https_user_missing(s: &mut State) {
    typed_remote(s, "https://git.example.com/team/programmer-board.git", "");
    s.vcs.remote_password = TextEdit::new("ghp_example_token");
}

pub fn remote_ssh(s: &mut State) {
    typed_remote(s, "git@git.example.com:team/programmer-board.git", "");
    s.vcs.remote_key = TextEdit::new("");
    s.vcs_check_key();
}

pub fn remote_ssh_missing_key(s: &mut State) {
    typed_remote(s, "git@git.example.com:team/programmer-board.git", "");
    s.vcs.remote_key = TextEdit::new("C:/Users/ada/.ssh/id_ed25519");
    s.vcs_check_key();
}

pub fn remote_ssh_encrypted_key(s: &mut State) {
    let key = std::env::temp_dir().join(format!("kelvin-scene-key-{}", std::process::id()));
    let text = "-----BEGIN RSA PRIVATE KEY-----\nProc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,00\n\nAAAA\n-----END RSA PRIVATE KEY-----\n";
    if let Err(error) = std::fs::write(&key, text) {
        eprintln!("kelvin: scene set-up key: {error}");
    }
    typed_remote(s, "git@git.example.com:team/programmer-board.git", "");
    s.vcs.remote_key = TextEdit::new(key.to_string_lossy().replace('\\', "/"));
    s.vcs_check_key();
    let _ = std::fs::remove_file(&key);
}

pub fn remote_local(s: &mut State) {
    typed_remote(s, "D:/remotes/programmer-board", "");
}

pub fn preferences(s: &mut State) {
    open(s, Section::Preferences);
    s.vcs.repositories = vec![
        kelvin_engine::vcs::Repository { name: "git@git.example.com:team/programmer-board.git".into(), path: "git@git.example.com:team/programmer-board.git".into(), auth_type: "ssh".into(), username: "git".into(), ssh_path: "C:/Users/ada/.ssh/id_ecdsa".into(), active: true },
        kelvin_engine::vcs::Repository { name: "https://example.com/team/shared-parts.git".into(), path: "https://example.com/team/shared-parts.git".into(), auth_type: "password".into(), username: "ada".into(), ssh_path: String::new(), active: true },
    ];
}

pub fn repository_edit(s: &mut State) {
    preferences(s);
    s.vcs_repository_form(Some(0));
}

pub fn repository_add_problem(s: &mut State) {
    preferences(s);
    s.vcs_repository_form(None);
    if let Some(form) = s.vcs.repository_form.as_mut() {
        form.path = TextEdit::new("https://example.com/team/shared-parts.git");
    }
    s.vcs_repository_save();
}

pub fn preferences_own_author(s: &mut State) {
    open(s, Section::Preferences);
    s.vcs.prefs.use_default_author = false;
    s.vcs.pref_name = TextEdit::new("Ada Lovelace");
    s.vcs.pref_email = TextEdit::new("ada@example.com");
}

pub fn preferences_bad_interval(s: &mut State) {
    open(s, Section::Preferences);
    s.vcs.pref_interval = TextEdit::new("90");
}

pub fn tracking_off(s: &mut State) {
    open(s, Section::Changes);
    if let Some(info) = s.vcs.info.as_mut() {
        *info = super::Info { git_off: true, ..super::Info::default() };
    }
}

pub fn integration_off(s: &mut State) {
    open(s, Section::Changes);
    if let Some(info) = s.vcs.info.as_mut() {
        *info = super::Info { integration_disabled: true, ..super::Info::default() };
    }
}
