// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_plot_base.cpp and kicad/dialogs/panel_jobset.cpp: the labels and the controls that name the parameters of a job in a jobset, where the dialogs of the export jobs are not ported yet.

use kelvin_engine::jobs::Job;
use kelvin_engine::jobs::layers::all_layers_mask;
use kelvin_engine::pcb::layer::PcbLayerId;
use kelvin_engine::pcb::plot::layers::ui_order;
use serde_json::Value;

pub enum Kind {
    Text,
    Toggle,
    Fixed,
    List,
    Choice(Vec<(Value, String)>),
    Layers(Vec<String>),
}

const LABELS: &[(&str, &str)] = &[
    ("layers", "Include layers"),
    ("layers_to_include_on_all_layers", "Layers to include on all layers"),
    ("mirror", "Mirrored plot"),
    ("negative", "Negative plot"),
    ("black_and_white", "Black and white"),
    ("plot_drawing_sheet", "Plot drawing sheet"),
    ("plot_footprint_values", "Plot footprint values"),
    ("plot_ref_des", "Plot reference designators"),
    ("plot_pad_numbers", "Include pad numbers"),
    ("sketch_pads_on_fab_layers", "Sketch pads on fabrication layers"),
    ("hide_dnp_footprints_on_fab_layers", "Hide DNP footprints on fabrication layers"),
    ("crossout_dnp_footprints_on_fab_layers", "Cross-out DNP footprints on fabrication layers"),
    ("sketch_dnp_footprints_on_fab_layers", "Indicate DNP on fabrication layers"),
    ("check_zones", "Check zone fills before plotting"),
    ("subtract_solder_mask_from_silk", "Subtract soldermask from silkscreen"),
    ("use_drill_origin", "Use drill/place file origin"),
    ("use_x2_format", "Use extended X2 format (recommended)"),
    ("include_netlist_attributes", "Include netlist attributes"),
    ("use_protel_file_extension", "Use Protel filename extensions"),
    ("disable_aperture_macros", "Disable aperture macros (not recommended)"),
    ("create_gerber_job_file", "Generate Gerber job file"),
    ("drill_shape", "Drill marks"),
    ("precision", "Precision"),
    ("scale", "Scaling"),
    ("force_a4", "Force A4 output"),
    ("fit_page_to_board", "Fit page to board"),
    ("track_width_correction", "Track width correction"),
    ("x_scale_factor", "X scale factor"),
    ("y_scale_factor", "Y scale factor"),
    ("plot_graphic_items_using_contours", "Plot graphic items using their contours"),
    ("gen_mode", "Output mode"),
    ("pdf_gen_mode", "Output mode"),
    ("units", "Export units"),
    ("pdf_metadata", "Generate metadata from AUTHOR && SUBJECT variables"),
    ("front_fp_property_popups", "Generate property popups for front footprints"),
    ("back_fp_property_popups", "Generate property popups for back footprints"),
    ("single_document", "Single document"),
    ("variant", "Design variant"),
    ("variant_name", "Design variant"),
    ("variant_names", "Design variants"),
    ("color_theme", "Color theme"),
    ("drawing_sheet", "Drawing sheet"),
    ("output_filename", "Output file"),
    ("output_dir", "Output directory"),
    ("background_color", "Background color"),
    ("use_global_settings", "Use global settings"),
    ("exclude_dnp", "Exclude DNP footprints"),
];

const ACRONYMS: &[&str] = &["dnp", "pdf", "svg", "dxf", "bom", "pth", "npth", "th", "smd", "ipc", "odb", "pcb", "erc", "drc", "id", "pn", "mfg", "dist", "x", "y", "z", "3d", "fp"];

