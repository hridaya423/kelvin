// Port of KiCad 10.0.8 eeschema/dialogs/panel_bom_presets.cpp with the `bom_presets` and `bom_fmt_presets` parameters
// of eeschema/schematic_settings.cpp.

use serde_json::{Value, json};

use crate::project::project_file::ProjectFile;
use crate::settings::bom_settings::{BomFmtPreset, BomPreset};
use crate::settings::params::ParamValue;

use super::super::CommandError;
use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;

const PRESETS: &str = "schematic.bom_presets";
const FORMATS: &str = "schematic.bom_fmt_presets";
const SETTINGS: &str = "schematic.bom_settings";
const FORMAT_SETTINGS: &str = "schematic.bom_fmt_settings";
const EXPORT_FILENAME: &str = "schematic.bom_export_filename";

fn listed<T: ParamValue>(file: &ProjectFile, path: &str) -> Vec<T> {
    file.get(path).and_then(Vec::<T>::from_json).unwrap_or_default()
}

pub fn read_bom_presets(file: &ProjectFile) -> Value {
    json!({
        "bom_presets": listed::<BomPreset>(file, PRESETS).to_json(),
        "bom_fmt_presets": listed::<BomFmtPreset>(file, FORMATS).to_json(),
        "bom_fmt_settings": file.get(FORMAT_SETTINGS).and_then(BomFmtPreset::from_json).unwrap_or_else(BomFmtPreset::csv).to_json(),
        "bom_export_filename": file.get(EXPORT_FILENAME).and_then(Value::as_str).unwrap_or("${PROJECTNAME}.csv"),
    })
}

pub const BOM_PRESETS: CommandDef = CommandDef {
    name: "bom_presets.set",
    effects: &[],
    title: "Set the BOM presets",
    description: "Replaces the project's Bill of Materials presets and Bill of Materials formatting presets, as the BOM \
                  Presets page of Schematic Setup does: the page deletes presets, and its import takes them from \
                  another project. Each argument is a list of presets in the form that the setup query with page \
                  bom_presets returns. An absent argument keeps that list. \
                  `bom_settings` sets the current settings of the Symbol Fields Table, `bom_fmt_settings` the current                   format of its Export tab and `bom_export_filename` the file that the tab writes.",
    args: &[
        ArgDef::new("bom_presets", ArgKind::Json, "The Bill of Materials presets."),
        ArgDef::new("bom_fmt_presets", ArgKind::Json, "The Bill of Materials formatting presets."),
        ArgDef::new("bom_settings", ArgKind::Json, "The current Bill of Materials settings: the view that the Symbol Fields Table opens with, in the shape of one preset."),
        ArgDef::new("bom_fmt_settings", ArgKind::Json, "The current Bill of Materials format: the format that the Export tab of the Symbol Fields Table opens with, in the shape of one format preset."),
        ArgDef::new("bom_export_filename", ArgKind::Text, "The file that the Export tab of the Symbol Fields Table writes."),
    ],
    kicad_actions: &[],
    run: bom_presets_set,
};

fn given<T: ParamValue>(args: &Args, arg: &str) -> Result<Option<Value>, CommandError> {
    let Some(value) = args.opt_json(arg) else { return Ok(None) };
    let refused = || CommandError::argument(arg, "the list holds presets in the form that the setup query returns".to_string());
    if !value.is_array() {
        return Err(refused());
    }
    let presets = Vec::<T>::from_json(value).ok_or_else(refused)?;
    Ok(Some(presets.to_json()))
}

fn bom_presets_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let presets = given::<BomPreset>(args, "bom_presets")?;
    let formats = given::<BomFmtPreset>(args, "bom_fmt_presets")?;
    let settings = match args.opt_json("bom_settings") {
        Some(value) => Some(BomPreset::from_json(value).ok_or_else(|| CommandError::argument("bom_settings", "is not a preset in the form that the setup query returns".to_string()))?.to_json()),
        None => None,
    };
    let format = match args.opt_json("bom_fmt_settings") {
        Some(value) => Some(BomFmtPreset::from_json(value).ok_or_else(|| CommandError::argument("bom_fmt_settings", "is not a format preset in the form that the setup query returns".to_string()))?.to_json()),
        None => None,
    };
    let filename = args.opt_text("bom_export_filename").map(str::to_owned);
    commit.edit_project(|file| {
        if let Some(value) = settings {
            file.set(SETTINGS, value);
        }
        if let Some(value) = format {
            file.set(FORMAT_SETTINGS, value);
        }
        if let Some(value) = filename {
            file.set(EXPORT_FILENAME, json!(value));
        }
        if let Some(value) = presets {
            file.set(PRESETS, value);
        }
        if let Some(value) = formats {
            file.set(FORMATS, value);
        }
        Ok(())
    })
}
