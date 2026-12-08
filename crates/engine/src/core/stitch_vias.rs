use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::fab::stitch::{self, Along, Request, Setting};
use crate::pcb::board::Board;
use crate::pcb::layer::Lset;
use crate::pcb::track::{BoardTrack, Via};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::{CommandDef, merge_filled};
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::CommandError;

pub(super) const STITCH_VIAS: CommandDef = CommandDef {
    name: "board.stitch_vias",
    effects: &[],
    title: "Add stitching vias",
    description: "Places free through vias for a net at an even spacing along the board edge or along a copper zone's \
                  outline, in one undo step. A via is placed only where the net has zone copper outline on two or more \
                  layers. Places that would break a clearance, hole, keepout or edge rule are skipped: the board is \
                  checked with the full DRC and refilled zones, and a via behind a new violation is taken out again. \
                  Zones are refilled. The output counts the places tried, skipped and filled, the violations \
                  before and after (equal or fewer: no placed via broke a rule), how many placed vias the filled zones \
                  of the net reach on each layer (connected), and the vias reached on fewer than two layers (isolated). removed_for counts, by DRC rule, the violations that took vias out. After 8 rounds that still find a new violation, nothing is placed and gave_up is true.",
    args: &[
        ArgDef::new("net", ArgKind::Text, "The net of the vias. Required along the edge; along a zone it picks the zone when no zone is given."),
        ArgDef::new("along", ArgKind::Text, "Where the vias go.").values(&["edge", "zone"]).default("\"edge\""),
        ArgDef::new("zone", ArgKind::Id, "The copper zone to follow, when along is zone."),
        ArgDef::new("spacing", ArgKind::Integer, "The distance from one via to the next in nanometres, 2000000 when not given."),
        ArgDef::new("offset", ArgKind::Integer, "How far inside the edge or zone outline the via centres lie, in nanometres. When not given: the copper to edge clearance (along the edge only) plus half the via plus 0.25 mm."),
        ArgDef::new("diameter", ArgKind::Integer, "The via diameter in nanometres, given with drill. When not given: the via size of the net's class if it meets the board's minimum via diameter, annular width and drill, else the first predefined via size that does, else the class size raised to them."),
        ArgDef::new("drill", ArgKind::Integer, "The drill diameter in nanometres, given with diameter."),
        ArgDef::new("fill_gaps", ArgKind::Bool, "Where a place is blocked, try spots up to 1 mm nearer to or further from the edge and between the places, keeping 0.8 of the spacing, so that no gap that has room is left."),
    ],
    kicad_actions: &[],
    run: stitch_vias,
};

fn length(args: &Args, name: &str) -> Result<Option<i32>, CommandError> {
    args.opt_int(name)
        .map(|value| i32::try_from(value).ok().filter(|value| *value >= 0).ok_or_else(|| CommandError::argument(name, format!("{value} is out of range"))))
        .transpose()
}

fn connections(board: &Board, net: i32, vias: &[Via]) -> (Value, Value) {
    let zones: Vec<_> = board.zones.iter().filter(|zone| !zone.is_rule_area && zone.net == net).collect();
    let mut counted: BTreeMap<String, usize> = BTreeMap::new();
    let mut reached = vec![0usize; vias.len()];
    for layer in zones.iter().fold(Lset::EMPTY, |all, zone| all.or(zone.layers)).copper_only().seq() {
        let count = counted.entry(layer.standard_name()).or_default();
        for (via, layers) in vias.iter().zip(&mut reached) {
            if zones.iter().any(|zone| zone.layers.contains(layer) && zone.hit_test_filled_area(layer, via.pos, 0)) {
                *count += 1;
                *layers += 1;
            }
        }
    }
    let alone: Vec<[f64; 2]> = vias.iter().zip(&reached).filter(|(_, layers)| **layers < 2).take(10).map(|(via, _)| [f64::from(via.pos.x) / 1e6, f64::from(via.pos.y) / 1e6]).collect();
    (json!(counted), json!(alone))
}

