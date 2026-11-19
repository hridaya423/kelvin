// Port of KiCad 10.0.8 common/filename_resolver.cpp (ResolvePath, createPathList, GetKicadPaths, SplitAlias).

use std::path::{Path, PathBuf};

use crate::project::env_vars::{versioned_env_var_name, Environment};

struct SearchPath {
    alias: String,
    path_exp: String,
}

/// `FILENAME_RESOLVER` for one project: `${KIPRJMOD}` first, then each KiCad path variable in its plain and its `${}`
/// form.
pub struct FilenameResolver {
    environment: Environment,
    paths: Vec<SearchPath>,
}

impl FilenameResolver {
    pub fn new(environment: Environment, project_dir: Option<&Path>) -> FilenameResolver {
        let mut environment = environment;
        let project = project_dir.map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        if !project.is_empty() {
            environment.set("KIPRJMOD", &project);
        }
        let mut paths = vec![SearchPath { alias: "${KIPRJMOD}".into(), path_exp: project }];
        for name in kicad_paths(&environment) {
            let value = environment.expand(&format!("${{{name}}}"), false);
            let path_exp = if value.is_empty() { String::new() } else { value.trim_end_matches(['/', '\\']).to_string() };
            paths.push(SearchPath { alias: name.clone(), path_exp: path_exp.clone() });
            paths.push(SearchPath { alias: format!("${{{name}}}"), path_exp });
        }
        FilenameResolver { environment, paths }
    }

    fn expand(&self, text: &str) -> String {
        self.environment.expand(text, false)
    }

    /// `ResolvePath` for a file on disk; `None` when no candidate exists. An embedded-file URI resolves to nothing:
    /// the caller reads embedded files from the board.
    pub fn resolve_path(&self, file_name: &str, working_path: &str) -> Option<PathBuf> {
        if file_name.is_empty() {
            return None;
        }
        let tname = self.expand(file_name);
        if tname.starts_with("kicad-embed://") {
            return None;
        }
        if Path::new(&tname).is_file() {
            return Some(normalize(Path::new(&tname)));
        }
        if file_name.starts_with("${") || file_name.starts_with("$(") {
            if tname == file_name {
                return self.resolve_unexpanded_alias(file_name);
            }
            return None;
        }
        let project = &self.paths[0].path_exp;
        if !project.is_empty() && !tname.starts_with(':') {
            let full = self.expand(&format!("{}{}{}", project, std::path::MAIN_SEPARATOR, tname));
            if Path::new(&full).is_file() {
                return Some(normalize(Path::new(&full)));
            }
        }
        if !working_path.is_empty() && !tname.starts_with(':') {
            let full = Path::new(working_path).join(&tname);
            if full.is_file() {
                return Some(normalize(&full));
            }
        }
        if !tname.starts_with(':') {
            let full = self.expand(&format!("${{{}}}{}{}", versioned_env_var_name("3DMODEL_DIR"), std::path::MAIN_SEPARATOR, tname));
            if Path::new(&full).is_file() {
                return Some(normalize(Path::new(&full)));
            }
        }
        let (alias, rel_path) = split_alias(&tname)?;
        self.find_in_alias(alias, rel_path)
    }

    fn resolve_unexpanded_alias(&self, file_name: &str) -> Option<PathBuf> {
        let brace = file_name.starts_with("${");
        let alias_end = file_name.find(if brace { '}' } else { ')' })?;
        if alias_end <= 2 {
            return None;
        }
        let alias = &file_name[2..alias_end];
        let mut rel_start = alias_end + 1;
        if file_name[rel_start..].starts_with(['/', '\\']) {
            rel_start += 1;
        }
        self.find_in_alias(alias, &file_name[rel_start..])
    }

    fn find_in_alias(&self, alias: &str, rel_path: &str) -> Option<PathBuf> {
        self.paths
            .iter()
            .filter(|path| !path.alias.starts_with("${") && !path.alias.starts_with("$(") && path.alias == alias && !path.path_exp.is_empty())
            .map(|path| PathBuf::from(self.expand(&format!("{}{}{}", path.path_exp, std::path::MAIN_SEPARATOR, rel_path))))
            .find(|full| full.is_file())
            .map(|full| normalize(&full))
    }
}

/// `GetKicadPaths`: the KiCad path variables in name order, without the footprint directories, the project template
/// directory and URLs, and with the versioned 3D model directory when no 3D model variable exists.
fn kicad_paths(environment: &Environment) -> Vec<String> {
    let mut names: Vec<String> = environment
        .variables
        .iter()
        .filter(|(name, value)| is_kicad_path_variable(name) && !value.contains("://"))
        .filter(|(name, _)| name.as_str() != "KICAD_PTEMPLATES" && !(name.starts_with("KICAD") && name.ends_with("_FOOTPRINT_DIR")))
        .map(|(name, _)| name.clone())
        .collect();
    if !names.iter().any(|name| name.starts_with("KICAD") && name.ends_with("_3DMODEL_DIR")) {
        names.push(versioned_env_var_name("3DMODEL_DIR"));
    }
    names
}

/// The variables of `ENV_VAR::GetPredefinedEnvVars` and the `KICAD*` path variables of the environment that
/// `PGM_BASE::GetLocalEnvVariables` lists.
fn is_kicad_path_variable(name: &str) -> bool {
    name.starts_with("KICAD") && (name.ends_with("_DIR") || name.ends_with("_3RD_PARTY") || name == "KICAD_PTEMPLATES")
}

/// `SplitAlias`: `[:]ALIAS:relative/path`.
fn split_alias(file_name: &str) -> Option<(&str, &str)> {
    let start = usize::from(file_name.starts_with(':'));
    let tag = start + file_name[start..].find(':')?;
    if tag == start || tag + 1 >= file_name.len() {
        return None;
    }
    Some((&file_name[start..tag], &file_name[tag + 1..]))
}

/// `wxFileName::Normalize( FN_NORMALIZE_FLAGS )`: absolute, with `.` and `..` removed.
fn normalize(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = PathBuf::new();
    for part in absolute.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}
