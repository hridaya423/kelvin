use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

const TIMEOUT: Duration = Duration::from_secs(900);
const SKIPPED_DIRECTORIES: [&str; 8] = ["3d_shapes", "3dmodels", "3d_lib", "img", "doc", "pcba", "CM5IO.3dshapes", "prj.3dshapes"];
const FAILING_SET_BOARDS: usize = 3;
const KICAD_NONDETERMINISTIC: &[&str] = &["pcb-upgrade__complex_hierarchy__force"];
const BUILD_VERSION_KICAD: &str = "10.0.8";
const BUILD_VERSION_KELVIN: &str = "10.0.8-kelvin";

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Pcb,
    Sch,
    FpLibrary,
    SymLibrary,
}

struct JobSpec {
    words: &'static [&'static str],
    source: Source,
    sets: &'static [(&'static str, &'static [&'static str])],
}

const JOBS: &[JobSpec] = &[
    JobSpec { words: &["pcb", "upgrade"], source: Source::Pcb, sets: &[("plain", &[]), ("force", &["--force"]), ("missing-input", &[])] },
    JobSpec { words: &["sch", "upgrade"], source: Source::Sch, sets: &[("plain", &[]), ("force", &["--force"]), ("missing-input", &[])] },
    JobSpec {
        words: &["fp", "upgrade"],
        source: Source::FpLibrary,
        sets: &[("plain", &[]), ("force-output", &["--force", "-o", "upgraded.pretty"]), ("output-conflict", &["--force", "-o", "{input}"])],
    },
    JobSpec {
        words: &["sym", "upgrade"],
        source: Source::SymLibrary,
        sets: &[("plain", &[]), ("force-output", &["--force", "-o", "upgraded.kicad_sym"]), ("missing-input", &[])],
    },
    JobSpec {
        words: &["pcb", "drc"],
        source: Source::Pcb,
        sets: &[
            ("default", &[]),
            ("json-all-inch", &["--format", "json", "--severity-all", "--units", "in", "-o", "out/drc.json"]),
            ("missing-input", &["--severity-all"]),
            ("errors-mils", &["--severity-error", "--units", "mils"]),
            ("json-warnings-exclusions", &["--format", "json", "--severity-warning", "--severity-exclusions"]),
            ("json-parity-exit", &["--format", "json", "--schematic-parity", "--exit-code-violations", "-o", "out/parity.json"]),
            ("json-all-track-errors-var", &["--format", "json", "--severity-all", "--all-track-errors", "-D", "KELVIN_TEST=1", "-o", "out/drc-${KELVIN_TEST}.json"]),
            ("json-refill-save", &["--format", "json", "--refill-zones", "--save-board"]),
        ],
    },
    JobSpec {
        words: &["sch", "erc"],
        source: Source::Sch,
        sets: &[
            ("default", &[]),
            ("json-all-exit", &["--format", "json", "--severity-all", "--exit-code-violations", "--units", "mils"]),
            ("missing-input", &[]),
            ("errors-inch", &["--severity-error", "--units", "in"]),
            ("all-mils", &["--severity-all", "--units", "mils", "-o", "out/erc.rpt"]),
            ("json-warnings-exclusions-var", &["--format", "json", "--severity-warning", "--severity-exclusions", "-D", "KELVIN_TEST=1", "-o", "out/erc-${KELVIN_TEST}.json"]),
        ],
    },
    JobSpec {
        words: &["pcb", "export", "drill"],
        source: Source::Pcb,
        sets: &[
            ("default", &["-o", "drill/"]),
            ("inch-keep-report", &["--excellon-units", "in", "--excellon-zeros-format", "keep", "--excellon-separate-th", "--generate-report", "-o", "drill/"]),
            ("missing-input", &["-o", "drill/"]),
        ],
    },
    JobSpec {
        words: &["pcb", "export", "pos"],
        source: Source::Pcb,
        sets: &[("default", &[]), ("csv-front-inch", &["--format", "csv", "--side", "front", "--units", "in", "--smd-only"]), ("missing-input", &[])],
    },
    JobSpec { words: &["pcb", "export", "ipcd356"], source: Source::Pcb, sets: &[("default", &[]), ("output", &["-o", "net/test.d356"]), ("missing-input", &[])] },
    JobSpec {
        words: &["pcb", "export", "stats"],
        source: Source::Pcb,
        sets: &[("default", &[]), ("json-inch", &["--format", "json", "--units", "in", "--subtract-holes-from-board"]), ("missing-input", &[])],
    },
    JobSpec {
        words: &["pcb", "export", "gencad"],
        source: Source::Pcb,
        sets: &[("default", &[]), ("options", &["-f", "--unique-pins", "--unique-footprints", "--store-origin-coord", "-o", "cad/test.cad"]), ("missing-input", &[])],
    },
    JobSpec { words: &["sch", "export", "netlist"], source: Source::Sch, sets: &[("default", &[]), ("xml", &["--format", "kicadxml", "-o", "net/test.xml"]), ("spice", &["--format", "spice"]), ("missing-input", &[])] },
    JobSpec {
        words: &["sch", "export", "bom"],
        source: Source::Sch,
        sets: &[
            ("default", &[]),
            ("preset-tsv", &["--preset", "Grouped By Value", "--format-preset", "TSV", "-o", "bom/test.tsv"]),
            (
                "custom",
                &[
                    "--fields",
                    "Reference,Value,Footprint,${QUANTITY},${DNP}",
                    "--group-by",
                    "Value,Footprint",
                    "--sort-field",
                    "Value",
                    "--filter",
                    "r*",
                    "--exclude-dnp",
                    "--ref-range-delimiter",
                    "-",
                    "-o",
                    "bom/custom.csv",
                ],
            ),
            ("variant", &["--variant", "Variant2", "-o", "bom/variant.csv"]),
            ("variants-two", &["--variant", "Variant 1", "--variant", "Variant2", "-o", "bom/${VARIANT}.csv"]),
            ("variants-no-placeholder", &["--variant", "Variant 1", "--variant", "Variant2"]),
            ("bad-preset", &["--preset", "nothing-like-it"]),
            ("missing-input", &[]),
        ],
    },
    JobSpec { words: &["sch", "export", "python-bom"], source: Source::Sch, sets: &[("default", &[]), ("output", &["-o", "bom/test.xml"]), ("missing-input", &[])] },
    JobSpec { words: &["sch", "export", "svg"], source: Source::Sch, sets: &[("default", &["-o", "svg/"]), ("bw-no-sheet", &["-b", "-e", "-o", "svg/", "--pages", "1"]), ("missing-input", &["-o", "svg/"])] },
    JobSpec { words: &["sch", "export", "ps"], source: Source::Sch, sets: &[("default", &["-o", "ps/"]), ("bw-no-sheet", &["-b", "-e", "-o", "ps/", "--pages", "1"]), ("missing-input", &["-o", "ps/"])] },
    JobSpec { words: &["sch", "export", "dxf"], source: Source::Sch, sets: &[("default", &["-o", "dxf/"]), ("bw-no-sheet", &["-b", "-e", "-o", "dxf/", "--pages", "1"]), ("missing-input", &["-o", "dxf/"])] },
    JobSpec { words: &["sch", "export", "pdf"], source: Source::Sch, sets: &[("default", &["-o", "out/test.pdf"]), ("bw-no-sheet", &["-b", "-e", "-o", "out/test.pdf", "--pages", "1"]), ("missing-input", &["-o", "out/test.pdf"])] },
    JobSpec {
        words: &["pcb", "export", "gerbers"],
        source: Source::Pcb,
        sets: &[
            ("default", &["-o", "gerbers/"]),
            ("no-x2-common", &["--no-x2", "--no-netlist", "--no-protel-ext", "-l", "F.Cu,B.Cu,F.SilkS", "--cl", "Edge.Cuts", "-o", "gerbers/"]),
            ("missing-input", &["-o", "gerbers/"]),
        ],
    },
    JobSpec {
        words: &["pcb", "export", "svg"],
        source: Source::Pcb,
        sets: &[
            ("default", &["-l", "F.Cu,Edge.Cuts", "-o", "svg/test.svg"]),
            ("multi-bw-no-sheet", &["--mode-multi", "-b", "--exclude-drawing-sheet", "-l", "F.Cu,B.Cu,F.SilkS", "-o", "svg/"]),
            ("missing-input", &["-l", "F.Cu", "-o", "svg/test.svg"]),
        ],
    },
    JobSpec {
        words: &["pcb", "render"],
        source: Source::Pcb,
        sets: &[
            ("default", &["--width", "400", "--height", "300", "-o", "out/render.png"]),
            ("missing-input", &["--width", "400", "--height", "300", "-o", "out/render.png"]),
        ],
    },
    JobSpec {
        words: &["pcb", "export", "pdf"],
        source: Source::Pcb,
        sets: &[
            ("default", &["-l", "F.Cu,Edge.Cuts", "-o", "out/test.pdf"]),
            ("separate", &["--mode-separate", "-l", "F.Cu,B.Cu", "-o", "pdf/"]),
            ("missing-input", &["-l", "F.Cu", "-o", "out/test.pdf"]),
        ],
    },
    JobSpec {
        words: &["pcb", "export", "dxf"],
        source: Source::Pcb,
        sets: &[
            ("default", &["-l", "F.Cu,Edge.Cuts", "-o", "dxf/test.dxf"]),
            ("multi-mm", &["--mode-multi", "--ou", "mm", "-l", "F.Cu,B.Cu", "-o", "dxf/"]),
            ("contours", &["--use-contours", "-l", "F.Cu,Edge.Cuts", "-o", "dxf/test.dxf"]),
            ("missing-input", &["-l", "F.Cu", "-o", "dxf/test.dxf"]),
        ],
    },
    JobSpec {
        words: &["pcb", "export", "ps"],
        source: Source::Pcb,
        sets: &[
            ("default", &["-l", "F.Cu,Edge.Cuts", "-o", "ps/test.ps"]),
            ("multi", &["--mode-multi", "-l", "F.Cu,B.Cu", "-o", "ps/"]),
            ("missing-input", &["-l", "F.Cu", "-o", "ps/test.ps"]),
        ],
    },
];

