use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

use crate::core::{Applied, ArgKind, Author, BatchError, Call, CommandError, Diff, Engine, ItemChange, Transaction, describe, find_command};
use crate::kiid::Kiid;
use crate::sch::screen::SchItem;

use super::error::{AxError, Fault};
use super::names::{Names, design_uuid_name, uuid_name};
use super::{Hint, nm_of};

const BOARD_FAMILIES: [&str; 8] = ["board", "board_item", "footprint", "footprint_item", "zone", "route", "pcb", "drc"];
const SCHEMATIC_FAMILIES: [&str; 13] = ["schematic", "sch", "sch_item", "symbol", "sheet", "sheet_pin", "wire", "bus", "label", "annotation", "pin", "erc", "text"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Board,
    Schematic,
    Either,
}

pub fn resolve(engine: &Engine, names: &Names, calls: &[Call]) -> Result<Vec<Call>, AxError> {
    calls.iter().enumerate().map(|(index, call)| resolve_call(engine, names, call).map_err(|error| at_call(error, index, &call.command))).collect()
}

fn at_call(mut error: AxError, index: usize, command: &str) -> AxError {
    error.cause = format!("calls[{index}] ({command}): {}", error.cause);
    error
}

fn resolve_call(engine: &Engine, names: &Names, call: &Call) -> Result<Call, AxError> {
    let Some(def) = find_command(&call.command) else {
        return Err(AxError::new(Fault::NotFound, Some(&call.command), "no engine command has this name", format!("search {{query: {:?}}} finds commands by words", call.command.replace(['.', '_'], " "))));
    };
    let Value::Object(given) = &call.args else {
        return Ok(call.clone());
    };
    let family = call.command.split('.').next().unwrap_or_default();
    let side = if BOARD_FAMILIES.contains(&family) {
        Side::Board
    } else if SCHEMATIC_FAMILIES.contains(&family) {
        Side::Schematic
    } else {
        Side::Either
    };
    let mut args = given.clone();
    for arg in def.args {
        let Some(value) = args.get_mut(arg.name) else { continue };
        let resolved = match arg.kind {
            ArgKind::Id => match value.as_str().filter(|text| Kiid::parse(text).is_none()) {
                Some(name) => match ids_of(engine, names, name, side)?.as_slice() {
                    [one] => Some(Value::String(one.to_string())),
                    many => {
                        return Err(AxError::new(
                            Fault::Ambiguous,
                            Some(name),
                            format!("the name stands for {} items and `{}` takes one", many.len(), arg.name),
                            "pass one id; find with fields [id] lists them",
                        ));
                    }
                },
                None => None,
            },
            ArgKind::Ids => match value.as_array() {
                Some(list) if list.iter().any(|item| item.as_str().is_some_and(|text| Kiid::parse(text).is_none())) => {
                    let mut ids = Vec::new();
                    for item in list {
                        match item.as_str() {
                            Some(text) if Kiid::parse(text).is_none() => ids.extend(ids_of(engine, names, text, side)?.into_iter().map(|id| Value::String(id.to_string()))),
                            _ => ids.push(item.clone()),
                        }
                    }
                    Some(Value::Array(ids))
                }
                _ => None,
            },
            ArgKind::Integer => value.as_str().map(|text| length(arg.name, text)).transpose()?.map(Value::from),
            ArgKind::Point | ArgKind::Box | ArgKind::Points => lengths_in(arg.name, value)?,
            _ => None,
        };
        if let Some(resolved) = resolved {
            *value = resolved;
        }
    }
    Ok(Call { command: call.command.clone(), args: Value::Object(args) })
}

fn lengths_in(name: &str, value: &Value) -> Result<Option<Value>, AxError> {
    match value {
        Value::String(text) => length(name, text).map(|length| Some(Value::from(length))),
        Value::Array(items) => {
            let mut changed = false;
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match lengths_in(name, item)? {
                    Some(resolved) => {
                        changed = true;
                        out.push(resolved);
                    }
                    None => out.push(item.clone()),
                }
            }
            Ok(changed.then_some(Value::Array(out)))
        }
        _ => Ok(None),
    }
}

