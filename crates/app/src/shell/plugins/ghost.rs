use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use kelvin_cli::ax::Out;
use kelvin_engine::ax::{AxError, Fault};
use kelvin_engine::core::{Author, Diff, DocId, Parked};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::footprint::Footprint;
use serde_json::{Value, json};

use super::super::attach::Pending;
use super::super::model::Proposal;
use super::super::{BoardChange, State, View};

const RESULT_LINES: usize = 4;
const LINE_LIMIT: usize = 72;

pub struct ParkedChange {
    pub parked: Parked,
    pub board: Option<Arc<Board>>,
    pub on_board: Vec<Kiid>,
    pub label: String,
    pub author: Author,
    pub report: Value,
}

pub enum Change {
    Calls(Vec<kelvin_engine::core::Call>),
    Parked(Box<ParkedChange>),
}

fn placement(footprint: &Footprint) -> impl PartialEq + use<> {
    (footprint.pos, footprint.orient.degrees().to_bits(), footprint.layer, footprint.reference().to_string())
}

fn placements(board: &Board) -> HashMap<Kiid, impl PartialEq + use<>> {
    board.footprints.iter().map(|footprint| (footprint.uuid, placement(footprint))).collect()
}

fn noun(kind: &str, count: usize) -> String {
    let one = match kind {
        "segment" | "arc" => "track",
        "gr_line" => "line",
        "gr_text" => "text",
        "gr_rect" => "rectangle",
        "gr_circle" => "circle",
        "gr_poly" => "polygon",
        other => other,
    };
    let mut word = one.replace('_', " ");
    if count != 1 {
        match word.strip_suffix('y') {
            Some(stem) => word = format!("{stem}ies"),
            None if word.ends_with('s') => word.push_str("es"),
            None => word.push('s'),
        }
    }
    format!("{count} {word}")
}

fn counts(diff: &Diff, unmoved: &HashSet<Kiid>) -> String {
    let said: Vec<String> = [("Adds", &diff.added), ("Changes", &diff.modified), ("Removes", &diff.removed)]
        .into_iter()
        .filter_map(|(verb, changes)| {
            let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
            for change in changes {
                if !Kiid::parse(&change.id).is_some_and(|id| unmoved.contains(&id)) {
                    *kinds.entry(change.kind).or_default() += 1;
                }
            }
            let listed: Vec<String> = kinds.into_iter().map(|(kind, count)| noun(kind, count)).collect();
            (!listed.is_empty()).then(|| format!("{verb} {}.", listed.join(", ")))
        })
        .collect();
    said.join(" ")
}

