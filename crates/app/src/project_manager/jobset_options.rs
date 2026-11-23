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
    ("excellon.mirror_y", "Mirror Y axis"),
    ("excellon.minimal_header", "Minimal header"),
    ("excellon.combine_pth_npth", "PTH and NPTH in single file"),
    ("excellon.oval_drill_route", "Use alternate drill mode for oval holes"),
    ("generate_tenting", "Generate tenting layers"),
    ("generate_map", "Generate map"),
    ("map_format", "Map file format"),
    ("gerber_precision", "Precision"),
    ("generate_report", "Generate report file"),
    ("report_filename", "Report file"),
    ("drill_origin", "Origin"),
    ("zero_format", "Zeros"),
    ("smd_only", "Include only SMD footprints"),
    ("exclude_footprints_with_th", "Exclude all footprints with through hole pads"),
    ("exclude_bom", "Exclude all footprints with the Exclude from BOM flag set"),
    ("gerber_board_edge", "Include board edge layer"),
    ("use_drill_place_file_origin", "Use drill/place file origin"),
    ("negate_bottom_x", "Use negative X coordinates for footprints on bottom layer"),
    ("single_file", "Generate single file with both front and back positions"),
    ("side", "Side"),
    ("page_size", "Page size"),
    ("use_background_color", "Plot background color"),
    ("min_pen_width", "Minimum line width"),
    ("pdf_property_popups", "Generate property popups"),
    ("pdf_hierarchical_links", "Generate clickable links for hierarchical elements"),
    ("spice.save_all_voltages", "Save all voltages"),
    ("spice.save_all_currents", "Save all currents"),
    ("spice.save_all_dissipations", "Save all power dissipations"),
    ("spice.save_all_events", "Save all digital event data"),
    ("field_delimiter", "Field delimiter"),
    ("string_delimiter", "String delimiter"),
    ("ref_delimiter", "Reference delimiter"),
    ("ref_range_delimiter", "Range delimiter"),
    ("keep_tabs", "Keep tabs"),
    ("keep_line_breaks", "Keep line breaks"),
    ("group_symbols", "Group symbols"),
    ("bom_format_preset_name", "Format presets"),
    ("bom_preset_name", "View presets"),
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

const SCH_PLOT_OPTIONS: &[&str] = &["page_size", "plot_drawing_sheet", "black_and_white", "color_theme", "use_background_color", "min_pen_width"];

const SCH_PDF_OPTIONS: &[&str] = &["pdf_property_popups", "pdf_hierarchical_links", "pdf_metadata"];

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

