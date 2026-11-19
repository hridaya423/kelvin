// Port of KiCad 10.0.8 pcbnew/pcbplot.cpp.

use std::path::{Path, PathBuf};

use crate::pcb::board::Board;
use crate::pcb::export::plotter_gerber::gbr_make_project_guid_from_string;
use crate::pcb::export::{DateTime, BUILD_VERSION};
use crate::pcb::layer::*;
use crate::plot::Plotter;

/// `CopperLayerToOrdinal`.
pub fn copper_layer_to_ordinal(layer: PcbLayerId) -> i32 {
    match layer {
        F_CU => 0,
        B_CU => MAX_CU_LAYERS - 1,
        _ => (layer.0 - B_CU.0) / 2,
    }
}

/// `GetGerberProtelExtension`.
pub fn gerber_protel_extension(layer: PcbLayerId) -> String {
    if layer.is_copper() {
        return match layer {
            F_CU => "gtl".to_string(),
            B_CU => "gbl".to_string(),
            _ => format!("g{}", copper_layer_to_ordinal(layer)),
        };
    }
    match layer {
        B_ADHES => "gba",
        F_ADHES => "gta",
        B_PASTE => "gbp",
        F_PASTE => "gtp",
        B_SILKS => "gbo",
        F_SILKS => "gto",
        B_MASK => "gbs",
        F_MASK => "gts",
        EDGE_CUTS => "gm1",
        _ => "gbr",
    }
    .to_string()
}

/// `GetGerberFileFunctionAttribute`.
pub fn gerber_file_function_attribute(board: &Board, layer: PcbLayerId) -> String {
    let attrib = match layer {
        F_ADHES => "Glue,Top".to_string(),
        B_ADHES => "Glue,Bot".to_string(),
        F_SILKS => "Legend,Top".to_string(),
        B_SILKS => "Legend,Bot".to_string(),
        F_MASK => "Soldermask,Top".to_string(),
        B_MASK => "Soldermask,Bot".to_string(),
        F_PASTE => "Paste,Top".to_string(),
        B_PASTE => "Paste,Bot".to_string(),
        EDGE_CUTS => "Profile,NP".to_string(),
        DWGS_USER => "OtherDrawing,Comment".to_string(),
        CMTS_USER => "Other,Comment".to_string(),
        ECO1_USER => "Other,ECO1".to_string(),
        ECO2_USER => "Other,ECO2".to_string(),
        B_FAB => "AssemblyDrawing,Bot".to_string(),
        F_FAB => "AssemblyDrawing,Top".to_string(),
        B_CU => format!("Copper,L{},Bot", board.copper_layer_count),
        F_CU => "Copper,L1,Top".to_string(),
        _ if layer.is_copper() => format!("Copper,L{},Inr", (layer.0 - B_CU.0) / 2 + 1),
        _ => "Other,User".to_string(),
    };
    format!("%TF.FileFunction,{attrib}*%")
}

/// `GetGerberFilePolarityAttribute`.
fn gerber_file_polarity_attribute(layer: PcbLayerId) -> &'static str {
    match layer {
        F_ADHES | B_ADHES | F_SILKS | B_SILKS | F_PASTE | B_PASTE => "%TF.FilePolarity,Positive*%",
        F_MASK | B_MASK => "%TF.FilePolarity,Negative*%",
        _ if layer.is_copper() => "%TF.FilePolarity,Positive*%",
        _ => "",
    }
}

/// `makeStringCompatX1`.
fn make_string_compat_x1(text: &str, use_x1_compatibility_mode: bool) -> String {
    if use_x1_compatibility_mode { format!("G04 #@! {}", text.replace('%', "")) } else { text.to_string() }
}

/// `replaceReservedCharsField`.
fn replace_reserved_chars_field(text: &str) -> String {
    text.replace(',', "_").replace('*', "\\u002A").replace('%', "\\u0025")
}

/// `wxString::ToAscii`: characters outside ASCII become `_`.
fn to_ascii(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect()
}

/// `GbrMakeCreationDateAttributeString` for the X2 and X1 formats, in UTC.
pub fn gbr_make_creation_date_attribute_string(x1: bool, date: &DateTime) -> String {
    if x1 {
        format!("G04 #@! TF.CreationDate,{}*", date.iso8601_with_offset())
    } else {
        format!("%TF.CreationDate,{}*%", date.iso8601_with_offset())
    }
}

/// `AddGerberX2Header`. `board_path` is `BOARD::GetFileName()`.
pub fn add_gerber_x2_header(plotter: &mut dyn Plotter, board: &Board, board_path: &Path, use_x1_compatibility_mode: bool, date: &DateTime) {
    let text = format!("%TF.GenerationSoftware,KiCad,Pcbnew,{BUILD_VERSION}*%");
    plotter.add_line_to_header(&make_string_compat_x1(&text, use_x1_compatibility_mode));
    plotter.add_line_to_header(&gbr_make_creation_date_attribute_string(use_x1_compatibility_mode, date));
    let full_name = board_path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let guid = gbr_make_project_guid_from_string(&full_name);
    let name = replace_reserved_chars_field(&board_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
    let mut rev = replace_reserved_chars_field(&board.title_block.revision);
    if rev.is_empty() {
        rev = "rev?".to_string();
    }
    let text = format!("%TF.ProjectId,{},{guid},{}*%", to_ascii(&name), to_ascii(&rev));
    plotter.add_line_to_header(&make_string_compat_x1(&text, use_x1_compatibility_mode));
    let aux = board.design.aux_origin;
    let registration_id = if board.plot_params.use_aux_origin && aux.x != 0 && aux.y != 0 {
        format!("PX{:x}PY{:x}", aux.x, aux.y)
    } else {
        "Original".to_string()
    };
    let text = format!("%TF.SameCoordinates,{registration_id}*%");
    plotter.add_line_to_header(&make_string_compat_x1(&text, use_x1_compatibility_mode));
}

/// `AddGerberX2Attribute`.
pub fn add_gerber_x2_attribute(plotter: &mut dyn Plotter, board: &Board, board_path: &Path, layer: PcbLayerId, use_x1_compatibility_mode: bool, date: &DateTime) {
    add_gerber_x2_header(plotter, board, board_path, use_x1_compatibility_mode, date);
    let text = gerber_file_function_attribute(board, layer);
    plotter.add_line_to_header(&make_string_compat_x1(&text, use_x1_compatibility_mode));
    let text = gerber_file_polarity_attribute(layer);
    if !text.is_empty() {
        plotter.add_line_to_header(&make_string_compat_x1(text, use_x1_compatibility_mode));
    }
}

/// `PCB_PLOTTER::BuildPlotFileName`: `name` is the base name, without path and extension.
pub fn build_plot_file_name(name: &str, output_dir: &Path, suffix: &str, extension: &str) -> PathBuf {
    let mut suffix = suffix.trim().to_string();
    for bad in ['/', '\\', ':', '*', '?', '"', '<', '>', '|', '%', '.'] {
        suffix = suffix.replace(bad, "_");
    }
    let name = if suffix.is_empty() { name.to_string() } else { format!("{name}-{suffix}") };
    let file = if extension.is_empty() { name } else { format!("{name}.{extension}") };
    output_dir.join(file)
}