const CHOICE_LABELS: &[(&str, &str)] = &[
    ("in", "Inches"),
    ("mm", "Millimeters"),
    ("mils", "Mils"),
    ("full", "Actual size"),
    ("none", "None"),
    ("small", "Small"),
    ("abs", "Absolute"),
    ("plot", "Plot origin"),
    ("all-layers-one-file", "All layers in one file"),
    ("all-layers-separate-files", "All layers in separate files"),
    ("one-page-per-layer-one-file", "One page per layer in one file"),
    ("multi", "One file per layer"),
    ("single", "All layers in one file"),
    ("json", "JSON"),
    ("pdf", "PDF"),
    ("svg", "SVG"),
    ("dxf", "DXF"),
    ("png", "PNG"),
    ("jpeg", "JPEG"),
    ("hpgl", "HPGL"),
    ("post", "PostScript"),
    ("gbr", "Gerber"),
    ("xml", "XML"),
    ("kicad", "KiCad"),
    ("step", "STEP"),
    ("stpz", "STEPZ"),
    ("brep", "BREP"),
    ("glb", "GLB"),
    ("vrml", "VRML"),
    ("ply", "PLY"),
    ("stl", "STL"),
    ("u3d", "U3D"),
    ("xao", "XAO"),
    ("zip", "ZIP"),
];

const PLOT_TYPES: &[&str] = &["pcb_export_gerbers", "pcb_export_dxf", "pcb_export_pdf", "pcb_export_ps", "pcb_export_svg", "pcb_export_hpgl"];

const INCLUDE_LAYERS: &[&str] = &["layers", "layers_to_include_on_all_layers"];

const GENERAL_OPTIONS: &[&str] = &[
    "plot_drawing_sheet",
    "subtract_solder_mask_from_silk",
    "sketch_dnp_footprints_on_fab_layers",
    "hide_dnp_footprints_on_fab_layers",
    "crossout_dnp_footprints_on_fab_layers",
    "sketch_pads_on_fab_layers",
    "plot_pad_numbers",
    "check_zones",
    "drill_shape",
    "scale",
    "use_drill_origin",
    "mirror",
    "negative",
];

