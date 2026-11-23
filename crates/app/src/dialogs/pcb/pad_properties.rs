// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_pad_properties.cpp (the Pad Properties of the board editor and of the footprint editor, with the normal padstack).

use kelvin_engine::core::pcb_transform::reverse_pad_of_back_footprint;
use kelvin_engine::core::{ArgDef, ArgKind};
use kelvin_engine::libeval::layers::layer_name;
use kelvin_engine::pcb::layer::{B_ADHES, B_CU, B_MASK, B_PASTE, B_SILKS, DWGS_USER, ECO1_USER, ECO2_USER, F_ADHES, F_CU, F_MASK, F_PASTE, F_SILKS, Lset, PcbLayerId};
use kelvin_engine::pcb::pad::{Pad, PadAttrib, PadProp};
use kelvin_engine::pcb::padstack::{DrillShape, PadShape, UnconnectedLayerMode};
use serde_json::{Value, json};

use super::{ANGLE, LENGTH};
use crate::dialogs::{Control, Dialog, Picker, Values, no_check, no_close, unchanged};
use crate::shell::State;
use crate::shell::palette::form::Form;

const OVERRIDE: &str = "Empty: the value of the board setup.";
const KEEP: &str = "A percentage.";

const fn length(name: &'static str, label: &'static str, section: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Integer, LENGTH), label, section)
}

const fn over(name: &'static str, label: &'static str, section: &'static str) -> Control {
    length(name, label, section).help(OVERRIDE)
}

const fn percent(name: &'static str, label: &'static str, section: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Number, KEEP), label, section)
}

const fn toggle(name: &'static str, label: &'static str, section: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Bool, "").default("false"), label, section)
}

const fn choice(name: &'static str, values: &'static [&'static str], labels: &'static [&'static str], label: &'static str, section: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Text, "").values(values), label, section).choices(labels)
}

const TECHNICAL: [(&str, PcbLayerId, &str); 11] = [
    ("layer_f_adhes", F_ADHES, "Front adhesive"),
    ("layer_b_adhes", B_ADHES, "Back adhesive"),
    ("layer_f_paste", F_PASTE, "Front solder paste"),
    ("layer_b_paste", B_PASTE, "Back solder paste"),
    ("layer_f_silks", F_SILKS, "Front silk screen"),
    ("layer_b_silks", B_SILKS, "Back silk screen"),
    ("layer_f_mask", F_MASK, "Front solder mask"),
    ("layer_b_mask", B_MASK, "Back solder mask"),
    ("layer_dwgs", DWGS_USER, "Drafting notes"),
    ("layer_eco1", ECO1_USER, "E.C.O.1"),
    ("layer_eco2", ECO2_USER, "E.C.O.2"),
];

const SHAPES: [&str; 9] = ["circle", "oval", "rectangle", "trapezoid", "roundrect", "chamfered", "chamfered_rounded", "custom_circle", "custom_rectangle"];
const SHAPE_LABELS: [&str; 9] = [
    "Circular",
    "Oval",
    "Rectangular",
    "Trapezoidal",
    "Rounded rectangle",
    "Chamfered rectangle",
    "Chamfered with other corners rounded",
    "Custom (circular base)",
    "Custom (rectangular base)",
];
const FABRICATION: [&str; 9] = ["none", "bga", "fiducial_local", "fiducial_global", "testpoint", "heatsink", "mechanical", "castellated", "pressfit"];

const NAMES: usize = 57;