type Group = (&'static str, &'static [&'static str]);

fn groups(job_type: &str) -> Option<Vec<Group>> {
    match job_type {
        _ if PLOT_TYPES.contains(&job_type) => Some(vec![("Include Layers", INCLUDE_LAYERS), ("General Options", GENERAL_OPTIONS), format_options(job_type)]),
        "pcb_export_drill" => Some(vec![
            ("Format", &["format", "excellon.mirror_y", "excellon.minimal_header", "excellon.combine_pth_npth", "excellon.oval_drill_route", "generate_tenting", "gerber_precision"]),
            ("Generate map", &["generate_map", "map_format"]),
            ("Options", &["drill_origin", "units", "zero_format"]),
            ("Report file", &["generate_report", "report_filename"]),
        ]),
        "pcb_export_pos" => Some(vec![(
            "",
            &[
                "variant",
                "format",
                "units",
                "smd_only",
                "exclude_footprints_with_th",
                "exclude_dnp",
                "exclude_bom",
                "gerber_board_edge",
                "use_drill_place_file_origin",
                "negate_bottom_x",
                "single_file",
            ],
        )]),
        "pcb_export_ipc2581" => Some(vec![
            ("File Format", &["units", "precision", "version", "compress"]),
            ("BOM Columns", &["bom_rev", "field_bom_map.internal_id", "field_bom_map.mfg_pn", "field_bom_map.mfg", "field_bom_map.dist_pn", "field_bom_map.dist"]),
        ]),
        "sch_export_plot_pdf" => Some(vec![("", &["variant_name"]), ("Output Format", &["format"]), ("Options", SCH_PLOT_OPTIONS), ("PDF Options", SCH_PDF_OPTIONS)]),
        _ if job_type.starts_with("sch_export_plot_") => Some(vec![("", &["variant_name"]), ("Output Format", &["format"]), ("Options", SCH_PLOT_OPTIONS)]),
        "sch_export_bom" => Some(vec![
            ("Edit", &["bom_preset_name", "fields_ordered", "fields_labels", "fields_group_by", "sort_field", "sort_asc", "filter_string", "exclude_dnp", "group_symbols"]),
            ("Export", &["field_delimiter", "string_delimiter", "ref_delimiter", "ref_range_delimiter", "keep_tabs", "keep_line_breaks", "bom_format_preset_name"]),
        ]),
        "sch_export_netlist" => Some(vec![("Format", &["format"]), ("SPICE Options", &["spice.save_all_voltages", "spice.save_all_currents", "spice.save_all_dissipations", "spice.save_all_events"])]),
        "pcb_export_odb" => Some(vec![("", &["units", "precision", "compression", "check_zones"])]),
        "pcb_export_gencad" => Some(vec![("", &["flip_bottom_pads", "use_unique_pins", "use_individual_shapes", "use_drill_origin", "store_origin_coords"])]),
        "pcb_export_3d" => Some(vec![
            ("Board Options", &["export_board_body", "cut_vias_in_body", "export_silkscreen", "export_soldermask", "export_components"]),
            ("Conductor Options", &["export_tracks", "export_pads", "export_zones", "export_inner_copper", "fuse_shapes", "fill_all_vias", "net_filter"]),
            ("Coordinates", &["use_drill_origin", "use_grid_origin", "use_defined_origin", "use_pcb_center_origin", "has_user_origin", "user_origin.x", "user_origin.y"]),
            ("Other Options", &["include_dnp", "include_unspecified", "subst_models", "optimize_step", "board_outlines_chaining_epsilon", "overwrite"]),
        ]),
        _ => None,
    }
}

pub fn placement(job_type: &str, key: &str) -> Option<(&'static str, usize)> {
    let mut before = 0;
    for (title, keys) in groups(job_type)? {
        if let Some(at) = keys.iter().position(|name| *name == key) {
            return Some((title, before + at));
        }
        before += keys.len();
    }
    Some(("Other options", before))
}

const JOB_LABELS: &[(&str, &str, &str)] = &[
    ("pcb_export_drill", "units", "Units"),
    ("pcb_export_drill", "format", "Format"),
    ("pcb_export_pos", "units", "Units"),
    ("pcb_export_pos", "format", "Format"),
    ("pcb_export_pos", "exclude_dnp", "Exclude all footprints with the Do Not Populate flag set"),
    ("sch_export_bom", "bom_preset_name", "View presets"),
    ("sch_export_bom", "bom_format_preset_name", "Format presets"),
    ("sch_export_bom", "fields_ordered", "Include"),
    ("sch_export_bom", "fields_labels", "BOM Name"),
    ("sch_export_bom", "fields_group_by", "Group By"),
    ("sch_export_bom", "sort_field", "Sort field"),
    ("sch_export_bom", "sort_asc", "Sort ascending"),
    ("sch_export_bom", "filter_string", "Filter"),
    ("sch_export_bom", "exclude_dnp", "Exclude 'DNP' symbols"),
];

const JOB_CHOICE_LABELS: &[(&str, &str, &str, &str)] = &[
    ("pcb_export_drill", "format", "gerber", "Gerber X2"),
    ("pcb_export_pos", "format", "gerber", "Gerber X3"),
    ("pcb_export_drill", "map_format", "gerberx2", "Gerber X2"),
    ("pcb_export_drill", "map_format", "postscript", "PostScript"),
    ("pcb_export_drill", "zero_format", "decimal", "Decimal format (recommended)"),
    ("pcb_export_drill", "zero_format", "surpress_leading", "Suppress leading zeros"),
    ("pcb_export_drill", "zero_format", "surpress_trailing", "Suppress trailing zeros"),
    ("pcb_export_drill", "zero_format", "keep_zeros", "Keep zeros"),
    ("pcb_export_drill", "drill_origin", "plot", "Drill/place file origin"),
    ("pcb_export_pos", "format", "ascii", "ASCII"),
    ("pcb_export_pos", "format", "csv", "CSV"),
    ("pcb_export_odb", "compression", "tgz", "TGZ"),
    ("sch_export_netlist", "format", "orcadpcb2", "OrcadPCB2"),
    ("sch_export_netlist", "format", "pads", "PADS"),
    ("sch_export_netlist", "format", "cadstar", "CadStar"),
    ("sch_export_netlist", "format", "spice", "SPICE"),
    ("sch_export_netlist", "format", "spicemodel", "SPICE Model"),
    ("sch_export_plot_pdf", "page_size", "auto", "Schematic size"),
    ("sch_export_plot_dxf", "page_size", "auto", "Schematic size"),
    ("sch_export_plot_svg", "page_size", "auto", "Schematic size"),
    ("sch_export_plot_ps", "page_size", "auto", "Schematic size"),
    ("sch_export_plot_hpgl", "page_size", "auto", "Schematic size"),
];

pub fn job_label(job_type: &str, key: &str) -> String {
    match JOB_LABELS.iter().find(|(kind, name, _)| *kind == job_type && *name == key) {
        Some((_, _, label)) => (*label).to_owned(),
        None => spec_label(job_type, key).map_or_else(|| label(key), str::to_owned),
    }
}

fn spec_label(job_type: &str, key: &str) -> Option<&'static str> {
    let spec = crate::shell::job_specs::export_spec_of(job_type)?;
    spec.labels.iter().find(|(name, _)| *name == key).map(|(_, label)| *label)
}

fn job_choice_label(job_type: &str, key: &str, value: &Value) -> String {
    let name = value.as_str().unwrap_or_default();
    match JOB_CHOICE_LABELS.iter().find(|(kind, option, raw, _)| *kind == job_type && *option == key && *raw == name) {
        Some((_, _, _, label)) => (*label).to_owned(),
        None => choice_label(value),
    }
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
        return Kind::Choice(choices.into_iter().map(|choice| (choice.clone(), job_choice_label(job_type, key, &choice))).collect());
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
