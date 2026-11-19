use serde_json::{Value, json};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::queries::QueryDef;
use super::{CommandError, Engine};
use crate::pcb::drc::rule_editor::parse_rules_text;

pub(super) const DRC_RULES_SET: CommandDef = CommandDef {
    name: "drc_rules.set",
    title: "Edit design rules",
    description: "Replaces the text of the board's custom design rules file (<board>.kicad_dru beside the board), as \
                  the DRC rule editor writes it. The text must parse as KiCad design rules. Save writes the file.",
    args: &[ArgDef::new("text", ArgKind::Text, "The whole rules file, starting with (version 1).").required()],
    kicad_actions: &["pcbnew.DRETool.drcRuleEditor"],
    run: drc_rules_set,
};

pub(super) const DRC_RULES: QueryDef = QueryDef {
    name: "drc_rules",
    title: "Design rules file",
    description: "The board's custom design rules file: its name, whether it exists, whether a change is not saved \
                  yet, and its text (empty when there is no file).",
    args: &[],
    run: drc_rules,
};

fn drc_rules_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let text = args.text("text");
    parse_rules_text(text, "drc_rules.set").map_err(|error| CommandError::argument("text", error.to_string()))?;
    commit.set_drc_rules(Some(text.to_string()))
}

fn drc_rules(engine: &Engine, _: &Args) -> Result<Value, CommandError> {
    let design = engine.design();
    let Some(file) = design.drc_rules_file() else {
        return Err(CommandError::Refused("the design has no board, so it has no design rules file".to_string()));
    };
    Ok(json!({
        "file": file.file_name().map(|name| name.to_string_lossy().into_owned()),
        "exists": design.drc_rules.is_some(),
        "modified": engine.drc_rules_modified(),
        "text": design.drc_rules.clone().unwrap_or_default(),
    }))
}
