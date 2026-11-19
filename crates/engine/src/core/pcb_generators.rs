// Port of KiCad 10.0.8 pcbnew/tools/generator_tool.cpp (RegenerateAllOfType, RegenerateSelected and GenEditAction),
// and of the lone-generator branch of EDIT_TOOL::doMoveSelection in pcbnew/tools/edit_tool_move_fct.cpp.

use std::path::PathBuf;

use serde_json::{json, Value as Json};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::generator::TuningStatus;
use crate::router::pcb_tuning_pattern::{self, regenerate, PatternChange};

use super::CommandError;
use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_align::refuse_locked;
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

pub(super) const MOVE: CommandDef = CommandDef {
    name: "board.move_tuning_pattern",
    title: "Move a tuning pattern",
    description: "Moves one tuning pattern by an offset, as KiCad's Move tool does with a lone pattern: the pattern's \
                  ends move, its tracks and base lines stay, and the router tunes the line again between the moved \
                  ends, so that the pattern slides along its line. A locked pattern makes KiCad move nothing, and \
                  the command is refused; so is a pattern that tunes in the time domain or that has no base line. \
                  board_item.move_exact moves a pattern with its tracks. The output gives the pattern's tuning \
                  status and tuned length in nanometres.",
    args: &[
        ArgDef::new("id", ArgKind::Id, "The tuning pattern.").required(),
        ArgDef::new("dx", ArgKind::Integer, "The offset to the right, in nanometres.").default("0"),
        ArgDef::new("dy", ArgKind::Integer, "The offset down, in nanometres.").default("0"),
    ],
    kicad_actions: &["pcbnew.Generator.genStartEdit", "pcbnew.Generator.genUpdateEdit", "pcbnew.Generator.genFinishEdit"],
    run: move_tuning_pattern,
};

/// The board file's rules and the board editor's auto track width, which the router adapter reads.
fn router_settings(commit: &Commit) -> (Option<PathBuf>, bool) {
    let use_connected_track_width =
        commit.project().and_then(|p| p.local_settings.as_ref()).is_none_or(|settings| settings.board().auto_track_width);
    let rules_path = commit.design().file(DocId::Board).with_extension("kicad_dru");
    (rules_path.is_file().then_some(rules_path), use_connected_track_width)
}

fn is_generator(commit: &Commit, id: Kiid) -> bool {
    commit.design().pcb().generators.iter().any(|generator| generator.uuid == id)
}

/// `EditStart`, `Move`, `Update` and `EditFinish` of the generator `uuid` on the board as the commit holds it, and the
/// commit's changes: the router's removals and additions, the new members and the new properties. The output entry
/// gives the tuning status and length.
fn edit(commit: &mut Commit, uuid: Kiid, movement: V2) -> Result<Json, CommandError> {
    let (rules_path, use_connected_track_width) = router_settings(commit);
    let board = commit.design().pcb();
    let generator = board.generators.iter().find(|generator| generator.uuid == uuid).expect("the generator is on the board");
    let project_file = commit.project().map(|p| &p.file);
    let regenerated = regenerate(board, project_file, rules_path.as_deref(), use_connected_track_width, generator, movement)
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
    let entry = json!({ "id": uuid.to_string(), "status": status, "tuning_length": pattern.tuning_length });
    commit.modify(DocId::Board, uuid, |slot| {
        if let Item::Board(BoardItem::Generator(generator)) = slot {
            generator.pattern = pattern;
            generator.members.extend(members);
        }
    })?;
    Ok(entry)
}

fn regenerate_generators(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let ids: Vec<Kiid> = match args.opt_ids("ids") {
        Some(ids) => {
            if let Some(id) = ids.iter().find(|id| !is_generator(commit, **id)) {
                return Err(CommandError::argument("ids", format!("{id} is not a generator of the board")));
            }
            ids.to_vec()
        }
        None => commit.design().pcb().generators.iter().map(|generator| generator.uuid).collect(),
    };

    let mut report = Vec::new();
    for uuid in ids {
        report.push(edit(commit, uuid, V2::ZERO)?);
    }

    commit.output(json!({ "generators": report }));
    Ok(())
}

fn move_tuning_pattern(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    if !is_generator(commit, id) {
        return Err(CommandError::argument("id", format!("{id} is not a generator of the board")));
    }
    refuse_locked(commit, &[id], "moves")?;
    let movement = commit.design().offset(DocId::Board, args.int("dx"), args.int("dy"))?;
    let entry = edit(commit, id, movement)?;
    commit.output(entry);
    Ok(())
}

/// The generator-only branch of `EDIT_TOOL::DeleteItems`: `genRemove` for each generator in turn, each on the board
/// that the previous one left. The generator goes, and its tuned lines go back to their base lines.
pub(super) fn remove_generators(commit: &mut Commit, ids: &[Kiid]) -> Result<(), CommandError> {
    let (rules_path, use_connected_track_width) = router_settings(commit);

    for &uuid in ids {
        let board = commit.design().pcb();
        let generator = board.generators.iter().find(|generator| generator.uuid == uuid).expect("the generator is on the board");
        let project_file = commit.project().map(|p| &p.file);
        let changes = pcb_tuning_pattern::remove(board, project_file, rules_path.as_deref(), use_connected_track_width, generator)
            .map_err(|reason| CommandError::Refused(format!("generator {uuid}: {reason}")))?;

        commit.remove(DocId::Board, uuid)?;
        for change in changes {
            match change {
                PatternChange::Remove(id) => commit.remove(DocId::Board, id)?,
                PatternChange::Add { item, .. } => commit.add(DocId::Board, Item::Board(BoardItem::Track(item)))?,
            }
        }
    }

    Ok(())
}
