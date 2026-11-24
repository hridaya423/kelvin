// Port of KiCad 10.0.8 common/dialogs/git/panel_git_repos.cpp (the `m_Git` block of COMMON_SETTINGS) and of
// `DIALOG_GIT_REPOSITORY::setDefaultSSHKey` of common/dialogs/git/dialog_git_repository.cpp.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::project::user_settings_dir;
use crate::settings::common_settings::{CommonSettings, new_common_settings};
use crate::settings::json_settings::JsonSettings;

pub const UPDATE_INTERVAL_MAX: i32 = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitPreferences {
    pub enable_git: bool,
    pub update_interval: i32,
    pub use_default_author: bool,
    pub author_name: String,
    pub author_email: String,
}

fn load(dir: Option<&Path>) -> JsonSettings<CommonSettings> {
    let mut common = new_common_settings();
    let _ = common.load_from_file(dir);
    common
}

fn settings_dir() -> Result<PathBuf, String> {
    user_settings_dir().ok_or_else(|| "The settings folder of the user is not known.".to_string())
}

pub fn git_preferences() -> GitPreferences {
    git_preferences_in(user_settings_dir().as_deref())
}

pub fn git_preferences_in(dir: Option<&Path>) -> GitPreferences {
    let common = load(dir);
    let values = &common.values;
    GitPreferences {
        enable_git: values.git_enable_git,
        update_interval: values.git_updat_interval.clamp(0, UPDATE_INTERVAL_MAX),
        use_default_author: values.git_use_default_author,
        author_name: values.git_author_name.clone(),
        author_email: values.git_author_email.clone(),
    }
}

pub fn set_git_preferences(preferences: &GitPreferences) -> Result<(), String> {
    set_git_preferences_in(&settings_dir()?, preferences)
}

pub fn set_git_preferences_in(dir: &Path, preferences: &GitPreferences) -> Result<(), String> {
    let mut common = load(Some(dir));
    common.values.git_enable_git = preferences.enable_git;
    common.values.git_updat_interval = preferences.update_interval.clamp(0, UPDATE_INTERVAL_MAX);
    common.values.git_use_default_author = preferences.use_default_author;
    common.values.git_author_name = preferences.author_name.clone();
    common.values.git_author_email = preferences.author_email.clone();
    common.try_save_to_file(Some(dir), false).map_err(|error| error.to_string())?;
    Ok(())
}

pub fn default_git_author() -> (String, String) {
    let git = super::Git::new(&std::env::temp_dir());
    let value = |key: &str| git.try_run(&["config", "--get", key]).map(|text| text.trim_end().to_string());
    match (value("user.name"), value("user.email")) {
        (Some(name), Some(email)) => (name, email),
        _ => (String::new(), String::new()),
    }
}

pub fn default_ssh_key() -> Option<String> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)?;
    ["id_rsa", "id_dsa", "id_ecdsa"].into_iter().map(|name| home.join(".ssh").join(name)).find(|path| path.is_file()).map(|path| path.to_string_lossy().replace('\\', "/"))
}

pub fn repository_ssh_key(address: &str) -> Option<String> {
    repository_ssh_key_in(user_settings_dir().as_deref(), address)
}

pub fn repository_ssh_key_in(dir: Option<&Path>, address: &str) -> Option<String> {
    let common = load(dir);
    common.values.git_repositories.as_array()?.iter().find(|entry| entry["path"] == address).and_then(|entry| entry["ssh_path"].as_str()).filter(|path| !path.is_empty()).map(str::to_owned)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Repository {
    pub name: String,
    pub path: String,
    pub auth_type: String,
    pub username: String,
    pub ssh_path: String,
    pub active: bool,
}

pub fn repositories() -> Vec<Repository> {
    repositories_in(user_settings_dir().as_deref())
}

pub fn repositories_in(dir: Option<&Path>) -> Vec<Repository> {
    let common = load(dir);
    let text = |entry: &Value, key: &str| entry[key].as_str().unwrap_or_default().to_owned();
    common
        .values
        .git_repositories
        .as_array()
        .into_iter()
        .flatten()
        .map(|entry| Repository { name: text(entry, "name"), path: text(entry, "path"), auth_type: text(entry, "authType"), username: text(entry, "username"), ssh_path: text(entry, "ssh_path"), active: entry["active"].as_bool().unwrap_or(false) })
        .collect()
}

pub fn save_repositories(list: &[Repository]) -> Result<(), String> {
    save_repositories_in(&settings_dir()?, list)
}

pub fn save_repositories_in(dir: &Path, list: &[Repository]) -> Result<(), String> {
    let mut common = load(Some(dir));
    let entries = list.iter().map(|entry| json!({ "name": entry.name, "path": entry.path, "authType": entry.auth_type, "username": entry.username, "ssh_path": entry.ssh_path, "active": entry.active }));
    common.values.git_repositories = Value::Array(entries.collect());
    common.try_save_to_file(Some(dir), false).map_err(|error| error.to_string())?;
    Ok(())
}

pub fn repository_problem(list: &[Repository], index: Option<usize>, entry: &Repository) -> Option<&'static str> {
    if entry.path.trim().is_empty() {
        return Some("Enter the address of the repository.");
    }
    if entry.auth_type == "ssh" && entry.username.trim().is_empty() {
        return Some("An SSH sign-in needs a user name.");
    }
    let taken = list.iter().enumerate().any(|(at, other)| Some(at) != index && other.path == entry.path.trim());
    taken.then_some("The list has this address already.")
}

