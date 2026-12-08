// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (a single-track route of ROUTER_TOOL::MainLoop and
// performRouting, as one call) on the board adapter of pcbnew/router/pns_kicad_iface.cpp.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::SystemTime;

use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::layer::PcbLayerId;
use crate::project::layer_pairs::LayerPairSettings;
use crate::project::project_file::ProjectFile;
use crate::project::Project;
use crate::router::pns_item::NetHandle;
use crate::router::pns_kicad_iface::{net_handle, BoardChange, SizeChoice};
use crate::router::pns_routing_settings::PnsMode;
use crate::router::router_tool::{RouteFailure, RouterTool};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::pcb_item::BoardItem;
use super::pcb_route_why::{self, Request};
use super::pcb_route_pair::anchor_point;
use super::CommandError;

pub(super) const ROUTE: CommandDef = CommandDef {
    name: "board.route",
    effects: &[],
    title: "Route a track",
    description: "Routes one track with KiCad's push-and-shove router, as a click at `from` and a click at `to` do in \
                  the board editor: the route starts on the pad, via or track at `from`, and it is committed only when \
                  it reaches an item of its net at `to`. The router keeps the board's design rules; in shove mode it \
                  may move other tracks and vias. Without a width, the width is the start track's width, or the width \
                  of the narrowest track at the start via or pad, when the project's automatic track width is on (the \
                  default); else the track width of the net class. A route that does not reach `to` is refused with \
                  the point where it stops in mm, the item that blocks it by name, and what to try next.",
    args: &[
        ArgDef::new("from", ArgKind::Anchor, "The start: a pad name such as C50.1, or [x, y] in nanometres on a pad, via or track.").required(),
        ArgDef::new("to", ArgKind::Anchor, "The end: a pad name such as U2.14, or [x, y] in nanometres on a pad, via or track.").required(),
        ArgDef::new("net", ArgKind::Text, "A net name: only an item of this net starts the route."),
        ArgDef::new(
            "layer",
            ArgKind::Text,
            "The active copper layer, such as F.Cu: the route runs on it when the start item is on it, else on the \
             start item's first layer.",
        )
        .default("\"F.Cu\""),
        ArgDef::new("width", ArgKind::Integer, "The track width in nanometres; without it, the width that KiCad's router takes."),
        ArgDef::new("mode", ArgKind::Text, "The router mode.")
            .default("\"walkaround\"")
            .values(&["walkaround", "shove", "mark_obstacles"]),
    ],
    kicad_actions: &[
        "pcbnew.InteractiveRouter.SingleTrack",
        "pcbnew.InteractiveRouter.WalkaroundMode",
        "pcbnew.InteractiveRouter.ShoveMode",
        "pcbnew.InteractiveRouter.HighlightMode",
    ],
    run: route,
};

pub(super) fn point(args: &Args, name: &str) -> Result<V2, CommandError> {
    let [x, y] = args.point(name);
    match (i32::try_from(x), i32::try_from(y)) {
        (Ok(x), Ok(y)) => Ok(V2::new(x, y)),
        _ => Err(CommandError::argument(name, format!("[{x}, {y}] is outside the board coordinate range"))),
    }
}

pub(super) fn copper_layer(board: &Board, name: &str) -> Result<PcbLayerId, CommandError> {
    board
        .enabled_layers
        .cu_stack()
        .into_iter()
        .find(|&layer| board.layer_name(layer) == name || layer.standard_name() == name)
        .ok_or_else(|| CommandError::argument("layer", format!("{name:?} is not an enabled copper layer of the board")))
}

pub(super) fn mode(name: &str) -> PnsMode {
    match name {
        "shove" => PnsMode::Shove,
        "mark_obstacles" => PnsMode::MarkObstacles,
        _ => PnsMode::Walkaround,
    }
}

pub(super) fn net(board: &Board, name: Option<&str>) -> Result<NetHandle, CommandError> {
    match name {
        Some(name) => {
            let code = board.find_net_by_name(name).ok_or_else(|| CommandError::argument("net", format!("the board has no net {name:?}")))?;
            Ok(net_handle(code))
        }
        None => Ok(NetHandle::NULL),
    }
}

pub(super) fn size(args: &Args, name: &str) -> Result<Option<i32>, CommandError> {
    args.opt_int(name)
        .map(|value| i32::try_from(value).ok().filter(|&v| v > 0).ok_or_else(|| CommandError::argument(name, format!("{value} is not a size"))))
        .transpose()
}

pub(super) fn refusal(failure: RouteFailure) -> CommandError {
    let RouteFailure { reason, at, blocking } = failure;
    let blocked = blocking.map_or(String::new(), |item| format!(", blocked by item {}", item.uuid));
    CommandError::Refused(format!("{reason}: the route stops at [{}, {}]{blocked}", at.x, at.y))
}

fn auto_track_width(project: Option<&Project>) -> bool {
    project.and_then(|p| p.local_settings.as_ref()).is_none_or(|settings| settings.board().auto_track_width)
}

pub(super) fn default_sizes(project: Option<&Project>) -> SizeChoice {
    SizeChoice::new(project.map(|p| &p.file), auto_track_width(project))
}

pub(super) fn router_tool(design: &Design, project: Option<&Project>, size_choice: Option<SizeChoice>, layer_pairs: Option<LayerPairSettings>) -> Result<RouterTool, CommandError> {
    RouterInputs::of(design, project, size_choice, layer_pairs).build(design.pcb())
}

