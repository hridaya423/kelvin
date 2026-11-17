// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (DrawVia: VIA_PLACER::CreateItem, findTrack, findPad,
// findGraphic, findStitchedZoneNet, PlaceItem), pcbnew/board_design_settings.cpp (GetCurrentViaSize,
// GetCurrentViaDrill) and pcbnew/pcb_track.cpp (ValidateViaParameters for a diameter and a drill).

use std::collections::BTreeSet;

use crate::geom::V2;
use crate::geom::seg::Seg;
use crate::geom::trigo::test_segment_hit;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::item::Drawing;
use crate::pcb::item_hit::shape_hit_point;
use crate::pcb::layer::{F_CU, Lset};
use crate::pcb::pad::Pad;
use crate::pcb::shape::Shape;
use crate::pcb::track::{BoardTrack, Track, Via};
use crate::pcb::units::mm_to_iu;
use crate::project::Project;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_create::coordinate;
use super::pcb_item::{BoardItem, shape_position};
use super::CommandError;

pub(super) const ADD_VIA: CommandDef = CommandDef {
    name: "board.add_via",
    title: "Place a via",
    description: "Places a through via, as KiCad's Place Via tool does with snapping on. The via takes the net of the \
                  track under it, else of the pad, else of a copper graphic with a net, else of the filled zone at \
                  the point; a via on a zone net is free. A via inside a straight track, off its ends, splits the \
                  track there. The size is the via size of the default net class, or the custom diameter and drill. \
                  KiCad's DRC check of the new via is not ported: a via that violates DRC is placed.",
    args: &[
        ArgDef::new("at", ArgKind::Point, "The via's centre, [x, y] in nanometres.").required(),
        ArgDef::new("diameter", ArgKind::Integer, "A custom via diameter in nanometres, given with drill."),
        ArgDef::new("drill", ArgKind::Integer, "A custom drill diameter in nanometres, given with diameter."),
        ArgDef::new(
            "net",
            ArgKind::Text,
            "The net to take when filled zones of more than one net cover the point, as KiCad asks in a menu.",
        ),
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.via"],
    run: add_via,
};

const DEFAULT_VIA_DIAMETER: i32 = 600_000;
const DEFAULT_VIA_DRILL: i32 = 300_000;
const GEOMETRY_MIN_SIZE: i32 = 1_000;

/// `GetCurrentViaSize` and `GetCurrentViaDrill` with the via size index 0: the default net class of the project, or
/// a default net class with KiCad's defaults when the project has none.
pub(super) fn current_via_size(project: Option<&Project>) -> (i32, i32) {
    let settings = project.map(|project| project.file.net_settings());
    let default = settings.as_ref().and_then(|settings| settings.classes.iter().rev().find(|class| class.name == "Default"));
    let (diameter, drill) = match default {
        Some(class) => (class.via_diameter.map_or(-1, mm_to_iu), class.via_drill.map_or(-1, mm_to_iu)),
        None => (DEFAULT_VIA_DIAMETER, DEFAULT_VIA_DRILL),
    };
    (diameter, if drill > 0 { drill } else { -1 })
}

/// `ValidateViaParameters` for the custom via size of `DIALOG_TRACK_VIA_SIZE`.
fn custom_via_size(args: &Args) -> Result<Option<(i32, i32)>, CommandError> {
    let value = |name: &str| -> Result<Option<i32>, CommandError> {
        args.opt_int(name)
            .map(|value| i32::try_from(value).map_err(|_| CommandError::argument(name, format!("{value} is out of range"))))
            .transpose()
    };
    let (diameter, drill) = (value("diameter")?, value("drill")?);
    if diameter.is_some_and(|diameter| diameter < GEOMETRY_MIN_SIZE) {
        return Err(CommandError::argument("diameter", "Via diameter is too small.".to_string()));
    }
    if drill.is_some_and(|drill| drill < GEOMETRY_MIN_SIZE) {
        return Err(CommandError::argument("drill", "Via drill is too small.".to_string()));
    }
    match (diameter, drill) {
        (Some(_), None) => Err(CommandError::argument("drill", "No via hole size defined.".to_string())),
        (None, Some(_)) => Err(CommandError::argument("diameter", "No via diameter defined.".to_string())),
        (Some(diameter), Some(drill)) if diameter <= drill => {
            Err(CommandError::argument("drill", "Via hole size must be smaller than via diameter".to_string()))
        }
        (Some(diameter), Some(drill)) => Ok(Some((diameter, drill))),
        (None, None) => Ok(None),
    }
}

/// `VIA_PLACER::CreateItem` for the current via type, which only a copy of the design settings sets: a through via
/// from F.Cu to B.Cu.
fn create_via(size: (i32, i32), at: V2) -> Via {
    let mut via = Via::new();
    via.net = 0;
    let (diameter, drill) = size;
    via.padstack.copper_layer_mut(F_CU).shape.size = V2::new(diameter, diameter);
    via.padstack.drill.size = V2::new(drill, drill);
    via.pos = at;
    via
}

/// `findTrack`: the track or arc under the via whose chord is nearest to the via's centre. Ties keep the board's
/// track order, which stands for KiCad's view query.
fn find_track<'b>(board: &'b Board, via: &Via, lset: Lset) -> Option<&'b Track> {
    let mut found = None;
    let mut min_d = i32::MAX;
    for item in &board.tracks {
        let BoardTrack::Track(track) = item else { continue };
        if !lset.contains(track.layer) {
            continue;
        }
        let hit = match track.mid {
            None => test_segment_hit(via.pos, track.start, track.end, (track.width + via.width(track.layer)) / 2),
            Some(_) => track.hit_test(via.pos, via.width(track.layer) / 2),
        };
        if !hit {
            continue;
        }
        let dist = (Seg::new(track.start, track.end).nearest_point(via.pos) - via.pos).euclidean_norm();
        if dist < min_d {
            min_d = dist;
            found = Some(track);
        }
    }
    found
}

