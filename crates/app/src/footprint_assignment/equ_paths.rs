// Port of KiCad 10.0.8 cvpcb/dialogs/dialog_config_equfiles.cpp (the path substitution table, OnAddFiles and OnEditEquFile).

use std::path::Path;

use kelvin_engine::project::env_vars::{Environment, versioned_env_var_name};

pub const PROJECT_VAR_NAME: &str = "KIPRJMOD";

pub fn substitutions(project_dir: &Path) -> Vec<(String, String)> {
    let footprint_dir = versioned_env_var_name("FOOTPRINT_DIR");
    let value = Environment::from_process().get(&footprint_dir).unwrap_or_default().to_owned();
    vec![(PROJECT_VAR_NAME.to_owned(), project_dir.to_string_lossy().into_owned()), (footprint_dir, value)]
}

pub fn shorten(path: &Path, substitutions: &[(String, String)]) -> String {
    let short = substitutions
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .find_map(|(name, value)| path.strip_prefix(value).ok().map(|relative| format!("${{{name}}}/{}", relative.to_string_lossy())))
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    short.replace('\\', "/")
}

pub fn expand(file: &str, substitutions: &[(String, String)]) -> String {
    substitutions.iter().fold(file.to_owned(), |text, (name, value)| text.replace(&format!("${{{name}}}"), value))
}

