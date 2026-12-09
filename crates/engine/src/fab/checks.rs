use std::path::Path;

use crate::libeval::drc_rule::Severity;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::engine::DrcEngine;
use crate::pcb::drc::job::DrcBoard;
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::report::{effective_exclusions, resolve_exclusions, Violation};
use crate::pcb::drc::run::run_tests;
use crate::pcb::layer::{copper_stack, PcbLayerId, B_CU, F_CU};
use crate::pcb::pad::{PadAttrib, PadProp};
use crate::pcb::track::BoardTrack;
use crate::pcb::board::Board;
use crate::project::project_file::ProjectFile;

use super::assembly::Assembly;
use super::house::{ounces, Bound, Copper, House};
use super::house_rules;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Pass,
    Info,
    Warn,
    Fail,
}

impl Level {
    pub fn word(self) -> &'static str {
        match self {
            Level::Pass => "pass",
            Level::Info => "info",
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

pub(super) fn millimetres(iu: i32) -> String {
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

fn ring_check(title: &str, found: Option<i32>, ring: Bound) -> Check {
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

fn weights(copper: Copper) -> String {
    let side = |thickness: i32| format!("{} oz ({} um)", (ounces(thickness) * 10.0).round() / 10.0, f64::from(thickness) / 1000.0);
    if copper.layers > 2 { format!("{} outer, {} inner", side(copper.outer), side(copper.inner)) } else { side(copper.outer) }
}

fn track_checks(copper: Copper, outer: Option<i32>, inner: Option<i32>, limits: (i32, i32)) -> Vec<Check> {
    if copper.layers <= 2 || limits.0 == limits.1 {
        return vec![minimum("Track width", outer.into_iter().chain(inner).min(), limits.0)];
    }
    vec![minimum("Track width, outer layers", outer, limits.0), minimum("Track width, inner layers", inner, limits.1)]
}

fn on_copper<'a>(board: &Board, holds: impl Fn(PcbLayerId) -> bool + 'a) -> impl Iterator<Item = PcbLayerId> + 'a {
    copper_stack(board.copper_layer_count).into_iter().filter(move |layer| holds(*layer))
}

pub fn board_checks(house: House, board: &Board) -> Vec<Check> {
    let stacked = Copper::of(board);
    let copper = stacked.layers;
    let limits = house.limits(stacked);
    let mut checks = Vec::new();
    let offered = house.layer_counts().contains(&copper);
    checks.push(Check::new(if offered { Level::Pass } else { Level::Fail }, "Copper layers", if offered { format!("{copper}") } else { format!("{copper} layers are not offered by {}", house.name()) }));
    let listed = house.offers_weight(stacked);
    checks.push(Check::new(
        if listed { Level::Pass } else { Level::Warn },
        "Copper weight",
        if listed { weights(stacked) } else { format!("{} is not a weight {} lists for {copper} layers: choose one when you order", weights(stacked), house.name()) },
    ));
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

    let (mut outer_track, mut inner_track) = (None, None);
    let (mut via_drill, mut via_diameter, mut via_ring, mut pad_ring) = (None, None, None, None);
    let (mut pad_drill, mut npth_drill) = (None, None);
    let lower = |slot: &mut Option<i32>, value: i32| *slot = Some(slot.map_or(value, |old: i32| old.min(value)));
    for item in board.tracks.iter() {
        match item {
            BoardTrack::Track(segment) if segment.layer.is_copper() => {
                lower(if matches!(segment.layer, F_CU | B_CU) { &mut outer_track } else { &mut inner_track }, segment.width)
            }
            BoardTrack::Track(_) => {}
            BoardTrack::Via(via) => {
                let drill = via.padstack.drill.size.x;
                let diameter = on_copper(board, |layer| via.is_on_layer(layer, board)).map(|layer| via.width(layer)).min().unwrap_or_else(|| via.width(F_CU));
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
                let ring_on = |layer| {
                    let size = pad.padstack.copper_layer(layer).shape.size;
                    (size.x - drill.x).min(size.y - if drill.y > 0 { drill.y } else { drill.x }) / 2
                };
                let ring = on_copper(board, |layer| pad.is_on_layer(layer)).map(ring_on).min().unwrap_or_else(|| ring_on(F_CU));
                let slot = if pad.property == PadProp::Heatsink { &mut via_ring } else { &mut pad_ring };
                lower(slot, ring);
            }
        }
    }
    checks.extend(track_checks(stacked, outer_track, inner_track, (limits.outer.track, limits.inner.track)));
    checks.push(minimum("Via drill", via_drill, limits.drill));
    if let Some(least) = limits.via_diameter {
        checks.push(minimum("Via diameter", via_diameter, least));
    }
    checks.push(ring_check("Via annular ring", via_ring, limits.via_ring));
    checks.push(ring_check("Pad annular ring", pad_ring, limits.pad_ring));
    checks.push(minimum("Plated hole", pad_drill, limits.drill));
    if let Some(least) = limits.npth {
        checks.push(minimum("Non-plated hole", npth_drill, least));
    }
    checks
}

#[derive(Clone, Copy)]
pub(crate) enum Rules<'a> {
    Beside,
    Text(Option<&'a str>, &'a str),
}

pub(crate) struct Examined {
    pub board: DrcBoard,
    built: bool,
}

impl Examined {
    pub fn new(path: &Path, board: Board, project: Option<ProjectFile>) -> Examined {
        Examined { board: DrcBoard::new(path, board, project), built: true }
    }