const PCB_PROJECTS: [&str; 10] =
    ["microwave", "ecc83", "sonde xilinx", "interf_u", "pic_programmer", "complex_hierarchy", "stickhub", "multichannel", "kit-dev-coldfire-xilinx_5213", "openair-max"];
const SCH_PROJECTS: [&str; 10] = [
    "ecc83",
    "sonde xilinx",
    "interf_u",
    "pic_programmer",
    "complex_hierarchy",
    "stickhub",
    "multichannel",
    "kit-dev-coldfire-xilinx_5213",
    "openair-max",
    "royalblue54L_feather",
];

struct Input {
    name: String,
    source_directory: PathBuf,
    file: String,
}

struct Case {
    id: String,
    job: String,
    arguments: Vec<String>,
    input: Input,
    jobset: Option<String>,
}

#[derive(Default)]
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
    changed: BTreeMap<String, Vec<u8>>,
    deleted: Vec<String>,
}

fn oracle_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("cli-jobs")
}

fn project_inputs(source: Source, filter: Option<&str>) -> Vec<Input> {
    let demos = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos");
    let extension = if source == Source::Pcb { "kicad_pcb" } else { "kicad_sch" };
    let names: &[&str] = if source == Source::Pcb { &PCB_PROJECTS } else { &SCH_PROJECTS };
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cli-jobs");
    let mut fixture_names: Vec<String> = fs::read_dir(&fixtures).map(|entries| entries.flatten().filter_map(|entry| entry.file_name().into_string().ok()).collect()).unwrap_or_default();
    fixture_names.sort();
    let mut directories: Vec<(String, PathBuf)> = names.iter().map(|name| (name.to_string(), demos.join(name))).collect();
    directories.extend(fixture_names.into_iter().map(|name| (name.clone(), fixtures.join(name))));
    if source == Source::Sch {
        directories.push(("variants".to_string(), demos.join("../qa/data/cli/variants")));
    }
    let mut inputs = Vec::new();
    for (name, directory) in directories {
        let mut files: Vec<String> = fs::read_dir(&directory)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| entry.file_name().into_string().ok())
                    .filter(|file| file.ends_with(&format!(".{extension}")))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        let project = fs::read_dir(&directory)
            .map(|entries| entries.flatten().filter_map(|entry| entry.file_name().into_string().ok()).filter(|f| f.ends_with(".kicad_pro")).min())
            .ok()
            .flatten();
        let stem = project.as_deref().map(|p| p.trim_end_matches(".kicad_pro").to_string());
        let file = stem.map(|stem| format!("{stem}.{extension}")).filter(|file| files.contains(file)).or_else(|| files.first().cloned());
        let Some(file) = file else { continue };
        if filter.is_some_and(|f| !name.contains(f)) {
            continue;
        }
        inputs.push(Input { name: name.replace(' ', "_"), source_directory: directory, file });
    }
    inputs
}

