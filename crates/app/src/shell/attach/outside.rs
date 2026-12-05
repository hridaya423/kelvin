use std::sync::mpsc::Sender;

use kelvin_cli::ax::{Out, Syntax};
use kelvin_cli::codemode;
use kelvin_engine::ax::{self as facade, Edited};
use kelvin_engine::core::{Applied, Author, Call, Diff, Engine, QUERIES, Transaction, describe};
use kelvin_plugins::Failure;
use serde_json::Value;

use super::{BoardChange, State, to_value, tool_name};

pub(super) fn said(failure: &Failure, named: Option<Out>) -> String {
    match named {
        Some(out) => codemode::failed(failure, &[], out),
        None => failure.to_string(),
    }
}

pub(super) fn barred(tool: &str, args: &Value) -> Option<String> {
    let mcp = Some(Out { format: Default::default(), syntax: Syntax::Mcp });
    let queried = match tool {
        "query" => args["name"].as_str().and_then(|name| kelvin_plugins::query_writes(name, &args["args"])),
        _ => QUERIES.iter().find(|def| tool_name(def.name) == tool).and_then(|def| kelvin_plugins::query_writes(def.name, args)),
    };
    if let Some(failure) = queried {
        return Some(said(&failure, mcp));
    }
    let previews = tool == "preview_batch" || (tool == "edit" && args["preview"].as_bool() == Some(true));
    let calls = previews.then(|| serde_json::from_value::<Vec<Call>>(args["calls"].clone()).ok()).flatten()?;
    kelvin_plugins::refused_in_preview(&calls).err().map(|failure| said(&failure, mcp.filter(|_| tool == "edit")))
}

pub(super) fn apply_for_agent(engine: &mut Engine, calls: Vec<Call>, agent: Author, named: Option<Out>) -> Result<(Value, Applied), (String, String)> {
    match named {
        Some(out) => facade::apply_resolved(engine, calls, agent).map(|(edited, applied)| (serde_json::json!({ "text": out.text(&edited, &edited.next) }), applied)).map_err(|error| (out.error(&error), error.cause)),
        None => engine.apply(Transaction { label: describe(&calls), author: agent, calls }).map(|applied| (to_value(&applied), applied)).map_err(|error| (error.to_string(), error.to_string())),
    }
}

impl State {
    pub(super) fn nothing_to_review(&mut self, session: u64, calls: Vec<Call>, named: Option<Out>, reply: Sender<Result<Value, String>>, diff: Diff) {
        if kelvin_plugins::runs_alone(&calls) {
            let author = self.agent_name(session);
            return self.run_alone(calls, author, named, reply);
        }
        let revision = self.engine.as_ref().map_or(0, Engine::revision);
        let _ = reply.send(Ok(match named {
            Some(out) => {
                let unchanged = Edited { revision, applied: false, description: describe(&calls), warnings: Vec::new(), added: 0, changed: 0, removed: 0, unrouted: None, items: Vec::new(), output: Vec::new(), next: Vec::new() };
                serde_json::json!({ "text": out.text(&unchanged, &[]) })
            }
            None => serde_json::json!({ "diff": diff }),
        }));
    }

    fn run_alone(&mut self, calls: Vec<Call>, author: String, named: Option<Out>, reply: Sender<Result<Value, String>>) {
        let title = describe(&calls);
        let engine = self.engine.as_mut().expect("a proposal needs a project");
        let board = match apply_for_agent(engine, calls, Author::Agent { name: author.clone() }, named) {
            Ok((answer, applied)) => {
                let board = self.board_change(&applied.diff);
                let _ = reply.send(Ok(answer));
                self.toast("Run for an agent", format!("{title}, by {author}."), true);
                board
            }
            Err((answer, cause)) => {
                let _ = reply.send(Err(answer));
                let words = self.refusal_words(cause);
                self.toast("The agent's call failed", words, false);
                BoardChange::None
            }
        };
        self.refresh(board);
    }
}

#[cfg(test)]
mod tests;
