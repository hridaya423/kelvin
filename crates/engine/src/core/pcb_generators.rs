// Port of KiCad 10.0.8 pcbnew/tools/generator_tool.cpp (RegenerateAllOfType and RegenerateSelected).

use serde_json::json;

use crate::kiid::Kiid;
use crate::pcb::generator::TuningStatus;
use crate::router::pcb_tuning_pattern::{regenerate, PatternChange};

use super::CommandError;
use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;

pub(super) const REGENERATE: CommandDef = CommandDef {
    name: "board.regenerate_generators",
    title: "Rebuild tuning patterns",
    description: "Rebuilds the tracks of tuning patterns, as KiCad's Rebuild All Generators and Rebuild Selected \
                  Generators do: the line of each pattern goes back to the pattern's base line, and the meander \
                  placer tunes it again between the pattern's ends, to the target of the net's length or skew rule \
                  unless the pattern overrides the rules. The tracks within the pattern's outline become its members. \
                  Without ids, every generator of the board is rebuilt in board order. The output gives each \
                  generator's tuning status and tuned length in nanometres. A pattern that tunes in the time domain, \
                  or that has no base line, is refused.",
    args: &[ArgDef::new("ids", ArgKind::Ids, "The generators to rebuild, in order (KiCad's selection order); without it, all of them.")],
    kicad_actions: &["pcbnew.Generator.regenerateAll", "pcbnew.Generator.regenerateAllTuning", "pcbnew.Generator.regenerateSelected"],
    run: regenerate_generators,
};

fn regenerate_generators(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let ids: Vec<Kiid> = match args.opt_ids("ids") {
        Some(ids) => {
            if let Some(id) = ids.iter().find(|id| !board.generators.iter().any(|generator| generator.uuid == **id)) {
                return Err(CommandError::argument("ids", format!("{id} is not a generator of the board")));
            }
            ids.to_vec()
        }
        None => board.generators.iter().map(|generator| generator.uuid).collect(),
    };

    let project = commit.project();
    let project_file = project.map(|p| &p.file);
    let use_connected_track_width = project.and_then(|p| p.local_settings.as_ref()).is_none_or(|settings| settings.board().auto_track_width);
    let rules_path = commit.design().file(DocId::Board).with_extension("kicad_dru");
    let rules_path = rules_path.is_file().then_some(rules_path.as_path());

    let mut report = Vec::new();
    for uuid in ids {
        let board = commit.design().pcb();
        let generator = board.generators.iter().find(|generator| generator.uuid == uuid).expect("the generator is on the board");
        let regenerated = regenerate(board, project_file, rules_path, use_connected_track_width, generator)
            .map_err(|reason| CommandError::Refused(format!("generator {uuid}: {reason}")))?;

        let mut members = Vec::new();
        for change in regenerated.changes {
            match change {
                PatternChange::Remove(id) => commit.remove(DocId::Board, id)?,
                PatternChange::Add { item, member } => {
                    let id = item.uuid();
                    commit.add(DocId::Board, Item::Board(BoardItem::Track(item)))?;
                    if member {
                        members.push(id);
                    }
                }
            }
        }

        let pattern = regenerated.generator.pattern;
        let status = match pattern.status {
            TuningStatus::TooLong => "too_long",
            TuningStatus::TooShort => "too_short",
            TuningStatus::Tuned => "tuned",
        };
        report.push(json!({ "id": uuid.to_string(), "status": status, "tuning_length": pattern.tuning_length }));
        commit.modify(DocId::Board, uuid, |slot| {
            if let Item::Board(BoardItem::Generator(generator)) = slot {
                generator.pattern = pattern;
                generator.members.extend(members);
            }
        })?;
    }

    commit.output(json!({ "generators": report }));
    Ok(())
}
