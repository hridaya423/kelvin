// Port of KiCad 10.0.8 pcbnew/tools/board_inspection_tool.cpp (InspectDRCError, InspectDRCErrorMenuText,
// InspectConstraints, reportHeader, reportCompileError, reportMin, reportOpt and reportMax). The pages are lists of
// the HTML lines that the book reporter dialogs receive.

use crate::libeval::drc_rule::DrcConstraintType;
use crate::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE};
use crate::properties::units::string_from_value;

use super::super::expr::item::ItemId;
use super::super::expr::ExprBoard;
use super::super::item::*;
use super::super::layer::{PcbLayerId, F_CU, B_CU, UNDEFINED_LAYER};
use super::super::pad::PadAttrib;
use super::code::DrcCode;
use super::describe::item_description;
use super::engine::{escape_html, Constraint, DrcEngine};
use super::item_props::{is_connected, pad_of};
use super::library_parity::FootprintLibraries;

/// One page of a book reporter: its lines, or one list of lines for each layer that the user picks between.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReportPage {
    pub title: String,
    pub lines: Vec<String>,
    pub per_layer: Vec<(String, Vec<String>)>,
}

impl ReportPage {
    pub fn new(title: impl Into<String>) -> ReportPage {
        ReportPage { title: title.into(), ..ReportPage::default() }
    }
}

/// The `BOARD_INSPECTION_TOOL` of one board: the drc engine that `makeDRCEngine` builds, the frame's units and the
/// active layer.
pub struct Inspector<'a> {
    pub engine: &'a DrcEngine,
    pub board: &'a ExprBoard<'a>,
    pub units: EdaUnits,
    pub active: PcbLayerId,
    pub compile_error: bool,
    pub courtyard_error: bool,
    pub libraries: &'a FootprintLibraries,
}

/// Why a report cannot be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectError {
    EmptyGroup,
    NoReport,
}