fn library_inputs(source: Source, filter: Option<&str>) -> Vec<Input> {
    let share = crate::kicad_cli::install().join("share/kicad");
    let (directory, suffix) = if source == Source::FpLibrary { ("footprints", ".pretty") } else { ("symbols", ".kicad_sym") };
    let mut entries: Vec<(u64, String)> = fs::read_dir(share.join(directory))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().ends_with(suffix))
                .map(|entry| {
                    let size = if source == Source::FpLibrary { fs::read_dir(entry.path()).map_or(0, |files| files.count() as u64) } else { entry.metadata().map_or(0, |m| m.len()) };
                    (size, entry.file_name().to_string_lossy().into_owned())
                })
                .collect()
        })
        .unwrap_or_default();
    entries.sort();
    entries
        .into_iter()
        .filter(|(size, _)| *size > 0)
        .filter(|(_, name)| filter.is_none_or(|f| name.contains(f)))
        .take(10)
        .map(|(_, name)| Input { name: name.replace(['.', ' '], "_"), source_directory: share.join(directory), file: name })
        .collect()
}

fn cases(job_filter: Option<&str>, project_filter: Option<&str>) -> Vec<Case> {
    let mut cases = Vec::new();
    for spec in JOBS {
        let job = spec.words.join(" ");
        if job_filter.is_some_and(|f| !job.contains(f)) {
            continue;
        }
        let inputs = match spec.source {
            Source::Pcb | Source::Sch => project_inputs(spec.source, project_filter),
            _ => library_inputs(spec.source, project_filter),
        };
        for (position, input) in inputs.into_iter().enumerate() {
            for (label, set) in spec.sets {
                let missing = label.starts_with("missing");
                if missing && spec.source == Source::Pcb && position >= FAILING_SET_BOARDS {
                    continue;
                }
                let mut arguments: Vec<String> = spec.words.iter().map(|word| word.to_string()).collect();
                let input_name = if missing { format!("missing-{}", input.file) } else { input.file.clone() };
                arguments.extend(set.iter().map(|argument| argument.replace("{input}", &input_name)));
                arguments.push(input_name);
                let id = format!("{}__{}__{}", spec.words.join("-"), input.name, label);
                if KICAD_NONDETERMINISTIC.contains(&id.as_str()) {
                    continue;
                }
                cases.push(Case {
                    id,
                    job: job.clone(),
                    arguments,
                    input: Input { name: input.name.clone(), source_directory: input.source_directory.clone(), file: input.file.clone() },
                    jobset: None,
                });
            }
        }
    }
    if job_filter.is_none_or(|f| "jobset run".contains(f) || f.contains("jobset")) {
        cases.extend(jobset_cases(project_filter));
    }
    cases
}

const JOBSET_ID_STATS: &str = "11111111-1111-4111-8111-111111111111";
const JOBSET_ID_DRILL: &str = "22222222-2222-4222-8222-222222222222";
const JOBSET_ID_POS: &str = "33333333-3333-4333-8333-333333333333";
const JOBSET_ID_BOM: &str = "44444444-4444-4444-8444-444444444444";
const JOBSET_ID_NETLIST: &str = "55555555-5555-4555-8555-555555555555";
const JOBSET_ID_ERC: &str = "66666666-6666-4666-8666-666666666666";
const JOBSET_ID_ECHO: &str = "77777777-7777-4777-8777-777777777777";
const JOBSET_ID_COPY: &str = "88888888-8888-4888-8888-888888888888";
const JOBSET_ID_FAIL: &str = "99999999-9999-4999-8999-999999999999";
const JOBSET_ID_FOLDER: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const JOBSET_ID_ARCHIVE: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
const JOBSET_FILE: &str = "gate.kicad_jobset";

fn jobset_job(id: &str, kind: &str, description: &str, settings: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "id": id, "type": kind, "description": description, "settings": settings })
}

fn jobset_destination(id: &str, kind: &str, description: &str, only: &[&str], path: &str) -> serde_json::Value {
    let mut settings = serde_json::json!({ "output_path": path });
    if kind == "archive" {
        settings["format"] = "zip".into();
    }
    serde_json::json!({ "id": id, "type": kind, "description": description, "only": only, "settings": settings })
}

fn jobset_text(set: &str, has_schematic: bool) -> String {
    use serde_json::json;
    let mut jobs = vec![
        jobset_job(JOBSET_ID_ECHO, "special_execute", "", json!({ "command": "echo hello from the jobset", "ignore_exit_code": false, "record_output": true })),
        jobset_job(JOBSET_ID_STATS, "pcb_export_stats", "Board statistics", json!({ "output_filename": "stats/${PROJECTNAME}.rpt" })),
        jobset_job(JOBSET_ID_DRILL, "pcb_export_drill", "", json!({ "output_dir": "drill/" })),
        jobset_job(JOBSET_ID_POS, "pcb_export_pos", "Positions", json!({ "output_filename": "pos/positions.pos" })),
    ];
    if has_schematic {
        jobs.push(jobset_job(JOBSET_ID_BOM, "sch_export_bom", "", json!({ "output_filename": "bom.csv" })));
        jobs.push(jobset_job(JOBSET_ID_NETLIST, "sch_export_netlist", "Netlist", json!({ "format": "kicad", "output_filename": "net/${PROJECTNAME}.net" })));
        jobs.push(jobset_job(JOBSET_ID_ERC, "sch_erc", "", json!({ "output_filename": "erc.rpt" })));
    }
    jobs.push(jobset_job(JOBSET_ID_COPY, "special_copyfiles", "", json!({ "source": "${PROJECTNAME}.kicad_pro", "dest": "copied", "overwrite": true, "zero_copies_error": false })));
    if set == "every-job" {
        jobs = every_job(has_schematic);
    }
    if set == "export-3d" {
        jobs = export_3d_jobs();
    }
    if set.contains("fail") {
        jobs = vec![
            jobs.remove(0),
            jobset_job(JOBSET_ID_FAIL, "special_execute", "Failing command", json!({ "command": "exit 3", "ignore_exit_code": false, "record_output": false })),
            jobs.remove(0),
        ];
    }
    let destinations = vec![
        jobset_destination(JOBSET_ID_FOLDER, "folder", "Out folder", &[], "out/"),
        jobset_destination(JOBSET_ID_ARCHIVE, "archive", "", &[JOBSET_ID_ECHO, JOBSET_ID_STATS], "archive/${PROJECTNAME}"),
    ];
    let file = json!({ "jobs": jobs, "meta": { "version": 1 }, "outputs": destinations });
    serde_json::to_string_pretty(&file).expect("a jobset serialises")
}

