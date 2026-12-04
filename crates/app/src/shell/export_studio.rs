use std::path::Path;

use kelvin_engine::core::{DocId, Engine};
use kelvin_engine::pcb::export::{Reporter, Severity};
use kelvin_render::export::{self, Input, Options};
use serde_json::Value;

pub const STUDIO_GLB: &str = "GLB for Blender and web viewers";
pub const PCB3D: &str = "PCB3D for pcb2blender";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Studio {
    Glb,
    Pcb3d,
}

impl Studio {
    pub fn chosen(values: &Value) -> Option<Studio> {
        match values["format"].as_str() {
            Some(STUDIO_GLB) => Some(Studio::Glb),
            Some(PCB3D) => Some(Studio::Pcb3d),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Studio::Glb => "glb",
            Studio::Pcb3d => "pcb3d",
        }
    }

    pub fn shows(self, name: &str) -> bool {
        matches!(name, "format" | "no_dnp" | "overwrite") || self == Studio::Glb && name == "export_components"
    }
}

pub fn run(engine: &Engine, format: Studio, args: &Value, file: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let flag = |name: &str| args[name].as_bool().unwrap_or(false);
    engine.design().board.as_ref().ok_or("The project has no board.")?;
    if file.exists() && !flag("overwrite") {
        return Err(format!("File '{}' already exists. Turn on Overwrite old file to replace it.", file.display()));
    }
    let board_file = engine.design().file(DocId::Board);
    let name = board_file.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let input = Input { board: engine.design().pcb(), project: engine.project.as_ref(), file: board_file, name: &name };
    let options = Options { components: args["export_components"].as_bool().unwrap_or(true), include_dnp: !flag("no_dnp"), ..Options::default() };
    let mut reporter = Reporter::default();
    let (bytes, report) = match format {
        Studio::Glb => export::glb(&input, &options, &mut reporter).map(|(bytes, summary)| {
            let report = format!("{} parts placed: {} models, {} synthesized, {} without a body.", summary.parts, summary.models, summary.synthesized, summary.missing.len());
            (bytes, report)
        }),
        Studio::Pcb3d => export::pcb3d(&input, &options, &mut reporter).map(|(bytes, summary)| {
            let report = format!("{} component files, {} synthesized footprints, {} pads.", summary.component_files, summary.synthesized, summary.pads);
            (bytes, report)
        }),
    }
    .map_err(|error| error.to_string())?;
    std::fs::write(file, &bytes).map_err(|error| format!("{}: {error}", file.display()))?;
    let warnings = reporter.messages.iter().filter(|(severity, _)| matches!(severity, Severity::Warning | Severity::Error)).map(|(_, message)| message.trim().to_owned()).filter(|message| !message.is_empty());
    Ok((vec![file.to_string_lossy().into_owned()], std::iter::once(report).chain(warnings).collect()))
}
