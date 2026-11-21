use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs};

use kelvin_engine::project::json;
use kelvin_engine::settings::common_settings::{new_common_settings, CommonSettings};
use kelvin_engine::settings::eda_3d_viewer_settings::new_eda_3d_viewer_settings;
use kelvin_engine::settings::eeschema_settings::new_eeschema_settings;
use kelvin_engine::settings::footprint_editor_settings::new_footprint_editor_settings;
use kelvin_engine::settings::json_settings::{JsonSettings, SettingsError};
use kelvin_engine::settings::params::Params;
use kelvin_engine::settings::pcbnew_settings::new_pcbnew_settings;
use kelvin_engine::settings::symbol_editor_settings::new_symbol_editor_settings;
use serde_json::Value;

const KICAD_CLI_TIMEOUT: Duration = Duration::from_secs(120);
const SETTINGS_VERSION_DIR: &str = "10.0";

struct Case {
    name: &'static str,
    file: &'static str,
    text: &'static str,
    extra_files: &'static [(&'static str, &'static str)],
    work_files: &'static [(&'static str, &'static str)],
    probe: &'static [&'static str],
}

const OPEN_ROWS: &[(&str, &str)] = &[("3d-viewer-v3-preset-color-names", "3D viewer layer preset colours that the file does not name")];

const COMMON_PROBE: &[&str] = &["version"];
const SCH_PROBE: &[&str] = &["sch", "export", "svg", "-o", "{dir}/out", "{dir}/probe.kicad_sch"];
const PCB_PROBE: &[&str] = &["pcb", "export", "svg", "--layers", "Edge.Cuts", "-o", "{dir}/out.svg", "{dir}/probe.kicad_pcb"];
const RENDER_PROBE: &[&str] = &["pcb", "render", "-o", "{dir}/out.png", "{dir}/probe.kicad_pcb"];
const SYM_PROBE: &[&str] = &["sym", "export", "svg", "-o", "{dir}/out", "{dir}/probe.kicad_sym"];
const FP_PROBE: &[&str] = &["fp", "export", "svg", "-o", "{dir}/out", "{dir}/probe.pretty"];

const SCH_FILE: &str = r#"(kicad_sch (version 20250114) (generator "eeschema") (generator_version "9.0") (uuid "11111111-1111-1111-1111-111111111111") (paper "A4") (lib_symbols) (sheet_instances (path "/" (page "1"))))"#;
const PCB_FILE: &str = r#"(kicad_pcb (version 20241229) (generator "pcbnew") (generator_version "9.0") (general (thickness 1.6) (legacy_teardrops no)) (paper "A4") (layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user)) (setup (pad_to_mask_clearance 0)) (net 0 "") (gr_rect (start 100 100) (end 120 110) (stroke (width 0.1) (type default)) (fill none) (layer "Edge.Cuts") (uuid "22222222-2222-2222-2222-222222222222")))"#;
const SYM_FILE: &str = r#"(kicad_symbol_lib (version 20241209) (generator "kicad_symbol_editor") (generator_version "9.0") (symbol "A" (property "Reference" "U" (at 0 0 0) (effects (font (size 1.27 1.27)))) (symbol "A_1_1" (rectangle (start -1 1) (end 1 -1) (stroke (width 0) (type default)) (fill (type none))))))"#;
const FP_FILE: &str = r#"(footprint "F" (version 20241229) (generator "pcbnew") (layer "F.Cu") (fp_line (start 0 0) (end 1 0) (stroke (width 0.1) (type default)) (layer "F.SilkS")))"#;