static CONTROLS: [Control; NAMES] = [
    Control::new(ArgDef::new("type", ArgKind::Text, "").values(&["through_hole", "smd", "connector", "npth", "aperture"]), "Pad type", "Pad")
        .choices(&["Through-hole", "SMD", "Edge connector", "NPTH, mechanical", "SMD aperture"]),
    Control::new(ArgDef::new("number", ArgKind::Text, ""), "Pad number", "Pad"),
    Control::new(ArgDef::new("net", ArgKind::Text, ""), "Net name", "Pad").help("Type to narrow the list. No net leaves the pad unconnected.").picker(Picker::Net("No net")),
    length("x", "Position X", "Pad"),
    length("y", "Position Y", "Pad"),
    Control::new(ArgDef::new("orientation", ArgKind::Number, ANGLE), "Orientation", "Pad"),
    choice("fabrication_property", &FABRICATION, &["None", "BGA pad", "Fiducial, local to footprint", "Fiducial, global to board", "Test point pad", "Heatsink pad", "Mechanical pad", "Castellated pad", "Press-fit pad"], "Fabrication property", "Pad"),
    choice("shape", &SHAPES, &SHAPE_LABELS, "Pad shape", "Shape"),
    length("size_x", "Pad size X", "Shape"),
    length("size_y", "Pad size Y", "Shape"),
    length("trapezoid_delta", "Trapezoid delta", "Shape"),
    choice("trapezoid_axis", &["horizontal", "vertical"], &["Horizontal", "Vertical"], "Trapezoid axis", "Shape"),
    percent("corner_ratio", "Corner size", "Shape").help("A percentage of the shorter side, from 0 to 50."),
    percent("chamfer_ratio", "Chamfer size", "Shape").help("A percentage of the shorter side, from 0 to 50."),
    toggle("chamfer_top_left", "Chamfer top left", "Shape"),
    toggle("chamfer_top_right", "Chamfer top right", "Shape"),
    toggle("chamfer_bottom_left", "Chamfer bottom left", "Shape"),
    toggle("chamfer_bottom_right", "Chamfer bottom right", "Shape"),
    length("offset_x", "Offset shape from hole X", "Shape").help("0 keeps the shape centred on the hole."),
    length("offset_y", "Offset shape from hole Y", "Shape"),
    choice("hole_shape", &["round", "oblong"], &["Round", "Oblong"], "Hole shape", "Hole"),
    length("hole_x", "Hole size X", "Hole"),
    length("hole_y", "Hole size Y", "Hole"),
    length("pad_to_die_length", "Pad to die length", "Hole").help("0 for none."),
    Control::new(ArgDef::new("pad_to_die_delay", ArgKind::Integer, "Picoseconds."), "Pad to die delay", "Hole").help("0 for none."),
    choice("copper_through", &["all", "front_back_connected", "connected_only", "none"], &["All copper layers", "Front, back and connected layers", "Connected layers only", "No copper layers"], "Copper layers", "Layers"),
    choice("copper_npth", &["front_back", "front", "back", "none"], &["Front and back", "Front only", "Back only", "No copper layers"], "Copper layers", "Layers"),
    choice("copper_smd", &["front", "back"], &["Front", "Back"], "Copper layers", "Layers"),
    toggle(TECHNICAL[0].0, TECHNICAL[0].2, "Technical Layers"),
    toggle(TECHNICAL[1].0, TECHNICAL[1].2, "Technical Layers"),
    toggle(TECHNICAL[2].0, TECHNICAL[2].2, "Technical Layers"),
    toggle(TECHNICAL[3].0, TECHNICAL[3].2, "Technical Layers"),
    toggle(TECHNICAL[4].0, TECHNICAL[4].2, "Technical Layers"),
    toggle(TECHNICAL[5].0, TECHNICAL[5].2, "Technical Layers"),
    toggle(TECHNICAL[6].0, TECHNICAL[6].2, "Technical Layers"),
    toggle(TECHNICAL[7].0, TECHNICAL[7].2, "Technical Layers"),
    toggle(TECHNICAL[8].0, TECHNICAL[8].2, "Technical Layers"),
    toggle(TECHNICAL[9].0, TECHNICAL[9].2, "Technical Layers"),
    toggle(TECHNICAL[10].0, TECHNICAL[10].2, "Technical Layers"),
    over("clearance", "Pad clearance", "Clearance"),
    over("solder_mask_margin", "Solder mask expansion", "Clearance"),
    over("solder_paste_margin", "Solder paste clearance", "Clearance"),
    percent("solder_paste_margin_ratio", "Solder paste relative clearance", "Clearance").help(OVERRIDE),
    choice("zone_connection", &["inherited", "full", "thermal", "none"], &["Use zone setting", "Solid", "Thermal relief", "None"], "Pad connection", "Connection to Copper Zones"),
    choice("zone_custom_shape", &["outline", "convex_hull"], &["Outline", "Convex hull"], "Zone knockout", "Connection to Copper Zones").help("How a zone clears this custom pad."),
    over("thermal_gap", "Thermal relief gap", "Connection to Copper Zones"),
    over("spoke_width", "Thermal relief spoke width", "Connection to Copper Zones"),
    Control::new(ArgDef::new("spoke_angle", ArgKind::Number, ANGLE), "Thermal relief spoke angle", "Connection to Copper Zones"),
    toggle("teardrops", "Add teardrops on the track connections of the pad", "Teardrops"),
    choice("teardrop_prefer_zone_connection", &["yes", "no"], &["Yes", "No"], "Prefer zone connection", "Teardrops"),
    choice("teardrop_allow_two_tracks", &["yes", "no"], &["Yes", "No"], "Allow teardrops to span two track segments", "Teardrops"),
    percent("teardrop_width_to_size_filter_percent", "Track width limit", "Teardrops").help("Maximum pad size to track width ratio that creates a teardrop. 100 always creates one."),
    percent("teardrop_length_percent", "Best length (L)", "Teardrops"),
    length("teardrop_max_length", "Maximum length (L)", "Teardrops"),
    percent("teardrop_width_percent", "Best width (W)", "Teardrops"),
    length("teardrop_max_width", "Maximum width (W)", "Teardrops"),
    choice("teardrop_curved_edges", &["yes", "no"], &["Yes", "No"], "Curved edges", "Teardrops"),
];