fn short(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(list) if list.is_empty() => "none".to_string(),
        Value::Array(list) => match list.iter().map(|item| item.as_str().or_else(|| item["reference"].as_str())).collect::<Option<Vec<_>>>() {
            Some(names) if !names.is_empty() => names.join(", "),
            _ => format!("{} items", list.len()),
        },
        Value::Object(map) => map.iter().map(|(key, value)| format!("{} {}", key.replace('_', " "), short(value))).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

pub(super) fn result_lines(report: &Value) -> Vec<String> {
    let mut lines: Vec<String> = match &report["result"] {
        Value::Null => report["logs"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
        Value::Object(map) => map.iter().map(|(key, value)| format!("{}: {}", key.replace('_', " "), short(value))).collect(),
        other => vec![short(other)],
    };
    let more = lines.len().saturating_sub(RESULT_LINES);
    lines.truncate(RESULT_LINES);
    for line in &mut lines {
        if let Some((at, _)) = line.char_indices().nth(LINE_LIMIT) {
            line.truncate(at);
            line.push('\u{2026}');
        }
    }
    if more > 0 {
        lines.push(format!("and {more} more"));
    }
    lines
}

impl State {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn propose_parked(&mut self, mut parked: Parked, label: String, author: Author, session: u64, reply: Option<Sender<Result<Value, String>>>, named: Option<Out>, report: Value) {
        let Some(engine) = self.engine.as_mut() else { return };
        let board_name = engine.design().board.as_ref().map(|_| engine.design().name(DocId::Board));
        let before = engine.design().board.as_ref().map(|(_, board)| placements(board)).unwrap_or_default();
        let sheets = self.sheets.as_ref();
        let seen = engine.inspect_parked(&mut parked, |design, diff| {
            let on_board = |document: &str| board_name.as_deref() == Some(document);
            let touched = diff.added.iter().chain(&diff.modified).chain(&diff.removed).any(|change| on_board(&change.document));
            let board = touched.then(|| design.board_snapshot()).flatten();
            let after = board.as_ref().map(|board| placements(board)).unwrap_or_default();
            let mut lit = HashSet::new();
            let mut pours = HashSet::new();
            let mut unmoved = HashSet::new();
            for change in diff.added.iter().chain(&diff.modified) {
                let Some(id) = Kiid::parse(&change.id) else { continue };
                match change.kind {
                    "footprint" if before.get(&id).is_some_and(|was| after.get(&id) == Some(was)) => {
                        unmoved.insert(id);
                    }
                    "zone" => {
                        pours.insert(id);
                    }
                    _ => {
                        lit.insert(id);
                    }
                }
            }
            if lit.is_empty() {
                lit = pours;
            }
            let ids: Vec<Kiid> = diff.added.iter().chain(&diff.modified).chain(&diff.removed).filter(|change| on_board(&change.document)).filter_map(|change| Kiid::parse(&change.id)).collect();
            let sheet = design.schematic.as_ref().zip(sheets).and_then(|(schematic, sheets)| sheets.holding(schematic, &lit));
            (board, ids, lit, sheet, counts(diff, &unmoved))
        });
        let Ok((board, on_board, lit, sheet, summary)) = seen else { return };
        let name = match &author {
            Author::Agent { name } => name.clone(),
            Author::Human => "a plugin".to_string(),
        };
        self.doc.agent.proposal = Some(Proposal { title: label.clone(), author: name.clone(), summary, commands: result_lines(&report) });
        let shows_board = board.is_some();
        let change = Change::Parked(Box::new(ParkedChange { parked, board, on_board: on_board.clone(), label, author, report }));
        self.agents.pending = Some(Pending { session, author: name, change, changed: lit, bounds: None, named, reply });
        if shows_board {
            if self.ui.view != View::Board {
                self.set_view(View::Board);
            }
            self.refresh(BoardChange::Items(on_board));
        } else {
            self.set_view(View::Schematic);
            if let Some(sheet) = sheet.filter(|&k| self.sheets.as_ref().is_some_and(|s| s.current != k)) {
                self.go_to_sheet(sheet);
            } else {
                self.rebuild_sheet();
            }
        }
    }

    pub(in crate::shell) fn ghost_board(&self) -> Option<Arc<Board>> {
        match &self.agents.pending.as_ref()?.change {
            Change::Parked(change) => change.board.clone(),
            Change::Calls(_) => None,
        }
    }

    pub(in crate::shell) fn ghost_lit(&self) -> Option<&HashSet<Kiid>> {
        let pending = self.agents.pending.as_ref()?;
        match &pending.change {
            Change::Parked(change) if change.board.is_some() => Some(&pending.changed),
            _ => None,
        }
    }

    pub(in crate::shell) fn settle_parked(&mut self, change: ParkedChange, reply: Option<Sender<Result<Value, String>>>, named: Option<Out>, accept: bool) {
        let ParkedChange { parked, on_board, label, author, mut report, .. } = change;
        let answer = |value: Result<Value, String>| {
            if let Some(reply) = &reply {
                let _ = reply.send(value);
            }
        };
        if !accept {
            let refusal = AxError::new(Fault::Refused, Some(&label), "the user rejected the proposal; nothing changed", "ask the user what to change, or propose something else");
            answer(Err(named.map_or_else(|| refusal.cause.clone(), |out| out.error(&refusal))));
            self.toast("Proposal rejected", label, false);
            self.refresh(BoardChange::Items(on_board));
            return;
        }
        let Some(engine) = self.engine.as_mut() else { return };
        match engine.commit_parked(parked, &label, author) {
            Ok(applied) => {
                let board = self.board_change(&applied.diff);
                report["applied"] = json!(true);
                report["revision"] = json!(applied.revision);
                answer(Ok(match named {
                    Some(out) => super::agent::text(out.text(&report, &[])),
                    None => report,
                }));
                self.toast("Proposal accepted", format!("{label}. Undo takes it back."), true);
                self.refresh(board);
            }
            Err(stale) => {
                answer(Err(stale.to_string()));
                self.toast("Not applied", "The design changed after the run. Run it again.", false);
                self.refresh(BoardChange::Whole);
            }
        }
    }

    pub(super) fn drop_stale_proposal(&mut self) -> bool {
        let (Some(engine), Some(Pending { change: Change::Parked(change), .. })) = (&self.engine, &self.agents.pending) else { return false };
        if engine.is_current(&change.parked) {
            return false;
        }
        let Some(Pending { change: Change::Parked(change), reply, .. }) = self.agents.pending.take() else { return false };
        self.doc.agent.proposal = None;
        if let Some(reply) = reply {
            let _ = reply.send(Err("the user changed the design, so the proposal was dropped; run it again".into()));
        }
        self.toast("Proposal dropped", format!("The design changed. Run {} again.", change.label), false);
        self.refresh(BoardChange::Whole);
        true
    }
}