const CASES: &[Case] = &[
    Case {
        name: "common-v0-wheel-pan-and-drag-chain",
        file: "kicad_common",
        text: r#"{
  "meta": { "version": 0 },
  "input": { "mousewheel_pan": true, "prefer_select_to_drag": true },
  "netclass_panel": { "eeschema_shown_columns": "0 1 9 10 11", "pcbnew_shown_columns": "0 10 12" },
  "dialog": { "controls": { "DIALOG_A": { "__geometry": { "w": 400, "h": 300, "dip": false, "x": 5, "y": 6 } } } },
  "auto_backup": { "enabled": true }
}"#,
        extra_files: &[],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "common-v0-no-wheel-pan",
        file: "kicad_common",
        text: r#"{ "meta": { "version": 0 }, "input": { "mousewheel_pan": false } }"#,
        extra_files: &[],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "common-v1-prefer-select-false",
        file: "kicad_common",
        text: r#"{ "meta": { "version": 1 }, "input": { "prefer_select_to_drag": false } }"#,
        extra_files: &[],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "common-v1-no-legacy-key",
        file: "kicad_common",
        text: r#"{ "meta": { "version": 1 }, "input": {} }"#,
        extra_files: &[],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "common-v3-eeschema-columns-only",
        file: "kicad_common",
        text: r#"{ "meta": { "version": 3 }, "netclass_panel": { "eeschema_shown_columns": "9 10 11 0" } }"#,
        extra_files: &[],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "common-v3-both-column-lists",
        file: "kicad_common",
        text: r#"{ "meta": { "version": 3 }, "netclass_panel": { "eeschema_shown_columns": "0 1 2", "pcbnew_shown_columns": "9  10\t11 20" } }"#,
        extra_files: &[],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "common-v4-dialog-geometry",
        file: "kicad_common",
        text: r#"{
  "meta": { "version": 4 },
  "dialog": { "controls": {
    "A": { "__geometry": { "w": 640, "h": 480, "dip": true } },
    "B": { "__geometry": { "x": 1 } },
    "C": { "other": 1 },
    "D": 7
  } }
}"#,
        extra_files: &[],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "common-v5-backup-enabled-without-format",
        file: "kicad_common",
        text: r#"{ "meta": { "version": 5 }, "auto_backup": { "enabled": true } }"#,
        extra_files: &[],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "common-v5-backup-format-kept",
        file: "kicad_common",
        text: r#"{ "meta": { "version": 5 }, "auto_backup": { "enabled": true, "format": 0 } }"#,
        extra_files: &[],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "common-v2-legacy-3d-resolver",
        file: "kicad_common",
        text: r#"{ "meta": { "version": 2 } }"#,
        extra_files: &[(
            "3d/3Dresolver.cfg",
            "#V1\n\"8:my-alias\" \"14:C:/models/mine\" \"13:a description\"\n\"8:Other 3d\" \"8:D:/other\" \"1:x\"\n\"8:bad name\" \"1:C\"\n\"22:${KICAD10_3DMODEL_DIR}\" \"4:C:/a\" \"1:x\"\n",
        )],
        probe: COMMON_PROBE,
        work_files: &[],
    },
    Case {
        name: "eeschema-v1-lib-tree-width",
        file: "eeschema",
        text: r#"{ "meta": { "version": 1 }, "lib_tree": { "column_width": 100 } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_sch", SCH_FILE)],
        probe: SCH_PROBE,
    },
    Case {
        name: "eeschema-v2-lib-tree-width-moves",
        file: "eeschema",
        text: r#"{ "meta": { "version": 2 }, "lib_tree": { "column_width": 200 } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_sch", SCH_FILE)],
        probe: SCH_PROBE,
    },
    Case {
        name: "eeschema-v0-without-bom-plugins",
        file: "eeschema",
        text: r#"{ "meta": { "version": 0 } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_sch", SCH_FILE)],
        probe: SCH_PROBE,
    },
    Case {
        name: "eeschema-v0-legacy-bom-plugins",
        file: "eeschema",
        text: r#"{ "meta": { "version": 0 }, "bom": { "plugins": "(plugins (plugin \"bom_a.py\" (cmd \"python a\") (opts \"nickname=Alpha\")) (plugin \"bom_b.xsl\" (opts \"nickname=Beta\")))" }, "lib_tree": { "column_width": 100 } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_sch", SCH_FILE)],
        probe: SCH_PROBE,
    },
    Case {
        name: "eeschema-v0-unreadable-bom-plugins",
        file: "eeschema",
        text: r#"{ "meta": { "version": 0 }, "bom": { "plugins": "(plugins (plugin \"bom_a.py\" (bogus 1)))" }, "lib_tree": { "column_width": 100 } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_sch", SCH_FILE)],
        probe: SCH_PROBE,
    },
    Case {
        name: "eeschema-v3-bom-and-netlist-plugins-normalised",
        file: "eeschema",
        text: r#"{ "meta": { "version": 3 }, "bom": { "plugins": [ { "name": "x", "path": "x.py" }, { "name": "no-path" }, { "path": "no-name.py", "command": "run" }, 5 ] }, "netlist": { "plugins": [ { "name": "n", "path": "n.xsl" }, { "path": "p" } ] } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_sch", SCH_FILE)],
        probe: SCH_PROBE,
    },
    Case {
        name: "eeschema-v3-empty-bom-plugins-take-the-default",
        file: "eeschema",
        text: r#"{ "meta": { "version": 3 }, "bom": { "plugins": [] }, "netlist": { "plugins": [] } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_sch", SCH_FILE)],
        probe: SCH_PROBE,
    },
    Case {
        name: "pcbnew-v0-chain",
        file: "pcbnew",
        text: r#"{ "meta": { "version": 0 }, "pcb_display": { "rotation_angle": 450 }, "editing": { "auto_fill_zones": true }, "lib_tree": { "column_width": 100 } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_pcb", PCB_FILE)],
        probe: PCB_PROBE,
    },
    Case {
        name: "symbol-editor-v0-lib-tree-width",
        file: "symbol_editor",
        text: r#"{ "meta": { "version": 0 }, "lib_tree": { "column_width": 100 } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_sym", SYM_FILE)],
        probe: SYM_PROBE,
    },
    Case {
        name: "fpedit-v1-lib-tree-width",
        file: "fpedit",
        text: r#"{ "meta": { "version": 1 }, "lib_tree": { "column_width": 100 } }"#,
        extra_files: &[],
        work_files: &[("probe.pretty/F.kicad_mod", FP_FILE)],
        probe: FP_PROBE,
    },
    Case {
        name: "fpedit-v0-theme-with-footprints-variant",
        file: "fpedit",
        text: r#"{ "meta": { "version": 0 }, "appearance": { "color_theme": "user" } }"#,
        extra_files: &[("colors/user_footprints.json", r#"{ "meta": { "filename": "user_footprints", "version": 5 }, "name": "User (Footprints)" }"#)],
        work_files: &[("probe.pretty/F.kicad_mod", FP_FILE)],
        probe: FP_PROBE,
    },
    Case {
        name: "fpedit-v0-theme-without-footprints-variant",
        file: "fpedit",
        text: r#"{ "meta": { "version": 0 }, "appearance": { "color_theme": "user" } }"#,
        extra_files: &[],
        work_files: &[("probe.pretty/F.kicad_mod", FP_FILE)],
        probe: FP_PROBE,
    },
    Case {
        name: "fpedit-v2-layer-presets",
        file: "fpedit",
        text: r#"{ "meta": { "version": 2 }, "pcb_display": { "layer_presets": [ { "name": "One", "layers": [0, 31, 35], "renderLayers": [125, 130], "activeLayer": 31 } ] } }"#,
        extra_files: &[],
        work_files: &[("probe.pretty/F.kicad_mod", FP_FILE)],
        probe: FP_PROBE,
    },
    Case {
        name: "fpedit-v5-layer-preset-name-only",
        file: "fpedit",
        text: r#"{ "meta": { "version": 5 }, "pcb_display": { "layer_presets": [ { "name": "Bare" }, { "nameless": true } ] } }"#,
        extra_files: &[],
        work_files: &[("probe.pretty/F.kicad_mod", FP_FILE)],
        probe: FP_PROBE,
    },
    Case {
        name: "fpedit-v4-text-item-layers-named",
        file: "fpedit",
        text: r#"{ "meta": { "version": 4 }, "design_settings": { "default_footprint_text_items": [ ["REF**", true, 0], ["", true, 31] ] } }"#,
        extra_files: &[],
        work_files: &[("probe.pretty/F.kicad_mod", FP_FILE)],
        probe: FP_PROBE,
    },
    Case {
        name: "fpedit-v4-text-item-layer-invalid-resets",
        file: "fpedit",
        text: r#"{ "meta": { "version": 4 }, "design_settings": { "default_footprint_text_items": [ ["REF**", true, 0], ["", true, 1000] ] } }"#,
        extra_files: &[],
        work_files: &[("probe.pretty/F.kicad_mod", FP_FILE)],
        probe: FP_PROBE,
    },
    Case {
        name: "3d-viewer-v0-chain",
        file: "3d_viewer",
        text: r#"{ "meta": { "version": 0 }, "colors": { "background_top": { "r": 1.0 } }, "render": { "show_copper": false, "show_comments": false, "show_eco": true } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_pcb", PCB_FILE)],
        probe: RENDER_PROBE,
    },
    Case {
        name: "3d-viewer-v3-preset-color-names",
        file: "3d_viewer",
        text: r#"{ "meta": { "version": 3 }, "layer_presets": [ { "name": "One", "colors": [ { "layer": 469, "color": "rgb(1,2,3)" }, { "layer": 999, "color": "rgb(4,5,6)" } ], "layers": [469, 472, 1] } ] }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_pcb", PCB_FILE)],
        probe: RENDER_PROBE,
    },
    Case {
        name: "3d-viewer-v2-layer-visibility",
        file: "3d_viewer",
        text: r#"{ "meta": { "version": 2 }, "render": { "show_copper": false, "show_silkscreen": false, "show_soldermask": true, "show_comments": false, "show_eco": false } }"#,
        extra_files: &[],
        work_files: &[("probe.kicad_pcb", PCB_FILE)],
        probe: RENDER_PROBE,
    },
];

fn work_root() -> PathBuf {
    env::temp_dir().join("settings-migrate")
}

fn write_case(dir: &Path, case: &Case) {
    let settings_dir = dir.join(SETTINGS_VERSION_DIR);
    fs::create_dir_all(&settings_dir).expect("the case directory is creatable");
    fs::write(settings_dir.join(format!("{}.json", case.file)), case.text).expect("the case file is writable");
    for (relative, text) in case.work_files {
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().expect("a work file has a directory")).expect("the work directory is creatable");
        fs::write(path, text).expect("the work file is writable");
    }
    for (relative, text) in case.extra_files {
        let path = settings_dir.join(relative);
        fs::create_dir_all(path.parent().expect("an extra file has a directory")).expect("the extra directory is creatable");
        fs::write(path, text).expect("the extra file is writable");
    }
}

