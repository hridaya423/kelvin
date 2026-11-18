// Port of KiCad 10.0.8 pcbnew/exporters/gerber_jobfile_writer.cpp.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::font::strings::{expand_text_vars, ExpandFlags};
use crate::libeval::units::ui_double_2_str;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::board_edges_bbox;
use crate::pcb::board_stackup::{board_stackup, build_default_stackup_list};
use crate::pcb::export::plotter_gerber::gbr_make_project_guid_from_string;
use crate::pcb::export::{BoardFile, DateTime, BUILD_VERSION};
use crate::pcb::layer::*;
use crate::pcb::pad::{Pad, PadAttrib, PadProp};
use crate::pcb::setup::{is_prm_specified, Stackup, StackupItemType};
use crate::pcb::track::BoardTrack;
use crate::pcb::units::{mm_to_iu, IU_PER_MM};
use crate::pcb::zone::Zone;
use crate::project::project_file::ProjectFile;
use crate::sch::connectivity::netclass::{NetClasses, DEFAULT};

use super::json::Json;

const BS_EDGE_CONNECTOR_BEVELLED: i32 = 2;

pub struct GerberJobfileWriter<'a> {
    board: &'a Board,
    file: &'a BoardFile,
    project: Option<&'a ProjectFile>,
    gerber_file_list: Vec<String>,
    layer_id: Vec<PcbLayerId>,
}