fn every_job(has_schematic: bool) -> Vec<serde_json::Value> {
    use serde_json::json;
    let layers = json!(["F.Cu", "B.Cu", "Edge.Cuts"]);
    let mut settings = vec![
        ("pcb_drc", json!({ "output_filename": "drc/${PROJECTNAME}.rpt" })),
        ("pcb_export_gerbers", json!({ "output_filename": "gerbers/", "layers": layers })),
        ("pcb_export_svg", json!({ "output_filename": "svg/", "layers": layers, "gen_mode": "multi" })),
        ("pcb_export_pdf", json!({ "output_filename": "pdf/${PROJECTNAME}.pdf", "layers": layers })),
        ("pcb_export_dxf", json!({ "output_filename": "dxf/", "layers": layers })),
        ("pcb_export_ps", json!({ "output_filename": "ps/", "layers": layers })),
        ("pcb_export_gencad", json!({ "output_filename": "cad/${PROJECTNAME}.cad" })),
        ("pcb_export_ipcd356", json!({ "output_filename": "net/${PROJECTNAME}.d356" })),
        ("pcb_export_ipc2581", json!({ "output_filename": "ipc/${PROJECTNAME}.xml" })),
        ("pcb_export_odb", json!({ "output_filename": "odb/${PROJECTNAME}-odb.zip" })),
        ("pcb_render", json!({ "output_filename": "render/${PROJECTNAME}.png", "width": 400, "height": 300 })),
    ];
    if has_schematic {
        settings.extend([
            ("sch_export_plot_svg", json!({ "output_dir": "sch-svg/", "format": "svg" })),
            ("sch_export_plot_pdf", json!({ "output_filename": "sch-pdf/${PROJECTNAME}.pdf", "format": "pdf" })),
            ("sch_export_plot_ps", json!({ "output_dir": "sch-ps/", "format": "post" })),
            ("sch_export_plot_dxf", json!({ "output_dir": "sch-dxf/", "format": "dxf" })),
        ]);
    }
    settings.into_iter().enumerate().map(|(index, (kind, value))| jobset_job(&format!("c0000000-0000-4000-8000-{index:012}"), kind, "", value)).collect()
}

fn export_3d_jobs() -> Vec<serde_json::Value> {
    use serde_json::json;
    let formats = [
        ("step", "step", json!({})),
        ("stpz", "stpz", json!({})),
        ("brep", "brep", json!({})),
        ("xao", "xao", json!({ "export_pads": true })),
        ("glb", "glb", json!({ "export_tracks": true, "export_zones": true })),
        ("ply", "ply", json!({ "export_silkscreen": true })),
        ("stl", "stl", json!({ "export_soldermask": true })),
        ("u3d", "u3d", json!({ "export_pads": true })),
        ("pdf", "pdf", json!({})),
    ];
    formats
        .into_iter()
        .enumerate()
        .map(|(index, (format, extension, extra))| {
            let mut settings = json!({ "output_filename": format!("3d/${{PROJECTNAME}}.{extension}"), "format": format, "board_only": true, "overwrite": true });
            for (key, value) in extra.as_object().expect("the extra settings are an object") {
                settings[key] = value.clone();
            }
            jobset_job(&format!("d0000000-0000-4000-8000-{index:012}"), "pcb_export_3d", "", settings)
        })
        .collect()
}

const JOBSET_SETS: &[(&str, &[&str])] = &[
    ("all-destinations", &[]),
    ("every-job", &[]),
    ("export-3d", &[]),
    ("archive-by-id", &["--output", JOBSET_ID_ARCHIVE]),
    ("fail-keeps-going", &[]),
    ("fail-stops", &["--stop-on-error"]),
    ("unknown-output", &["--output", "nothing like it"]),
    ("missing-input", &[]),
];

fn jobset_cases(project_filter: Option<&str>) -> Vec<Case> {
    let mut cases = Vec::new();
    for input in project_inputs(Source::Pcb, project_filter) {
        let stem = input.file.trim_end_matches(".kicad_pcb").to_string();
        let has_schematic = input.source_directory.join(format!("{stem}.kicad_sch")).exists();
        for (label, set) in JOBSET_SETS {
            let mut arguments: Vec<String> = vec!["jobset".into(), "run".into()];
            arguments.extend(set.iter().map(|argument| argument.to_string()));
            arguments.extend(["-f".to_string(), JOBSET_FILE.to_string()]);
            arguments.push(if label.starts_with("missing") { format!("missing-{stem}.kicad_pro") } else { format!("{stem}.kicad_pro") });
            cases.push(Case {
                id: format!("jobset-run__{}__{label}", input.name),
                job: "jobset run".to_string(),
                arguments,
                input: Input { name: input.name.clone(), source_directory: input.source_directory.clone(), file: input.file.clone() },
                jobset: Some(jobset_text(label, has_schematic)),
            });
        }
    }
    cases
}

pub(crate) fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !SKIPPED_DIRECTORIES.contains(&name.as_str()) {
                copy_tree(&path, &to.join(&name))?;
            }
        } else {
            let target = to.join(&name);
            fs::copy(&path, &target)?;
            let mut permissions = fs::metadata(&target)?.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            fs::set_permissions(&target, permissions)?;
        }
    }
    Ok(())
}

