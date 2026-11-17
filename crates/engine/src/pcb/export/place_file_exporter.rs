// Port of KiCad 10.0.8 pcbnew/exporters/place_file_exporter.cpp (GenPositionData) and place_file_exporter.h.

use std::fmt::Write as _;

use crate::font::strings::unescape_string;
use crate::geom::stl_sort;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::footprint::{Footprint, FP_SMD};
use crate::pcb::layer::*;
use crate::pcb::pad::PadAttrib;
use crate::pcb::sort::str_num_cmp;
use crate::pcb::units::{IU_PER_MILS, IU_PER_MM};

use super::{DateTime, BUILD_VERSION};

pub const FRONT_SIDE_NAME: &str = "top";
pub const BACK_SIDE_NAME: &str = "bottom";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectSide {
    NoSide,
    BackSide,
    FrontSide,
    BothSides,
}

#[derive(Clone)]
struct ListMod<'a> {
    footprint: &'a Footprint,
    reference: String,
    value: String,
    layer: PcbLayerId,
}

pub struct PlaceFileExporter<'a> {
    board: &'a Board,
    units_mm: bool,
    only_smd: bool,
    exclude_all_th: bool,
    exclude_dnp: bool,
    exclude_bom: bool,
    negate_bottom_x: bool,
    side: SelectSide,
    format_csv: bool,
    place_offset: V2,
    variant: String,
}

/// `FOOTPRINT::HasThroughHolePads`.
pub fn has_through_hole_pads(footprint: &Footprint) -> bool {
    footprint.pads.iter().any(|pad| pad.attribute != PadAttrib::Smd)
}

/// `printf( "%-*s" )` with the width in characters, as `wxString::Printf` counts them.
fn left(text: &str, width: usize) -> String {
    format!("{text:<width$}")
}

