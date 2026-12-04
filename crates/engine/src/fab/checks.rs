use std::path::Path;

use crate::libeval::drc_rule::Severity;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::engine::DrcEngine;
use crate::pcb::drc::job::DrcBoard;
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::report::{effective_exclusions, resolve_exclusions, Violation};
use crate::pcb::drc::run::run_tests;
use crate::pcb::layer::F_CU;
use crate::pcb::pad::{PadAttrib, PadProp};
use crate::pcb::track::BoardTrack;
use crate::pcb::board::Board;
use crate::project::project_file::ProjectFile;

use super::assembly::Assembly;
use super::house::{House, Ring};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Pass,
    Warn,
    Fail,
}

impl Level {
    pub fn word(self) -> &'static str {
        match self {
            Level::Pass => "pass",
            Level::Warn => "warn",
            Level::Fail => "FAIL",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Check {
    pub level: Level,
    pub title: String,
    pub detail: String,
}

impl Check {
    pub(crate) fn new(level: Level, title: &str, detail: impl Into<String>) -> Check {
        Check { level, title: title.to_string(), detail: detail.into() }
    }
}

fn millimetres(iu: i32) -> String {
    let text = format!("{:.4}", f64::from(iu) / 1e6);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn minimum(title: &str, found: Option<i32>, limit: i32) -> Check {
    match found {
        None => Check::new(Level::Pass, title, "none on the board"),
        Some(found) if found >= limit => Check::new(Level::Pass, title, format!("smallest {} mm, minimum {} mm", millimetres(found), millimetres(limit))),
        Some(found) => Check::new(Level::Fail, title, format!("smallest {} mm is under the minimum {} mm", millimetres(found), millimetres(limit))),
    }
}

fn ring_check(title: &str, found: Option<i32>, ring: Ring) -> Check {
    match found {
        Some(found) if found >= ring.least && found < ring.advised => {
            Check::new(Level::Warn, title, format!("smallest {} mm is under the advised {} mm (least {} mm)", millimetres(found), millimetres(ring.advised), millimetres(ring.least)))
        }
        found => minimum(title, found, ring.least),
    }
}

pub struct Outline {
    pub closed: bool,
    pub width: i32,
    pub height: i32,
}

pub fn outline(board: &Board) -> Outline {
    let (closed, set) = crate::pcb::board_outline::board_polygon_outlines(board, false);
    let bounds = set.bbox(0);
    Outline { closed: closed && set.outline_count() > 0, width: bounds.width() as i32, height: bounds.height() as i32 }
}

pub fn board_checks(house: House, board: &Board) -> Vec<Check> {
    let copper = board.copper_layer_count;
    let limits = house.limits(copper);
    let mut checks = Vec::new();
    let offered = house.layer_counts().contains(&copper);
    checks.push(Check::new(if offered { Level::Pass } else { Level::Fail }, "Copper layers", if offered { format!("{copper}") } else { format!("{copper} layers are not offered by {}", house.name()) }));
    let thickness = f64::from(board.design.board_thickness) / 1e6;
    let stocked = house.thicknesses_mm().iter().any(|offered| (offered - thickness).abs() < 0.02);
    checks.push(Check::new(
        if stocked { Level::Pass } else { Level::Warn },
        "Board thickness",
        if stocked { format!("{thickness:.2} mm") } else { format!("the board says {thickness:.3} mm, which is not a listed thickness: choose one when you order") },
    ));
    let outline = outline(board);
    if !outline.closed {
        checks.push(Check::new(Level::Fail, "Board outline", "Edge.Cuts does not form a closed outline"));
    } else {
        let (long, short) = (outline.width.max(outline.height), outline.width.min(outline.height));
        let (max_long, max_short) = (limits.max_board.0.max(limits.max_board.1), limits.max_board.0.min(limits.max_board.1));
        let min_short = limits.min_board.0.min(limits.min_board.1);
        let fits = long <= max_long && short <= max_short && short >= min_short;
        let size = format!("closed, {} x {} mm", millimetres(outline.width), millimetres(outline.height));
        let range = format!("allowed from {} mm up to {} x {} mm", millimetres(min_short), millimetres(max_long), millimetres(max_short));
        checks.push(Check::new(if fits { Level::Pass } else { Level::Fail }, "Board outline", if fits { size } else { format!("{size}; {range}") }));
    }

    let mut track = None;
    let (mut via_drill, mut via_diameter, mut via_ring, mut pad_ring) = (None, None, None, None);
    let (mut pad_drill, mut npth_drill) = (None, None);
    let lower = |slot: &mut Option<i32>, value: i32| *slot = Some(slot.map_or(value, |old: i32| old.min(value)));
    for item in board.tracks.iter() {
        match item {
            BoardTrack::Track(segment) if segment.layer.is_copper() => lower(&mut track, segment.width),
            BoardTrack::Track(_) => {}
            BoardTrack::Via(via) => {
                let drill = via.padstack.drill.size.x;
                let diameter = via.padstack.copper_layer(F_CU).shape.size.x;
                lower(&mut via_drill, drill);
                lower(&mut via_diameter, diameter);
                lower(&mut via_ring, (diameter - drill) / 2);
            }
        }
    }
    for pad in board.footprints.iter().flat_map(|footprint| &footprint.pads) {
        let drill = pad.padstack.drill.size;
        if drill.x <= 0 {
            continue;
        }
        let narrow = if drill.y > 0 { drill.x.min(drill.y) } else { drill.x };
        match pad.attribute {
            PadAttrib::Npth => lower(&mut npth_drill, narrow),
            _ => {
                lower(&mut pad_drill, narrow);
                let size = pad.padstack.copper_layer(F_CU).shape.size;
                let ring = (size.x - drill.x).min(size.y - if drill.y > 0 { drill.y } else { drill.x }) / 2;
                let slot = if pad.property == PadProp::Heatsink { &mut via_ring } else { &mut pad_ring };
                lower(slot, ring);
            }
        }
    }
    checks.push(minimum("Track width", track, limits.track));
    checks.push(minimum("Via drill", via_drill, limits.drill));
    if let Some(least) = limits.via_diameter {
        checks.push(minimum("Via diameter", via_diameter, least));
    }
    checks.push(ring_check("Via annular ring", via_ring, limits.via_ring));
    checks.push(ring_check("Pad annular ring", pad_ring, limits.pad_ring));
    checks.push(minimum("Plated hole", pad_drill, limits.drill));
    checks.push(minimum("Non-plated hole", npth_drill, limits.npth));
    checks
}

#[derive(Clone, Copy)]
pub(crate) enum Rules<'a> {
    Beside,
    Text(Option<&'a str>, &'a str),
}

pub(crate) struct Examined {
    pub board: DrcBoard,
}

impl Examined {
    pub fn new(path: &Path, board: Board, project: Option<ProjectFile>) -> Examined {
        Examined { board: DrcBoard::new(path, board, project) }
    }

    pub fn run(&mut self, rules: Rules, every_error: bool) -> Vec<Violation> {
        self.board.rebuild_connectivity();
        let expr = self.board.expr_board();
        let mut engine = match rules {
            Rules::Beside => self.board.engine(&expr),
            Rules::Text(text, source) => DrcEngine::with_rules_text(&expr, text, source).0,
        };
        if every_error {
            engine.report_every_error();
        }
        let exclusions = effective_exclusions(&expr);
        let options = RunOptions { units: crate::libeval::units::EdaUnits::Mm, report_all_track_errors: every_error, test_footprints: false };
        let mut violations = run_tests(&engine, &expr, &self.board.state, options, None);
        resolve_exclusions(&mut violations, &exclusions);
        violations
    }
}

fn places(violations: &[&Violation]) -> String {
    let shown: Vec<String> = violations.iter().take(3).map(|violation| format!("({}, {})", millimetres(violation.position.x), millimetres(violation.position.y))).collect();
    shown.join(" ")
}

pub fn drc_checks(house: House, path: &Path, board: &Board) -> Vec<Check> {
    let project = || std::fs::read_to_string(path.with_extension("kicad_pro")).ok().and_then(|text| ProjectFile::parse(&text).ok());
    let space = house.limits(board.copper_layer_count).space;
    let house_rules = format!("(version 1)\n(rule \"fab house spacing\"\n  (constraint clearance (min {}mm)))\n", millimetres(space));
    let (own, spacing) = rayon::join(
        || {
            let mut examined = Examined::new(path, board.clone(), project());
            let violations = examined.run(Rules::Beside, false);
            let mut counts = (0, 0, 0);
            for violation in &violations {
                match violation.severity(&examined.board.design) {
                    Severity::Error if violation.code == DrcCode::UnconnectedItems => counts.1 += 1,
                    Severity::Error => counts.0 += 1,
                    Severity::Warning => counts.2 += 1,
                    _ => {}
                }
            }
            counts
        },
        || Examined::new(path, board.clone(), project()).run(Rules::Text(Some(&house_rules), ""), false),
    );
    let (errors, unconnected, warnings) = own;
    let close: Vec<&Violation> = spacing.iter().filter(|violation| matches!(violation.code, DrcCode::Clearance | DrcCode::ShortingItems | DrcCode::TracksCrossing) && !violation.excluded).collect();
    vec![
        if close.is_empty() {
            Check::new(Level::Pass, "Copper spacing", format!("no copper of different nets closer than {} mm", millimetres(space)))
        } else {
            Check::new(Level::Fail, "Copper spacing", format!("{} places closer than {} mm, at {}", close.len(), millimetres(space), places(&close)))
        },
        Check::new(if unconnected == 0 { Level::Pass } else { Level::Fail }, "Unrouted connections", if unconnected == 0 { "none".to_string() } else { format!("{unconnected}") }),
        Check::new(if errors == 0 { Level::Pass } else { Level::Warn }, "Design rules", format!("{errors} errors, {warnings} warnings under the project's own rules")),
    ]
}

fn listed(names: &[String]) -> String {
    let mut text = names.iter().take(12).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > 12 {
        text.push_str(&format!(" and {} more", names.len() - 12));
    }
    text
}

pub fn assembly_checks(house: House, assembly: &Assembly) -> Vec<Check> {
    let mut checks = vec![Check::new(Level::Pass, "Assembly files", format!("{} BOM lines, {} placements", assembly.bom_lines, assembly.placements))];
    if !assembly.unannotated.is_empty() {
        checks.push(Check::new(Level::Fail, "Reference designators", format!("not annotated: {}", listed(&assembly.unannotated))));
    }
    if !assembly.duplicates.is_empty() {
        checks.push(Check::new(Level::Warn, "Reference designators", format!("used more than once, numbered _1, _2: {}", listed(&assembly.duplicates))));
    }
    let numbers = if house == House::Jlcpcb { "LCSC part number" } else { "manufacturer part number" };
    if house.assembles() && !assembly.missing_part_numbers.is_empty() {
        checks.push(Check::new(Level::Warn, "Part numbers", format!("{} without a {numbers}: {}", assembly.missing_part_numbers.len(), listed(&assembly.missing_part_numbers))));
    }
    if !assembly.odd_part_numbers.is_empty() {
        checks.push(Check::new(Level::Warn, "Part numbers", format!("not of the form C1234: {}", listed(&assembly.odd_part_numbers))));
    }
    if !assembly.not_populated.is_empty() {
        checks.push(Check::new(Level::Pass, "Not populated", listed(&assembly.not_populated)));
    }
    if !assembly.left_out.is_empty() {
        checks.push(Check::new(Level::Pass, "Left out of assembly", format!("excluded from the BOM or placement files: {}", listed(&assembly.left_out))));
    }
    if !house.assembles() {
        checks.push(Check::new(Level::Warn, "Assembly", format!("{} does not assemble boards: the BOM and placement files are for another assembler", house.name())));
    }
    checks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_common_via_passes_where_a_pad_ring_of_its_size_would_not() {
        let limits = House::Jlcpcb.limits(2);
        assert_eq!(ring_check("Via annular ring", Some(100_000), limits.via_ring).level, Level::Pass);
        assert_eq!(ring_check("Pad annular ring", Some(100_000), limits.pad_ring).level, Level::Fail);
        assert_eq!(ring_check("Pad annular ring", Some(200_000), limits.pad_ring).level, Level::Warn);
        assert_eq!(ring_check("Via annular ring", Some(100_000), House::Pcbway.limits(2).via_ring).level, Level::Warn);
    }
}