impl Inspector<'_> {
    pub(super) fn string_from_value(&self, value: i32) -> String {
        string_from_value(&PCB_IU_SCALE, self.units, value as f64, true, EdaDataType::Distance)
    }

    pub(super) fn report_min(&self, constraint: &Constraint) -> String {
        if constraint.value.has_min() { self.string_from_value(constraint.value.min()) } else { "<i>undefined</i>".to_string() }
    }

    pub(super) fn report_opt(&self, constraint: &Constraint) -> String {
        if constraint.value.has_opt() { self.string_from_value(constraint.value.opt()) } else { "<i>undefined</i>".to_string() }
    }

    pub(super) fn report_max(&self, constraint: &Constraint) -> String {
        if constraint.value.has_max() { self.string_from_value(constraint.value.max()) } else { "<i>undefined</i>".to_string() }
    }

    /// `BOARD_INSPECTION_TOOL::getItemDescription`.
    pub(super) fn item_description(&self, item: ItemId) -> String {
        let board = self.board.board;
        let mut text = item_description(board, item, self.units);
        let npth = pad_of(board, item).is_some_and(|(_, pad)| pad.attribute == PadAttrib::Npth);
        if is_connected(board, item) && !npth {
            text.push_str(&format!(" [netclass {}]", self.board.effective_net_class(item).human_readable_name()));
        }
        text
    }

    pub(super) fn report_compile_error(&self, lines: &mut Vec<String>) {
        lines.push(String::new());
        lines.push("Report incomplete: could not compile custom design rules.&nbsp;&nbsp;<a href='$CUSTOM_RULES'>Show design rules.</a>".to_string());
    }

    /// `reportHeader` with the items and, when given, the layer.
    pub(super) fn report_header(&self, lines: &mut Vec<String>, title: &str, items: &[ItemId], layer: Option<PcbLayerId>) {
        let items: Vec<Option<ItemId>> = items.iter().map(|&item| Some(item)).collect();
        self.report_header_with(lines, title, &items, layer);
    }

    /// `reportHeader` where an item can be missing: a null item has no description.
    pub(super) fn report_header_with(&self, lines: &mut Vec<String>, title: &str, items: &[Option<ItemId>], layer: Option<PcbLayerId>) {
        lines.push(format!("<h7>{}</h7>", escape_html(title)));
        let mut list = String::from("<ul>");
        if let Some(layer) = layer {
            list.push_str(&format!("<li>{}</li>", escape_html(&format!("Layer {}", self.board.board.layer_name(layer)))));
        }
        for item in items {
            let text = item.map(|item| self.item_description(item)).unwrap_or_default();
            list.push_str(&format!("<li>{}</li>", escape_html(&text)));
        }
        list.push_str("</ul>");
        lines.push(list);
    }

    fn eval(&self, ty: DrcConstraintType, a: Option<ItemId>, b: Option<ItemId>, layer: PcbLayerId, lines: &mut Vec<String>) -> Constraint {
        self.engine.eval_rules_reporting(self.board, ty, a, b, layer, lines)
    }

    fn courtyard_note(&self, lines: &mut Vec<String>) {
        if self.courtyard_error {
            lines.push(String::new());
            lines.push(
                "Report may be incomplete: some footprint courtyards are malformed.&nbsp;&nbsp;<a href='$DRC'>Run DRC for a full analysis.</a>".to_string(),
            );
        }
    }

    /// One page for a constraint: the header, the evaluation and the resolved values.
    fn constraint_page(
        &self,
        title: &str,
        header: &str,
        ty: DrcConstraintType,
        item: ItemId,
        layer: PcbLayerId,
        resolved: impl Fn(&Inspector, &Constraint) -> String,
    ) -> ReportPage {
        let mut page = ReportPage::new(title);
        self.report_header(&mut page.lines, header, &[item], None);
        let constraint = self.eval(ty, Some(item), None, layer, &mut page.lines);
        if self.compile_error {
            self.report_compile_error(&mut page.lines);
        }
        page.lines.push(String::new());
        page.lines.push(resolved(self, &constraint));
        page
    }

    /// `BOARD_INSPECTION_TOOL::InspectConstraints` for the single `item`.
    pub fn inspect_constraints(&self, item: ItemId) -> Vec<ReportPage> {
        use DrcConstraintType::*;
        let board = self.board.board;
        let kind = item.kicad_type(board);
        let layer = item.layer(board);
        let min_opt_max = |what: &'static str| {
            move |me: &Inspector, c: &Constraint| format!("Resolved {what} constraints: min {}; opt {}; max {}.", me.report_min(c), me.report_opt(c), me.report_max(c))
        };
        let mut pages = Vec::new();

        if kind == PCB_TRACE_T {
            pages.push(self.constraint_page("Track Width", "Track width resolution for:", TrackWidth, item, layer, min_opt_max("width")));
        }
        if kind == PCB_VIA_T {
            pages.push(self.constraint_page("Via Diameter", "Via diameter resolution for:", ViaDiameter, item, UNDEFINED_LAYER, min_opt_max("diameter")));
            pages.push(self.constraint_page(
                "Via Annular Width",
                "Via annular width resolution for:",
                AnnularWidth,
                item,
                UNDEFINED_LAYER,
                min_opt_max("annular width"),
            ));
        }
        let drilled_pad = pad_of(board, item).is_some_and(|(_, pad)| pad.padstack.drill.size.x > 0);
        if (kind == PCB_PAD_T && drilled_pad) || kind == PCB_VIA_T {
            pages.push(self.constraint_page("Hole Size", "Hole size resolution for:", HoleSize, item, UNDEFINED_LAYER, min_opt_max("hole size")));
        }
        let is_track = matches!(kind, PCB_TRACE_T | PCB_ARC_T | PCB_VIA_T);
        if kind == PCB_PAD_T || kind == PCB_SHAPE_T || is_track {
            pages.push(self.constraint_page(
                "Solder Mask",
                "Solder mask expansion resolution for:",
                SolderMaskExpansion,
                item,
                UNDEFINED_LAYER,
                |me, c| format!("Resolved solder mask expansion: {}.", me.report_opt(c)),
            ));
        }
        if kind == PCB_PAD_T {
            let mut page = ReportPage::new("Solder Paste");
            self.report_header(&mut page.lines, "Solder paste absolute clearance resolution for:", &[item], None);
            let constraint = self.eval(SolderPasteAbsMargin, Some(item), None, UNDEFINED_LAYER, &mut page.lines);
            if self.compile_error {
                self.report_compile_error(&mut page.lines);
            }
            page.lines.push(String::new());
            page.lines.push(format!("Resolved solder paste absolute clearance: {}.", self.report_opt(&constraint)));
            self.report_header(&mut page.lines, "Solder paste relative clearance resolution for:", &[item], None);
            let constraint = self.eval(SolderPasteRelMargin, Some(item), None, UNDEFINED_LAYER, &mut page.lines);
            if self.compile_error {
                self.report_compile_error(&mut page.lines);
            }
            page.lines.extend([String::new(), String::new(), String::new()]);
            page.lines.push(format!("Resolved solder paste relative clearance: {}.", self.report_opt(&constraint)));
            pages.push(page);
        }
        if matches!(kind, PCB_FIELD_T | PCB_TEXT_T | PCB_TEXTBOX_T) {
            let mut page = ReportPage::new("Text Size");
            self.report_header(&mut page.lines, "Text height resolution for:", &[item], None);
            let constraint = self.eval(TextHeight, Some(item), None, UNDEFINED_LAYER, &mut page.lines);
            if self.compile_error {
                self.report_compile_error(&mut page.lines);
            }
            page.lines.push(String::new());
            page.lines.push(min_opt_max("height")(self, &constraint));
            page.lines.extend([String::new(), String::new(), String::new()]);
            self.report_header(&mut page.lines, "Text thickness resolution for:", &[item], None);
            let constraint = self.eval(TextThickness, Some(item), None, UNDEFINED_LAYER, &mut page.lines);
            if self.compile_error {
                self.report_compile_error(&mut page.lines);
            }
            page.lines.push(String::new());
            page.lines.push(min_opt_max("thickness")(self, &constraint));
            pages.push(page);
        }

        let mut keepouts = ReportPage::new("Keepouts");
        self.report_header(&mut keepouts.lines, "Keepout resolution for:", &[item], None);
        let constraint = self.eval(Disallow, Some(item), None, layer, &mut keepouts.lines);
        if self.compile_error {
            self.report_compile_error(&mut keepouts.lines);
        }
        self.courtyard_note(&mut keepouts.lines);
        keepouts.lines.push(String::new());
        keepouts.lines.push(if constraint.disallow_flags != 0 { "Item <b>disallowed</b> at current location." } else { "Item allowed at current location." }.to_string());
        pages.push(keepouts);

        let mut assertions = ReportPage::new("Assertions");
        self.report_header(&mut assertions.lines, "Assertions for:", &[item], None);
        if self.compile_error {
            self.report_compile_error(&mut assertions.lines);
        }
        self.courtyard_note(&mut assertions.lines);
        self.engine.process_assertions_reporting(self.board, item, &mut assertions.lines);
        pages.push(assertions);
        pages
    }

    /// `BOARD_INSPECTION_TOOL::InspectDRCErrorMenuText`: which report the violation of `code` offers.
    pub fn inspect_menu_kind(code: DrcCode) -> Option<InspectKind> {
        use DrcCode::*;
        match code {
            Clearance | EdgeClearance | HoleClearance | DrilledHolesTooClose | StarvedThermal => Some(InspectKind::Clearance),
            TextHeight | TextThickness | DiffPairUncoupledLengthTooLong | TrackWidth | TrackAngle | TrackSegmentLength | ViaDiameter
            | AnnularWidth | DrillOutOfRange | MicroviaDrillOutOfRange | ConnectionWidth | AssertionFailure => Some(InspectKind::Constraints),
            LibFootprintMismatch => Some(InspectKind::DiffFootprint),
            _ => None,
        }
    }

    /// `BOARD_INSPECTION_TOOL::InspectDRCError`: the report of the violation of `code` for the items `ids`, the main
    /// item first. The mismatch of a library footprint has a footprint compare instead, which this does not make.
    pub fn inspect_drc_error(&self, code: DrcCode, main: Option<ItemId>, aux: Option<ItemId>, all: &[ItemId]) -> Result<Vec<ReportPage>, InspectError> {
        use DrcConstraintType::*;
        let board = self.board.board;
        let (Some(a), b) = (main, aux) else { return Err(InspectError::NoReport) };
        let mut layer = self.active;
        let items = |with_b: bool| -> Vec<ItemId> { std::iter::once(a).chain(b.filter(|_| with_b)).collect() };
        let same_net = |a: ItemId, b: Option<ItemId>| match b {
            Some(b) if is_connected(board, a) && is_connected(board, b) => a.net(board).unwrap_or(0) == b.net(board).unwrap_or(0),
            _ => false,
        };
        let mut page;
        match code {
            DrcCode::DiffPairUncoupledLengthTooLong => {
                let ac = Some(a).filter(|&a| is_connected(board, a));
                let mut bc = b.filter(|&b| is_connected(board, b));
                for &id in all {
                    bc = Some(id).filter(|&id| is_connected(board, id));
                    if ac.is_some_and(|ac| bc.is_some_and(|bc| ac.net(board) != bc.net(board))) {
                        break;
                    }
                }
                page = ReportPage::new("Uncoupled Length");
                self.report_header_with(&mut page.lines, "Diff pair uncoupled length resolution for:", &[ac, bc], None);
                if self.compile_error {
                    self.report_compile_error(&mut page.lines);
                }
                let constraint = self.eval(MaxUncoupled, Some(a), b, layer, &mut page.lines);
                page.lines.push(String::new());
                page.lines.push(format!("Resolved max uncoupled length: {}.", self.report_max(&constraint)));
            }
            DrcCode::TextHeight | DrcCode::TextThickness => {
                let (title, header, ty, word) = if code == DrcCode::TextHeight {
                    ("Text Height", "Text height resolution for:", TextHeight, "height")
                } else {
                    ("Text Thickness", "Text thickness resolution for:", TextThickness, "thickness")
                };
                page = ReportPage::new(title);
                self.report_header(&mut page.lines, header, &[a], None);
                if self.compile_error {
                    self.report_compile_error(&mut page.lines);
                }
                let constraint = self.eval(ty, Some(a), b, layer, &mut page.lines);
                page.lines.push(String::new());
                page.lines.push(format!("Resolved {word} constraints: min {}; max {}.", self.report_min(&constraint), self.report_max(&constraint)));
            }
            DrcCode::TrackWidth
            | DrcCode::TrackAngle
            | DrcCode::TrackSegmentLength
            | DrcCode::ViaDiameter
            | DrcCode::AnnularWidth
            | DrcCode::DrillOutOfRange
            | DrcCode::MicroviaDrillOutOfRange => {
                let (title, header, ty, word) = match code {
                    DrcCode::TrackWidth => ("Track Width", "Track width resolution for:", TrackWidth, "width"),
                    DrcCode::TrackAngle => ("Track Angle", "Track Angle resolution for:", TrackAngle, "angle"),
                    DrcCode::TrackSegmentLength => ("Track Segment Length", "Track segment length resolution for:", TrackSegmentLength, "segment length"),
                    DrcCode::ViaDiameter => ("Via Diameter", "Via diameter resolution for:", ViaDiameter, "diameter"),
                    DrcCode::AnnularWidth => ("Via Annulus", "Via annular width resolution for:", AnnularWidth, "annular width"),
                    _ => ("Hole Size", "Hole size resolution for:", HoleSize, "hole size"),
                };
                page = ReportPage::new(title);
                self.report_header(&mut page.lines, header, &[a], None);
                if self.compile_error {
                    self.report_compile_error(&mut page.lines);
                }
                let constraint = self.eval(ty, Some(a), b, layer, &mut page.lines);
                page.lines.push(String::new());
                page.lines.push(format!("Resolved {word} constraints: min {}; max {}.", self.report_min(&constraint), self.report_max(&constraint)));
            }
            DrcCode::ConnectionWidth => {
                page = ReportPage::new("Connection Width");
                self.report_header(&mut page.lines, "Connection width resolution for:", &items(true), None);
                if self.compile_error {
                    self.report_compile_error(&mut page.lines);
                }
                let constraint = self.eval(ConnectionWidth, Some(a), b, layer, &mut page.lines);
                page.lines.push(String::new());
                page.lines.push(format!("Resolved min connection width: {}.", self.report_min(&constraint)));
            }
            DrcCode::HoleClearance => {
                page = ReportPage::new("Hole Clearance");
                self.report_header(&mut page.lines, "Hole clearance resolution for:", &items(true), None);
                if self.compile_error {
                    self.report_compile_error(&mut page.lines);
                }
                if same_net(a, b) {
                    page.lines.push(String::new());
                    page.lines.push("Items belong to the same net. Clearance is 0.".to_string());
                } else {
                    let constraint = self.eval(HoleClearance, Some(a), b, layer, &mut page.lines);
                    page.lines.push(String::new());
                    page.lines.push(format!("Resolved min clearance: {}.", self.string_from_value(constraint.value.min())));
                }
                page.lines.extend([String::new(), String::new(), String::new()]);
                self.report_header(&mut page.lines, "Physical hole clearance resolution for:", &items(true), Some(layer));
                let constraint = self.eval(PhysicalHoleClearance, Some(a), b, layer, &mut page.lines);
                page.lines.push(String::new());
                if !self.engine.has_rules_for_constraint_type(PhysicalHoleClearance) {
                    page.lines.push("No 'physical_hole_clearance' constraints defined.".to_string());
                } else {
                    page.lines.push(format!("Resolved min clearance: {}.", self.string_from_value(constraint.value.min())));
                }
            }
            DrcCode::DrilledHolesTooClose => {
                page = ReportPage::new("Hole to Hole");
                self.report_header(&mut page.lines, "Hole-to-hole clearance resolution for:", &items(true), None);
                if self.compile_error {
                    self.report_compile_error(&mut page.lines);
                }
                let constraint = self.eval(HoleToHole, Some(a), b, UNDEFINED_LAYER, &mut page.lines);
                page.lines.push(String::new());
                page.lines.push(format!("Resolved min clearance: {}.", self.string_from_value(constraint.value.min())));
            }
            DrcCode::EdgeClearance => {
                page = ReportPage::new("Edge Clearance");
                self.report_header(&mut page.lines, "Edge clearance resolution for:", &items(true), None);
                if self.compile_error {
                    self.report_compile_error(&mut page.lines);
                }
                let constraint = self.eval(EdgeClearance, Some(a), b, layer, &mut page.lines);
                page.lines.push(String::new());
                page.lines.push(format!("Resolved min clearance: {}.", self.string_from_value(constraint.value.min())));
            }
            DrcCode::Clearance => {
                let b_item = b;
                let smd_layer = |item: ItemId| {
                    pad_of(board, item).filter(|(_, pad)| pad.attribute == PadAttrib::Smd).map(|_| if item.is_on_layer(board, F_CU) { F_CU } else { B_CU })
                };
                if matches!(a.kicad_type(board), PCB_TRACE_T | PCB_ARC_T) {
                    layer = a.layer(board);
                } else if b_item.is_some_and(|b| matches!(b.kicad_type(board), PCB_TRACE_T | PCB_ARC_T)) {
                    layer = b_item.expect("a second item").layer(board);
                } else if let Some(smd) = smd_layer(a) {
                    layer = smd;
                } else if let Some(smd) = b_item.and_then(|b| (b.kicad_type(board) == PCB_PAD_T).then_some(b)).and_then(smd_layer) {
                    layer = smd;
                }
                page = ReportPage::new("Clearance");
                self.report_header(&mut page.lines, "Clearance resolution for:", &items(true), Some(layer));
                if self.compile_error {
                    self.report_compile_error(&mut page.lines);
                }
                if same_net(a, b) {
                    page.lines.push(String::new());
                    page.lines.push("Items belong to the same net. Clearance is 0.".to_string());
                } else {
                    let constraint = self.eval(Clearance, Some(a), b, layer, &mut page.lines);
                    page.lines.push(String::new());
                    page.lines.push(format!("Resolved min clearance: {}.", self.string_from_value(constraint.value.min())));
                }
                page.lines.extend([String::new(), String::new(), String::new()]);
                self.report_header(&mut page.lines, "Physical clearance resolution for:", &items(true), Some(layer));
                let constraint = self.eval(PhysicalClearance, Some(a), b, layer, &mut page.lines);
                page.lines.push(String::new());
                if !self.engine.has_rules_for_constraint_type(PhysicalClearance) {
                    page.lines.push("No 'physical_clearance' constraints defined.".to_string());
                } else {
                    page.lines.push(format!("Resolved min clearance: {}.", self.string_from_value(constraint.value.min())));
                }
            }
            DrcCode::AssertionFailure => {
                page = ReportPage::new("Assertions");
                self.report_header(&mut page.lines, "Assertions for:", &[a], None);
                if self.compile_error {
                    self.report_compile_error(&mut page.lines);
                }
                self.engine.process_assertions_reporting(self.board, a, &mut page.lines);
            }
            _ => return Err(InspectError::NoReport),
        }
        Ok(vec![page])
    }
}

/// Which action `InspectDRCErrorMenuText` names for a violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectKind {
    Clearance,
    Constraints,
    DiffFootprint,
}