impl<'a> PlaceFileExporter<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        board: &'a Board,
        units_mm: bool,
        only_smd: bool,
        exclude_all_th: bool,
        exclude_dnp: bool,
        exclude_bom: bool,
        top_side: bool,
        bottom_side: bool,
        format_csv: bool,
        use_aux_origin: bool,
        negate_bottom_x: bool,
    ) -> PlaceFileExporter<'a> {
        let side = match (top_side, bottom_side) {
            (true, true) => SelectSide::BothSides,
            (true, false) => SelectSide::FrontSide,
            (false, true) => SelectSide::BackSide,
            (false, false) => SelectSide::NoSide,
        };
        PlaceFileExporter {
            board,
            units_mm,
            only_smd,
            exclude_all_th,
            exclude_dnp,
            exclude_bom,
            negate_bottom_x,
            side,
            format_csv,
            place_offset: if use_aux_origin { board.design.aux_origin } else { V2::default() },
            variant: String::new(),
        }
    }

    pub fn set_variant(&mut self, variant: &str) {
        self.variant = variant.to_string();
    }

    pub fn gen_position_data(&self) -> String {
        let mut buffer = String::new();
        let (mut len_ref_text, mut len_val_text, mut len_pkg_text) = (8, 8, 16);
        let conv_unit = if self.units_mm { 1.0 / IU_PER_MM } else { 0.001 / IU_PER_MILS };
        let unit_text = if self.units_mm { "## Unit = mm, Angle = deg.\n" } else { "## Unit = inches, Angle = deg.\n" };
        let mut list = Vec::new();
        for footprint in &self.board.footprints {
            if self.side != SelectSide::BothSides {
                if footprint.layer == B_CU && self.side != SelectSide::BackSide {
                    continue;
                }
                if footprint.layer == F_CU && self.side != SelectSide::FrontSide {
                    continue;
                }
            }
            if footprint.excluded_from_pos_files_for_variant(&self.variant) {
                continue;
            }
            if self.only_smd && footprint.attributes & FP_SMD == 0 {
                continue;
            }
            if self.exclude_all_th && has_through_hole_pads(footprint) {
                continue;
            }
            if self.exclude_dnp && footprint.dnp_for_variant(&self.variant) {
                continue;
            }
            if self.exclude_bom && footprint.excluded_from_bom_for_variant(&self.variant) {
                continue;
            }
            let item = ListMod {
                footprint,
                reference: footprint.reference().to_string(),
                value: unescape_string(&footprint.field_value_for_variant(&self.variant, "Value")),
                layer: footprint.layer,
            };
            len_ref_text = len_ref_text.max(item.reference.chars().count());
            len_val_text = len_val_text.max(item.value.chars().count());
            len_pkg_text = len_pkg_text.max(footprint.fpid.item.chars().count());
            list.push(item);
        }
        if list.len() > 1 {
            stl_sort::sort_by(&mut list, |a, b| if a.layer == b.layer { str_num_cmp(&a.reference, &b.reference) < 0 } else { a.layer > b.layer });
        }
        let side_name = |layer: PcbLayerId| if layer == F_CU { FRONT_SIDE_NAME } else { BACK_SIDE_NAME };
        if self.format_csv {
            buffer.push_str("Ref,Val,Package,PosX,PosY,Rot,Side\n");
            for item in &list {
                let mut pos = item.footprint.pos - self.place_offset;
                if item.layer == B_CU && self.negate_bottom_x {
                    pos.x = -pos.x;
                }
                let _ = writeln!(
                    buffer,
                    "\"{}\",\"{}\",\"{}\",{:.6},{:.6},{:.6},{}",
                    item.reference,
                    item.value,
                    item.footprint.fpid.item,
                    pos.x as f64 * conv_unit,
                    -pos.y as f64 * conv_unit,
                    item.footprint.orient.degrees(),
                    side_name(item.layer)
                );
            }
        } else {
            let _ = writeln!(buffer, "### Footprint positions - created on {} ###", DateTime::now().iso8601());
            let _ = writeln!(buffer, "### Printed by KiCad version {BUILD_VERSION}");
            buffer.push_str(unit_text);
            buffer.push_str("## Side : ");
            buffer.push_str(match self.side {
                SelectSide::BackSide => BACK_SIDE_NAME,
                SelectSide::FrontSide => FRONT_SIDE_NAME,
                SelectSide::BothSides => "All",
                SelectSide::NoSide => "---",
            });
            buffer.push('\n');
            let _ = writeln!(
                buffer,
                "{}  {}  {}  {:>9.9}  {:>9.9}  {:>8.8}  {}",
                left("# Ref", len_ref_text),
                left("Val", len_val_text),
                left("Package", len_pkg_text),
                "PosX",
                "PosY",
                "Rot",
                "Side"
            );
            for item in &list {
                let mut pos = item.footprint.pos - self.place_offset;
                if item.layer == B_CU && self.negate_bottom_x {
                    pos.x = -pos.x;
                }
                let _ = writeln!(
                    buffer,
                    "{}  {}  {}  {:9.4}  {:9.4}  {:8.4}  {}",
                    left(&item.reference.replace(' ', "_"), len_ref_text),
                    left(&item.value.replace(' ', "_"), len_val_text),
                    left(&item.footprint.fpid.item.replace(' ', "_"), len_pkg_text),
                    pos.x as f64 * conv_unit,
                    -pos.y as f64 * conv_unit,
                    item.footprint.orient.degrees(),
                    side_name(item.layer)
                );
            }
            buffer.push_str("## End\n");
        }
        buffer
    }

    /// `DecorateFilename`.
    pub fn decorate_filename(base_name: &str, front: bool, back: bool) -> String {
        match (front, back) {
            (true, true) => format!("{base_name}-all"),
            (true, false) => format!("{base_name}-{FRONT_SIDE_NAME}"),
            (false, true) => format!("{base_name}-{BACK_SIDE_NAME}"),
            (false, false) => base_name.to_string(),
        }
    }
}