pub static BOARD_PAD_PROPERTIES: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Pad Properties",
    command: "board.set_pad_properties",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown,
    changed: unchanged,
    key: key_of,
    check: no_check,
    apply: "OK",
    buttons: &[],
    default: None,
    modeless: false,
    selection: true,
    load,
    closed: no_close,
};

pub static FOOTPRINT_PAD_PROPERTIES: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Pad Properties of a Library Footprint",
    command: "footprint.set_pad_properties",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: shown_in_library,
    changed: unchanged,
    key: key_of,
    check: no_check,
    apply: "OK",
    buttons: &[],
    default: None,
    modeless: false,
    selection: true,
    load,
    closed: no_close,
};

fn key_of(form: &Form) -> String {
    form.dialog.map_or_else(String::new, |dialog| dialog.title.to_owned())
}

fn text<'a>(values: &'a Values, name: &str) -> &'a str {
    values.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn shown_in_library(values: &Values, name: &str) -> bool {
    name != "net" && shown(values, name)
}

fn shown(values: &Values, name: &str) -> bool {
    let kind = text(values, "type");
    let shape = text(values, "shape");
    let plated = matches!(kind, "through_hole" | "npth");
    let chamfered = matches!(shape, "chamfered" | "chamfered_rounded");
    match name {
        "number" | "net" => kind != "npth",
        "size_y" => !matches!(shape, "circle" | "custom_circle"),
        "trapezoid_delta" | "trapezoid_axis" => shape == "trapezoid",
        "corner_ratio" => matches!(shape, "roundrect" | "chamfered_rounded"),
        "chamfer_ratio" | "chamfer_top_left" | "chamfer_top_right" | "chamfer_bottom_left" | "chamfer_bottom_right" => chamfered,
        "hole_shape" | "hole_x" => plated,
        "hole_y" => plated && text(values, "hole_shape") == "oblong",
        "copper_through" => kind == "through_hole",
        "copper_npth" => kind == "npth",
        "copper_smd" => matches!(kind, "smd" | "connector"),
        "zone_custom_shape" => shape.starts_with("custom"),
        "teardrop_prefer_zone_connection" | "teardrop_allow_two_tracks" | "teardrop_width_to_size_filter_percent" | "teardrop_length_percent" | "teardrop_max_length" | "teardrop_width_percent" | "teardrop_max_width" | "teardrop_curved_edges" => {
            values.get("teardrops") == Some(&Value::Bool(true))
        }
        _ => true,
    }
}

fn selected(s: &State, ids: &[String]) -> Option<Pad> {
    let boards = [s.engine.as_ref()?.design().board.as_ref().map(|(_, board)| board), s.footprint_editor.board.as_ref()];
    boards.into_iter().flatten().find_map(|board| {
        board.footprints.iter().find_map(|footprint| {
            let mut pad = footprint.pads.iter().find(|pad| ids.iter().any(|id| *id == pad.uuid.to_string()))?.clone();
            reverse_pad_of_back_footprint(board, footprint, &mut pad);
            Some(pad)
        })
    })
}