fn prepare(case: &Case, work: &Path) -> std::io::Result<()> {
    let _ = fs::remove_dir_all(work);
    if case.input.file.ends_with(".pretty") {
        copy_tree(&case.input.source_directory.join(&case.input.file), &work.join(&case.input.file))
    } else if case.input.source_directory.ends_with("symbols") {
        fs::create_dir_all(work)?;
        fs::copy(case.input.source_directory.join(&case.input.file), work.join(&case.input.file)).map(|_| ())
    } else {
        copy_tree(&case.input.source_directory, work)
    }
}

fn snapshot(directory: &Path, prefix: &str, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        let relative = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if path.is_dir() {
            snapshot(&path, &format!("{relative}/"), files);
        } else if let Ok(bytes) = fs::read(&path) {
            files.insert(relative, bytes);
        }
    }
}

fn spawn_with_timeout(mut program: Command, arguments: &[String], work: &Path, temporary: &Path) -> Option<(i32, Vec<u8>, Vec<u8>)> {
    let mut child = program
        .args(arguments)
        .current_dir(work)
        .env("TMP", temporary)
        .env("TEMP", temporary)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .inspect_err(|_| crate::oracle_run::count_child_code(Some(-1)))
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let mut stderr = child.stderr.take()?;
    let out_reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let err_reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        bytes
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < TIMEOUT => thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                crate::oracle_run::count_child_code(None);
                return None;
            }
        }
    };
    crate::oracle_run::count_child_code(status.code());
    Some((status.code().unwrap_or(-1), out_reader.join().ok()?, err_reader.join().ok()?))
}

fn run_in_copy(program: Command, case: &Case, work: &Path, before: &BTreeMap<String, Vec<u8>>) -> Option<Run> {
    prepare(case, work).ok()?;
    if let Some(text) = &case.jobset {
        fs::write(work.join(JOBSET_FILE), text).ok()?;
    }
    let temporary = oracle_root().join(own_scratch()).join("tmp");
    let _ = fs::remove_dir_all(&temporary);
    fs::create_dir_all(&temporary).ok()?;
    let own_temporary = env::var("LOCALAPPDATA").map(|directory| PathBuf::from(directory).join("Temp")).ok();
    let spawned = spawn_with_timeout(program, &case.arguments, work, &temporary);
    let _ = fs::remove_dir_all(&temporary);
    let (code, stdout, stderr) = spawned?;
    if let Some(directory) = &own_temporary {
        let said = [String::from_utf8_lossy(&stdout), String::from_utf8_lossy(&stderr)];
        for named in identifier_directories(directory).iter().filter(|name| said.iter().any(|text| text.contains(name.as_str()))) {
            let _ = fs::remove_dir_all(directory.join(named));
        }
    }
    let mut after = BTreeMap::new();
    snapshot(work, "", &mut after);
    let changed = after.iter().filter(|(path, bytes)| before.get(*path) != Some(*bytes)).map(|(p, b)| (p.clone(), b.clone())).collect();
    let deleted = before.keys().filter(|path| !after.contains_key(*path)).cloned().collect();
    let work_text = work.to_string_lossy().into_owned();
    let temporary_names: Vec<String> = [Some(temporary.clone()), own_temporary].into_iter().flatten().map(|path| path.to_string_lossy().into_owned()).collect();
    let clean = |bytes: Vec<u8>| {
        let mut text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        for name in std::iter::once(&work_text).chain(&temporary_names) {
            let label = if *name == work_text { "<WORK>" } else { "<TEMP>" };
            text = text.replace(&name.replace('/', "\\"), label).replace(&name.replace('\\', "/"), label);
        }
        mask_uuids(&text).split('\n').map(|line| if line.starts_with("Export time ") { "Export time <SECONDS> s" } else { line }).collect::<Vec<_>>().join("\n")
    };
    Some(Run { code, stdout: clean(stdout), stderr: clean(stderr), changed, deleted })
}

fn identifier_directories(directory: &Path) -> std::collections::BTreeSet<String> {
    fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.len() == 36 && mask_uuids(name) == "<UUID>")
        .collect()
}

fn mask_uuids(text: &str) -> String {
    let bytes = text.as_bytes();
    let is_uuid_at = |at: usize| {
        at + 36 <= bytes.len()
            && bytes[at..at + 36].iter().enumerate().all(|(i, b)| if [8, 13, 18, 23].contains(&i) { *b == b'-' } else { b.is_ascii_hexdigit() })
    };
    let mut result = String::new();
    let mut at = 0;
    while at < bytes.len() {
        if is_uuid_at(at) {
            result.push_str("<UUID>");
            at += 36;
        } else {
            let next = (at + 1..=bytes.len()).find(|&end| text.is_char_boundary(end)).unwrap_or(bytes.len());
            result.push_str(&text[at..next]);
            at = next;
        }
    }
    result
}

fn store(directory: &Path, run: &Run) {
    let _ = fs::remove_dir_all(directory);
    let _ = fs::create_dir_all(directory.join("changed"));
    let _ = fs::write(directory.join("code"), run.code.to_string());
    let _ = fs::write(directory.join("stdout"), &run.stdout);
    let _ = fs::write(directory.join("stderr"), &run.stderr);
    let _ = fs::write(directory.join("deleted"), run.deleted.join("\n"));
    for (path, bytes) in &run.changed {
        let target = directory.join("changed").join(path);
        let _ = fs::create_dir_all(target.parent().expect("a stored file has a directory"));
        let _ = fs::write(target, bytes);
    }
    let _ = fs::write(directory.join("done"), "");
}

fn publish(cache: &Path, staged: &Path, run: &Run) {
    store(staged, run);
    if !cache.join("done").exists() {
        let _ = fs::remove_dir_all(cache);
        let _ = fs::create_dir_all(cache.parent().expect("a cached run has a directory"));
        let _ = fs::rename(staged, cache);
    }
    let _ = fs::remove_dir_all(staged);
}

fn load(directory: &Path) -> Option<Run> {
    if !directory.join("done").exists() {
        return None;
    }
    let mut changed = BTreeMap::new();
    snapshot(&directory.join("changed"), "", &mut changed);
    let deleted = fs::read_to_string(directory.join("deleted")).ok()?.lines().map(String::from).collect();
    Some(Run {
        code: fs::read_to_string(directory.join("code")).ok()?.parse().ok()?,
        stdout: fs::read_to_string(directory.join("stdout")).ok()?,
        stderr: fs::read_to_string(directory.join("stderr")).ok()?,
        changed,
        deleted,
    })
}