pub(super) const REUSING_COMMANDS: &[&str] = &["board.route", "board.autoroute_selected", "board.autoroute"];

pub(super) fn command_tool(commit: &mut Commit) -> Result<RouterTool, CommandError> {
    match commit.take_route_tool() {
        Some(mut tool) => {
            let project = commit.project();
            tool.reset_session(default_sizes(project), LayerPairSettings::from_project(project.map(|p| &p.file)), RouterTool::command_settings());
            Ok(tool)
        }
        None => router_tool(commit.design(), commit.project(), None, None),
    }
}

pub(super) fn finish_command(commit: &mut Commit, mut tool: RouterTool, changes: Vec<BoardChange>) -> Result<(), CommandError> {
    let reusable = tool.idle() && tool.committed(&changes);
    apply(commit, changes)?;
    if reusable {
        commit.give_route_tool(tool);
    }
    Ok(())
}

#[derive(Clone, PartialEq)]
pub(super) struct RouterInputs {
    project_file: Option<ProjectFile>,
    auto_track_width: bool,
    rules: Option<(PathBuf, Option<SystemTime>, u64)>,
    size_choice: Option<SizeChoice>,
    layer_pairs: Option<LayerPairSettings>,
}

impl RouterInputs {
    pub(super) fn of(design: &Design, project: Option<&Project>, size_choice: Option<SizeChoice>, layer_pairs: Option<LayerPairSettings>) -> RouterInputs {
        let path = design.file(DocId::Board).with_extension("kicad_dru");
        let rules = std::fs::metadata(&path).ok().filter(|m| m.is_file()).map(|m| (m.modified().ok(), m.len()));
        RouterInputs {
            project_file: project.map(|p| p.file.clone()),
            auto_track_width: auto_track_width(project),
            rules: rules.map(|(modified, len)| (path, modified, len)),
            size_choice,
            layer_pairs,
        }
    }

    pub(super) fn project_file(&self) -> Option<&ProjectFile> {
        self.project_file.as_ref()
    }

    pub(super) fn rules_path(&self) -> Option<&Path> {
        self.rules.as_ref().map(|(path, ..)| path.as_path())
    }

    pub(super) fn auto_track_width(&self) -> bool {
        self.auto_track_width
    }

    pub(super) fn same_rules(&self, other: &RouterInputs) -> bool {
        self.project_file == other.project_file && self.auto_track_width == other.auto_track_width && self.rules == other.rules
    }

    pub(super) fn build(&self, board: &Board) -> Result<RouterTool, CommandError> {
        let project_file = self.project_file.as_ref();
        let layer_pairs = self.layer_pairs.clone().unwrap_or_else(|| LayerPairSettings::from_project(project_file));
        RouterTool::new(board, project_file, self.rules_path(), self.auto_track_width, self.size_choice.clone(), layer_pairs)
            .map_err(|e| CommandError::Refused(e.to_string()))
    }
}

pub(super) struct Warm {
    board: Arc<Board>,
    inputs: RouterInputs,
    thread: JoinHandle<Result<RouterTool, CommandError>>,
}

impl Warm {
    pub(super) fn spawn(board: Arc<Board>, inputs: RouterInputs) -> Option<Warm> {
        let (on, with) = (board.clone(), inputs.clone());
        let thread = std::thread::Builder::new().name("kelvin-router-warm".into()).spawn(move || with.build(&on)).ok()?;
        Some(Warm { board, inputs, thread })
    }

    pub(super) fn fits(&self, board: &Arc<Board>, inputs: &RouterInputs) -> bool {
        Arc::ptr_eq(&self.board, board) && self.inputs == *inputs
    }

    pub(super) fn tool(self) -> Result<RouterTool, CommandError> {
        self.thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }
}

fn route(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let request = Request {
        from: anchor_point(board, "from", args.anchor("from"))?,
        to: anchor_point(board, "to", args.anchor("to"))?,
        layer: copper_layer(board, args.text("layer"))?,
        net: net(board, args.opt_text("net"))?,
        width: size(args, "width")?,
        mode: mode(args.text("mode")),
        ends: [args.anchor("from").clone(), args.anchor("to").clone()],
    };

    let mut tool = command_tool(commit)?;
    if let Err(failure) = request.run(&mut tool) {
        return Err(pcb_route_why::route(commit.design(), commit.project(), &mut tool, &request, failure));
    }
    let changes = tool.take_changes();
    finish_command(commit, tool, changes)
}

pub(super) fn apply(commit: &mut Commit, changes: Vec<BoardChange>) -> Result<(), CommandError> {
    for change in changes {
        match change {
            BoardChange::Add { item, group } => {
                let uuid = item.uuid();
                commit.add(DocId::Board, Item::Board(BoardItem::Track(item)))?;
                if let Some(group) = group {
                    commit.modify(DocId::Board, group, |slot| slot.members_mut().into_iter().for_each(|members| members.push(uuid)))?;
                }
            }
            BoardChange::Remove(uuid) => commit.remove(DocId::Board, uuid)?,
            BoardChange::Modify(item) => {
                let uuid = item.uuid();
                commit.modify(DocId::Board, uuid, |slot| *slot = Item::Board(BoardItem::Track(item)))?;
            }
            BoardChange::MoveFootprint { uuid, offset } => commit.modify(DocId::Board, uuid, |slot| slot.move_by(offset))?,
        }
    }
    Ok(())
}
