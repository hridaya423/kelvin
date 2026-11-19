// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_drc.cpp: the lists of the dialog after a run (UpdateData,
// updateDisplayedCounts, the ignored tests list).

use crate::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_WARNING};
use crate::rc_tree::{MarkerNode, Page, TREE_LIMIT, tab_title};

use super::super::design_settings::BoardDesignSettings;
use super::code::DrcCode;
use super::engine::DrcEngine;
use super::report::{MarkerType, Providers, ReportContext, SEVERITY_EXCLUSION, Violation};

/// The dialog after a run: the three marker pages, the badges, and the ignored tests.
#[derive(Debug, Clone, PartialEq)]
pub struct DrcLists {
    pub violations: Page,
    pub unconnected: Page,
    pub parity: Page,
    pub errors: usize,
    pub errors_overflowed: bool,
    pub warnings: usize,
    pub warnings_overflowed: bool,
    pub exclusions: usize,
    pub ignored_title: String,
    pub ignored: Vec<(DrcCode, String)>,
}

const MARKERS: &[MarkerType] = &[MarkerType::Drc, MarkerType::DrawingSheet];
const RATSNEST: &[MarkerType] = &[MarkerType::Ratsnest];
const PARITY: &[MarkerType] = &[MarkerType::Parity];

#[derive(Clone, Copy, PartialEq)]
enum PageKind {
    Markers,
    Unconnected,
    Footprints,
}

/// The page that `updateDisplayedCounts` charges with the error limit of a code.
fn page_of(code: DrcCode) -> PageKind {
    use DrcCode::*;
    match code {
        UnconnectedItems => PageKind::Unconnected,
        MissingFootprint | DuplicateFootprint | ExtraFootprint | NetConflict | SchematicParity | FootprintFilters | SchematicFieldsParity => {
            PageKind::Footprints
        }
        _ => PageKind::Markers,
    }
}

/// `RC_TREE_MODEL::rebuildTree` and `GetValue` for one DRC marker.
pub fn marker_node(context: &ReportContext, violation: &Violation) -> MarkerNode {
    let design = context.board.design;
    let mut node = MarkerNode::new(
        violation.serialize(),
        violation.severity(design) as i32,
        design.severity(violation.code) as i32,
        violation.error_message(),
    );
    for (slot, &uuid) in violation.items.iter().take(4).enumerate() {
        let text = if slot == 0 && violation.marker_type() == MarkerType::DrawingSheet { "Drawing Sheet".to_string() } else { context.item_text(uuid) };
        node.add_item(uuid, &text);
    }
    node.set_comment(violation.excluded, &violation.comment);
    node
}

/// The lists of the dialog after a run with the severities of its filter. The schematic parity page counts only
/// when the run tested the footprints.
pub fn drc_lists(context: &ReportContext, engine: &DrcEngine, violations: &[Violation], severities: i32, footprint_tests_run: bool) -> DrcLists {
    let design = context.board.design;
    let providers = Providers::new(violations, design, severities);
    let count = |types: &[MarkerType], severity: i32| {
        violations.iter().filter(|v| types.contains(&v.marker_type()) && v.severity(design) as i32 & severity > 0).count()
    };
    let counted: Vec<&[MarkerType]> = if footprint_tests_run { vec![MARKERS, RATSNEST, PARITY] } else { vec![MARKERS, RATSNEST] };
    let total = |severity: i32| counted.iter().map(|types| count(types, severity)).sum::<usize>();

    let (mut errors_overflowed, mut warnings_overflowed) = (false, false);
    let mut overflowed = Vec::new();
    for code in DrcCode::ALL.into_iter().filter(|&code| engine.is_error_limit_exceeded(code)) {
        let severity = design.severity(code) as i32;
        errors_overflowed |= severity == RPT_SEVERITY_ERROR;
        warnings_overflowed |= severity == RPT_SEVERITY_WARNING;
        if (severities & RPT_SEVERITY_WARNING != 0 && severity == RPT_SEVERITY_WARNING) || (severities & RPT_SEVERITY_ERROR != 0 && severity == RPT_SEVERITY_ERROR) {
            overflowed.push(page_of(code));
        }
    }

    let page = |template: &str, indices: &[usize], kind: PageKind| Page {
        title: tab_title(template, Some(indices.len()), overflowed.contains(&kind)),
        markers: indices.iter().take(TREE_LIMIT).map(|&i| marker_node(context, &violations[i])).collect(),
    };
    let mut parity = page("Schematic Parity (%s)", &providers.parity, PageKind::Footprints);
    if !footprint_tests_run {
        parity.title = "Schematic Parity (%s)".replace("%s", "not run");
    }
    let ignored = ignored_tests(design);
    DrcLists {
        violations: page("Violations (%s)", &providers.markers, PageKind::Markers),
        unconnected: page("Unconnected Items (%s)", &providers.ratsnest, PageKind::Unconnected),
        parity,
        errors: total(RPT_SEVERITY_ERROR),
        errors_overflowed,
        warnings: total(RPT_SEVERITY_WARNING),
        warnings_overflowed,
        exclusions: total(SEVERITY_EXCLUSION),
        ignored_title: tab_title("Ignored Tests (%s)", Some(ignored.len()), false),
        ignored,
    }
}

/// The ignored tests list: each test of `DRC_ITEM::GetItemsWithSeverities` whose severity is ignore.
pub fn ignored_tests(design: &BoardDesignSettings) -> Vec<(DrcCode, String)> {
    DrcCode::WITH_SEVERITIES.into_iter().filter(|&code| design.ignore(code)).map(|code| (code, format!(" \u{2022} {}", code.title()))).collect()
}
