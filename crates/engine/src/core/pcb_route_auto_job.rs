use std::sync::Arc;

use serde_json::Value;

use super::args::Args;
use super::commands::CommandDef;
use super::commit::Commit;
use super::job::Job;
use super::pcb_route::RouterInputs;
use super::pcb_route_auto::{AUTOROUTE, Plan, Routed, keep, route};
use super::{CommandError, Engine, Stamp};
use crate::pcb::board::Board;

pub struct AutorouteInput {
    plan: Plan,
    board: Arc<Board>,
    inputs: RouterInputs,
    of: Stamp,
}

pub struct Autorouted {
    routed: Routed,
    of: Stamp,
}

impl Engine {
    pub fn autoroute_input(&self, args: &Value) -> Result<AutorouteInput, CommandError> {
        let plan = Plan::read(self.design(), &Args::parse(AUTOROUTE.args, args)?)?;
        let Some((_, board)) = &self.design().board else {
            return Err(CommandError::Refused("the design has no board".to_string()));
        };
        Ok(AutorouteInput { plan, board: board.clone(), inputs: RouterInputs::of(self.design(), self.project.as_ref(), None, None), of: self.stamp() })
    }

    pub fn hand_over_autorouted(&mut self, done: Autorouted) -> bool {
        let current = done.of == self.stamp();
        if current {
            self.pending_autoroute = Some(done.routed);
        }
        current
    }
}

impl AutorouteInput {
    pub fn run(self, job: &Job) -> Result<Autorouted, CommandError> {
        job.begin(self.plan.len());
        let tool = self.inputs.build(&self.board)?;
        let (routed, _) = route(&self.plan, &self.board, &self.inputs, tool, job)?;
        Ok(Autorouted { routed, of: self.of })
    }
}

pub(super) const MERGE_AUTOROUTED: CommandDef = CommandDef {
    name: "board.merge_autorouted",
    effects: &[],
    title: "Autoroute",
    description: "Internal: puts the tracks that a background autoroute made (`Engine::hand_over_autorouted`) into the board as one undo step. It fails without them.",
    args: &[],
    kicad_actions: &[],
    run: merge_autorouted,
};

fn merge_autorouted(commit: &mut Commit, _args: &Args) -> Result<(), CommandError> {
    let routed = commit.take_pending_autoroute().ok_or_else(|| CommandError::Refused("no autoroute result waits".to_string()))?;
    keep(commit, routed)
}