fn format_options(job_type: &str) -> (&'static str, &'static [&'static str]) {
    match job_type {
        "pcb_export_gerbers" => ("Gerber Options", &["use_protel_file_extension", "create_gerber_job_file", "precision", "use_x2_format", "include_netlist_attributes", "disable_aperture_macros"]),
        "pcb_export_ps" => ("Postscript Options", &["x_scale_factor", "y_scale_factor", "track_width_correction", "force_a4"]),
        "pcb_export_dxf" => ("DXF Options", &["plot_graphic_items_using_contours", "units", "polygon_mode", "gen_mode"]),
        "pcb_export_svg" => ("SVG Options", &["precision", "black_and_white", "fit_page_to_board", "gen_mode"]),
        "pcb_export_pdf" => ("PDF Options", &["black_and_white", "front_fp_property_popups", "back_fp_property_popups", "pdf_metadata", "single_document", "background_color", "pdf_gen_mode"]),
        _ => ("", &[]),
    }
}

pub fn placement(job_type: &str, key: &str) -> Option<(&'static str, usize)> {
    if !PLOT_TYPES.contains(&job_type) {
        return None;
    }
    let (format_title, format_keys) = format_options(job_type);
    let groups: [(&'static str, &[&str]); 3] = [("Include Layers", INCLUDE_LAYERS), ("General Options", GENERAL_OPTIONS), (format_title, format_keys)];
    let mut before = 0;
    for (title, keys) in groups {
        if let Some(at) = keys.iter().position(|name| *name == key) {
            return Some((title, before + at));
        }
        before += keys.len();
    }
    Some(("Other options", before))
}

pub fn label(key: &str) -> String {
    if let Some((_, label)) = LABELS.iter().find(|(name, _)| *name == key) {
        return (*label).to_owned();
    }
    let words: Vec<String> = key
        .split(['_', '.'])
        .enumerate()
        .map(|(at, word)| {
            if ACRONYMS.contains(&word) {
                return word.to_uppercase();
            }
            match (at, word.get(0..1)) {
                (0, Some(first)) => first.to_uppercase() + &word[1..],
                _ => word.to_owned(),
            }
        })
        .collect();
    words.join(" ")
}

pub fn choice_label(value: &Value) -> String {
    let name = value.as_str().unwrap_or_default();
    match CHOICE_LABELS.iter().find(|(raw, _)| *raw == name) {
        Some((_, label)) => (*label).to_owned(),
        None => {
            let spaced = name.replace(['_', '-'], " ");
            spaced.get(0..1).map(|first| first.to_uppercase() + &spaced[1..]).unwrap_or_default()
        }
    }
}

pub fn layer_names() -> Vec<String> {
    ui_order(all_layers_mask()).iter().map(|layer| layer.name()).collect()
}

const SHOWN_INNER_LAYERS: u32 = 6;
const SHOWN_USER_LAYERS: u32 = 9;

fn numbered(name: &str, prefix: &str, suffix: &str) -> Option<u32> {
    name.strip_prefix(prefix)?.strip_suffix(suffix)?.parse().ok()
}

fn offered_layers(value: &Value) -> Vec<String> {
    let chosen: Vec<String> = chosen_layers(value).iter().map(|layer| layer.name()).collect();
    layer_names()
        .into_iter()
        .filter(|name| {
            let within = numbered(name, "In", ".Cu").is_none_or(|number| number <= SHOWN_INNER_LAYERS) && numbered(name, "User.", "").is_none_or(|number| number <= SHOWN_USER_LAYERS);
            within || chosen.contains(name)
        })
        .collect()
}

pub fn chosen_layers(value: &Value) -> Vec<PcbLayerId> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| match entry {
            Value::String(name) => PcbLayerId::name_to_layer(name),
            Value::Number(number) => number.as_i64().map(|id| PcbLayerId(id as i32)),
            _ => None,
        })
        .collect()
}

pub fn toggled_layers(value: &Value, name: &str) -> Value {
    let mut chosen = chosen_layers(value);
    match PcbLayerId::name_to_layer(name) {
        Some(layer) if chosen.contains(&layer) => chosen.retain(|other| *other != layer),
        Some(layer) => chosen.push(layer),
        None => {}
    }
    let order = layer_names();
    let mut names: Vec<String> = chosen.iter().map(|layer| layer.name()).collect();
    names.sort_by_key(|name| order.iter().position(|other| other == name));
    names.dedup();
    Value::Array(names.into_iter().map(Value::String).collect())
}

pub fn kind_of(job: &Job, job_type: &str, key: &str, value: &Value) -> Kind {
    if matches!(key, "layers" | "layers_to_include_on_all_layers") {
        return Kind::Layers(offered_layers(value));
    }
    if value.is_boolean() {
        return Kind::Toggle;
    }
    if key == "format" && job_type.starts_with("sch_export_plot_") {
        return Kind::Fixed;
    }
    if let Some(choices) = job.option_choices(key) {
        return Kind::Choice(choices.into_iter().map(|choice| (choice.clone(), choice_label(&choice))).collect());
    }
    match value {
        Value::Array(_) => Kind::List,
        _ => Kind::Text,
    }
}

pub fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        Value::Array(items) => items.iter().map(shown).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

pub fn parse_list(original: &Value, text: &str) -> Result<Value, String> {
    let parts = text.split(',').map(str::trim).filter(|part| !part.is_empty());
    let numbers = original.as_array().is_some_and(|items| !items.is_empty() && items.iter().all(Value::is_number));
    if !numbers {
        return Ok(Value::Array(parts.map(|part| Value::String(part.to_owned())).collect()));
    }
    parts.map(|part| part.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map(Value::Number).ok_or_else(|| "A list of numbers is needed.".to_owned())).collect::<Result<Vec<_>, _>>().map(Value::Array)
}
