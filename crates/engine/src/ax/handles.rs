use std::borrow::Cow;

use crate::core::Engine;
use crate::kiid::Kiid;
use crate::pcb::expr::item::all_items;
use crate::sch::screen::SchItem;

use super::error::{AxError, Fault};

const SHOWN: usize = 6;
const LONGER: usize = 10;
const SHORTEST: usize = 4;

fn key(uuid: Kiid) -> String {
    let hex: String = uuid.to_string().chars().filter(|c| *c != '-').collect::<String>().to_ascii_lowercase();
    hex.trim_start_matches('0').to_owned()
}

const LEGACY: usize = 8;

pub fn handle(uuid: Kiid) -> String {
    let key = key(uuid);
    let shown = if key.len() <= LEGACY { key.len() } else { SHOWN };
    format!("#{}", &key[..shown])
}

fn wanted(text: &str) -> Option<String> {
    let digits = text.strip_prefix("id:").unwrap_or(text).trim().strip_prefix('#')?;
    (digits.len() >= SHORTEST && digits.len() <= 32 && digits.bytes().all(|b| b.is_ascii_hexdigit())).then(|| digits.to_ascii_lowercase())
}

pub(super) fn every_id(engine: &Engine) -> Vec<Kiid> {
    let design = engine.design();
    let mut ids = Vec::new();
    if let Some((_, board)) = &design.board {
        ids.extend(all_items(board).into_iter().map(|item| item.uuid(board)));
    }
    if let Some(schematic) = &design.schematic {
        for path in &schematic.hierarchy {
            for item in &schematic.screens[path.screen].screen.items {
                ids.push(item.uuid());
                if let SchItem::Symbol(symbol) = item {
                    ids.extend(symbol.pins.iter().map(|pin| pin.uuid));
                }
            }
        }
    }
    ids
}

pub fn lookup(engine: &Engine, text: &str) -> Result<Option<Kiid>, AxError> {
    let Some(digits) = wanted(text) else { return Ok(None) };
    let mut found: Vec<Kiid> = every_id(engine).into_iter().filter(|uuid| key(*uuid).starts_with(&digits)).collect();
    found.sort_by_key(|uuid| uuid.to_string());
    found.dedup();
    match found.as_slice() {
        [one] => Ok(Some(*one)),
        [] => Err(AxError::new(Fault::NotFound, Some(text), "no item of the design has an id that starts with these digits", "check lists the handles of its violations; find with fields [id] lists full ids")),
        many => {
            let longer: Vec<String> = many.iter().map(|uuid| format!("#{}", &key(*uuid)[..key(*uuid).len().min(LONGER)])).collect();
            Err(AxError::new(Fault::Ambiguous, Some(text), format!("{} items have an id that starts with {text}: {}", many.len(), longer.join(", ")), "pass one of the longer handles, or the full id").choices(longer))
        }
    }
}

pub fn expanded<'a>(engine: &Engine, text: &'a str) -> Result<Cow<'a, str>, AxError> {
    Ok(match lookup(engine, text)? {
        Some(uuid) => Cow::Owned(format!("id:{uuid}")),
        None => Cow::Borrowed(text),
    })
}