fn yes_no(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

fn load(s: &State, form: &mut Form) {
    let Some(pad) = selected(s, &form.ids) else { return };
    let pad = &pad;
    let props = &pad.padstack.copper_layer(F_CU).shape;
    let layers = pad.padstack.layer_set;
    let copper = layers.and(Lset::all_cu());
    let aperture = pad.attribute == PadAttrib::Smd && !copper.any();
    form.choose("type", match (pad.attribute, aperture) {
        (PadAttrib::Pth, _) => "through_hole",
        (PadAttrib::Smd, true) => "aperture",
        (PadAttrib::Smd, false) => "smd",
        (PadAttrib::Conn, _) => "connector",
        (PadAttrib::Npth, _) => "npth",
    });
    form.fill("number", &pad.number);
    let net = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| usize::try_from(pad.net).ok().and_then(|code| board.nets.get(code)));
    form.fill("net", net.map_or("", String::as_str));
    form.fill_length("x", i64::from(pad.pos.x));
    form.fill_length("y", i64::from(pad.pos.y));
    form.fill_number("orientation", { let mut angle = pad.padstack.orientation; angle.normalize180().degrees() });
    form.choose("fabrication_property", match pad.property {
        PadProp::None => "none",
        PadProp::Bga => "bga",
        PadProp::FiducialLocal => "fiducial_local",
        PadProp::FiducialGlbl => "fiducial_global",
        PadProp::Testpoint => "testpoint",
        PadProp::Heatsink => "heatsink",
        PadProp::Mechanical => "mechanical",
        PadProp::Castellated => "castellated",
        PadProp::Pressfit => "pressfit",
    });
    form.choose("shape", match props.shape {
        PadShape::Circle => "circle",
        PadShape::Oval => "oval",
        PadShape::Rectangle => "rectangle",
        PadShape::Trapezoid => "trapezoid",
        PadShape::RoundRect => "roundrect",
        PadShape::ChamferedRect if props.round_rect_radius_ratio > 0.0 => "chamfered_rounded",
        PadShape::ChamferedRect => "chamfered",
        PadShape::Custom if props.anchor_shape == PadShape::Circle => "custom_circle",
        PadShape::Custom => "custom_rectangle",
    });
    form.fill_length("size_x", i64::from(props.size.x));
    form.fill_length("size_y", i64::from(props.size.y));
    let (delta, vertical) = if props.trapezoid_delta_size.y != 0 { (props.trapezoid_delta_size.y, true) } else { (props.trapezoid_delta_size.x, false) };
    form.fill_length("trapezoid_delta", i64::from(delta));
    form.choose("trapezoid_axis", if vertical { "vertical" } else { "horizontal" });
    form.fill_number("corner_ratio", props.round_rect_radius_ratio * 100.0);
    form.fill_number("chamfer_ratio", props.chamfered_rect_ratio * 100.0);
    for (name, bit) in [("chamfer_top_left", 1), ("chamfer_top_right", 2), ("chamfer_bottom_left", 4), ("chamfer_bottom_right", 8)] {
        form.toggle(name, props.chamfered_rect_positions & bit != 0);
    }
    form.fill_length("offset_x", i64::from(props.offset.x));
    form.fill_length("offset_y", i64::from(props.offset.y));
    form.choose("hole_shape", if pad.padstack.drill.shape == DrillShape::Oblong { "oblong" } else { "round" });
    form.fill_length("hole_x", i64::from(pad.padstack.drill.size.x));
    form.fill_length("hole_y", i64::from(pad.padstack.drill.size.y));
    form.fill_length("pad_to_die_length", i64::from(pad.pad_to_die_length));
    form.fill("pad_to_die_delay", &pad.pad_to_die_delay.to_string());
    form.choose("copper_through", match (copper.any(), pad.padstack.unconnected_layer_mode) {
        (false, _) => "none",
        (true, UnconnectedLayerMode::RemoveExceptStartAndEnd) => "front_back_connected",
        (true, UnconnectedLayerMode::RemoveAll) => "connected_only",
        _ => "all",
    });
    form.choose("copper_npth", match (copper.contains(F_CU), copper.contains(B_CU)) {
        (true, true) => "front_back",
        (true, false) => "front",
        (false, true) => "back",
        _ => "none",
    });
    form.choose("copper_smd", if copper.contains(B_CU) { "back" } else { "front" });
    for (name, layer, _) in TECHNICAL {
        form.toggle(name, layers.contains(layer));
    }
    let overrides = [
        ("clearance", pad.padstack.copper_layer(F_CU).clearance),
        ("solder_mask_margin", pad.padstack.solder_mask_margin),
        ("solder_paste_margin", pad.padstack.solder_paste_margin),
        ("thermal_gap", pad.padstack.copper_layer(F_CU).thermal_gap),
        ("spoke_width", pad.padstack.copper_layer(F_CU).thermal_spoke_width),
    ];
    for (name, value) in overrides {
        match value {
            Some(nm) => form.fill_length(name, i64::from(nm)),
            None => {
                form.fill(name, "");
            }
        }
    }
    match pad.padstack.solder_paste_margin_ratio {
        Some(ratio) => form.fill_number("solder_paste_margin_ratio", ratio * 100.0),
        None => {
            form.fill("solder_paste_margin_ratio", "");
        }
    }
    form.choose("zone_connection", match pad.padstack.copper_layer(F_CU).zone_connection {
        Some(0) => "none",
        Some(1) => "thermal",
        Some(2) => "full",
        _ => "inherited",
    });
    form.choose("zone_custom_shape", if pad.padstack.custom_shape_in_zone_convexhull { "convex_hull" } else { "outline" });
    form.fill_number("spoke_angle", pad.padstack.thermal_spoke_angle(F_CU).degrees());
    let teardrop = &pad.teardrop;
    form.toggle("teardrops", teardrop.enabled);
    form.choose("teardrop_prefer_zone_connection", yes_no(!teardrop.on_pads_in_zones));
    form.choose("teardrop_allow_two_tracks", yes_no(teardrop.allow_two_tracks));
    form.fill_number("teardrop_width_to_size_filter_percent", teardrop.filter_ratio * 100.0);
    form.fill_number("teardrop_length_percent", teardrop.best_length_ratio * 100.0);
    form.fill_length("teardrop_max_length", i64::from(teardrop.max_len));
    form.fill_number("teardrop_width_percent", teardrop.best_width_ratio * 100.0);
    form.fill_length("teardrop_max_width", i64::from(teardrop.max_width));
    form.choose("teardrop_curved_edges", yes_no(teardrop.curved_edges));
}

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    args.insert("selection".into(), json!(form.ids));
    let clearable = ["clearance", "solder_mask_margin", "solder_paste_margin", "solder_paste_margin_ratio", "thermal_gap", "spoke_width"];
    for control in CONTROLS.iter().map(|control| control.def.name) {
        let technical = TECHNICAL.iter().any(|(name, ..)| *name == control);
        if technical || control.starts_with("copper_") || !shown(values, control) {
            continue;
        }
        if matches!(control, "number" | "net") {
            args.insert(control.to_owned(), values.get(control).filter(|value| !value.is_null()).cloned().unwrap_or_else(|| json!("")));
            continue;
        }
        let value = values.get(control).filter(|value| !value.is_null() && value.as_str() != Some(""));
        match (value, clearable.contains(&control)) {
            (Some(value), _) => {
                let converted = match (control, value.as_str()) {
                    ("teardrop_prefer_zone_connection" | "teardrop_allow_two_tracks" | "teardrop_curved_edges", Some(answer)) => json!(answer == "yes"),
                    _ => value.clone(),
                };
                args.insert(control.to_owned(), converted);
            }
            (None, true) => {
                args.insert(control.to_owned(), Value::Null);
            }
            (None, false) => {}
        }
    }
    let variant = match text(values, "type") {
        "through_hole" => Some("copper_through"),
        "npth" => Some("copper_npth"),
        "smd" | "connector" => Some("copper_smd"),
        _ => None,
    };
    if let Some(copper) = variant.and_then(|name| values.get(name)).filter(|value| value.as_str().is_some_and(|text| !text.is_empty())) {
        args.insert("copper_layers".into(), copper.clone());
    } else if variant.is_none() {
        args.insert("copper_layers".into(), json!("none"));
    }
    let layers: Vec<String> = TECHNICAL.iter().filter(|(name, ..)| values.get(*name) == Some(&Value::Bool(true))).map(|(_, layer, _)| layer_name(layer.0)).collect();
    args.insert("technical_layers".into(), json!(layers));
    args
}