/// `findPad`: the first pad that holds the via's centre, in the board's footprint and pad order.
fn find_pad<'b>(board: &'b Board, via: &Via, lset: Lset) -> Option<&'b Pad> {
    board.footprints.iter().flat_map(|footprint| &footprint.pads).find(|pad| {
        pad.padstack.layer_set.and(lset).any() && pad.hit_test(via.pos, 0, board.design.max_error)
    })
}

/// `findGraphic`: the copper graphic under the via whose position is nearest to the via's centre. Footprint
/// graphics come before board graphics, as in the view list of the selection queries.
fn find_graphic<'b>(board: &'b Board, via: &Via, lset: Lset) -> Option<&'b Shape> {
    let lset = lset.and(Lset::all_cu());
    let accuracy = via.width(F_CU) / 2;
    let footprint_shapes = board.footprints.iter().flat_map(|footprint| &footprint.drawings);
    let mut found = None;
    let mut min_d = i32::MAX;
    for drawing in footprint_shapes.chain(&board.drawings) {
        let Drawing::Shape(shape) = drawing else { continue };
        if !shape.layer_set().and(lset).any() || !shape_hit_point(&shape.base, via.pos, accuracy, board.design.max_error) {
            continue;
        }
        let dist = (shape_position(&shape.base).unwrap_or_default() - via.pos).euclidean_norm();
        if dist < min_d {
            min_d = dist;
            found = Some(shape);
        }
    }
    found
}

/// The nets of `findStitchedZoneNet`: the zones, not rule areas, whose fill holds the via's centre on a layer of the
/// via. An agent has no high-contrast mode and sees every layer.
fn stitched_zone_nets(board: &Board, via: &Via, lset: Lset) -> BTreeSet<i32> {
    let mut nets = BTreeSet::new();
    for zone in board.zones.iter().filter(|zone| !zone.is_rule_area) {
        if lset.seq().into_iter().any(|layer| zone.layers.contains(layer) && zone.hit_test_filled_area(layer, via.pos, 0)) {
            nets.insert(zone.net.max(0));
        }
    }
    nets
}

/// The net that KiCad's menu offers for a choice among the stitched zone nets.
fn chosen_net(board: &Board, nets: &BTreeSet<i32>, args: &Args) -> Result<i32, CommandError> {
    let names: Vec<&str> = nets.iter().map(|&net| board.net_name(net)).collect();
    let Some(name) = args.opt_text("net") else {
        return Err(CommandError::argument("net", format!("filled zones of the nets {names:?} cover the point; name one")));
    };
    nets.iter()
        .copied()
        .find(|&net| board.net_name(net) == name)
        .ok_or_else(|| CommandError::argument("net", format!("{name:?} is not one of the zone nets {names:?} at the point")))
}

/// `VIA_PLACER::PlaceItem` with snapping on, after `CreateItem` at the given position. The DRC check is not ported.
fn add_via(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let [x, y] = args.point("at");
    let at = V2::new(coordinate(x)?, coordinate(y)?);
    let size = custom_via_size(args)?.unwrap_or_else(|| current_via_size(commit.project()));
    let mut via = create_via(size, at);
    let board = commit.design().pcb();
    let lset = via.board_layer_set(board);
    let track = find_track(board, &via, lset).cloned();
    let pad_net = find_pad(board, &via, lset).map(|pad| pad.net);
    let shape_net = find_graphic(board, &via, lset).map(|shape| shape.net).filter(|&net| net > 0);
    let net = match (&track, pad_net, shape_net) {
        (Some(track), _, _) => Some(track.net),
        (None, Some(net), _) | (None, None, Some(net)) => Some(net),
        (None, None, None) => None,
    };
    let mut asked = false;
    match net {
        Some(net) => via.net = net,
        None => {
            let nets = stitched_zone_nets(board, &via, lset);
            asked = nets.len() > 1;
            via.net = match nets.first() {
                None => 0,
                Some(&net) if !asked => net,
                Some(_) => chosen_net(board, &nets, args)?,
            };
            via.is_free = via.net > 0;
        }
    }
    if !asked && args.opt_text("net").is_some() {
        return Err(CommandError::argument("net", "only a point covered by filled zones of more than one net takes a net".to_string()));
    }
    commit.add(DocId::Board, Item::Board(BoardItem::Track(BoardTrack::Via(via))))?;
    let Some(track) = track else { return Ok(()) };
    if at == track.start || at == track.end || !Seg::new(track.start, track.end).contains(at) {
        return Ok(());
    }
    commit.modify(DocId::Board, track.uuid, |item| {
        if let Item::Board(BoardItem::Track(BoardTrack::Track(track))) = item {
            track.end = at;
        }
    })?;
    let mut new_track = track.clone();
    new_track.uuid = Kiid::random();
    new_track.start = at;
    commit.add(DocId::Board, Item::Board(BoardItem::Track(BoardTrack::Track(new_track))))
}
