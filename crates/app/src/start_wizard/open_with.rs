use std::path::PathBuf;

use kelvin_engine::project::start_wizard::SourceContents;

use crate::project_manager::welcome::demo_project;

const RECENT: usize = 5;
pub const DEMOS: [&str; 2] = ["pic_programmer", "jetson-agx-thor-baseboard"];

pub struct Project {
    pub name: String,
    pub file: PathBuf,
}

impl Project {
    pub fn at(file: PathBuf) -> Project {
        Project {
            name: file.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
            file,
        }
    }
}

#[derive(Default)]
pub struct Choices {
    pub recent: Vec<Project>,
    pub demos: Vec<Project>,
}

impl Choices {
    pub fn of(sources: &[SourceContents]) -> Choices {
        let mut files: Vec<PathBuf> = Vec::new();
        for file in sources.iter().flat_map(|source| &source.recent_projects) {
            if !files.contains(file) {
                files.push(file.clone());
            }
        }
        Choices {
            recent: files.into_iter().take(RECENT).map(Project::at).collect(),
            demos: DEMOS.iter().filter_map(|name| demo_project(name)).map(Project::at).collect(),
        }
    }
}