const MASKED_LINES: &[(&str, &str)] = &[
    ("netlist date", "(date \""),
    ("netlist date", "<date>"),
    ("statistics report date", "- Date: "),
    ("ERC report date", "ERC report ("),
    ("DRC report date", "** Created on "),
    ("drill report date", "Created on "),
    ("IPC-2581 history date", "<HistoryRecord "),
    ("IPC-2581 BOM date", "<AvlHeader "),
    ("ODB++ EDA data date", "# 20"),
    ("JSON report date", "\"date\": \""),
    ("drill file date", "; DRILL file "),
    ("position file date", "### Footprint positions - created on "),
    ("Gerber creation date", "TF.CreationDate,"),
    ("Gerber creation date", "G04 Created by KiCad ("),
    ("Gerber job file date", "\"CreationDate\": "),
    ("SVG title date", "<title>SVG Image created as "),
    ("PostScript date", "%%CreationDate: "),
];

fn own_scratch() -> String {
    format!("scratch-{}", std::process::id())
}

fn same_run_directory(text: &str) -> String {
    let mut pieces = text.split("scratch-");
    let mut result = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        let digits = piece.bytes().take_while(u8::is_ascii_digit).count();
        let rest = &piece[digits..];
        let replaced = ["\\\\\\\\", "\\\\", "\\", "/"].iter().filter(|_| digits > 0).find_map(|separator| {
            let name = rest.strip_prefix(separator)?;
            if let Some(after) = name.strip_prefix("tmp") {
                return Some(format!("tmp{after}"));
            }
            let after = name.strip_prefix("kelvin").or_else(|| name.strip_prefix("kicad"))?;
            Some(format!("scratch{separator}kicad{after}"))
        });
        match replaced {
            Some(replaced) => result.push_str(&replaced),
            None => {
                result.push_str("scratch-");
                result.push_str(piece);
            }
        }
    }
    result
}

fn without_clock(text: &str) -> String {
    let is_clock = |line: &str| {
        let bytes = line.as_bytes();
        bytes.len() >= 10 && bytes[2] == b':' && bytes[5] == b':' && bytes[8] == b':' && bytes[9] == b' ' && [0, 1, 3, 4, 6, 7].iter().all(|&i| bytes[i].is_ascii_digit())
    };
    text.split('\n').map(|line| if is_clock(line) { &line[10..] } else { line }).collect::<Vec<_>>().join("\n")
}

#[derive(Default)]
struct Masks {
    counts: BTreeMap<String, usize>,
}

fn le(bytes: &[u8], at: usize, width: usize) -> Option<usize> {
    let slice = bytes.get(at..at + width)?;
    Some(slice.iter().rev().fold(0usize, |value, byte| (value << 8) | *byte as usize))
}

fn zip_entries(bytes: &[u8]) -> Option<BTreeMap<String, Vec<u8>>> {
    let end = bytes.windows(4).rposition(|window| window == [0x50, 0x4b, 0x05, 0x06])?;
    let (count, mut offset) = (le(bytes, end + 10, 2)?, le(bytes, end + 16, 4)?);
    let mut entries = BTreeMap::new();
    for _ in 0..count {
        let (method, size, name_length, extra_length, comment_length, local) =
            (le(bytes, offset + 10, 2)?, le(bytes, offset + 20, 4)?, le(bytes, offset + 28, 2)?, le(bytes, offset + 30, 2)?, le(bytes, offset + 32, 2)?, le(bytes, offset + 42, 4)?);
        let name = String::from_utf8_lossy(bytes.get(offset + 46..offset + 46 + name_length)?).into_owned();
        let data_start = local + 30 + le(bytes, local + 26, 2)? + le(bytes, local + 28, 2)?;
        let stored = bytes.get(data_start..data_start + size)?;
        let content = if method == 8 { miniz_oxide::inflate::decompress_to_vec(stored).ok()? } else { stored.to_vec() };
        entries.insert(name, content);
        offset += 46 + name_length + extra_length + comment_length;
    }
    Some(entries)
}

fn normalized(path: &str, bytes: &[u8], masks: &mut Masks) -> Vec<u8> {
    if path.ends_with(".zip")
        && let Some(entries) = zip_entries(bytes)
    {
        let mut listing = Vec::new();
        for (name, content) in entries {
            let content = normalized(&name, &content, masks);
            listing.extend(format!("zip entry {name} ({} bytes)\n", content.len()).bytes());
            listing.extend(content);
            listing.push(b'\n');
        }
        return listing;
    }
    if path.starts_with("out/3d/") {
        return b"<3D model output>".to_vec();
    }
    if path.ends_with(".png")
        && let Ok(image) = kelvin_engine::plot::png::decode(bytes)
    {
        return format!("PNG {}x{}", image.width, image.height).into_bytes();
    }
    let pdf;
    let bytes = if path.ends_with(".pdf") {
        pdf = crate::plot::pdf_text(bytes);
        pdf.as_bytes()
    } else {
        bytes
    };
    let Ok(text) = std::str::from_utf8(bytes) else { return bytes.to_vec() };
    let text = crate::fab_export::canonical_fab_output(text.to_string());
    let mut lines: Vec<String> = Vec::new();
    for line in same_run_directory(&text).split('\n') {
        let line = line.replace(BUILD_VERSION_KELVIN, BUILD_VERSION_KICAD);
        match MASKED_LINES.iter().find(|(_, marker)| line.contains(marker)) {
            Some((label, _)) => {
                let extension = path.rsplit('.').next().unwrap_or_default();
                *masks.counts.entry(format!("{label} (*.{extension})")).or_default() += 1;
                lines.push(format!("<{label}>"));
            }
            None => lines.push(line),
        }
    }
    lines.join("\n").into_bytes()
}

