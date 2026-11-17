// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (a single-track route of ROUTER_TOOL::MainLoop and
// performRouting, as one call) on the board adapter of pcbnew/router/pns_kicad_iface.cpp.

use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::layer::{PcbLayerId, F_CU};
use crate::router::pns_item::NetHandle;
use crate::router::pns_kicad_iface::{net_handle, BoardChange, BoardRules, KicadIface};
use crate::router::pns_router::Router;
use crate::router::pns_routing_settings::{PnsMode, RoutingSettings};
use crate::router::router_tool::{route_between, RouteFailure};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::CommandError;

pub(super) const ROUTE: CommandDef = CommandDef {
    name: "board.route",
    title: "Route a track",
    description: "Routes one track with KiCad's push-and-shove router, as a click at `from` and a click at `to` do in \
                  the board editor: the route starts on the pad, via or track at `from`, and it is committed only when \
                  it reaches an item of its net at `to`. The router keeps the board's design rules; in shove mode it \
                  may move other tracks and vias. Without a width, the width is the start track's width, or the width \
                  of the narrowest track at the start via or pad, when the project's automatic track width is on (the \
                  default); else the track width of the net class. A route that does not reach `to` is refused with \
                  the point where it stops and the item that blocks it.",
    args: &[
        ArgDef::new("from", ArgKind::Point, "The start point, [x, y] in nanometres.").required(),
        ArgDef::new("to", ArgKind::Point, "The end point, [x, y] in nanometres.").required(),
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

fn point(args: &Args, name: &str) -> Result<V2, CommandError> {
    let [x, y] = args.point(name);
    match (i32::try_from(x), i32::try_from(y)) {
        (Ok(x), Ok(y)) => Ok(V2::new(x, y)),
        _ => Err(CommandError::argument(name, format!("[{x}, {y}] is outside the board coordinate range"))),
    }
}

fn copper_layer(board: &Board, name: &str) -> Result<PcbLayerId, CommandError> {
    board
        .enabled_layers
        .cu_stack()
        .into_iter()
        .find(|&layer| board.layer_name(layer) == name || layer.standard_name() == name)
        .ok_or_else(|| CommandError::argument("layer", format!("{name:?} is not an enabled copper layer of the board")))
}

fn mode(name: &str) -> PnsMode {
    match name {
        "shove" => PnsMode::Shove,
        "mark_obstacles" => PnsMode::MarkObstacles,
        _ => PnsMode::Walkaround,
    }
}

fn refusal(failure: RouteFailure) -> CommandError {
    let RouteFailure { reason, at, blocking } = failure;
    let blocked = blocking.map_or(String::new(), |item| format!(", blocked by item {}", item.uuid));
    CommandError::Refused(format!("{reason}: the route stops at [{}, {}]{blocked}", at.x, at.y))
}

fn route(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let from = point(args, "from")?;
    let to = point(args, "to")?;
    let layer = copper_layer(board, args.text("layer"))?;
    let net = match args.opt_text("net") {
        Some(name) => {
            let code = board.find_net_by_name(name).ok_or_else(|| CommandError::argument("net", format!("the board has no net {name:?}")))?;
            net_handle(code)
        }
        None => NetHandle::NULL,
    };
    let width = match args.opt_int("width") {
        Some(width) => {
            Some(i32::try_from(width).ok().filter(|&w| w > 0).ok_or_else(|| CommandError::argument("width", format!("{width} is not a track width")))?)
        }
        None => None,
    };

    let project = commit.project();
    let project_file = project.map(|p| &p.file);
    let auto_track_width = project.and_then(|p| p.local_settings.as_ref()).is_none_or(|settings| settings.board().auto_track_width);
    let rules_path = commit.design().file(DocId::Board).with_extension("kicad_dru");
    let rules = BoardRules::new(board, project_file, rules_path.is_file().then_some(rules_path.as_path()));
    let iface = KicadIface::new(board, &rules, project_file, auto_track_width).map_err(|e| CommandError::Refused(e.to_string()))?;
    iface.set_custom_track_width(width);

    let mut router = Router::new(&iface);
    router.sync_world();
    let mut settings = RoutingSettings::default();
    settings.set_mode(mode(args.text("mode")));
    router.load_settings(settings);
    route_between(&mut router, &iface, from, to, net, layer).map_err(refusal)?;
    drop(router);

    let changes: Vec<BoardChange> = iface.take_commits().into_iter().flatten().collect();
    drop(iface);
    drop(rules);
    apply(commit, changes)
}

/// Stages the router's board changes in the order `BOARD_COMMIT::Push` applies them.
fn apply(commit: &mut Commit, changes: Vec<BoardChange>) -> Result<(), CommandError> {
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
