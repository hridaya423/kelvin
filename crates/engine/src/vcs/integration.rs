// Port of the Git integration switches of KiCad 10.0.8 kicad/project_tree_pane.cpp (`PROJECT_TREE_PANE::onRight` and
// `onGitRemoveVCS`): `m_Git.enableGit` of the common settings and `m_GitIntegrationDisabled` of the project's local
// settings (`git.integration_disabled` in the `.kicad_prl`).

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::project::local_settings::LocalSettings;
use crate::project::user_settings_dir;
use crate::settings::common_settings::new_common_settings;

/// `COMMON_SETTINGS::m_Git.enableGit`, true when no setting file says otherwise.
pub fn git_enabled() -> bool {
    let mut common = new_common_settings();
    let _ = common.load_from_file(user_settings_dir().as_deref());
    common.values.git_enable_git
}

fn local_settings_file(dir: &std::path::Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.kicad_prl"))
}

fn read_local_settings(dir: &std::path::Path, name: &str) -> LocalSettings {
    let file = local_settings_file(dir, name);
    fs::read_to_string(&file)
        .ok()
        .and_then(|text| LocalSettings::parse(&text).ok())
        .unwrap_or_else(|| LocalSettings::new_default(&format!("{name}.kicad_prl")))
}

/// `PROJECT_LOCAL_SETTINGS::m_GitIntegrationDisabled` of the project `name` in `dir`.
pub fn integration_disabled(dir: &std::path::Path, name: &str) -> bool {
    read_local_settings(dir, name).get("git.integration_disabled").and_then(Value::as_bool).unwrap_or(false)
}

/// `onGitRemoveVCS`: sets the preference in the `.kicad_prl`, which holds every other local setting as it was.
pub fn set_integration_disabled(dir: &std::path::Path, name: &str, disabled: bool) -> Result<(), String> {
    let mut local = read_local_settings(dir, name);
    local.set("git.integration_disabled", Value::Bool(disabled));
    let file = local_settings_file(dir, name);
    fs::write(&file, local.write()).map_err(|error| format!("{}: {error}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preference_is_stored_in_the_local_settings_and_nothing_else_changes() {
        let dir = std::env::temp_dir().join(format!("kelvin-git-integration-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(!integration_disabled(&dir, "demo"), "a project with no local settings has the integration on");
        set_integration_disabled(&dir, "demo", true).unwrap();
        assert!(integration_disabled(&dir, "demo"));
        let text = fs::read_to_string(dir.join("demo.kicad_prl")).unwrap();
        assert!(text.contains("\"integration_disabled\": true") && text.contains("\"filename\": \"demo.kicad_prl\""), "{text}");
        set_integration_disabled(&dir, "demo", false).unwrap();
        assert!(!integration_disabled(&dir, "demo"));
        let _ = fs::remove_dir_all(&dir);
    }
}