fn stitch_vias(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let size = match (length(args, "diameter")?, length(args, "drill")?) {
        (Some(diameter), Some(drill)) => Some((diameter, drill)),
        (None, None) => None,
        (Some(_), None) => return Err(CommandError::argument("drill", "give the drill with the diameter".to_string())),
        (None, Some(_)) => return Err(CommandError::argument("diameter", "give the diameter with the drill".to_string())),
    };
    let spacing = length(args, "spacing")?.unwrap_or(stitch::DEFAULT_SPACING);
    let offset = length(args, "offset")?;
    let refused = |error: crate::fab::FabError| CommandError::Refused(error.to_string());
    let design = commit.design();
    let Some((path, board)) = &design.board else {
        return Err(CommandError::Refused("the project has no board".to_string()));
    };
    let (net, along) = if args.text("along") == "zone" {
        let (net, zone) = stitch::zone_for(board, args.opt_text("net"), args.opt_id("zone")).map_err(refused)?;
        (net, Along::Zone(zone))
    } else {
        let name = args.opt_text("net").ok_or_else(|| CommandError::argument("net", "name the net of the vias".to_string()))?;
        (stitch::net_code(board, name).map_err(refused)?, Along::Edge)
    };
    let rules_file = design.drc_rules_file().map(|file| file.to_string_lossy().into_owned()).unwrap_or_default();
    let setting = Setting { path, project: commit.project_file().ok(), rules: design.drc_rules.as_deref(), rules_file: &rules_file, teardrops: !design.keep_nets_on_commit };
    let stitched = stitch::stitch(board, &setting, &Request { net, along, spacing, offset, size, fill_gaps: args.opt_bool("fill_gaps").unwrap_or(false) }).map_err(refused)?;
    let mut report = json!({
        "net": board.net_name(net),
        "diameter": stitched.diameter,
        "drill": stitched.drill,
        "spacing": spacing,
        "offset": stitched.offset,
        "places_tried": stitched.counts.candidates,
        "skipped_without_room": stitched.counts.no_room,
        "removed_by_drc": stitched.counts.removed_by_drc,
        "placed": stitched.vias.len(),
        "drc_rounds": stitched.counts.rounds,
        "gave_up": stitched.counts.gave_up,
        "violations_before": stitched.counts.violations_before,
        "violations_after": stitched.counts.violations_after,
    });
    if !stitched.counts.removed_for.is_empty() {
        report["removed_for"] = json!(stitched.counts.removed_for);
    }
    if !stitched.refused.is_empty() {
        report["warnings"] = stitched.refused.iter().map(|&zone| crate::pcb::zone_fill::refused_zone_warning(zone)).collect::<Vec<_>>().into();
    }
    if let Some(filled) = &stitched.filled {
        let (connected, isolated) = connections(filled, net, &stitched.vias);
        report["connected"] = connected;
        report["isolated"] = isolated;
        merge_filled(commit, filled)?;
        for via in stitched.vias {
            commit.add(DocId::Board, Item::Board(BoardItem::Track(BoardTrack::Via(via))))?;
        }
    }
    commit.output(report);
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::pcb::track::BoardTrack;

    use super::super::pcb_tests::{board, call};
    use super::super::{DocId, Engine};

    fn stitched_board() -> Engine {
        let mut engine = board("stitch", "");
        let zone = "(zone (net \"GND\") (layers \"F.Cu\" \"B.Cu\") (uuid \"dddddddd-0000-4000-8000-000000000001\") (hatch edge 0.5) \
                    (connect_pads (clearance 0.2)) (min_thickness 0.2) (filled_areas_thickness no) (fill (thermal_gap 0.3) (thermal_bridge_width 0.3)) \
                    (polygon (pts (xy 0 0) (xy 20 0) (xy 20 10) (xy 0 10))))";
        let edge = "(gr_rect (start 0 0) (end 20 10) (stroke (width 0.1) (type default)) (fill no) (layer \"Edge.Cuts\") (uuid \"dddddddd-0000-4000-8000-000000000002\"))";
        let track = "(segment (start 1 1.1) (end 19 1.1) (width 0.2) (layer \"F.Cu\") (net \"SIG\") (uuid \"dddddddd-0000-4000-8000-000000000003\"))";
        let calls: Vec<_> = [edge, zone, track].iter().map(|text| call("item.add", json!({ "document": "b.kicad_pcb", "text": text }))).collect();
        engine.apply_batch(&calls).unwrap();
        engine
    }

    #[test]
    fn stitching_keeps_clear_of_other_nets_and_undoes_in_one_step() {
        let mut engine = stitched_board();
        let before = engine.design().render(DocId::Board);
        let applied = engine.apply_batch(&[call("board.stitch_vias", json!({ "net": "GND" }))]).unwrap();
        let report = &applied.output[0];
        let vias: Vec<_> = engine.design().pcb().tracks.iter().filter_map(|item| match item {
            BoardTrack::Via(via) => Some(via.clone()),
            BoardTrack::Track(_) => None,
        }).collect();
        assert!(vias.len() > 10, "{report}");
        assert_eq!(report["placed"], vias.len(), "{report}");
        assert!(vias.iter().all(|via| via.is_free && engine.design().pcb().net_name(via.net) == "GND"));
        let radius = report["diameter"].as_i64().unwrap() as i32 / 2;
        assert!(vias.iter().all(|via| (via.pos.y - 1_100_000).abs() >= radius + 100_000 + 200_000 || via.pos.x < 1_000_000 || via.pos.x > 19_000_000), "{report}");
        assert_eq!(report["violations_after"], report["violations_before"], "{report}");
        engine.undo().unwrap();
        assert_eq!(engine.design().render(DocId::Board), before);
    }

    #[test]
    fn a_zone_the_filler_refuses_is_named_in_the_report() {
        let mut engine = stitched_board();
        let zone = "(zone (net \"SIG\") (layer \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-000000000004\") (hatch edge 0.5) (connect_pads (clearance 0.2)) (min_thickness 0.2) \
                    (fill yes (mode hatch) (thermal_gap 0.3) (thermal_bridge_width 0.3) (hatch_thickness 0.3) (hatch_gap -0.3) (hatch_orientation 0)) \
                    (polygon (pts (xy 2 5) (xy 5 5) (xy 5 8) (xy 2 8))))";
        engine.apply_batch(&[call("item.add", json!({ "document": "b.kicad_pcb", "text": zone }))]).unwrap();
        let applied = engine.apply_batch(&[call("board.stitch_vias", json!({ "net": "GND" }))]).unwrap();
        let warnings = applied.output[0]["warnings"].as_array().cloned().unwrap_or_default();
        assert_eq!(warnings.len(), 1, "{}", applied.output[0]);
        assert!(warnings[0].as_str().is_some_and(|warning| warning.contains("dddddddd-0000-4000-8000-000000000004")), "{warnings:?}");
    }

    #[test]
    fn a_net_poured_on_one_layer_is_refused() {
        let mut engine = stitched_board();
        let error = engine.apply_batch(&[call("board.stitch_vias", json!({ "net": "SIG" }))]).unwrap_err();
        assert!(error.error.to_string().contains("fewer than two layers"), "{}", error.error);
    }
}