fn run_kicad(home: &Path, probe: &[&str]) -> bool {
    let dir = home.to_string_lossy().replace('\\', "/");
    let mut child = crate::kicad_cli::command()
        .args(probe.iter().map(|argument| argument.replace("{dir}", &dir)))
        .current_dir(home)
        .env("KICAD_CONFIG_HOME", home)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start the KiCad command line tool");
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if started.elapsed() < KICAD_CLI_TIMEOUT => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

fn kelvin_migrate<T: Params + Default>(make: &dyn Fn() -> JsonSettings<T>, dir: &Path, file: &str, before_save: &dyn Fn(&mut T)) -> Result<(), String> {
    let mut settings = make();
    let settings_dir = dir.join(SETTINGS_VERSION_DIR);
    match settings.load_from_file(Some(&settings_dir)) {
        Ok(()) | Err(SettingsError::MigrationFailed(_)) => {}
        Err(error) => return Err(error.to_string()),
    }
    before_save(&mut settings.values);
    settings.save_to_file(Some(&settings_dir), true);
    if settings_dir.join(format!("{file}.json")).is_file() { Ok(()) } else { Err("no file written".to_string()) }
}

fn leaves(value: &Value, path: &str, out: &mut BTreeMap<String, Value>) {
    match value {
        Value::Object(members) if !members.is_empty() => {
            for (key, member) in members {
                leaves(member, &format!("{path}/{key}"), out);
            }
        }
        _ => {
            out.insert(path.to_string(), value.clone());
        }
    }
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    json::parse(&text).map_err(|error| format!("{}: {error}", path.display()))
}

const RUN_TIME_VALUES: [&str; 1] = ["/system/working_dir"];

fn compare(case: &Case, expected: &Value, actual: &Value) -> Vec<String> {
    let (mut want, mut got) = (BTreeMap::new(), BTreeMap::new());
    leaves(expected, "", &mut want);
    leaves(actual, "", &mut got);
    for path in RUN_TIME_VALUES {
        want.remove(path);
        got.remove(path);
    }
    let mut differences = Vec::new();
    for (path, value) in &want {
        match got.get(path) {
            None => differences.push(format!("{}: {path} is {value} in KiCad and missing in Kelvin", case.name)),
            Some(other) if other != value => differences.push(format!("{}: {path} is {value} in KiCad and {other} in Kelvin", case.name)),
            Some(_) => {}
        }
    }
    for (path, value) in &got {
        if !want.contains_key(path) {
            differences.push(format!("{}: {path} is {value} in Kelvin and missing in KiCad", case.name));
        }
    }
    differences
}

pub fn compare_all(filter: Option<&str>) -> ExitCode {
    let root = work_root();
    let _ = fs::remove_dir_all(&root);
    let mut failed = 0;
    let mut ran = 0;
    let mut unloaded = 0;
    let mut open = 0;
    for case in CASES.iter().filter(|case| filter.is_none_or(|text| case.name.contains(text))) {
        ran += 1;
        let (kicad_dir, kelvin_dir) = (root.join(case.name).join("kicad"), root.join(case.name).join("kelvin"));
        write_case(&kicad_dir, case);
        write_case(&kelvin_dir, case);
        if !run_kicad(&kicad_dir, case.probe) {
            println!("FAIL {}: the KiCad command line tool did not finish", case.name);
            failed += 1;
            continue;
        }
        let migrated = match case.file {
            "kicad_common" => kelvin_migrate(&new_common_settings, &kelvin_dir, case.file, &CommonSettings::fill_session_values),
            "eeschema" => kelvin_migrate(&new_eeschema_settings, &kelvin_dir, case.file, &|_| {}),
            "pcbnew" => kelvin_migrate(&new_pcbnew_settings, &kelvin_dir, case.file, &|_| {}),
            "symbol_editor" => kelvin_migrate(&new_symbol_editor_settings, &kelvin_dir, case.file, &|_| {}),
            "fpedit" => kelvin_migrate(&new_footprint_editor_settings, &kelvin_dir, case.file, &|_| {}),
            "3d_viewer" => kelvin_migrate(&new_eda_3d_viewer_settings, &kelvin_dir, case.file, &|_| {}),
            other => Err(format!("no Kelvin settings class for {other}")),
        };
        if let Err(error) = migrated {
            println!("FAIL {}: Kelvin: {error}", case.name);
            failed += 1;
            continue;
        }
        let file = format!("{}.json", case.file);
        let (expected, actual) = match (read_json(&kicad_dir.join(SETTINGS_VERSION_DIR).join(&file)), read_json(&kelvin_dir.join(SETTINGS_VERSION_DIR).join(&file))) {
            (Ok(expected), Ok(actual)) => (expected, actual),
            (Err(error), _) | (_, Err(error)) => {
                println!("FAIL {}: {error}", case.name);
                failed += 1;
                continue;
            }
        };
        if json::parse(case.text).is_ok_and(|original| original == expected) {
            println!("UNLOADED {}: the KiCad command line tool did not touch the file with this command", case.name);
            unloaded += 1;
            continue;
        }
        let differences = compare(case, &expected, &actual);
        let open_row = OPEN_ROWS.iter().find(|(name, _)| *name == case.name).map(|(_, row)| *row);
        if differences.is_empty() {
            if let Some(row) = open_row {
                println!("FAIL {}: now equal; remove it from OPEN_ROWS and close the row \"{row}\"", case.name);
                failed += 1;
            } else {
                println!("same {}", case.name);
            }
        } else if let Some(row) = open_row {
            println!("OPEN {}: {} differences, tracked by the row \"{row}\"", case.name, differences.len());
            open += 1;
        } else {
            failed += 1;
            for line in differences {
                println!("DIFF {line}");
            }
        }
    }
    println!("settings-migrate: {ran} cases, {failed} differ, {open} open in rows, {unloaded} not loaded by the KiCad command");
    if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