    pub fn run(&mut self, rules: Rules, every_error: bool) -> Vec<Violation> {
        if std::mem::take(&mut self.built) {
            self.board.finish_connectivity();
        } else {
            self.board.rebuild_connectivity();
        }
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

pub(super) fn counted(number: usize, noun: &str) -> String {
    format!("{number} {noun}{}", if number == 1 { "" } else { "s" })
}

pub(super) fn places(violations: &[&Violation]) -> String {
    let shown: Vec<String> = violations.iter().take(3).map(|violation| format!("({}, {})", millimetres(violation.position.x), millimetres(violation.position.y))).collect();
    shown.join(" ")
}

pub fn drc_checks(house: House, path: &Path, board: &Board) -> Vec<Check> {
    let project = std::fs::read_to_string(path.with_extension("kicad_pro")).ok().and_then(|text| ProjectFile::load(&text).ok());
    let copper = Copper::of(board);
    let limits = house.limits(copper);
    let (own, house_found) = rayon::join(
        || {
            let mut examined = Examined::new(path, board.clone(), project);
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
        || house_rules::checks(&limits, copper, path, board),
    );
    let (errors, unconnected, warnings) = own;
    let design = match (errors, warnings) {
        (0, 0) => Level::Pass,
        (0, _) => Level::Warn,
        _ => Level::Fail,
    };
    let mut checks = house_found;
    checks.push(Check::new(if unconnected == 0 { Level::Pass } else { Level::Fail }, "Unrouted connections", if unconnected == 0 { "none".to_string() } else { format!("{unconnected}") }));
    checks.push(Check::new(design, "Design rules", format!("{}, {} under the project's own rules", counted(errors, "error"), counted(warnings, "warning"))));
    checks
}

fn listed(names: &[String]) -> String {
    let mut text = names.iter().take(12).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > 12 {
        text.push_str(&format!(" and {} more", names.len() - 12));
    }
    text
}

pub fn assembly_checks(house: House, assembly: &Assembly) -> Vec<Check> {
    let mut checks = vec![Check::new(Level::Info, "Assembly files", format!("{} BOM lines, {} placements", assembly.bom_lines, assembly.placements))];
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
        checks.push(Check::new(Level::Info, "Not populated", listed(&assembly.not_populated)));
    }
    if !assembly.not_placed.is_empty() {
        checks.push(Check::new(Level::Info, "Not in the placement file", format!("in the BOM, excluded from position files: {}", listed(&assembly.not_placed))));
    }
    if !assembly.left_out.is_empty() {
        checks.push(Check::new(Level::Warn, "Left out of assembly", format!("with pads but excluded from the BOM or placement files: {}", listed(&assembly.left_out))));
    }
    if !house.assembles() {
        checks.push(Check::new(Level::Warn, "Assembly", format!("{} does not assemble boards: the BOM and placement files are for another assembler", house.name())));
    }
    checks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::V2;
    use crate::pcb::padstack::{PadstackMode, INNER_LAYERS};

        #[test]
    fn fab_ring_levels() {
        let cases: &[(&str, fn())] = &[
            ("pcbway_rings_follow_its_published_rows", || {
        let limits = House::Pcbway.limits(Copper::standard(2));
        let level = |found: i32| ring_check("Via annular ring", Some(found), limits.via_ring).level;
        assert_eq!((level(80_000), level(101_600), level(120_000), level(150_000)), (Level::Fail, Level::Warn, Level::Warn, Level::Pass));
        let heavy = House::Pcbway.limits(Copper { layers: 2, outer: 70_000, inner: 70_000 });
        assert_eq!(ring_check("Via annular ring", Some(120_000), heavy.via_ring).level, Level::Fail);
    }),
            ("a_common_via_passes_where_a_pad_ring_of_its_size_would_not", || {
        let limits = House::Jlcpcb.limits(Copper::standard(2));
        assert_eq!(ring_check("Via annular ring", Some(100_000), limits.via_ring).level, Level::Pass);
        assert_eq!(ring_check("Pad annular ring", Some(100_000), limits.pad_ring).level, Level::Fail);
        assert_eq!(ring_check("Pad annular ring", Some(200_000), limits.pad_ring).level, Level::Warn);

    }),
        ];
        for &(label, case) in cases {
            if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
                let message = payload.downcast_ref::<String>().map(String::as_str).or_else(|| payload.downcast_ref::<&str>().copied()).unwrap_or("panic");
                panic!("{label}: {message}");
            }
        }
    }

    #[test]
    fn limits_follow_layer_count_and_copper_weight() {
        let single = House::Jlcpcb.limits(Copper::standard(1));
        assert_eq!((single.drill, single.via_diameter, single.max_board), (300_000, Some(500_000), (606_000_000, 510_000_000)));
        let heavy = House::Jlcpcb.limits(Copper { layers: 2, outer: 70_000, inner: 70_000 });
        assert_eq!((heavy.outer.track, heavy.outer.space, heavy.pad_ring.least), (160_000, 160_000, 254_000));
        let stacked = House::Jlcpcb.limits(Copper { layers: 4, outer: 35_000, inner: 70_000 });
        assert_eq!((stacked.outer.track, stacked.inner.track), (90_000, 150_000));
        let drills: Vec<i32> = [2, 4, 6].map(|layers| House::Oshpark.limits(Copper::standard(layers)).drill).to_vec();
        assert_eq!(drills, [254_000, 254_000, 203_200]);
        assert!(!House::Oshpark.offers_weight(Copper { layers: 4, outer: 70_000, inner: 17_500 }));
        assert!(House::Oshpark.offers_weight(Copper { layers: 4, outer: 43_200, inner: 17_500 }));
    }

    #[test]
    fn rings_and_diameters_are_taken_over_every_copper_layer_of_a_padstack() {
        let via = "(via (at 10 10) (size 0.7) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000001\"))";
        let footprint = "(footprint \"T\" (layer \"F.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000100\") (at 0 0) (pad \"1\" thru_hole circle (at 20 20) (size 1.2 1.2) (drill 0.8) (layers \"*.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000101\")))";
        let (_, mut board) = super::super::house_rules::tests::board("padstack-layers", None, &[via, footprint]);
        let square = |size: i32| V2::new(size, size);
        for item in board.tracks.iter_mut() {
            if let BoardTrack::Via(via) = item {
                via.padstack.mode = PadstackMode::FrontInnerBack;
                via.padstack.set_size(square(700_000), F_CU);
                via.padstack.set_size(square(360_000), INNER_LAYERS);
                via.padstack.set_size(square(700_000), B_CU);
            }
        }
        let found = |board: &Board, title: &str| {
            let checks = board_checks(House::Jlcpcb, board);
            checks.into_iter().find(|check| check.title == title).unwrap_or_else(|| panic!("no {title} row"))
        };
        assert_eq!(found(&board, "Via annular ring").level, Level::Pass, "a 2 layer board has no inner layer");
        board.set_copper_layer_count(4);
        let ring = found(&board, "Via annular ring");
        assert_eq!((ring.level, ring.detail.contains("0.03 mm")), (Level::Fail, true), "{}", ring.detail);
        let diameter = found(&board, "Via diameter");
        assert!(diameter.detail.contains("0.36 mm"), "{}", diameter.detail);
        for (mode, layer) in [(PadstackMode::FrontInnerBack, B_CU), (PadstackMode::Custom, PcbLayerId(6))] {
            let mut board = board.clone();
            let pad = &mut board.footprints[0].pads[0];
            pad.padstack.mode = mode;
            pad.padstack.set_size(square(1_200_000), F_CU);
            pad.padstack.set_size(square(1_200_000), INNER_LAYERS);
            pad.padstack.set_size(square(1_200_000), B_CU);
            pad.padstack.set_size(square(850_000), layer);
            let ring = found(&board, "Pad annular ring");
            assert_eq!((ring.level, ring.detail.contains("0.025 mm")), (Level::Fail, true), "{mode:?}: {}", ring.detail);
        }
    }
}