fn length(name: &str, text: &str) -> Result<i64, AxError> {
    nm_of(text).ok_or_else(|| AxError::argument(name, format!("{text:?} is not a length"), "write a number of nanometres, or a length with its unit such as \"2.54mm\", \"10mil\" or \"0.1in\""))
}

fn ids_of(engine: &Engine, names: &Names, name: &str, side: Side) -> Result<Vec<Kiid>, AxError> {
    let design = engine.design();
    let (side, name) = match name.split_once(':') {
        Some(("pcb", rest)) => (Side::Board, rest),
        Some(("sch", rest)) => (Side::Schematic, rest),
        _ => (side, name),
    };
    let (reference, pad) = match name.rsplit_once('.') {
        Some((reference, pad)) if !names.is_part(name) && !names.is_symbol(name) && !pad.is_empty() => (reference, Some(pad)),
        _ => (name, None),
    };
    let on_board = design.board.is_some() && names.is_part(reference);
    let on_sheet = names.is_symbol(reference);
    let side = match side {
        Side::Either if on_board && on_sheet => {
            return Err(AxError::new(
                Fault::Ambiguous,
                Some(name),
                "the name is a footprint on the board and a symbol in the schematic",
                format!("write pcb:{name} for the footprint or sch:{name} for the symbol"),
            ));
        }
        Side::Either if on_sheet => Side::Schematic,
        Side::Either => Side::Board,
        side => side,
    };
    match (side, pad) {
        (Side::Schematic, pad) => {
            let schematic = design.schematic.as_ref().ok_or_else(AxError::no_schematic)?;
            let mut ids = Vec::new();
            for at in names.symbols(reference)? {
                let SchItem::Symbol(symbol) = &schematic.screens[at.screen].screen.items[at.item] else { unreachable!("the index names a symbol") };
                match pad {
                    Some(number) => ids.extend(symbol.pins.iter().filter(|pin| pin.number == number).map(|pin| pin.uuid)),
                    None => ids.push(symbol.uuid),
                }
            }
            ids.sort();
            ids.dedup();
            if ids.is_empty() {
                return Err(AxError::new(Fault::NotFound, Some(name), format!("{reference} has no pin {}", pad.unwrap_or_default()), format!("summary {{of: {reference:?}}} lists its pins")));
            }
            Ok(ids)
        }
        (_, None) => {
            let board = design.board.as_ref().map(|(_, board)| board).ok_or_else(AxError::no_board)?;
            Ok(vec![board.footprints[names.part(reference)? as usize].uuid])
        }
        (_, Some(_)) => {
            let board = design.board.as_ref().map(|(_, board)| board).ok_or_else(AxError::no_board)?;
            let (footprint, pads) = names.pads(board, name)?;
            Ok(pads.into_iter().map(|pad| board.footprints[footprint as usize].pads[pad as usize].uuid).collect())
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Edited {
    pub revision: u64,
    pub applied: bool,
    pub description: String,
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Changed>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub output: Vec<Value>,
    #[serde(skip)]
    pub next: Vec<Hint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Changed {
    pub change: &'static str,
    pub item: String,
    pub kind: &'static str,
}

pub const LISTED_CHANGES: usize = 20;

pub fn edit(engine: &mut Engine, names: &Names, calls: &[Call], preview: bool, author: Author) -> Result<Edited, AxError> {
    let calls = resolve(engine, names, calls)?;
    let label = describe(&calls);
    if preview {
        let (diff, seen) = engine
            .preview_batch_with(&calls, |design, diff| {
                let listed = diff.added.iter().chain(&diff.modified).take(LISTED_CHANGES);
                listed.filter_map(|item| Kiid::parse(&item.id).map(|uuid| (item.id.clone(), design_uuid_name(design, uuid)))).collect::<HashMap<String, String>>()
            })
            .map_err(batch_error)?;
        let name = |id: &str| seen.get(id).cloned().or_else(|| Kiid::parse(id).map(|uuid| uuid_name(engine, uuid))).unwrap_or_else(|| id.to_owned());
        return Ok(edited(engine.revision(), false, label, &diff, Vec::new(), name));
    }
    let before: HashMap<Kiid, String> = mentioned(&calls).into_iter().map(|uuid| (uuid, uuid_name(engine, uuid))).collect();
    let applied = engine.apply(Transaction { label, author, calls }).map_err(batch_error)?;
    let name = |id: &str| match Kiid::parse(id) {
        Some(uuid) => before.get(&uuid).cloned().unwrap_or_else(|| uuid_name(engine, uuid)),
        None => id.to_owned(),
    };
    Ok(edited(applied.revision, true, applied.description, &applied.diff, applied.output, name))
}

pub fn named(engine: &Engine, applied: &Applied) -> Edited {
    let name = |id: &str| Kiid::parse(id).map_or_else(|| id.to_owned(), |uuid| uuid_name(engine, uuid));
    edited(applied.revision, true, applied.description.clone(), &applied.diff, applied.output.clone(), name)
}

pub fn undone(engine: &Engine, applied: &Applied, redo: bool) -> Edited {
    let mut edited = named(engine, applied);
    edited.next.retain(|hint| hint.tool != "undo");
    edited.next.push(if redo { Hint::new("undo", "take it back again") } else { Hint::new("undo", "make the change again").arg("redo", true) });
    edited
}

fn mentioned(calls: &[Call]) -> Vec<Kiid> {
    let mut ids = Vec::new();
    for call in calls {
        let Some(def) = find_command(&call.command) else { continue };
        for arg in def.args.iter().filter(|arg| matches!(arg.kind, ArgKind::Id | ArgKind::Ids)) {
            match call.args.get(arg.name) {
                Some(Value::String(text)) => ids.extend(Kiid::parse(text)),
                Some(Value::Array(list)) => ids.extend(list.iter().filter_map(Value::as_str).filter_map(Kiid::parse)),
                _ => {}
            }
        }
    }
    ids
}

fn edited(revision: u64, applied: bool, description: String, diff: &Diff, output: Vec<Value>, name: impl Fn(&str) -> String) -> Edited {
    let named = |change: &'static str, item: &ItemChange| Changed { change, item: name(&item.id), kind: item.kind };
    let items: Vec<Changed> = diff
        .added
        .iter()
        .map(|item| named("added", item))
        .chain(diff.modified.iter().map(|item| named("changed", item)))
        .chain(diff.removed.iter().map(|item| named("removed", item)))
        .take(LISTED_CHANGES)
        .collect();
    let mut next = Vec::new();
    let parts: Vec<String> = items.iter().filter(|item| item.kind == "footprint" && item.change != "removed").map(|item| item.item.clone()).take(8).collect();
    if !parts.is_empty() {
        next.push(Hint::new("check", "DRC around the changed parts").arg("parts", serde_json::json!(parts)));
    }
    if applied {
        next.push(Hint::new("undo", "take the change back"));
    } else if !diff.is_empty() {
        next.push(Hint::new("edit", "apply the same calls").arg("preview", false));
    }
    Edited { revision, applied, description, added: diff.added.len(), changed: diff.modified.len(), removed: diff.removed.len(), items, output, next }
}

pub fn batch_error(error: BatchError) -> AxError {
    let hint = match &error.error {
        CommandError::UnknownCommand(_) => "search finds the command by words".to_owned(),
        CommandError::Argument { name, .. } => format!("search {{query: {:?}}} shows the arguments; `{name}` is wrong", error.command),
        CommandError::UnknownItem(_) => "the id is not in the design; find lists items with fields [id]".to_owned(),
        CommandError::UnknownProperty(_) => format!("query {{name: \"item.properties\"}} lists the properties of the item ({})", error.command),
        _ => "nothing changed; fix the call and send the batch again".to_owned(),
    };
    AxError { error: Fault::Refused, target: Some(format!("calls[{}] {}", error.index, error.command)), cause: error.error.to_string(), hint }
}
