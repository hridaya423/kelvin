// Port of KiCad 10.0.8 eeschema/dialogs/dialog_export_netlist.cpp (NETLIST_DIALOG) and eeschema/eeschema_jobs_handler.cpp (JobExportNetlist): Export Netlist as the argument form of the netlist job, one output folder and the file that the chosen format names.

use std::path::{Path, PathBuf};

use kelvin_cli::cli::execute;
use kelvin_engine::core::{ArgDef, ArgKind, DocId, Engine};
use kelvin_engine::jobs::SchNetlistFormat;
use kelvin_engine::sch::netlist::with_netlist;
use serde_json::Value;

use super::job_run::Written;
use super::palette::form::{ExportSpec, Form, JobSpec, Runner, Task};
use super::{State, View};

const ARGS: [ArgDef; 2] = [
    ArgDef::new("format", ArgKind::Text, "").values(&["kicadsexpr", "kicadxml", "pads", "allegro", "cadstar", "orcadpcb2", "spice", "spicemodel"]).default("\"kicadsexpr\""),
    ArgDef::new("current_sheet_as_root", ArgKind::Bool, "Lists the components of the sheet on view and of the sheets below it.").default("false"),
];

const JOB: JobSpec = JobSpec {
    title: "Export Netlist",
    name: "sch.netlist",
    args: &ARGS,
    output: "Output folder",
    output_note: "Absolute, or relative to the schematic file. Created when it does not exist.",
    default_output: output_directory,
    notice,
    run: Runner::Worker(run),
    opens: false,
    report: "",
    file: false,
    options: super::fab_board::no_options,
    verb: "Export",
    placeholder: "Path of the folder to write",
    preview,
    suffix: |_| None,
    asks_before_replacing: None,
    extras: None,
};

const SPEC: ExportSpec = ExportSpec {
    shown,
    job: Some(&JOB),
    query: "",
    files: &[],
    initial: &[],
    about: "Writes the netlist of the schematic in the format that your board tool, your simulator or your fab reads.",
    labels: &[("format", "Netlist format"), ("current_sheet_as_root", "Use current sheet as root")],
    choices: &[("format", &["KiCad", "KiCad XML", "PADS", "Allegro", "CADSTAR", "OrCAD PCB2", "SPICE", "SPICE model"])],
};

pub(super) fn shown(values: &Value, name: &str) -> bool {
    name != "current_sheet_as_root" || matches!(values["format"].as_str(), Some("spice" | "spicemodel"))
}

fn root_file(engine: &Engine) -> Option<PathBuf> {
    engine.design().schematic.as_ref()?;
    Some(engine.design().file(DocId::Screen(0)).to_path_buf())
}

fn output_directory(engine: &Engine) -> Option<String> {
    Some(root_file(engine)?.parent()?.to_string_lossy().into_owned())
}

fn notice(engine: &Engine) -> Option<String> {
    super::plot::unsaved(engine).then(|| "Unsaved changes are not in the netlist: save first.".to_owned())
}

fn extension(format: &str) -> &'static str {
    match format {
        "kicadxml" => "xml",
        "pads" => "asc",
        "allegro" => "txt",
        "cadstar" => "frp",
        "spice" | "spicemodel" => "cir",
        _ => "net",
    }
}

fn file_name(root: &Path, args: &Value) -> String {
    let stem = root.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    format!("{stem}.{}", extension(args["format"].as_str().unwrap_or("kicadsexpr")))
}

fn preview(engine: &Engine, args: &Value) -> Vec<String> {
    root_file(engine).map(|root| vec![file_name(&root, args)]).unwrap_or_default()
}

fn run(engine: &Engine, args: &Value, directory: &Path) -> Result<Task, String> {
    let root = root_file(engine).ok_or("The project has no schematic.")?;
    let file = directory.join(file_name(&root, args));
    let format = args["format"].as_str().unwrap_or("kicadsexpr");
    if args["current_sheet_as_root"].as_bool() == Some(true) && matches!(format, "spice" | "spicemodel") {
        let format = if format == "spice" { SchNetlistFormat::Spice } else { SchNetlistFormat::SpiceModel };
        let page = args["current_page"].as_str().unwrap_or_default().to_owned();
        let directory = directory.to_path_buf();
        return Ok(Box::new(move || -> Result<Written, String> {
            let text = with_netlist(&root, |netlist| netlist.write_spice_from_sheet(format, &page))?;
            std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
            std::fs::write(&file, kelvin_engine::jobs::upgrade::text_mode(&text)).map_err(|error| error.to_string())?;
            Ok((vec![file.to_string_lossy().into_owned()], Vec::new()))
        }));
    }
    let words: Vec<String> = ["kicad-cli", "sch", "export", "netlist", "--format", args["format"].as_str().unwrap_or("kicadsexpr"), "-o"].map(str::to_owned).into_iter().chain([file.to_string_lossy().into_owned(), root.to_string_lossy().into_owned()]).collect();
    Ok(Box::new(move || -> Result<Written, String> {
        let outcome = execute(&words);
        if outcome.code != 0 {
            let message: Vec<&str> = outcome.stderr.lines().chain(outcome.stdout.lines()).map(str::trim).filter(|line| !line.is_empty()).collect();
            return Err(message.join(" "));
        }
        Ok((vec![file.to_string_lossy().into_owned()], Vec::new()))
    }))
}

impl State {
    pub(super) fn export_netlist(&mut self) {
        if self.ui.view != View::Schematic {
            self.toast("Export Netlist", "The netlist is made from the schematic: open the schematic first.", false);
            return;
        }
        let Some(form) = Form::of_export(self, &SPEC) else {
            self.toast("Export Netlist", "The project has no schematic.", false);
            return;
        };
        self.ui.palette_open = true;
        self.palette.form = Some(form);
    }
}

pub mod scenes {
    use super::super::{State, View};

    pub fn open(s: &mut State) {
        s.set_view(View::Schematic);
        s.export_netlist();
    }

    pub fn spice(s: &mut State) {
        open(s);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("format", "spice");
            form.toggle("current_sheet_as_root", true);
        }
        crate::shell::palette::form::check(s);
    }
}
