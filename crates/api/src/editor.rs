// Port of KiCad 10.0.8 common/api/api_handler_editor.cpp: the commits of API clients, and the checks that every editor
// handler makes.

use std::collections::{BTreeMap, BTreeSet};

use kelvin_engine::core::pcb_item::BoardItem;
use kelvin_engine::core::typed_items::{Typed, REPLACE_TYPED};
use kelvin_engine::core::{Author, Call, Engine, Transaction};
use kelvin_engine::import::common::render_cache::fill_footprint_render_caches;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::footprint::Footprint;

use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::ApiResponseStatus;
use crate::server::bad_request;

const DEFAULT_COMMIT_MESSAGE: &str = "Modification from API";

#[derive(Default)]
pub struct PendingCommit {
    pub calls: Vec<Call>,
    pub footprints: BTreeMap<Kiid, Footprint>,
    pub nets: Option<Vec<String>>,
    pub typed: Vec<BoardItem>,
}

#[derive(Default)]
pub struct Commits {
    commits: BTreeMap<String, (Kiid, PendingCommit)>,
    active_clients: BTreeSet<String>,
}

impl Commits {
    pub fn is_active(&self, client: &str) -> bool {
        self.active_clients.contains(client)
    }

    pub fn staged_calls(&self) -> usize {
        self.commits.values().map(|(_, pending)| pending.calls.len()).sum()
    }

    pub fn current(&mut self, client: &str) -> &mut PendingCommit {
        &mut self.commits.entry(client.to_string()).or_insert_with(|| (Kiid::random(), PendingCommit::default())).1
    }

    pub fn push(&mut self, engine: &mut Engine, client: &str, message: &str) -> Result<(), ApiResponseStatus> {
        self.active_clients.remove(client);
        let Some((_, pending)) = self.commits.remove(client) else {
            return Ok(());
        };
        let mut calls = pending.calls;
        let nets = pending.nets.unwrap_or_else(|| board_nets(engine));
        let mut typed = pending.typed;
        for mut footprint in pending.footprints.into_values() {
            let board = &engine.design().board.as_ref().expect("a staged footprint belongs to a board").1;
            fill_footprint_render_caches(board, &mut footprint);
            calls.push(Call { command: REPLACE_TYPED.to_string(), args: serde_json::json!({ "index": typed.len() }) });
            typed.push(BoardItem::Footprint(footprint));
        }
        if calls.is_empty() {
            return Ok(());
        }
        let label = if message.is_empty() { DEFAULT_COMMIT_MESSAGE } else { message };
        let transaction = Transaction { label: label.to_string(), author: Author::Agent { name: client.to_string() }, calls };
        engine.apply_typed(transaction, Typed { nets: Some(nets), items: typed }).map(|_| ()).map_err(|error| bad_request(error.to_string()))
    }

    pub fn begin(&mut self, client: &str) -> Result<cmd::BeginCommitResponse, ApiResponseStatus> {
        if self.commits.contains_key(client) {
            return Err(bad_request(format!("the client {client} already has a commit in progress")));
        }
        let id = Kiid::random();
        self.commits.insert(client.to_string(), (id, PendingCommit::default()));
        self.active_clients.insert(client.to_string());
        Ok(cmd::BeginCommitResponse { id: Some(ct::Kiid { value: id.to_string() }) })
    }

    pub fn end(&mut self, engine: &mut Engine, client: &str, request: &cmd::EndCommit) -> Result<cmd::EndCommitResponse, ApiResponseStatus> {
        let Some((id, _)) = self.commits.get(client) else {
            return Err(bad_request(format!("the client {client} does not has a commit in progress")));
        };
        match request.action() {
            cmd::CommitAction::CmaDrop => {
                self.commits.remove(client);
                self.active_clients.remove(client);
            }
            cmd::CommitAction::CmaCommit => {
                let requested = request.id.as_ref().map_or("", |id| id.value.as_str());
                if requested != id.to_string() {
                    return Err(bad_request(format!("the id {requested} does not match the commit in progress")));
                }
                self.push(engine, client, &request.message)?;
            }
            _ => {}
        }
        Ok(cmd::EndCommitResponse {})
    }
}

fn board_nets(engine: &Engine) -> Vec<String> {
    engine.design().board.as_ref().map_or_else(Vec::new, |(_, board)| board.nets.clone())
}

pub fn reject_if_multiple_editors(engine: &Engine, func_name: &str) -> Option<ApiResponseStatus> {
    let design = engine.design();
    let editors = usize::from(design.board.is_some()) + usize::from(design.schematic.is_some());
    (editors > 1).then(|| bad_request(format!("{func_name} without a document specified is not allowed when multiple editors are open")))
}