pub fn set_repository_login(address: &str, auth_type: &str, username: &str, ssh_path: &str) -> Result<(), String> {
    set_repository_login_in(&settings_dir()?, address, auth_type, username, ssh_path)
}

pub fn set_repository_login_in(dir: &Path, address: &str, auth_type: &str, username: &str, ssh_path: &str) -> Result<(), String> {
    let mut common = load(Some(dir));
    let mut entries = match std::mem::take(&mut common.values.git_repositories) {
        Value::Array(entries) => entries,
        _ => Vec::new(),
    };
    entries.retain(|entry| entry["path"] != address);
    entries.push(json!({ "name": address, "path": address, "authType": auth_type, "username": username, "ssh_path": ssh_path, "active": true }));
    common.values.git_repositories = Value::Array(entries);
    common.try_save_to_file(Some(dir), false).map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kelvin-git-preferences-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn preferences_default_as_kicad_and_survive_a_write() {
        let dir = scratch("roundtrip");
        let defaults = git_preferences_in(Some(&dir));
        assert_eq!(defaults, GitPreferences { enable_git: true, update_interval: 5, use_default_author: true, author_name: String::new(), author_email: String::new() });
        let changed = GitPreferences { enable_git: false, update_interval: 90, use_default_author: false, author_name: "Ada".into(), author_email: "ada@example.com".into() };
        set_git_preferences_in(&dir, &changed).unwrap();
        let read = git_preferences_in(Some(&dir));
        assert_eq!(read, GitPreferences { update_interval: UPDATE_INTERVAL_MAX, ..changed });
        let text = std::fs::read_to_string(dir.join("kicad_common.json")).unwrap();
        assert!(text.contains("\"enableGit\": false") && text.contains("\"updatInterval\": 60"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_repository_keeps_one_entry_with_its_key() {
        let dir = scratch("repositories");
        let address = "git@example.com:team/board.git";
        assert_eq!(repository_ssh_key_in(Some(&dir), address), None);
        set_repository_login_in(&dir, address, "ssh", "git", "C:/Users/ada/.ssh/id_rsa").unwrap();
        set_repository_login_in(&dir, address, "ssh", "git", "C:/Users/ada/.ssh/id_ecdsa").unwrap();
        set_repository_login_in(&dir, "https://example.com/x.git", "password", "ada", "").unwrap();
        assert_eq!(repository_ssh_key_in(Some(&dir), address).as_deref(), Some("C:/Users/ada/.ssh/id_ecdsa"));
        assert_eq!(repository_ssh_key_in(Some(&dir), "https://example.com/x.git"), None);
        let common = load(Some(&dir));
        assert_eq!(common.values.git_repositories.as_array().map(Vec::len), Some(2));
        let listed = repositories_in(Some(&dir));
        assert_eq!(listed.iter().map(|entry| (entry.path.as_str(), entry.auth_type.as_str(), entry.username.as_str(), entry.ssh_path.as_str())).collect::<Vec<_>>(), [(address, "ssh", "git", "C:/Users/ada/.ssh/id_ecdsa"), ("https://example.com/x.git", "password", "ada", "")]);
        assert!(listed.iter().all(|entry| entry.active));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_list_of_repositories_takes_an_added_an_edited_and_a_deleted_entry() {
        let dir = scratch("repository-list");
        let entry = |path: &str, auth_type: &str, username: &str| Repository { name: path.into(), path: path.into(), auth_type: auth_type.into(), username: username.into(), ssh_path: String::new(), active: true };
        let mut list = repositories_in(Some(&dir));
        assert!(list.is_empty());
        let first = entry("https://example.com/a.git", "password", "ada");
        assert_eq!(repository_problem(&list, None, &first), None);
        list.push(first);
        list.push(entry("git@example.com:b.git", "ssh", "git"));
        save_repositories_in(&dir, &list).unwrap();
        assert_eq!(repositories_in(Some(&dir)), list);
        assert_eq!(repository_problem(&list, None, &entry("https://example.com/a.git", "password", "x")), Some("The list has this address already."));
        assert_eq!(repository_problem(&list, Some(0), &entry("https://example.com/a.git", "password", "x")), None, "an entry keeps its own address");
        assert_eq!(repository_problem(&list, None, &entry("  ", "local", "")), Some("Enter the address of the repository."));
        assert_eq!(repository_problem(&list, None, &entry("git@example.com:c.git", "ssh", " ")), Some("An SSH sign-in needs a user name."));
        list[0].username = "grace".into();
        list[1].active = false;
        save_repositories_in(&dir, &list).unwrap();
        assert_eq!(repositories_in(Some(&dir)), list);
        list.remove(0);
        save_repositories_in(&dir, &list).unwrap();
        let read = repositories_in(Some(&dir));
        assert_eq!(read.iter().map(|entry| (entry.path.as_str(), entry.active)).collect::<Vec<_>>(), [("git@example.com:b.git", false)]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
