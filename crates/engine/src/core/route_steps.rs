// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (the events of ROUTER_TOOL::performRouting, onLayerCommand and
// onViaCommand) as the steps of a routing session.

use crate::pcb::board::Board;
use crate::router::pns_item::NetHandle;
use crate::router::pns_kicad_iface::net_handle;
use crate::router::pns_via::ViaType;
use crate::router::router_tool_session::{LayerEvent, RouterTool};

use super::args::{ArgDef, ArgKind, Args};
use super::pcb_route::{copper_layer, mode, point, refusal};
use super::CommandError;

/// One step of a routing session. A step changes the session; the step that ends a route commits it as one
/// transaction.
pub struct StepDef {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgDef],
    pub kicad_actions: &'static [&'static str],
    pub(super) run: fn(&mut RouterTool, &Board, &Args) -> Result<(), CommandError>,
}

const AT: ArgDef = ArgDef::new("at", ArgKind::Point, "The mouse position, [x, y] in nanometres.").required();

pub static ROUTE_STEPS: &[StepDef] = &[
    StepDef {
        name: "route.start",
        title: "Start a route",
        description: "Starts a route at `at`, as a click with the routing tool does: on the pad, via or track there, \
                      else at the point. The head follows route.move until route.fix ends the route on an item of its \
                      net, or route.finish or route.cancel ends it. Nothing changes on the board until the route ends; \
                      then the fixed part is one transaction.",
        args: &[
            AT,
            ArgDef::new("net", ArgKind::Text, "A net name: only an item of this net starts the route."),
            ArgDef::new("layer", ArgKind::Text, "The active copper layer, such as F.Cu.").default("\"F.Cu\""),
            ArgDef::new("width", ArgKind::Integer, "A custom track width in nanometres, as the track and via size dialog sets it."),
            ArgDef::new("mode", ArgKind::Text, "The router mode.").default("\"walkaround\"").values(&["walkaround", "shove", "mark_obstacles"]),
        ],
        kicad_actions: &["pcbnew.InteractiveRouter.SingleTrack"],
        run: start,
    },
    StepDef {
        name: "route.move",
        title: "Move the head",
        description: "Moves the end of the head to `at`, as a mouse motion does while routing.",
        args: &[AT],
        kicad_actions: &[],
        run: |tool, _, args| {
            tool.move_to(point(args, "at")?);
            Ok(())
        },
    },
    StepDef {
        name: "route.fix",
        title: "Fix the route",
        description: "Fixes the head up to `at`, as a click does while routing. On an item of the route's net, the route \
                      ends and is committed; elsewhere the route goes on from the fixed end, on the other layer after a via.",
        args: &[AT],
        kicad_actions: &[],
        run: |tool, _, args| {
            tool.fix(point(args, "at")?);
            Ok(())
        },
    },
    StepDef {
        name: "route.finish",
        title: "Finish the route",
        description: "Ends the route at the head's end and commits it, as a double click does.",
        args: &[],
        kicad_actions: &["common.Interactive.finish"],
        run: |tool, _, _| {
            tool.finish();
            Ok(())
        },
    },
    StepDef {
        name: "route.cancel",
        title: "Cancel the route",
        description: "Ends the route and drops the head, as the escape key does. The part that route.fix fixed is committed.",
        args: &[],
        kicad_actions: &["common.Interactive.cancel"],
        run: |tool, _, _| {
            tool.cancel();
            Ok(())
        },
    },
    StepDef {
        name: "route.undo_segment",
        title: "Undo the last segment",
        description: "Makes the last fixed segment part of the head again.",
        args: &[],
        kicad_actions: &["pcbnew.InteractiveRouter.UndoLastSegment"],
        run: |tool, _, _| {
            tool.undo_segment();
            Ok(())
        },
    },
    StepDef {
        name: "route.flip_posture",
        title: "Switch the posture",
        description: "Swaps the order of the straight and the diagonal part of the head.",
        args: &[],
        kicad_actions: &["pcbnew.InteractiveRouter.SwitchPosture"],
        run: |tool, _, _| {
            tool.flip_posture();
            Ok(())
        },
    },
    StepDef {
        name: "route.switch_layer",
        title: "Switch layer",
        description: "Moves the head to another copper layer; when the head cannot change layer where it starts, it ends \
                      in a through via to that layer.",
        args: &[ArgDef::new("layer", ArgKind::Text, "The copper layer, such as B.Cu.").required()],
        kicad_actions: &["pcbnew.Control.layerTop", "pcbnew.Control.layerBottom"],
        run: |tool, board, args| {
            tool.layer_event(LayerEvent::Direct(copper_layer(board, args.text("layer"))?));
            Ok(())
        },
    },
    StepDef {
        name: "route.place_via",
        title: "Place a via",
        description: "Ends the head in a via, or removes the via that ends it. Without a layer, a through via goes to \
                      the layer of the nearest unrouted item of the net, else to the other side.",
        args: &[
            ArgDef::new("type", ArgKind::Text, "The via type.").default("\"through\"").values(&["through", "blind", "micro"]),
            ArgDef::new("layer", ArgKind::Text, "The layer the via goes to."),
        ],
        kicad_actions: &[
            "pcbnew.InteractiveRouter.PlaceVia",
            "pcbnew.InteractiveRouter.PlaceBlindVia",
            "pcbnew.InteractiveRouter.PlaceMicroVia",
            "pcbnew.InteractiveRouter.SelLayerAndPlaceVia",
            "pcbnew.InteractiveRouter.SelLayerAndPlaceBlindVia",
            "pcbnew.InteractiveRouter.SelLayerAndPlaceMicroVia",
        ],
        run: place_via,
    },
];

pub fn find_route_step(name: &str) -> Option<&'static StepDef> {
    ROUTE_STEPS.iter().find(|def| def.name == name)
}

fn start(tool: &mut RouterTool, board: &Board, args: &Args) -> Result<(), CommandError> {
    let at = point(args, "at")?;
    let layer = copper_layer(board, args.text("layer"))?;
    let net = match args.opt_text("net") {
        Some(name) => net_handle(
            board.find_net_by_name(name).ok_or_else(|| CommandError::argument("net", format!("the board has no net {name:?}")))?,
        ),
        None => NetHandle::NULL,
    };
    let width = match args.opt_int("width") {
        Some(width) => {
            Some(i32::try_from(width).ok().filter(|&w| w > 0).ok_or_else(|| CommandError::argument("width", format!("{width} is not a track width")))?)
        }
        None => None,
    };
    tool.set_custom_track_width(width);
    tool.set_mode(mode(args.text("mode")));
    tool.start(at, net, layer).map_err(refusal)
}

fn place_via(tool: &mut RouterTool, board: &Board, args: &Args) -> Result<(), CommandError> {
    let via_type = match args.text("type") {
        "blind" => ViaType::Blind,
        "micro" => ViaType::Microvia,
        _ => ViaType::Through,
    };
    let select_layer = args.opt_text("layer").map(|name| copper_layer(board, name)).transpose()?;
    tool.layer_event(LayerEvent::Via { via_type, select_layer });
    Ok(())
}
