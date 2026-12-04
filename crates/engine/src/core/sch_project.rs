// Port of KiCad 10.0.8 eeschema/files-io.cpp (SCH_EDIT_FRAME::SaveProject with aSaveAs and the "Create a new
// project for this schematic" box of FILEDLG_HOOK_SAVE_PROJECT, saving under the same name: the sheet list of the
// hierarchy, then SETTINGS_MANAGER::SaveProjectAs of the project that SCH_EDIT_FRAME::OpenProjectFiles loaded read-only,
// whose schematic.bus_aliases SCHEMATIC::updateProjectBusAliases filled on load).

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::project::Project;
use crate::project::local_settings::LocalSettings;
use crate::project::project_file::ProjectFile;
use crate::sch::Schematic;
use crate::sch::bus_aliases::project_bus_aliases;

use super::{Engine, SaveError, write_replacing};

pub const CREATE_PROJECT_CALL: &str = "create_project";

fn hierarchy_sheets(schematic: &Schematic) -> Value {
    let pairs = schematic.hierarchy.iter().filter_map(|path| {
        let uuid = *path.path.0.last()?;
        let name = match path.path.0.len() {
            1 => "Root".to_string(),
            depth => {
                let parent = schematic.hierarchy.iter().find(|parent| parent.path.0[..] == path.path.0[..depth - 1])?;
                schematic.screens[parent.screen].screen.sheets().find(|sheet| sheet.uuid == uuid)?.name().to_string()
            }
        };
        Some(json!([uuid.to_string(), name]))
    });
    Value::Array(pairs.collect())
}

fn new_project_texts(schematic: &Schematic, stem: &str) -> (String, String) {
    let mut project = ProjectFile::parse("{}").expect("an empty object parses");
    project.set("meta.filename", json!(format!("{stem}.kicad_pro")));
    project.set("schematic.bus_aliases", json!(project_bus_aliases(&schematic.bus_aliases)));
    project.set("sheets", hierarchy_sheets(schematic));
    project.apply_defaults(false, true);
    for key in ["net_settings.net_colors", "net_settings.netclass_assignments"] {
        if project.get(key).is_some_and(Value::is_null) {
            project.set(key, json!({}));
        }
    }
    project.set("meta.version", json!(3));
    project.set("schematic.top_level_sheets", json!([]));
    let mut local = LocalSettings::new_default("");
    local.apply_defaults();
    local.set("meta.filename", json!(format!("{stem}.kicad_prl")));
    (project.write(), local.write())
}

impl Engine {
    pub fn bus_aliases_lost_without_project(&self) -> Vec<String> {
        match (&self.project, &self.design.schematic) {
            (None, Some(schematic)) => project_bus_aliases(&schematic.bus_aliases).into_keys().collect(),
            _ => Vec::new(),
        }
    }

    pub fn save_warning(&self) -> Option<String> {
        let lost = self.bus_aliases_lost_without_project();
        (!lost.is_empty()).then(|| {
            format!(
                "This schematic has no project file, and KiCad keeps bus aliases only there: the save drops {} bus alias{} ({}). Call {CREATE_PROJECT_CALL} before the save to keep them.",
                lost.len(),
                if lost.len() == 1 { "" } else { "es" },
                lost.join(", ")
            )
        })
    }

    pub fn create_schematic_project(&mut self) -> Result<Vec<PathBuf>, SaveError> {
        let refused = |path: PathBuf, kind: std::io::ErrorKind, message: &str| SaveError { path, error: std::io::Error::new(kind, message.to_string()) };
        let Some(schematic) = self.design.schematic.as_ref().filter(|_| self.project.is_none()) else {
            return Err(refused(self.design.dir.clone(), std::io::ErrorKind::InvalidInput, "only a schematic opened without a project file gets a new one"));
        };
        let root = schematic.screens[schematic.top_levels[0].screen].file.clone();
        let project_file = root.with_extension("kicad_pro");
        if project_file.exists() {
            return Err(refused(project_file, std::io::ErrorKind::AlreadyExists, "the project file exists already"));
        }
        let stem = root.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let (project_text, local_text) = new_project_texts(schematic, &stem);
        let local_file = root.with_extension("kicad_prl");
        write_replacing(&project_file, &project_text).map_err(|error| SaveError { path: project_file.clone(), error })?;
        write_replacing(&local_file, &local_text).map_err(|error| SaveError { path: local_file.clone(), error })?;
        let project = Project::open(&project_file).map_err(|error| refused(project_file.clone(), std::io::ErrorKind::InvalidData, &error.to_string()))?;
        self.project = Some(project);
        Ok(vec![project_file, local_file])
    }
}