impl<'a> GerberJobfileWriter<'a> {
    pub fn new(board: &'a Board, file: &'a BoardFile, project: Option<&'a ProjectFile>) -> GerberJobfileWriter<'a> {
        GerberJobfileWriter { board, file, project, gerber_file_list: Vec::new(), layer_id: Vec::new() }
    }

    pub fn add_gbr_file(&mut self, layer: PcbLayerId, filename: &str) {
        self.gerber_file_list.push(filename.to_string());
        self.layer_id.push(layer);
    }

    /// `CreateJobFile` without a reporter, as `JobExportGerbers` calls it.
    pub fn create_job_file(&self, full_filename: &Path, date: &DateTime) -> bool {
        let mut json = Json::object();
        json.set("Header", self.json_header(date));
        json.set("GeneralSpecs", self.json_general_specs());
        json.set("DesignRules", self.json_design_rules());
        json.set("FilesAttributes", self.json_files_attributes());
        json.set("MaterialStackup", self.json_material_stackup());
        let mut text = json.dump(2);
        text.push('\n');
        fs::write(full_filename, text).is_ok()
    }

    fn json_header(&self, date: &DateTime) -> Json {
        let mut software = Json::object();
        software.set("Vendor", Json::str("KiCad"));
        software.set("Application", Json::str("Pcbnew"));
        software.set("Version", Json::str(BUILD_VERSION));
        let mut header = Json::object();
        header.set("GenerationSoftware", software);
        header.set("CreationDate", Json::str(&date.iso8601_with_offset()));
        header
    }

    fn json_general_specs(&self) -> Json {
        let board = self.board;
        let mut project_id = Json::object();
        let guid = gbr_make_project_guid_from_string(&self.file.full_name());
        let mut rev = self.expand_project_vars(&board.title_block.revision);
        if rev.is_empty() {
            rev = "rev?".to_string();
        }
        project_id.set("Name", Json::str(&self.file.name()));
        project_id.set("GUID", Json::str(&guid));
        project_id.set("Revision", Json::str(&rev));
        let brect = board_edges_bbox(board);
        let mut size = Json::object();
        size.set("X", Json::Num(map_value(brect.width() as f64)));
        size.set("Y", Json::Num(map_value(brect.height() as f64)));
        let mut specs = Json::object();
        specs.set("ProjectId", project_id);
        specs.set("Size", size);
        specs.set("LayerNumber", Json::Int(board.copper_layer_count as i64));
        specs.set("BoardThickness", Json::Num(map_value(board.design.board_thickness as f64)));
        let stackup = board_stackup(board);
        if !stackup.finish_type.is_empty() {
            specs.set("Finish", Json::str(&stackup.finish_type));
        }
        if stackup.has_dielectric_constrains {
            specs.set("ImpedanceControlled", Json::Bool(true));
        }
        if self.pad_count_with_property(PadProp::Castellated) > 0 {
            specs.set("Castellated", Json::Bool(true));
        }
        if self.pad_count_with_property(PadProp::Pressfit) > 0 {
            specs.set("Press-fit", Json::Bool(true));
        }
        if stackup.edge_plating {
            specs.set("EdgePlating", Json::Bool(true));
        }
        if stackup.edge_connector_constraints != 0 {
            specs.set("EdgeConnector", Json::Bool(true));
            specs.set("EdgeConnectorBevelled", Json::Bool(stackup.edge_connector_constraints == BS_EDGE_CONNECTOR_BEVELLED));
        }
        specs
    }

    fn expand_project_vars(&self, text: &str) -> String {
        let variables = self.project.map(ProjectFile::text_variables).unwrap_or_default();
        let resolver = |token: &mut String| match variables.get(token.as_str()) {
            Some(value) => {
                *token = value.clone();
                true
            }
            None => false,
        };
        expand_text_vars(text, Some(&resolver), ExpandFlags::default(), 0)
    }

    fn pad_count_with_property(&self, property: PadProp) -> usize {
        self.board.footprints.iter().flat_map(|footprint| &footprint.pads).filter(|pad| pad.property == property).count()
    }

    fn json_files_attributes(&self) -> Json {
        let mut list = Json::array();
        for (name, &layer) in self.gerber_file_list.iter().zip(&self.layer_id) {
            let mut polarity = "Positive";
            let gbr_layer_id = if layer.is_copper() {
                let index = if layer == B_CU {
                    self.board.copper_layer_count
                } else if layer == F_CU {
                    1
                } else {
                    (layer.0 - B_CU.0) / 2 + 1
                };
                let side = if layer == B_CU {
                    "Bot"
                } else if layer == F_CU {
                    "Top"
                } else {
                    "Inr"
                };
                format!("Copper,L{index},{side}")
            } else if is_user_layer(layer) {
                "Other,User".to_string()
            } else {
                let function = match layer {
                    B_ADHES => "Glue,Bot",
                    F_ADHES => "Glue,Top",
                    B_PASTE => "SolderPaste,Bot",
                    F_PASTE => "SolderPaste,Top",
                    B_SILKS => "Legend,Bot",
                    F_SILKS => "Legend,Top",
                    B_MASK => "SolderMask,Bot",
                    F_MASK => "SolderMask,Top",
                    EDGE_CUTS => "Profile",
                    B_FAB => "AssemblyDrawing,Bot",
                    F_FAB => "AssemblyDrawing,Top",
                    _ => continue,
                };
                if layer == B_MASK || layer == F_MASK {
                    polarity = "Negative";
                }
                function.to_string()
            };
            let mut file_json = Json::object();
            file_json.set("Path", Json::str(name));
            file_json.set("FileFunction", Json::str(&gbr_layer_id));
            file_json.set("FilePolarity", Json::str(polarity));
            list.push(file_json);
        }
        list
    }

    fn json_design_rules(&self) -> Json {
        let board = self.board;
        let rules = OwnClearance::new(board, self.project);
        let default_clearance = rules.default_class_clearance;
        let mut minclearance_outer = default_clearance;
        let has_inner_layers = board.copper_layer_count > 2;
        for &clearance in &rules.class_clearances {
            minclearance_outer = minclearance_outer.min(clearance);
        }
        let minclearance_track2track = minclearance_outer;
        let mut min_pad_clearance_outer = default_clearance;
        let mut min_pad_clearance_inner = default_clearance;
        for footprint in &board.footprints {
            for pad in &footprint.pads {
                let pad_clearance = rules.pad(pad, footprint.clearance);
                for layer in pad.padstack.layer_set.seq() {
                    if layer == B_CU || layer == F_CU {
                        min_pad_clearance_outer = min_pad_clearance_outer.min(pad_clearance);
                    } else {
                        min_pad_clearance_inner = min_pad_clearance_inner.min(pad_clearance);
                    }
                }
            }
        }
        let mut outer = Json::object();
        outer.set("Layers", Json::str("Outer"));
        outer.set("PadToPad", Json::Num(map_value(min_pad_clearance_outer as f64)));
        outer.set("PadToTrack", Json::Num(map_value(min_pad_clearance_outer as f64)));
        outer.set("TrackToTrack", Json::Num(map_value(minclearance_track2track as f64)));
        let mut mintrack_width_outer = i32::MAX;
        let mut mintrack_width_inner = i32::MAX;
        for track in &board.tracks {
            let BoardTrack::Track(track) = track else { continue };
            if track.layer == B_CU || track.layer == F_CU {
                mintrack_width_outer = mintrack_width_outer.min(track.width);
            } else {
                mintrack_width_inner = mintrack_width_inner.min(track.width);
            }
        }
        if mintrack_width_outer != i32::MAX {
            outer.set("MinLineWidth", Json::Num(map_value(mintrack_width_outer as f64)));
        }
        let mut minclearance_outer = i32::MAX;
        let mut minclearance_inner = i32::MAX;
        for zone in &board.zones {
            if zone.is_rule_area || !zone.is_on_copper_layer() {
                continue;
            }
            let zone_clearance = rules.zone(zone);
            for layer in zone.layers.seq() {
                if layer == B_CU || layer == F_CU {
                    minclearance_outer = minclearance_outer.min(zone_clearance);
                } else {
                    minclearance_inner = minclearance_inner.min(zone_clearance);
                }
            }
        }
        if minclearance_outer != i32::MAX {
            outer.set("TrackToRegion", Json::Num(map_value(minclearance_outer as f64)));
            outer.set("RegionToRegion", Json::Num(map_value(minclearance_outer as f64)));
        }
        let mut design_rules = Json::array();
        design_rules.push(outer);
        if has_inner_layers {
            let mut inner = Json::object();
            inner.set("Layers", Json::str("Inner"));
            inner.set("PadToPad", Json::Num(map_value(min_pad_clearance_inner as f64)));
            inner.set("PadToTrack", Json::Num(map_value(min_pad_clearance_inner as f64)));
            inner.set("TrackToTrack", Json::Num(map_value(minclearance_track2track as f64)));
            if mintrack_width_inner != i32::MAX {
                inner.set("MinLineWidth", Json::Num(map_value(mintrack_width_inner as f64)));
            }
            if minclearance_inner != i32::MAX {
                inner.set("TrackToRegion", Json::Num(map_value(minclearance_inner as f64)));
                inner.set("RegionToRegion", Json::Num(map_value(minclearance_inner as f64)));
            }
            design_rules.push(inner);
        }
        design_rules
    }

    fn json_material_stackup(&self) -> Json {
        let board = self.board;
        let mut list = Json::array();
        let (brd_stackup, changed) = synchronize_with_board(&board_stackup(board), board);
        let uptodate = !changed;
        let mut last_copper_layer = F_CU;
        for item in &brd_stackup.items {
            let sub_layer_count = if item.item_type == StackupItemType::Dielectric { item.sublayers.len() } else { 1 };
            for sub_idx in 0..sub_layer_count {
                let prms = &item.sublayers[sub_idx];
                let thickness = map_value(prms.thickness as f64);
                let (layer_type, layer_name) = match item.item_type {
                    StackupItemType::Copper => {
                        last_copper_layer = item.layer;
                        ("Copper", board.layer_name(item.layer))
                    }
                    StackupItemType::Silkscreen => ("Legend", item.type_name.clone()),
                    StackupItemType::SolderMask => ("SolderMask", item.type_name.clone()),
                    StackupItemType::SolderPaste => ("SolderPaste", item.type_name.clone()),
                    StackupItemType::Dielectric => {
                        let name = if sub_layer_count > 1 {
                            format!("dielectric layer {} - {}/{}", item.dielectric_layer_id, sub_idx + 1, sub_layer_count)
                        } else {
                            format!("dielectric layer {}", item.dielectric_layer_id)
                        };
                        ("Dielectric", name)
                    }
                };
                let mut layer_json = Json::object();
                layer_json.set("Type", Json::str(layer_type));
                if item.is_color_editable() && uptodate && is_prm_specified(&prms.color) {
                    layer_json.set("Color", Json::str(&gbrjob_color_name(&prms.color, item.item_type)));
                }
                if item.is_thickness_editable() && uptodate {
                    layer_json.set("Thickness", Json::Num(thickness));
                }
                if item.item_type == StackupItemType::Dielectric {
                    if item.has_material_value(sub_idx) {
                        layer_json.set("Material", Json::str(&prms.material));
                        if brd_stackup.has_dielectric_constrains {
                            if prms.epsilon_r > 1.0 {
                                layer_json.set("DielectricConstant", Json::str(&ui_double_2_str(prms.epsilon_r)));
                            }
                            if prms.loss_tangent > 0.0 {
                                layer_json.set("LossTangent", Json::str(&ui_double_2_str(prms.loss_tangent)));
                            }
                        }
                    }
                    let mut next_copper_layer = PcbLayerId(last_copper_layer.0 + 2);
                    if last_copper_layer == F_CU {
                        next_copper_layer = IN1_CU;
                    }
                    if next_copper_layer.0 / 2 >= board.copper_layer_count {
                        next_copper_layer = B_CU;
                    }
                    let sub_layer_name =
                        if sub_layer_count > 1 { format!(" ({}/{})", sub_idx + 1, sub_layer_count) } else { String::new() };
                    let last_name = board.layer_name(last_copper_layer);
                    let next_name = board.layer_name(next_copper_layer);
                    layer_json.set("Name", Json::str(&format!("{last_name}/{next_name}{sub_layer_name}")));
                    layer_json.set("Notes", Json::str(&format!("Type: {layer_name} (from {last_name} to {next_name})")));
                } else if matches!(item.item_type, StackupItemType::SolderMask | StackupItemType::Silkscreen) {
                    let first = &item.sublayers[0];
                    if item.has_material_value(0) {
                        layer_json.set("Material", Json::str(&first.material));
                        if brd_stackup.has_dielectric_constrains {
                            if first.epsilon_r > 1.0 {
                                layer_json.set("DielectricConstant", Json::str(&ui_double_2_str(first.epsilon_r)));
                            }
                            if first.loss_tangent > 0.0 {
                                layer_json.set("LossTangent", Json::str(&ui_double_2_str(first.loss_tangent)));
                            }
                        }
                    }
                    layer_json.set("Name", Json::str(&layer_name));
                } else {
                    layer_json.set("Name", Json::str(&layer_name));
                }
                list.push(layer_json);
            }
        }
        list
    }
}

/// `mapValue`: millimetres rounded to four decimals, as `"%.4f"` then `"%Lg"`.
fn map_value(ui_value: f64) -> f64 {
    let text = format!("{:.4}", ui_value * (1.0 / IU_PER_MM));
    text.parse().expect("a formatted number parses")
}

fn is_user_layer(layer: PcbLayerId) -> bool {
    layer == DWGS_USER || layer == CMTS_USER || layer == ECO1_USER || layer == ECO2_USER || (layer >= USER_1 && !layer.is_copper())
}

/// The `.gbrjob` color name of a stackup color: `R<r>G<g>B<b>` for a user color or a color without a
/// normalized name.
fn gbrjob_color_name(color_name: &str, item_type: StackupItemType) -> String {
    if let Some(hex) = color_name.strip_prefix('#') {
        let channel = |index: usize| hex.get(index..index + 2).and_then(|digits| u8::from_str_radix(digits, 16).ok()).unwrap_or(0);
        return format!("R{}G{}B{}", channel(0), channel(2), channel(4));
    }
    let standard: &[(&str, (u8, u8, u8))] = match item_type {
        StackupItemType::Silkscreen | StackupItemType::SolderMask => &GBRJOB_COLORS,
        StackupItemType::Dielectric => &DIELECTRIC_COLORS,
        _ => &[],
    };
    for &(name, (r, g, b)) in standard {
        if color_name == name {
            if is_color_name_normalized(name) {
                return name.to_string();
            }
            let component = |value: u8| ((value as f64 / 255.0) * 255.0) as i32;
            return format!("R{}G{}B{}", component(r), component(g), component(b));
        }
    }
    color_name.to_string()
}

const GBRJOB_COLORS: [(&str, (u8, u8, u8)); 9] = [
    ("Not specified", (80, 80, 80)),
    ("Green", (60, 150, 80)),
    ("Red", (128, 0, 0)),
    ("Blue", (0, 0, 128)),
    ("Purple", (80, 0, 80)),
    ("Black", (20, 20, 20)),
    ("White", (200, 200, 200)),
    ("Yellow", (128, 128, 0)),
    ("User defined", (128, 128, 128)),
];

const DIELECTRIC_COLORS: [(&str, (u8, u8, u8)); 7] = [
    ("Not specified", (80, 80, 80)),
    ("FR4 natural", (109, 116, 75)),
    ("PTFE natural", (252, 252, 250)),
    ("Polyimide", (205, 130, 0)),
    ("Phenolic natural", (92, 17, 6)),
    ("Aluminum", (213, 213, 213)),
    ("User defined", (128, 128, 128)),
];

fn is_color_name_normalized(name: &str) -> bool {
    ["Green", "Red", "Blue", "Black", "White", "Yellow"].iter().any(|candidate| candidate.eq_ignore_ascii_case(name))
}

/// `BOARD_STACKUP::SynchronizeWithBoard`: the default stackup of the enabled layers with the items of
/// `stackup` that it keeps, and whether a layer was added or removed.
fn synchronize_with_board(stackup: &Stackup, board: &Board) -> (Stackup, bool) {
    let mut synced = build_default_stackup_list(board);
    let same_slot = |a: &crate::pcb::setup::StackupItem, b: &crate::pcb::setup::StackupItem| {
        if a.layer != UNDEFINED_LAYER {
            b.layer == a.layer
        } else {
            b.layer == UNDEFINED_LAYER && b.dielectric_layer_id == a.dielectric_layer_id
        }
    };
    let mut change = stackup.items.iter().any(|current| !synced.items.iter().any(|item| same_slot(current, item)));
    for item in &mut synced.items {
        match stackup.items.iter().find(|initial| same_slot(item, initial)) {
            Some(initial) => *item = initial.clone(),
            None => change = true,
        }
    }
    (synced, change)
}

/// `BOARD_CONNECTED_ITEM::GetOwnClearance` through `DRC_ENGINE::EvalRules` for a board without explicit
/// clearance rules: the item's net class clearance, raised to its local clearance and the board minimum.
struct OwnClearance<'a> {
    board: &'a Board,
    classes: NetClasses,
    clearances: BTreeMap<String, i32>,
    default_class_clearance: i32,
    class_clearances: Vec<i32>,
    min_clearance: i32,
    hole_clearance: i32,
}

