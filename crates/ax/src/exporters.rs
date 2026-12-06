use std::path::Path;

use kelvin_engine::jobs::Job;
use kelvin_engine::pcb::export::place_file_exporter::PlaceFileExporter;
use kelvin_engine::pcb::export::{DateTime, Reporter};
use kelvin_engine::pcb::footprint_bbox::BoardVisibility;
use kelvin_engine::pcb::plot::gerber_jobfile::GerberJobfileWriter;
use kelvin_engine::pcb::plot::jobs::{convert_layer_arg, get_board};
use serde_json::json;

use crate::cli::Outcome;

const PLACE_USAGE: &str = "usage: kelvin pcb place [--units mm|in] [--only-smd] [--exclude-th] [--exclude-dnp] [--exclude-bom] [--top] [--bottom] [--csv] \
                           [--aux-origin] [--negate-bottom-x] [--variant NAME] [--report] BOARD";
const JOBFILE_USAGE: &str = "usage: kelvin pcb jobfile [--gerber LAYER=FILE]... --output FILE BOARD";

fn failure(message: String) -> Outcome {
    Outcome { code: 1, stderr: format!("{message}\n"), ..Outcome::default() }
}

pub fn run_place(args: &[String]) -> Outcome {
    let (mut board, mut units_mm, mut variant, mut report) = (None, true, String::new(), false);
    let mut flags = [false; 8];
    let names = ["--only-smd", "--exclude-th", "--exclude-dnp", "--exclude-bom", "--top", "--bottom", "--csv", "--aux-origin"];
    let mut negate_bottom_x = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--units" => match rest.next().map(String::as_str) {
                Some("mm") => units_mm = true,
                Some("in") => units_mm = false,
                _ => return failure(PLACE_USAGE.into()),
            },
            "--variant" => match rest.next() {
                Some(name) => variant = name.clone(),
                None => return failure(PLACE_USAGE.into()),
            },
            "--negate-bottom-x" => negate_bottom_x = true,
            "--report" => report = true,
            flag if names.contains(&flag) => flags[names.iter().position(|name| *name == flag).expect("the flag is listed")] = true,
            path if !path.starts_with("--") && board.is_none() => board = Some(path.to_string()),
            _ => return failure(format!("unknown argument {arg}\n{PLACE_USAGE}")),
        }
    }
    let Some(board) = board else { return failure(PLACE_USAGE.into()) };
    let mut reporter = Reporter::default();
    let Some(loaded) = get_board(&board, &mut reporter) else { return failure(format!("cannot read {board}")) };
    let [only_smd, exclude_th, exclude_dnp, exclude_bom, top, bottom, csv, aux_origin] = flags;
    let mut exporter = PlaceFileExporter::new(&loaded.board, units_mm, only_smd, exclude_th, exclude_dnp, exclude_bom, top, bottom, csv, aux_origin, negate_bottom_x);
    exporter.set_variant(&variant);
    let text = if report { exporter.gen_report_data(&BoardVisibility::default()) } else { exporter.gen_position_data() };
    Outcome { stdout: json!({ "text": text, "count": exporter.footprint_count() }).to_string(), ..Outcome::default() }
}

pub fn run_jobfile(args: &[String]) -> Outcome {
    let (mut board, mut output, mut gerbers) = (None, None, Vec::new());
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--output" => output = rest.next().cloned(),
            "--gerber" => match rest.next().and_then(|text| text.split_once('=')) {
                Some((layer, file)) => gerbers.push((layer.to_string(), file.to_string())),
                None => return failure(JOBFILE_USAGE.into()),
            },
            path if !path.starts_with("--") && board.is_none() => board = Some(path.to_string()),
            _ => return failure(format!("unknown argument {arg}\n{JOBFILE_USAGE}")),
        }
    }
    let (Some(board), Some(output)) = (board, output) else { return failure(JOBFILE_USAGE.into()) };
    let mut reporter = Reporter::default();
    let Some(loaded) = get_board(&board, &mut reporter) else { return failure(format!("cannot read {board}")) };
    let mut writer = GerberJobfileWriter::new(&loaded.board, &loaded.file, loaded.project.as_ref(), loaded.plot_connectivity());
    for (layer, file) in &gerbers {
        let Some(&id) = convert_layer_arg(layer, &loaded.board, &mut reporter).first() else { return failure(format!("no layer {layer}")) };
        writer.add_gbr_file(id, file);
    }
    if writer.create_job_file(Path::new(&output), &DateTime::now()) {
        Outcome::default()
    } else {
        failure(format!("cannot write {output}"))
    }
}

pub fn run_vrml(args: &[String]) -> Outcome {
    let (mut scale, mut origin, mut rest) = (None, None, vec!["kicad-cli".to_string(), "pcb".into(), "export".into(), "vrml".into(), "--units".into(), "mm".into()]);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--scale" => scale = args.next().and_then(|text| text.parse::<f64>().ok()),
            "--origin" => origin = args.next().and_then(|text| text.split_once(',')).and_then(|(x, y)| Some((x.parse::<f64>().ok()?, y.parse::<f64>().ok()?))),
            _ => rest.push(arg.clone()),
        }
    }
    let (Some(scale), Some((x, y))) = (scale, origin) else { return failure("usage: kelvin pcb vrml --scale FACTOR --origin X,Y [export vrml options] BOARD".into()) };
    let (outcome, job) = crate::cli::execute_to_job(&rest);
    match job {
        Some(Job::ExportPcb3d(mut vrml)) => {
            vrml.vrml_scale = Some(scale);
            vrml.has_user_origin = true;
            vrml.origin_x = kelvin_engine::jobs::MillimetresInFile(x * 1e6);
            vrml.origin_y = kelvin_engine::jobs::MillimetresInFile(y * 1e6);
            crate::cli::finish(outcome, &Job::ExportPcb3d(vrml))
        }
        _ => outcome,
    }
}