fn first_difference(a: &[u8], b: &[u8]) -> String {
    let (a, b) = (String::from_utf8_lossy(a), String::from_utf8_lossy(b));
    let (a_lines, b_lines): (Vec<&str>, Vec<&str>) = (a.split('\n').collect(), b.split('\n').collect());
    let line = a_lines.iter().zip(&b_lines).position(|(x, y)| x != y).unwrap_or(a_lines.len().min(b_lines.len()));
    let shown = |lines: &[&str]| lines.get(line).map_or("<end>".to_string(), |l| format!("{:?}", l.chars().take(120).collect::<String>()));
    format!("line {}: kicad {} kelvin {}", line + 1, shown(&a_lines), shown(&b_lines))
}

fn mask_pointer_order_items(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            let in_pointer_order = map.get("type").and_then(serde_json::Value::as_str).is_some_and(|ty| crate::erc::POINTER_ORDER_TYPES.contains(&ty));
            if in_pointer_order && let Some(items) = map.get_mut("items") {
                *items = serde_json::json!(items.as_array().map_or(0, Vec::len));
            }
            for (key, child) in map.iter_mut() {
                mask_pointer_order_items(child);
                if key == "violations" && let Some(list) = child.as_array_mut() {
                    list.sort_by_key(serde_json::Value::to_string);
                }
            }
        }
        serde_json::Value::Array(list) => list.iter_mut().for_each(mask_pointer_order_items),
        _ => {}
    }
}

