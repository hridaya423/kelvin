// Port of KiCad 10.0.8 pcbnew/dialogs/panel_assign_component_classes.cpp (TransferDataFromWindow, Validate) with the
// writer of common/project/component_class_settings.cpp.

use serde_json::{Value, json};

use crate::pcb::component_class::{ComponentClassAssignment, ComponentClassSettings, Condition, ConditionType};
use crate::project::project_file::ProjectFile;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::CommandError;

const SETTINGS: &str = "component_class_settings";

/// The Component Classes page: the sheet option and the assignments with their conditions in file order.
pub fn read_component_classes(file: &ProjectFile) -> Value {
    let settings = ComponentClassSettings::load(Some(file));
    let assignments: Vec<Value> = settings
        .assignments
        .iter()
        .map(|assignment| {
            let conditions: Vec<Value> = assignment
                .conditions
                .iter()
                .map(|condition| json!({ "type": condition.ty.name(), "primary": condition.primary, "secondary": condition.secondary }))
                .collect();
            json!({ "component_class": assignment.component_class, "match_all": assignment.match_all, "conditions": conditions })
        })
        .collect();
    json!({ "sheet_component_classes": settings.enable_sheet_component_classes, "assignments": assignments })
}

pub const COMPONENT_CLASSES: CommandDef = CommandDef {
    name: "component_classes.set",
    title: "Set component classes",
    description: "Replaces the project's component class assignments, as the Component Classes page of Board Setup \
                  does. Each assignment names a class, whether all or any of its conditions must match, and its \
                  conditions. A condition type is REFERENCE, FOOTPRINT, SIDE, ROTATION, FOOTPRINT_FIELD, CUSTOM, or \
                  SHEET_NAME; FOOTPRINT_FIELD takes the field name as primary and the value as secondary. The setup \
                  query with page component_classes returns them in this form.",
    args: &[
        ArgDef::new("sheet_component_classes", ArgKind::Bool, "Assign a component class per sheet.").default("false"),
        ArgDef::new("assignments", ArgKind::Json, "The assignments: objects with component_class, match_all, and conditions (objects with type, primary, secondary).")
            .default("[]"),
    ],
    kicad_actions: &[],
    run: component_classes_set,
};

fn text<'a>(value: &'a Value, key: &str, arg: &str) -> Result<&'a str, CommandError> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(""),
        Some(Value::String(text)) => Ok(text),
        Some(_) => Err(CommandError::argument(arg, format!("{key} is text"))),
    }
}

fn component_classes_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let Value::Array(given) = args.json("assignments") else {
        return Err(CommandError::argument("assignments", "the value is a list".to_string()));
    };
    let mut assignments = Vec::new();
    for (index, entry) in given.iter().enumerate() {
        let arg = format!("assignments[{index}]");
        let mut conditions = Vec::new();
        if let Some(list) = entry.get("conditions").filter(|list| !list.is_null()) {
            let Value::Array(list) = list else { return Err(CommandError::argument(&arg, "conditions is a list".to_string())) };
            for condition in list {
                let name = text(condition, "type", &arg)?;
                let ty = ConditionType::from_known_name(name)
                    .ok_or_else(|| CommandError::argument(&arg, format!("no condition type is named {name:?}")))?;
                conditions.push(Condition { ty, primary: text(condition, "primary", &arg)?.to_string(), secondary: text(condition, "secondary", &arg)?.to_string() });
            }
        }
        let assignment = ComponentClassAssignment {
            component_class: text(entry, "component_class", &arg)?.to_string(),
            match_all: entry.get("match_all").and_then(Value::as_bool).unwrap_or(true),
            conditions,
        };
        if !assignment.compiles() {
            return Err(CommandError::argument(&arg, format!("Error with conditions for component class assignment {}", assignment.component_class)));
        }
        assignments.push(assignment.save());
    }
    let sheets = args.opt_bool("sheet_component_classes").unwrap_or(false);
    commit.edit_project(|file| {
        if file.get(&format!("{SETTINGS}.meta")).is_none() {
            file.set(&format!("{SETTINGS}.meta"), json!({ "version": 0 }));
        }
        file.set(&format!("{SETTINGS}.assignments"), Value::Array(assignments));
        file.set(&format!("{SETTINGS}.sheet_component_classes"), json!({ "enabled": sheets }));
        Ok(())
    })
}