impl<'a> OwnClearance<'a> {
    fn new(board: &'a Board, project: Option<&ProjectFile>) -> OwnClearance<'a> {
        let settings = project.map(ProjectFile::net_settings).unwrap_or_default();
        let rules = project.map(|p| p.board_design_settings().rules).unwrap_or_default();
        let mut label_assignments: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (net, classes) in &settings.netclass_assignments {
            label_assignments.entry(net.clone()).or_default().extend(classes.iter().cloned());
        }
        let mut clearances = BTreeMap::new();
        let mut default_class_clearance = mm_to_iu(0.2);
        let mut class_clearances = Vec::new();
        for class in &settings.classes {
            let clearance = class.clearance.map(mm_to_iu);
            if class.name == DEFAULT {
                if let Some(clearance) = clearance {
                    default_class_clearance = clearance;
                }
            } else {
                class_clearances.push(clearance.unwrap_or(-1));
                if let Some(clearance) = clearance {
                    clearances.insert(class.name.clone(), clearance);
                }
            }
        }
        clearances.insert(DEFAULT.to_string(), default_class_clearance);
        OwnClearance {
            board,
            classes: NetClasses::new(&settings, label_assignments),
            clearances,
            default_class_clearance,
            class_clearances,
            min_clearance: mm_to_iu(rules.min_clearance.unwrap_or(0.0)),
            hole_clearance: mm_to_iu(rules.min_hole_clearance.unwrap_or(0.25)),
        }
    }

    fn net_class_clearance(&self, net: i32) -> i32 {
        let net_name = usize::try_from(net).ok().and_then(|code| self.board.nets.get(code)).map(String::as_str).unwrap_or("");
        let effective = self.classes.effective_name(net_name);
        effective.split(',').find_map(|name| self.clearances.get(name).copied()).unwrap_or(0)
    }

    fn pad(&self, pad: &Pad, footprint_clearance: Option<i32>) -> i32 {
        let local = pad.padstack.copper_layer(F_CU).clearance;
        let overrides = local.or(footprint_clearance);
        let on_copper = pad.padstack.layer_set.and(Lset::all_cu()).count() > 0;
        if pad.attribute == PadAttrib::Npth {
            return match overrides.filter(|&value| value != 0) {
                Some(value) => value.max(self.hole_clearance),
                None => self.hole_clearance,
            };
        }
        if let Some(value) = overrides.filter(|&value| value != 0) {
            return value.max(self.min_clearance);
        }
        let mut clearance = if on_copper { self.net_class_clearance(pad.net) } else { 0 };
        if let Some(value) = local {
            clearance = clearance.max(value);
        }
        if on_copper {
            clearance = clearance.max(self.min_clearance);
        }
        clearance
    }

    fn zone(&self, zone: &Zone) -> i32 {
        self.net_class_clearance(zone.net).max(zone.clearance).max(self.min_clearance)
    }
}
