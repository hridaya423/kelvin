// Port of KiCad 10.0.8 pcbnew/tools/board_inspection_tool.cpp (ShowBoardStatistics) and
// pcbnew/dialogs/dialog_board_statistics.cpp (getDataFromPCB, saveReportClicked) as a query.

use serde_json::Value as Json;

use crate::pcb::export::board_statistics_report::{BoardStatisticsOptions, Units, board_statistics};
use crate::pcb::units::mm_to_iu;

use super::args::{ArgDef, ArgKind, Args};
use super::design::DocId;
use super::queries::QueryDef;
use super::{CommandError, Engine};

pub(super) const STATISTICS: QueryDef = QueryDef {
    name: "board.statistics",
    title: "Board statistics",
    description: "The board statistics of KiCad's dialog, as `kicad-cli pcb export stats --format json` writes them: \
                  board size and areas, minimum track width, clearance and drill, footprint counts by type and side, \
                  pad and via counts by type, and the drill holes. Values carry their units as text.",
    args: &[
        ArgDef::new("units", ArgKind::Text, "The units of the values.").default("\"mm\"").values(&["mm", "in"]),
        ArgDef::new("exclude_footprints_without_pads", ArgKind::Bool, "Leave out footprints that have no pad.").default("false"),
        ArgDef::new("subtract_holes_from_board", ArgKind::Bool, "Subtract the holes from the board area.").default("false"),
        ArgDef::new("subtract_holes_from_copper", ArgKind::Bool, "Subtract the holes from the copper areas.").default("false"),
    ],
    run: statistics,
};

fn statistics(engine: &Engine, args: &Args) -> Result<Json, CommandError> {
    let design = engine.design();
    if design.connectivity().is_none() {
        return Err(CommandError::Refused("the design has no board".to_string()));
    }
    let options = BoardStatisticsOptions {
        exclude_footprints_without_pads: args.bool("exclude_footprints_without_pads"),
        subtract_holes_from_board_area: args.bool("subtract_holes_from_board"),
        subtract_holes_from_copper_areas: args.bool("subtract_holes_from_copper"),
    };
    let units = if args.text("units") == "mm" { Units::Mm } else { Units::Inch };
    let board_name = design.file(DocId::Board).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let project_name = engine.project.as_ref().map_or_else(|| board_name.clone(), |project| project.name.clone());
    let default_clearance = engine
        .project
        .as_ref()
        .and_then(|project| project.file.net_settings().classes.into_iter().find(|class| class.name == "Default"))
        .and_then(|class| class.clearance)
        .unwrap_or(0.2);
    let report = board_statistics(design.pcb(), &options, mm_to_iu(default_clearance), units, true, &project_name, &board_name);
    Ok(serde_json::from_str(&report).expect("the statistics writer writes JSON"))
}