fn same_report_in_other_order(path: &str, (kicad, kelvin): (&[u8], &[u8]), normalized: (&[u8], &[u8])) -> bool {
    if path.ends_with(".json") {
        let parse = |bytes: &[u8]| -> Option<serde_json::Value> {
            let mut report: serde_json::Value = serde_json::from_slice(bytes).ok()?;
            report.as_object_mut()?.remove("date");
            mask_pointer_order_items(&mut report);
            for key in ["violations", "unconnected_items", "schematic_parity"] {
                if let Some(list) = report[key].as_array_mut() {
                    list.sort_by_key(serde_json::Value::to_string);
                }
            }
            Some(report)
        };
        return parse(kicad).is_some_and(|report| parse(kelvin) == Some(report));
    }
    if !path.ends_with(".rpt") {
        return false;
    }
    let blocks = |bytes: &[u8]| {
        let text = String::from_utf8_lossy(bytes).into_owned();
        let mut section = 0;
        let mut blocks: Vec<(usize, String)> = Vec::new();
        for line in text.split('\n') {
            if line.starts_with("** Found") {
                section += 1;
            }
            match blocks.last_mut() {
                Some((_, block)) if line.starts_with("    ") => {
                    block.push('\n');
                    block.push_str(line);
                }
                _ => blocks.push((section, line.to_string())),
            }
        }
        for (_, block) in &mut blocks {
            let in_pointer_order = crate::erc::POINTER_ORDER_TYPES.iter().any(|ty| block.starts_with(&format!("[{ty}]")));
            if in_pointer_order {
                let items = block.lines().filter(|line| line.starts_with("    @")).count();
                let kept: Vec<&str> = block.lines().filter(|line| !line.starts_with("    @")).collect();
                *block = format!("{}
{items} items", kept.join("
"));
            }
        }
        blocks.sort();
        blocks
    };
    blocks(normalized.0) == blocks(normalized.1)
}

fn compare(kicad: &Run, kelvin: &Run, masks: &mut Masks, reorderable: &dyn Fn(&str) -> bool, reordered: &mut Vec<String>) -> Vec<String> {
    let mut differences = Vec::new();
    if kicad.code != kelvin.code {
        differences.push(format!("exit code: kicad {} kelvin {}", kicad.code, kelvin.code));
    }
    let without_render_times = |text: String| text.split('\n').map(|line| if line.starts_with("Reload time ") || line.starts_with("Rendering time ") { "<render time>" } else { line }).collect::<Vec<_>>().join("\n");
    let (kicad_stdout, kelvin_stdout) = (without_render_times(same_run_directory(&kicad.stdout)), without_render_times(same_run_directory(&kelvin.stdout)));
    if kicad_stdout != kelvin_stdout {
        differences.push(format!("stdout: {}", first_difference(kicad_stdout.as_bytes(), kelvin_stdout.as_bytes())));
    }
    let (kicad_stderr, kelvin_stderr) = (without_clock(&same_run_directory(&kicad.stderr)), without_clock(&same_run_directory(&kelvin.stderr)));
    if kicad_stderr != kelvin_stderr {
        differences.push(format!("stderr: {}", first_difference(kicad_stderr.as_bytes(), kelvin_stderr.as_bytes())));
    }
    for path in kicad.changed.keys().filter(|path| !kelvin.changed.contains_key(*path)) {
        differences.push(format!("file only kicad: {path}"));
    }
    for path in kelvin.changed.keys().filter(|path| !kicad.changed.contains_key(*path)) {
        differences.push(format!("file only kelvin: {path}"));
    }
    if kicad.deleted != kelvin.deleted {
        differences.push("deleted files differ".to_string());
    }
    for (path, bytes) in &kicad.changed {
        if let Some(other) = kelvin.changed.get(path) {
            let (a, b) = (normalized(path, bytes, masks), normalized(path, other, masks));
            if a != b {
                if reorderable(path) && same_report_in_other_order(path, (bytes, other), (&a, &b)) {
                    reordered.push(format!("{path}: {}", first_difference(&a, &b)));
                } else {
                    differences.push(format!("{path}: {}", first_difference(&a, &b)));
                }
            }
        }
    }
    differences
}

#[derive(Default)]
struct Tally {
    equal: usize,
    order: usize,
    different: usize,
}

pub(crate) fn kelvin_binary() -> Result<PathBuf, String> {
    let exe = env::current_exe().map_err(|e| format!("cannot find the xtask binary: {e}"))?;
    let directory = exe.parent().ok_or("the xtask binary has no directory")?;
    let kelvin = directory.join(if cfg!(windows) { "kelvin.exe" } else { "kelvin" });
    let profile = directory.display();
    let rebuild = format!("build both with the profile of this xtask: cargo build -j 4 --profile <that profile> -p kelvin-cli -p xtask (directory {profile})");
    let kelvin_time = fs::metadata(&kelvin).and_then(|m| m.modified()).map_err(|_| format!("{} is missing; {rebuild}", kelvin.display()))?;
    let library_time = fs::metadata(directory.join("libkelvin_ax.rlib")).and_then(|m| m.modified()).ok();
    if library_time.is_some_and(|library| library > kelvin_time) {
        return Err(format!("{} is older than libkelvin_ax.rlib, so it is stale; {rebuild}", kelvin.display()));
    }
    Ok(kelvin)
}

pub fn compare_all(arguments: &[&str]) -> ExitCode {
    let kelvin = match kelvin_binary() {
        Ok(path) => path,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let root = oracle_root();
    let cases = cases(arguments.first().copied(), arguments.get(1).copied());
    let mut before_cache: BTreeMap<String, BTreeMap<String, Vec<u8>>> = BTreeMap::new();
    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    let mut masks = Masks::default();
    let mut failures = Vec::new();
    let mut orders = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let started = Instant::now();
        let key = format!("{}/{}", case.input.source_directory.display(), case.input.file);
        if !before_cache.contains_key(&key) {
            let scratch = root.join(own_scratch()).join("before");
            if prepare(case, &scratch).is_err() {
                failures.push(format!("{}: cannot copy the input", case.id));
                continue;
            }
            let mut files = BTreeMap::new();
            snapshot(&scratch, "", &mut files);
            before_cache.clear();
            before_cache.insert(key.clone(), files);
            let _ = fs::remove_dir_all(&scratch);
        }
        let before = &before_cache[&key];
        let cache = root.join("cache").join(&case.id);
        let kicad_run = match load(&cache) {
            Some(run) => run,
            None => {
                let work = root.join(own_scratch()).join("kicad");
                let Some(run) = run_in_copy(crate::kicad_cli::command(), case, &work, before) else {
                    failures.push(format!("{}: kicad-cli did not finish", case.id));
                    continue;
                };
                publish(&cache, &root.join(own_scratch()).join("store"), &run);
                let _ = fs::remove_dir_all(&work);
                run
            }
        };
        let work = root.join(own_scratch()).join("kelvin");
        let Some(kelvin_run) = run_in_copy(Command::new(&kelvin), case, &work, before) else {
            failures.push(format!("{}: kelvin did not finish", case.id));
            continue;
        };
        let _ = fs::remove_dir_all(&work);
        let mut reordered = Vec::new();
        let in_jobset = case.job == "jobset run";
        let reorderable = |path: &str| case.job == "pcb drc" || case.job == "sch erc" || in_jobset && (path.starts_with("out/drc/") || path == "out/erc.rpt");
        let differences = compare(&kicad_run, &kelvin_run, &mut masks, &reorderable, &mut reordered);
        let tally = tallies.entry(case.job.clone()).or_default();
        if differences.is_empty() && reordered.is_empty() {
            tally.equal += 1;
        } else if differences.is_empty() {
            tally.order += 1;
            orders.push(format!("{}: {}", case.id, reordered.join("; ")));
        } else {
            tally.different += 1;
            let diff_dir = root.join("diff").join(&case.id);
            store(&diff_dir.join("kicad"), &kicad_run);
            store(&diff_dir.join("kelvin"), &kelvin_run);
            failures.push(format!("{} [{}]: {}", case.id, case.arguments.join(" "), differences.join("; ")));
            eprintln!("DIFF {}", failures.last().expect("a failure was just pushed"));
        }
        eprintln!("[{}/{}] {} {:.1?}", index + 1, cases.len(), case.id, started.elapsed());
    }
    let (mut equal, mut order, mut different) = (0, 0, 0);
    for (job, tally) in &tallies {
        if tally.order > 0 {
            println!("{job}: equal {}, equal apart from the violation order {}, different {}", tally.equal, tally.order, tally.different);
        } else {
            println!("{job}: equal {}, different {}", tally.equal, tally.different);
        }
        equal += tally.equal;
        order += tally.order;
        different += tally.different;
    }
    let _ = fs::remove_dir_all(root.join(own_scratch()));
    for (label, count) in &masks.counts {
        println!("masked lines: {label}: {count}");
    }
    for case in &orders {
        println!("ORDER {case}");
    }
    for failure in &failures {
        println!("DIFF {failure}");
    }
    let order_text = if order > 0 { format!(", equal apart from the violation order: {order}") } else { String::new() };
    println!("cases: {}, equal: {equal}{order_text}, different: {different}, not run: {}", cases.len(), cases.len() - equal - order - different);
    println!("{}", crate::oracle_run::child_process_line());
    if different == 0 && equal + order == cases.len() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod pointer_order_tests {
    use super::*;

    fn erc_report(kind: &str, item: &str) -> Vec<u8> {
        serde_json::json!({
            "date": "x",
            "sheets": [{ "path": "/", "violations": [
                { "type": kind, "severity": "error", "description": "d", "items": [{ "description": item, "pos": { "x": 1, "y": 2 } }] },
                { "type": "label_dangling", "severity": "error", "description": "e", "items": [{ "description": "label", "pos": { "x": 3, "y": 4 } }] }
            ] }]
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn an_erc_report_that_names_another_item_for_a_pointer_order_type_is_the_same_report_and_for_another_type_it_is_not() {
        let (a, b) = (erc_report("multiple_net_names", "#PWR066"), erc_report("multiple_net_names", "#PWR091"));
        assert!(same_report_in_other_order("r.json", (&a, &b), (&a, &b)));
        let (c, d) = (erc_report("label_dangling", "#PWR066"), erc_report("label_dangling", "#PWR091"));
        assert!(!same_report_in_other_order("r.json", (&c, &d), (&c, &d)), "a type that is not in pointer order keeps its items");
    }
}

#[cfg(test)]
mod tests {
    use super::same_run_directory;

    #[test]
    fn the_folder_of_any_run_reads_as_the_folder_of_the_stored_kicad_run() {
        assert_eq!(same_run_directory(r"D:\o\cli-jobs\scratch-12\kelvin\a.cad"), r"D:\o\cli-jobs\scratch\kicad\a.cad");
        assert_eq!(same_run_directory("o/cli-jobs/scratch-7/kicad/a"), "o/cli-jobs/scratch/kicad/a");
        assert_eq!(same_run_directory(r"cli-jobs\\scratch-345\\tmp\\x"), r"cli-jobs\\tmp\\x");
        assert_eq!(same_run_directory(r"scratch-pad\kelvin scratch-9\before"), r"scratch-pad\kelvin scratch-9\before");
    }
}
