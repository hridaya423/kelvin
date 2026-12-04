use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::super::{Call, Engine};
use crate::project::project_file::ProjectFile;
use crate::sch::items::BusAlias;

fn corpus(project: &str) -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var("KELVIN_KICAD_REF").unwrap_or_else(|_| "D:/kelvin/ref/kicad".into()));
    let dir = root.join("demos").join(project);
    dir.is_dir().then_some(dir)
}

fn open_copy(project: &str, name: &str) -> Option<(Engine, PathBuf, String)> {
    let source = corpus(project)?;
    let dir = std::env::temp_dir().join(format!("kelvin-setup-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut pro = None;
    for entry in std::fs::read_dir(&source).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            let target = dir.join(path.file_name().unwrap());
            std::fs::copy(&path, &target).unwrap();
            if path.extension().is_some_and(|e| e == "kicad_pro") {
                pro = Some(target);
            }
        }
    }
    let pro = pro.unwrap();
    let mut file = ProjectFile::parse(&std::fs::read_to_string(&pro).unwrap()).unwrap();
    file.apply_defaults(true, true);
    let text = file.write();
    std::fs::write(&pro, &text).unwrap();
    Some((Engine::open(&pro).unwrap(), pro, text))
}

fn apply(engine: &mut Engine, command: &str, args: Value) {
    engine.apply_batch(&[Call { command: command.to_string(), args }]).unwrap();
}

fn saved(engine: &mut Engine, pro: &Path) -> String {
    let written = engine.save().unwrap();
    assert!(written.iter().any(|path| path == pro), "{written:?}");
    std::fs::read_to_string(pro).unwrap()
}

fn replace_after(text: &str, anchor: &str, old: &str, new: &str) -> String {
    let start = text.find(anchor).unwrap_or_else(|| panic!("{anchor} is in the file"));
    let at = start + text[start..].find(old).unwrap_or_else(|| panic!("{old} follows {anchor}"));
    format!("{}{new}{}", &text[..at], &text[at + old.len()..])
}

fn saved_board(path: &std::path::Path) -> String {
    let text = std::fs::read_to_string(path).unwrap();
    let lines = text.replace("\r\n", "\n");
    assert_eq!(text, crate::richio::text_mode(&lines), "a saved board has the line ends that KiCad writes on this platform");
    lines
}

#[test]
fn constraints_write_the_rule_as_kicad_stores_it() {
    let Some((mut engine, pro, before)) = open_copy("pic_programmer", "constraints") else { return };
    apply(&mut engine, "constraints.set", json!({ "min_clearance": 200_000, "max_error": 1 }));
    let expected = replace_after(&before, "\"rules\": {", "\"max_error\": 0.01,", "\"max_error\": 0.001,");
    let expected = replace_after(&expected, "\"rules\": {", "\"min_clearance\": 0.0,", "\"min_clearance\": 0.2,");
    assert_eq!(saved(&mut engine, &pro), expected);
}

#[test]
fn constraints_refuse_kicad_ranges_with_kicad_messages() {
    let Some((mut engine, _, _)) = open_copy("pic_programmer", "ranges") else { return };
    let call = |args| Call { command: "constraints.set".to_string(), args };
    let error = engine.apply_batch(&[call(json!({ "min_through_hole_diameter": 10_000 }))]).unwrap_err();
    assert_eq!(error.error.to_string(), "Minimum drill size must be at least 0.0508 mm.");
    let error = engine.apply_batch(&[call(json!({ "min_clearance": 300_000_000 }))]).unwrap_err();
    assert_eq!(error.error.to_string(), "Minimum clearance must be less than 254 mm.");
}

#[test]
fn text_variables_replace_the_map() {
    let Some((mut engine, pro, before)) = open_copy("pic_programmer", "textvars") else { return };
    apply(&mut engine, "text_variables.set", json!({ "variables": { "REV": "B", "AUTHOR": "Kelvin" } }));
    let expected = before.replace("\"text_variables\": {}", "\"text_variables\": {\n    \"AUTHOR\": \"Kelvin\",\n    \"REV\": \"B\"\n  }");
    assert_eq!(saved(&mut engine, &pro), expected);
    let error = engine.apply_batch(&[Call { command: "text_variables.set".into(), args: json!({ "variables": { "": "x" } }) }]).unwrap_err();
    assert_eq!(error.error.to_string(), "Variable name cannot be empty.");
}

#[test]
fn a_net_class_is_assigned_to_patterns_and_bus_members_once() {
    let Some((mut engine, _, _)) = open_copy("pic_programmer", "assignclass") else { return };
    apply(&mut engine, "net_classes.set", json!({ "classes": [{ "name": "Default" }, { "name": "Power" }], "patterns": [] }));
    apply(&mut engine, "netclass.assign", json!({ "patterns": ["VCC", "D[0..1]", "VCC"], "netclass": "Power" }));
    let patterns = || engine.project.as_ref().unwrap().file.net_settings().netclass_patterns.iter().map(|p| format!("{}={}", p.pattern, p.netclass)).collect::<Vec<_>>();
    assert_eq!(patterns(), ["VCC=Power", "D0=Power", "D1=Power"]);
    let error = engine.apply_batch(&[Call { command: "netclass.assign".into(), args: json!({ "patterns": ["X"], "netclass": "Nope" }) }]).unwrap_err();
    assert!(error.error.to_string().contains("Nope"));
}

#[test]
fn footprint_equivalence_files_replace_the_project_list() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "equfiles") else { return };
    apply(&mut engine, "footprint.set_equivalence_files", json!({ "files": ["a.equ", "${KIPRJMOD}/b.equ"] }));
    assert_eq!(engine.project.as_ref().unwrap().file.equivalence_files(), ["a.equ", "${KIPRJMOD}/b.equ"]);
    assert!(saved(&mut engine, &pro).contains("\"equivalence_files\""));
    apply(&mut engine, "footprint.set_equivalence_files", json!({ "files": [] }));
    assert!(engine.project.as_ref().unwrap().file.equivalence_files().is_empty());
}

#[test]
fn predefined_sizes_sort_and_lead_with_the_net_class_entry() {
    let Some((mut engine, pro, before)) = open_copy("pic_programmer", "sizes") else { return };
    let page = engine.query("setup", &json!({ "page": "predefined_sizes" })).unwrap();
    assert_eq!(page["track_widths"], json!([400_000, 500_000]));
    apply(&mut engine, "predefined_sizes.set", json!({ "track_widths": [500_000, 300_000, 400_000], "via_dimensions": page["via_dimensions"] }));
    let expected = before.replace("      \"track_widths\": [\n        0.5,\n        0.4,\n        0.5\n      ],", "      \"track_widths\": [\n        0.0,\n        0.3,\n        0.4,\n        0.5\n      ],");
    let text = saved(&mut engine, &pro);
    let via = text.find("\"via_dimensions\"").unwrap();
    assert_eq!(text[..via], expected[..via]);
    let call = |args| Call { command: "predefined_sizes.set".to_string(), args };
    let error = engine.apply_batch(&[call(json!({ "via_dimensions": [{ "diameter": 600_000, "drill": 600_000 }] }))]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `via_dimensions[0]`: Via hole size must be smaller than via diameter");
    let error = engine.apply_batch(&[call(json!({ "diff_pair_dimensions": [{ "width": 200_000 }] }))]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `diff_pair_dimensions[0]`: No differential pair gap defined.");
}

#[test]
fn net_classes_round_trip_and_a_new_class_loses_what_the_grid_lacks() {
    let Some((mut engine, pro, before)) = open_copy("pic_programmer", "netclasses") else { return };
    let mut page = engine.query("setup", &json!({ "page": "net_classes" })).unwrap();
    assert_eq!(page["classes"][0]["name"], "POWER");
    assert_eq!(page["classes"][1]["name"], "Default");
    assert_eq!(page["classes"][0]["wire_width"], 6 * 25_400);
    page["classes"][0]["clearance"] = json!(300_000);
    apply(&mut engine, "net_classes.set", page.clone());
    let power = before.find("\"name\": \"POWER\"").unwrap();
    let start = before[..power].rfind('{').unwrap();
    let class = &before[start..];
    let class = &class[..class.find('}').unwrap()];
    let edited = class.replace("\"clearance\": 0.28,", "\"clearance\": 0.3,").replace("        \"diff_pair_via_gap\": 0.25,\n", "");
    let expected = before.replacen(class, &edited, 1);
    assert_eq!(saved(&mut engine, &pro), expected);

    page["classes"][0]["name"] = json!("default");
    let error = engine.apply_batch(&[Call { command: "net_classes.set".into(), args: page }]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `classes[1].name`: Netclass name already in use.");
}

#[test]
fn net_class_patterns_expand_buses() {
    let Some((mut engine, _, _)) = open_copy("pic_programmer", "buses") else { return };
    let mut page = engine.query("setup", &json!({ "page": "net_classes" })).unwrap();
    page["patterns"] = json!([{ "pattern": "D[0..2]", "netclass": "POWER" }, { "pattern": "D1", "netclass": "POWER" }]);
    apply(&mut engine, "net_classes.set", page);
    let read = engine.query("setup", &json!({ "page": "net_classes" })).unwrap();
    let patterns: Vec<&str> = read["patterns"].as_array().unwrap().iter().map(|p| p["pattern"].as_str().unwrap()).collect();
    assert_eq!(patterns, ["D0", "D1", "D2"]);
}

#[test]
fn severities_rebuild_the_map_from_the_rules_kicad_knows_and_undo_restores_the_file() {
    let Some((mut engine, pro, before)) = open_copy("pic_programmer", "severities") else { return };
    apply(&mut engine, "drc_severities.set", json!({ "severities": { "lib_footprint_issues": "ignore" } }));
    apply(&mut engine, "erc_severities.set", json!({ "severities": { "pin_to_pin": "ignore" } }));
    let rows = engine.query("setup", &json!({ "page": "schematic_severities" })).unwrap();
    assert_eq!(rows["rules"].as_array().unwrap().last().unwrap()["severity"], "ignore");
    let mut text: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    let mut old: Value = serde_json::from_str(&before).unwrap();
    let drc = text["board"]["design_settings"]["rule_severities"].take();
    let erc = text["erc"]["rule_severities"].take();
    old["board"]["design_settings"]["rule_severities"].take();
    old["erc"]["rule_severities"].take();
    assert_eq!(text, old);
    let keys = |page: &str| -> Vec<String> {
        let mut keys: Vec<String> = engine.query("setup", &json!({ "page": page })).unwrap()["rules"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap().to_string()).collect();
        keys.sort();
        keys
    };
    assert_eq!(drc.as_object().unwrap().keys().cloned().collect::<Vec<_>>(), keys("board_severities"));
    assert_eq!(erc.as_object().unwrap().keys().cloned().collect::<Vec<_>>(), keys("schematic_severities"));
    assert_eq!((drc["lib_footprint_issues"].as_str(), erc["pin_to_pin"].as_str()), (Some("ignore"), Some("ignore")));
    assert_eq!(drc["track_dangling"], "warning");
    engine.undo().unwrap();
    let undone = engine.undo().unwrap();
    assert_eq!(undone.diff.modified.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["board.design_settings.rule_severities"]);
    assert_eq!(saved(&mut engine, &pro), before);
}

fn design_settings(text: &str) -> Value {
    serde_json::from_str::<Value>(text).unwrap()["board"]["design_settings"].clone()
}

#[test]
fn teardrops_and_tuning_patterns_write_whole_lists_as_kicad_does() {
    let Some((mut engine, pro, before)) = open_copy("pic_programmer", "teardrops") else { return };
    apply(&mut engine, "teardrops.set", json!({ "round": { "max_length": 1_500_000, "length_ratio": 0.4 }, "track": { "curved_edges": true } }));
    apply(&mut engine, "tuning_patterns.set", json!({ "diff_pair": { "corner_style": "chamfer", "spacing": 800_000 } }));
    let mut expected = design_settings(&before);
    for target in 0..3 {
        expected["teardrop_parameters"][target]["td_enabled"] = json!(false);
    }
    expected["teardrop_parameters"][0]["td_maxlen"] = json!(1.5);
    expected["teardrop_parameters"][0]["td_length_ratio"] = json!(0.4);
    expected["teardrop_parameters"][2]["td_curve_segcount"] = json!(1);
    expected["tuning_pattern_settings"]["diff_pair_defaults"]["corner_style"] = json!(0);
    expected["tuning_pattern_settings"]["diff_pair_defaults"]["spacing"] = json!(0.8);
    assert_eq!(design_settings(&saved(&mut engine, &pro)), expected);
    let page = engine.query("setup", &json!({ "page": "teardrops" })).unwrap();
    assert_eq!((page["round"]["max_length"].as_i64(), page["track"].get("prefer_zone_connection")), (Some(1_500_000), None));
}

#[test]
fn mask_and_paste_change_the_board_setup_and_the_project_and_undo_restores_both() {
    let Some((mut engine, pro, before)) = open_copy("pic_programmer", "maskpaste") else { return };
    let pcb = pro.with_extension("kicad_pcb");
    let board_before = std::fs::read_to_string(&pcb).unwrap();
    apply(&mut engine, "mask_paste.set", json!({ "solder_mask_min_width": 100_000, "solder_mask_to_copper_clearance": 50_000 }));
    let applied = engine.undo().unwrap();
    let mut ids: Vec<String> = applied.diff.modified.iter().map(|change| change.id.clone()).collect();
    ids.sort();
    assert_eq!(ids, ["board.design_settings.rules", "setup"]);
    engine.redo().unwrap();
    let written = engine.save().unwrap();
    assert!(written.contains(&pcb) && written.contains(&pro), "{written:?}");
    let board = saved_board(&pcb);
    assert_eq!(board, board_before.replacen("(pad_to_mask_clearance 0)\n", "(pad_to_mask_clearance 0)\n\t\t(solder_mask_min_width 0.1)\n", 1));
    let mut expected = design_settings(&before);
    expected["rules"]["solder_mask_to_copper_clearance"] = json!(0.05);
    assert_eq!(design_settings(&std::fs::read_to_string(&pro).unwrap()), expected);
    engine.undo().unwrap();
    engine.save().unwrap();
    assert_eq!((saved_board(&pcb), std::fs::read_to_string(&pro).unwrap()), (board_before, before));
}

#[test]
fn component_classes_name_repeated_conditions_and_refuse_a_rule_that_does_not_compile() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "classes") else { return };
    let assignment = json!({
        "component_class": "Power",
        "match_all": false,
        "conditions": [{ "type": "REFERENCE", "primary": "U1" }, { "type": "REFERENCE", "primary": "U2" }, { "type": "SIDE", "primary": "Front" }],
    });
    apply(&mut engine, "component_classes.set", json!({ "assignments": [assignment] }));
    let written: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    assert_eq!(
        written["component_class_settings"]["assignments"],
        json!([{
            "component_class": "Power",
            "conditions": { "REFERENCE": { "primary": "U1" }, "REFERENCE-1": { "primary": "U2" }, "SIDE": { "primary": "Front" } },
            "conditions_operator": "ANY",
        }])
    );
    let bad = json!({ "assignments": [{ "component_class": "X", "conditions": [{ "type": "CUSTOM", "primary": "A.Reference ==" }] }] });
    let error = engine.apply_batch(&[Call { command: "component_classes.set".into(), args: bad }]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `assignments[0]`: Error with conditions for component class assignment X");
}

#[test]
fn custom_rules_change_the_rules_text_that_the_save_writes() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "rules") else { return };
    let dru = pro.with_extension("kicad_dru");
    let page = || json!({ "page": "custom_rules" });
    assert_eq!(engine.query("setup", &page()).unwrap(), json!({ "text": "(version 1)\n", "exists": false }));
    let text = "(version 1)\n(rule \"wide\" (condition \"A.NetClass == 'POWER'\") (constraint track_width (min 0.4mm)))\n";
    let applied = engine.apply_batch(&[Call { command: "custom_rules.set".into(), args: json!({ "text": text }) }]).unwrap();
    assert_eq!(applied.diff.modified.iter().map(|c| (c.document.as_str(), c.id.as_str())).collect::<Vec<_>>(), [("pic_programmer.kicad_dru", "rules")]);
    assert_eq!(engine.query("setup", &page()).unwrap()["text"], text);
    assert!(engine.drc_rules_modified() && !dru.exists());
    engine.undo().unwrap();
    assert_eq!(engine.query("setup", &page()).unwrap()["exists"], false);
    engine.redo().unwrap();
    engine.save().unwrap();
    assert_eq!(std::fs::read_to_string(&dru).unwrap(), text);
    let checked = engine.query("custom_rules.check", &json!({ "text": "(version 1)\n(rule \"x\" (constraint" })).unwrap();
    assert_eq!(checked["messages"].as_array().unwrap().last().unwrap()["severity"], "error");
    let clean = engine.query("custom_rules.check", &json!({ "text": text })).unwrap();
    assert_eq!(clean["messages"], json!([{ "severity": "info", "message": "No errors found." }]));
}

#[test]
fn custom_rules_read_lines_as_wx_text_file_gives_them() {
    let page = super::rules::custom_rules_page(Some("(version 1)\r\n(rule \u{201C}a\u{201D}\r(constraint clearance (min 1mm)))"));
    assert_eq!(page["text"], "(version 1)\n(rule \"a\"\n(constraint clearance (min 1mm)))\n");
}

#[test]
fn board_layers_rename_retype_enable_and_check_names_as_kicad_does() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "layers") else { return };
    let pcb = pro.with_extension("kicad_pcb");
    let before = std::fs::read_to_string(&pcb).unwrap();
    let page = engine.query("setup", &json!({ "page": "board_layers" })).unwrap();
    let rows = page["layers"].as_array().unwrap();
    assert_eq!(rows[0]["id"], "F.CrtYd");
    let user = rows.iter().find(|row| row["id"] == "Eco1.User").unwrap();
    assert_eq!(user["type"], Value::Null);
    let call = |layers: Value| Call { command: "board_layers.set".into(), args: json!({ "layers": layers }) };
    let error = engine.apply_batch(&[call(json!([{ "id": "B.Cu", "name": "top_layer" }]))]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `layers.B.Cu.name`: Layer name 'top_layer' already in use.");
    let error = engine.apply_batch(&[call(json!([{ "id": "F.Cu", "name": "top:1" }]))]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `layers.F.Cu.name`: *?\\/:\"<>|% are forbidden in layer names.");
    let error = engine.apply_batch(&[call(json!([{ "id": "In1.Cu", "enabled": true }]))]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `layers[0]`: Use the Physical Stackup page to change the number of copper layers.");
    apply(&mut engine, "board_layers.set", json!({ "layers": [{ "id": "B.Cu", "type": "power" }, { "id": "User.1", "enabled": true, "type": "front" }] }));
    let page = engine.query("setup", &json!({ "page": "board_layers" })).unwrap();
    let user = page["layers"].as_array().unwrap().iter().find(|row| row["id"] == "User.1").unwrap().clone();
    assert_eq!((user["enabled"].as_bool(), user["type"].as_str()), (Some(true), Some("front")));
    engine.save().unwrap();
    let after = saved_board(&pcb);
    assert!(after.contains("(2 \"B.Cu\" power \"bottom_layer\")"), "{}", &after[..after.find("(setup").unwrap()]);
    assert!(after.contains("(39 \"User.1\" front)"), "{}", &after[..after.find("(setup").unwrap()]);
    engine.undo().unwrap();
    engine.save().unwrap();
    assert_eq!(saved_board(&pcb), before);
}

#[test]
fn board_defaults_write_kicad_keys_and_refuse_with_every_message_of_a_row() {
    let Some((mut engine, pro, before)) = open_copy("pic_programmer", "defaults") else { return };
    apply(&mut engine, "board_defaults.set", json!({ "copper_line_width": 200_000, "dimension_precision": 3, "dimension_units_format": 2 }));
    let mut expected = design_settings(&before);
    expected["defaults"]["copper_line_width"] = json!(0.2);
    expected["defaults"]["dimension_precision"] = json!(3);
    expected["defaults"]["dimensions"]["units_format"] = json!(2);
    assert_eq!(design_settings(&saved(&mut engine, &pro)), expected);
    let call = Call { command: "board_defaults.set".to_string(), args: json!({ "silk_line_width": 1_000, "silk_text_size_h": 500 }) };
    let error = engine.apply_batch(&[call]).unwrap_err();
    assert_eq!(
        error.error.to_string(),
        "Silk Layers: Incorrect line width.
It must be between 0.005 mm and 100 mm

Silk Layers: Text size is incorrect.
Size must be between 0.001 mm and 250 mm"
    );
}

#[test]
fn the_default_zone_properties_are_written_in_the_defaults_and_reach_the_next_zone() {
    let Some((mut engine, pro, before)) = open_copy("pic_programmer", "zone-defaults") else { return };
    let page = engine.query("setup", &json!({ "page": "board_defaults" })).unwrap();
    assert_eq!((page["zone_min_clearance"].as_i64(), page["zone_pad_connection"].as_i64(), page["zone_remove_islands"].as_i64()), (Some(508_000), Some(1), Some(0)));
    apply(&mut engine, "board_defaults.set", json!({ "zone_min_clearance": 300_000, "zone_pad_connection": 2, "zone_hatch_orientation": 45.0, "zone_fill_mode": 1 }));
    let mut expected = design_settings(&before);
    expected["defaults"]["zones"]["min_clearance"] = json!(0.3);
    expected["defaults"]["zones"]["pad_connection"] = json!(2);
    expected["defaults"]["zones"]["hatch_orientation"] = json!(45.0);
    expected["defaults"]["zones"]["fill_mode"] = json!(1);
    assert_eq!(design_settings(&saved(&mut engine, &pro)), expected);
    let square = json!([[0, 0], [5_000_000, 0], [5_000_000, 5_000_000], [0, 5_000_000]]);
    apply(&mut engine, "board.add_zone", json!({ "layer": "F.Cu", "points": square }));
    let zone = engine.design().pcb().zones.last().unwrap().clone();
    assert_eq!((zone.clearance, zone.fill_mode, zone.hatch_orientation), (300_000, crate::pcb::zone::ZoneFillMode::HatchPattern, 45.0));
    let refused = Call { command: "board_defaults.set".to_string(), args: json!({ "zone_min_thickness": 1_000 }) };
    assert!(engine.apply_batch(&[refused]).is_err(), "a minimum width below 0.025 mm is refused");
}

fn stackup_item<'a>(page: &'a Value, key: &str, value: Value) -> &'a Value {
    page["items"].as_array().unwrap().iter().find(|item| item[key] == value).unwrap_or_else(|| panic!("{key} {value}"))
}

#[test]
fn board_stackup_adds_a_sublayer_and_sums_the_board_thickness() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "stackup") else { return };
    let sublayers = json!([
        { "thickness": 1_510_000 },
        { "material": "PTFE", "thickness": 100_000, "epsilon_r": 2.1, "loss_tangent": 0.0002, "color": "PTFE natural" },
    ]);
    apply(&mut engine, "board_stackup.set", json!({ "impedance_controlled": true, "items": [{ "dielectric_id": 1, "sublayers": sublayers }] }));
    engine.save().unwrap();
    let pcb = saved_board(&pro.with_extension("kicad_pcb"));
    assert!(pcb.contains("(general
		(thickness 1.7)") && pcb.contains("(dielectric_constraints yes)"), "{}", &pcb[..400]);
    let page = Engine::open(&pro).unwrap().query("setup", &json!({ "page": "board_stackup" })).unwrap();
    let dielectric = stackup_item(&page, "dielectric_id", json!(1));
    assert_eq!(dielectric["sublayers"][1]["material"], "PTFE");
    assert_eq!((dielectric["sublayers"][1]["thickness"].as_i64(), dielectric["sublayers"].as_array().unwrap().len()), (Some(100_000), 2));
    let call = Call { command: "board_stackup.set".to_string(), args: json!({ "items": [{ "layer": "F.Mask", "sublayers": [{ "thickness": -1, "epsilon_r": -1.0 }] }] }) };
    let error = engine.apply_batch(&[call]).unwrap_err();
    assert_eq!(error.error.to_string(), "Incorrect value for Epsilon R (Epsilon R must be positive or null if not used)
A layer thickness is < 0. Fix it");
}

#[test]
fn board_stackup_changes_the_copper_layer_count() {
    let Some((mut engine, _, _)) = open_copy("pic_programmer", "copper") else { return };
    apply(&mut engine, "board_stackup.set", json!({ "copper_layers": 4 }));
    let layers = engine.query("setup", &json!({ "page": "board_layers" })).unwrap();
    let ids: Vec<&str> = layers["layers"].as_array().unwrap().iter().filter_map(|l| l["id"].as_str()).filter(|id| id.ends_with(".Cu")).collect();
    assert_eq!(ids, ["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"]);
    let page = engine.query("setup", &json!({ "page": "board_stackup" })).unwrap();
    assert_eq!((page["copper_layers"].as_i64(), stackup_item(&page, "dielectric_id", json!(3))["enabled"].as_bool()), (Some(4), Some(true)));
    apply(&mut engine, "board_stackup.set", json!({ "copper_layers": 2 }));
    let page = engine.query("setup", &json!({ "page": "board_stackup" })).unwrap();
    assert_eq!((page["copper_layers"].as_i64(), stackup_item(&page, "dielectric_id", json!(2))["enabled"].as_bool()), (Some(2), Some(false)));
}

#[test]
fn board_finish_writes_the_stackup_keywords() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "finish") else { return };
    apply(&mut engine, "board_finish.set", json!({ "finish": "ENIG", "edge_connector": "bevelled", "edge_plating": true }));
    engine.save().unwrap();
    let pcb = saved_board(&pro.with_extension("kicad_pcb"));
    let finish = "			(copper_finish \"ENIG\")
			(dielectric_constraints no)
			(edge_connector bevelled)
			(edge_plating yes)
";
    assert!(pcb.contains(finish), "{}", &pcb[pcb.find("(copper_finish").unwrap()..][..200]);
    let page = engine.query("setup", &json!({ "page": "board_finish" })).unwrap();
    assert_eq!(page, json!({ "finish": "ENIG", "edge_connector": "bevelled", "edge_plating": true }));
}

#[test]
fn zone_hatch_offsets_write_zone_defaults_for_the_layers_with_an_offset() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "hatch") else { return };
    let page = engine.query("setup", &json!({ "page": "zone_hatch_offsets" })).unwrap();
    assert_eq!(page, json!({ "layers": [{ "layer": "F.Cu", "name": "top_layer", "offset": null }, { "layer": "B.Cu", "name": "bottom_layer", "offset": null }] }));
    apply(&mut engine, "zone_hatch_offsets.set", page);
    engine.save().unwrap();
    let pcb = saved_board(&pro.with_extension("kicad_pcb"));
    assert!(pcb.contains("(zone_defaults)"), "the page applied as read gives every copper layer an entry, so KiCad writes an empty zone_defaults");
    apply(&mut engine, "zone_hatch_offsets.set", json!({ "layers": [{ "layer": "B.Cu", "offset": [100_000, -250_000] }] }));
    engine.save().unwrap();
    let pcb = saved_board(&pro.with_extension("kicad_pcb"));
    let start = pcb.find("(zone_defaults").expect("the board has zone_defaults");
    let section = &pcb[start..start + pcb[start..].find("(pcbplotparams").unwrap()];
    assert!(section.contains("(layer \"B.Cu\")") && section.contains("0.1 -0.25") && !section.contains("F.Cu"), "{section}");
}

#[test]
fn plot_settings_change_the_board_plot_options_and_undo_restores_them() {
    let Some((mut engine, pro, pro_before)) = open_copy("pic_programmer", "plotsettings") else { return };
    let pcb = pro.with_extension("kicad_pcb");
    let before = std::fs::read_to_string(&pcb).unwrap();
    let args = json!({
        "use_x2_format": false,
        "output_directory": "gerbers\\out",
        "layers_to_include_on_all_layers": ["Edge.Cuts", "F.Fab"],
        "layers": ["F.Cu", "B.Cu"],
        "dnp": "hide",
    });
    apply(&mut engine, "plot_settings.set", args.clone());
    let again = engine.apply_batch(&[Call { command: "plot_settings.set".to_string(), args }]).unwrap();
    assert!(again.diff.is_empty(), "the same settings again change nothing");
    engine.save().unwrap();
    let written = saved_board(&pcb);
    for line in [
        "(usegerberattributes no)",
        "(outputdirectory \"gerbers/out\")",
        "(plot_on_all_layers_selection 0x00000000_00000000_00000008_02000000)",
        "(hidednponfab yes)",
    ] {
        assert!(written.contains(line), "{line}");
    }
    let project: Value = serde_json::from_str(&std::fs::read_to_string(&pro).unwrap()).unwrap();
    assert_eq!(project["pcbnew"]["last_paths"]["plot"], "gerbers/out", "the dialog also keeps the last plot path in the project");
    let error = engine.apply_batch(&[Call { command: "plot_settings.set".to_string(), args: json!({ "layers": ["Nowhere"] }) }]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `layers`: `Nowhere` is not a layer name");
    engine.undo().unwrap();
    engine.save().unwrap();
    assert_eq!((saved_board(&pcb), std::fs::read_to_string(&pro).unwrap()), (before, pro_before));
}

#[test]
fn every_page_written_back_unchanged_keeps_the_bytes() {
    let pages = [
        ("text_variables", "text_variables.set"),
        ("net_classes", "net_classes.set"),
        ("constraints", "constraints.set"),
        ("predefined_sizes", "predefined_sizes.set"),
        ("teardrops", "teardrops.set"),
        ("tuning_patterns", "tuning_patterns.set"),
        ("mask_paste", "mask_paste.set"),
        ("board_formatting", "board_formatting.set"),
        ("component_classes", "component_classes.set"),
        ("board_defaults", "board_defaults.set"),
        ("board_stackup", "board_stackup.set"),
        ("board_finish", "board_finish.set"),
        ("schematic_formatting", "schematic_formatting.set"),
        ("schematic_annotation", "schematic_annotation.set"),
        ("field_name_templates", "field_name_templates.set"),
        ("pin_map", "pin_map.set"),
        ("bus_aliases", "bus_aliases.set"),
        ("bom_presets", "bom_presets.set"),
    ];
    for project in ["pic_programmer", "video", "complex_hierarchy"] {
        let Some((mut engine, pro, before)) = open_copy(project, &format!("unchanged-{project}")) else { return };
        for (page, command) in pages {
            let args = engine.query("setup", &json!({ "page": page })).unwrap();
            apply(&mut engine, command, args);
        }
        let written = engine.save().unwrap();
        let screen = |path: &PathBuf| path.extension().is_some_and(|extension| extension == "kicad_sch");
        assert!(
            written.iter().all(|path| path == &pro || screen(path)),
            "{project}: only the project file is written, and the screens of a schematic in an older format: {written:?}"
        );
        let after = std::fs::read_to_string(&pro).unwrap();
        let mut expected: Value = serde_json::from_str(&before).unwrap();
        let sizes = &mut expected["board"]["design_settings"];
        let lead = |list: &mut Value, zero: Value| match list.as_array_mut() {
            Some(entries) if !entries.is_empty() => entries[0] = zero,
            _ => *list = json!([zero]),
        };
        lead(&mut sizes["track_widths"], json!(0.0));
        lead(&mut sizes["via_dimensions"], json!({ "diameter": 0.0, "drill": 0.0 }));
        lead(&mut sizes["diff_pair_dimensions"], json!({ "gap": 0.0, "via_gap": 0.0, "width": 0.0 }));
        for target in sizes["teardrop_parameters"].as_array_mut().into_iter().flatten() {
            target.as_object_mut().unwrap().entry("td_enabled").or_insert(json!(false));
        }
        for class in expected["net_settings"]["classes"].as_array_mut().into_iter().flatten().filter(|class| class["name"] != "Default") {
            class.as_object_mut().unwrap().remove("diff_pair_via_gap");
        }
        if expected.get("component_class_settings").is_none() {
            expected["component_class_settings"] = json!({ "assignments": [], "meta": { "version": 0 }, "sheet_component_classes": { "enabled": false } });
        }
        if expected == serde_json::from_str::<Value>(&before).unwrap() {
            let first = before.lines().zip(after.lines()).position(|(a, b)| a != b);
            assert!(after == before, "{project}: first different line {first:?}: {:?}", first.map(|i| (before.lines().nth(i), after.lines().nth(i))));
        } else {
            assert_eq!(serde_json::from_str::<Value>(&after).unwrap(), expected, "{project}: only KiCad's own normalisations change");
        }
    }
}

#[test]
fn tuning_profiles_write_the_project_and_rename_the_profile_of_a_net_class() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "tuning") else { return };
    let page = engine.query("setup", &json!({ "page": "tuning_profiles" })).unwrap();
    assert_eq!(page, json!({ "layers": [{ "layer": "F.Cu", "name": "top_layer" }, { "layer": "B.Cu", "name": "bottom_layer" }], "profiles": [] }));
    let track = json!({ "signal_layer": "F.Cu", "top_reference_layer": null, "bottom_reference_layer": "B.Cu", "width": 200_000, "diff_pair_gap": 150_000, "delay": 6_000 });
    let via = json!({ "signal_layer_from": "B.Cu", "signal_layer_to": "F.Cu", "via_layer_from": "F.Cu", "via_layer_to": "B.Cu", "delay": 2_000 });
    let profile = |name: &str| {
        json!({ "name": name, "type": "differential", "target_impedance": 90.0, "enable_time_domain_tuning": true, "via_prop_delay": 7_000, "tracks": [track], "via_overrides": [via] })
    };
    apply(&mut engine, "tuning_profiles.set", json!({ "profiles": [profile("USB")] }));
    let mut classes = engine.query("setup", &json!({ "page": "net_classes" })).unwrap();
    assert_eq!(classes["classes"][0]["name"], "POWER");
    classes["classes"][0]["tuning_profile"] = json!("USB");
    apply(&mut engine, "net_classes.set", classes);
    apply(&mut engine, "tuning_profiles.set", json!({ "profiles": [profile("USB 2")], "renames": { "USB": "USB 2" } }));
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    assert_eq!(
        file["tuning_profiles"]["tuning_profiles_impedance_geometric"],
        json!([{
            "profile_name": "USB 2", "type": 1, "target_impedance": 90.0, "enable_time_domain_tuning": true, "via_prop_delay": 7_000,
            "layer_entries": [{ "signal_layer": "F.Cu", "top_reference_layer": "UNDEFINED", "bottom_reference_layer": "B.Cu", "width": 200_000, "diff_pair_gap": 150_000, "delay": 6_000 }],
            "via_overrides": [{ "signal_layer_from": "F.Cu", "signal_layer_to": "B.Cu", "via_layer_from": "F.Cu", "via_layer_to": "B.Cu", "delay": 2_000 }],
        }])
    );
    let power = file["net_settings"]["classes"].as_array().unwrap().iter().find(|class| class["name"] == "POWER").unwrap();
    assert_eq!(power["tuning_profile"], "USB 2");
    let page = engine.query("setup", &json!({ "page": "tuning_profiles" })).unwrap();
    assert_eq!(page["profiles"][0]["tracks"][0], track);
    let refused = |engine: &mut Engine, profiles: Value| {
        engine.apply_batch(&[Call { command: "tuning_profiles.set".to_string(), args: json!({ "profiles": profiles }) }]).unwrap_err().error.to_string()
    };
    assert_eq!(refused(&mut engine, json!([profile("")])), "Tuning profile must have a name");
    assert_eq!(refused(&mut engine, json!([profile("A"), profile("A")])), "Tuning profile name already in use");
    let mut twice = profile("A");
    twice["tracks"] = json!([track, track]);
    assert_eq!(refused(&mut engine, json!([twice])), "Duplicated signal layer configuration in tuning profile");
}

#[test]
fn tuning_profile_calculation_follows_the_stackup() {
    let Some((engine, _, _)) = open_copy("video", "tuning-calc") else { return };
    let calculate = |args: Value| engine.query("tuning_profile.calculate", &args);
    let stripline = calculate(json!({ "target_impedance": 50.0, "signal_layer": "In1.Cu", "top_reference_layer": "F.Cu", "bottom_reference_layer": "In2.Cu", "solve": "width" })).unwrap();
    let delay = 4.5f64.sqrt() * (1.0e10 / 2.99e8) / 10.0 * 1e6;
    assert!((stripline["delay"].as_f64().unwrap() - delay).abs() <= 1.0, "{stripline}");
    let width = stripline["width"].as_i64().unwrap();
    assert!((200_000..500_000).contains(&width), "{stripline}");
    let microstrip = calculate(json!({ "target_impedance": 50.0, "signal_layer": "F.Cu", "bottom_reference_layer": "In1.Cu", "solve": "width" })).unwrap();
    let analysed = calculate(json!({ "target_impedance": 50.0, "signal_layer": "F.Cu", "bottom_reference_layer": "In1.Cu", "width": microstrip["width"], "solve": "delay" })).unwrap();
    assert_eq!(analysed.as_object().unwrap().keys().collect::<Vec<_>>(), ["delay"]);
    let (synthesised, analysed) = (microstrip["delay"].as_f64().unwrap(), analysed["delay"].as_f64().unwrap());
    assert!(synthesised < delay && (synthesised - analysed).abs() / synthesised < 1e-3, "{microstrip} {analysed}");
    let message = |args: Value| calculate(args).unwrap_err().to_string();
    assert_eq!(message(json!({ "target_impedance": 0.0, "signal_layer": "F.Cu", "solve": "width" })), "Error: Target impedance must be greater than 0");
    assert_eq!(message(json!({ "target_impedance": 50.0, "signal_layer": "F.Cu", "solve": "width" })), "Error: Reference layer not found in stackup");
    assert_eq!(
        message(json!({ "target_impedance": 50.0, "signal_layer": "In1.Cu", "top_reference_layer": "In2.Cu", "bottom_reference_layer": "B.Cu", "solve": "width" })),
        "Error: Top reference layer must be above signal layer in board stackup"
    );
    assert_eq!(
        message(json!({ "type": "differential", "target_impedance": 90.0, "signal_layer": "F.Cu", "bottom_reference_layer": "In1.Cu", "solve": "width" })),
        "Error: Diff pair gap must be greater than 0 to calculate width"
    );
    let pair = calculate(json!({ "type": "differential", "target_impedance": 90.0, "signal_layer": "F.Cu", "bottom_reference_layer": "In1.Cu", "diff_pair_gap": 150_000, "solve": "width" })).unwrap();
    assert!(pair["width"].as_i64().unwrap() > 0 && pair["delay"].as_i64().unwrap() > 0, "{pair}");
}

#[test]
fn schematic_formatting_writes_the_drawing_keys_and_the_design_reads_them() {
    let Some((mut engine, pro, _)) = open_copy("complex_hierarchy", "sch-formatting") else { return };
    let page = engine.query("setup", &json!({ "page": "schematic_formatting" })).unwrap();
    assert_eq!((page["connection_grid_size"].clone(), page["default_text_size"].clone(), page["junction_size_choice"].clone()), (json!(12_700), json!(12_700), json!(3)));
    assert_eq!(page["operating_point_overlay_v_range"], "~V");
    apply(
        &mut engine,
        "schematic_formatting.set",
        json!({ "default_text_size": 15_240, "intersheets_ref_show": true, "operating_point_overlay_v_range": "mV", "text_offset_ratio": 0.2 }),
    );
    assert_eq!(engine.design().drawing.default_text_size, 15_240);
    assert!(engine.design().drawing.intersheets_ref_show);
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    let drawing = &file["schematic"]["drawing"];
    assert_eq!(
        (drawing["default_text_size"].clone(), drawing["intersheets_ref_show"].clone(), drawing["operating_point_overlay_v_range"].clone(), drawing["text_offset_ratio"].clone()),
        (json!(60.0), json!(true), json!("mV"), json!(0.2))
    );
    engine.undo().unwrap();
    assert_eq!(engine.design().drawing.default_text_size, 12_700);
    let call = Call { command: "schematic_formatting.set".to_string(), args: json!({ "connection_grid_size": 2_540 }) };
    assert_eq!(engine.apply_batch(&[call]).unwrap_err().error.to_string(), "Connection grid must be at least 25 mils.");
}

#[test]
fn schematic_annotation_writes_the_unit_notation_pair_and_undo_restores_the_design() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "sch-annotation") else { return };
    let page = engine.query("setup", &json!({ "page": "schematic_annotation" })).unwrap();
    assert_eq!(page, json!({ "unit_notation": 0, "sort_order": 0, "method": 0, "start_number": 0, "reuse_designators": true }));
    apply(&mut engine, "schematic_annotation.set", json!({ "unit_notation": 5, "method": 1, "reuse_designators": false }));
    assert_eq!((engine.design().annotation.subpart_first_id, engine.design().annotation.subpart_id_separator), (u32::from(b'1'), u32::from(b'-')));
    assert!(!engine.design().refdes_tracker.reuse_ref_des);
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    let schematic = &file["schematic"];
    assert_eq!(
        (schematic["subpart_first_id"].clone(), schematic["subpart_id_separator"].clone(), schematic["annotation"]["method"].clone(), schematic["reuse_designators"].clone()),
        (json!(49), json!(45), json!(1), json!(false))
    );
    engine.undo().unwrap();
    assert_eq!(engine.design().annotation.subpart_first_id, u32::from(b'A'));
    assert!(engine.design().refdes_tracker.reuse_ref_des);
}

#[test]
fn field_name_templates_drop_mandatory_and_empty_names_and_a_repeat_replaces_the_first() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "field-names") else { return };
    let templates = json!([
        { "name": "MPN", "visible": false, "url": false },
        { "name": "value", "visible": true, "url": false },
        { "name": "", "visible": true, "url": true },
        { "name": "Datasheet2", "visible": false, "url": true },
        { "name": "MPN", "visible": true, "url": false },
    ]);
    apply(&mut engine, "field_name_templates.set", json!({ "templates": templates }));
    assert_eq!(engine.design().drawing.template_field_names, vec![("MPN".to_string(), true), ("Datasheet2".to_string(), false)]);
    let page = engine.query("setup", &json!({ "page": "field_name_templates" })).unwrap();
    assert_eq!(page["templates"][1], json!({ "name": "Datasheet2", "visible": false, "url": true }));
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    assert_eq!(file["schematic"]["drawing"]["field_names"], page["templates"]);
    engine.undo().unwrap();
    assert!(engine.design().drawing.template_field_names.is_empty());
}

#[test]
fn pin_map_writes_both_cells_of_a_pair_and_refuses_a_map_of_the_wrong_shape() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "pin-map") else { return };
    let mut page = engine.query("setup", &json!({ "page": "pin_map" })).unwrap();
    assert_eq!(page["pin_map"][1][1], 2, "output to output is an error in KiCad's default map");
    page["pin_map"][0][1] = json!(1);
    page["pin_map"][1][0] = json!(1);
    apply(&mut engine, "pin_map.set", page.clone());
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    assert_eq!(file["erc"]["pin_map"], page["pin_map"]);
    assert_eq!(engine.query("setup", &json!({ "page": "pin_map" })).unwrap(), page);
    let mut short = page.clone();
    short["pin_map"].as_array_mut().unwrap().pop();
    let error = engine.apply_batch(&[Call { command: "pin_map.set".into(), args: short }]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `pin_map`: the map is 12 rows of 12 levels from 0 to 3");
    engine.undo().unwrap();
    assert_eq!(engine.query("setup", &json!({ "page": "pin_map" })).unwrap()["pin_map"][0][1], 0);
}

#[test]
fn bus_aliases_split_member_words_keep_name_order_and_refuse_a_repeated_name() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "bus-aliases") else { return };
    let aliases = json!([
        { "name": "data", "members": ["D0 D1", "", "D2"] },
        { "name": "ADDR", "members": ["A0", "  A1 "] },
    ]);
    apply(&mut engine, "bus_aliases.set", json!({ "aliases": aliases }));
    let expected = json!({ "ADDR": ["A0", "A1"], "data": ["D0", "D1", "D2"] });
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    assert_eq!(file["schematic"]["bus_aliases"], expected);
    let data = BusAlias { name: "data".to_string(), members: vec!["D0".to_string(), "D1".to_string(), "D2".to_string()] };
    assert!(engine.design().schematic().bus_aliases.contains(&data));
    let page = engine.query("setup", &json!({ "page": "bus_aliases" })).unwrap();
    assert_eq!(page["aliases"][0]["name"], "ADDR");
    assert_eq!(page["aliases"][1], json!({ "name": "data", "members": ["D0", "D1", "D2"] }));
    let repeated = json!({ "aliases": [{ "name": "ADDR", "members": [] }, { "name": "ADDR", "members": ["A0"] }] });
    let error = engine.apply_batch(&[Call { command: "bus_aliases.set".into(), args: repeated }]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `aliases[1].name`: Alias name 'ADDR' already in use.");
    engine.undo().unwrap();
    assert!(engine.design().schematic().bus_aliases.is_empty());
}

#[test]
fn bom_presets_write_kicads_preset_form_and_keep_an_absent_list() {
    use crate::settings::bom_settings::{BomFmtPreset, BomPreset};
    use crate::settings::params::ParamValue;
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "bom-presets") else { return };
    let mut preset = BomPreset::grouped_by_value().to_json();
    preset["name"] = json!("Assembly");
    let mut format = BomFmtPreset::csv().to_json();
    format["name"] = json!("Supplier CSV");
    apply(&mut engine, "bom_presets.set", json!({ "bom_presets": [preset.clone()], "bom_fmt_presets": [format] }));
    apply(&mut engine, "bom_presets.set", json!({ "bom_fmt_presets": [] }));
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    assert_eq!(file["schematic"]["bom_presets"], json!([preset]));
    assert_eq!(file["schematic"]["bom_fmt_presets"], json!([]));
    let page = engine.query("setup", &json!({ "page": "bom_presets" })).unwrap();
    assert_eq!(page["bom_presets"][0]["name"], "Assembly");
    assert_eq!(page["bom_fmt_settings"]["name"], "CSV", "the format of the Export tab is CSV until one is set");
    assert_eq!(page["bom_export_filename"], "${PROJECTNAME}.csv");
    let tsv = BomFmtPreset::tsv().to_json();
    apply(&mut engine, "bom_presets.set", json!({ "bom_fmt_settings": tsv, "bom_export_filename": "out/bom.tsv" }));
    let page = engine.query("setup", &json!({ "page": "bom_presets" })).unwrap();
    assert_eq!((page["bom_fmt_settings"]["name"].as_str(), page["bom_export_filename"].as_str()), (Some("TSV"), Some("out/bom.tsv")));
    let error = engine.apply_batch(&[Call { command: "bom_presets.set".into(), args: json!({ "bom_presets": [{ "name": "Half" }] }) }]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `bom_presets`: the list holds presets in the form that the setup query returns");
}

#[test]
fn viewports_3d_write_kicads_matrix_keys_sorted_by_name_and_keep_the_first_of_a_name() {
    use crate::project::viewports_3d::{IDENTITY, Viewport3d, viewports_3d};
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "viewports-3d") else { return };
    assert!(viewports_3d(&engine.project.as_ref().unwrap().file).is_empty());
    let mut top = IDENTITY;
    top[3][2] = -80.5;
    let side = Viewport3d { name: "Side".into(), matrix: [[0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, -90.0, 1.0]] };
    let list = json!([side.to_json(), Viewport3d { name: "Above".into(), matrix: top }.to_json(), { "name": "Side", "xx": 7.0 }]);
    apply(&mut engine, "viewports_3d.set", json!({ "viewports": list }));
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    let written = file["board"]["3dviewports"].as_array().unwrap();
    assert_eq!(written.iter().map(|v| v["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Above", "Side"]);
    assert_eq!(written[1]["xz"], -1.0);
    assert_eq!(written[0]["wz"], -80.5);
    assert_eq!(written[0].as_object().unwrap().len(), 17);
    let read = viewports_3d(&engine.project.as_ref().unwrap().file);
    assert_eq!(read, vec![Viewport3d { name: "Above".into(), matrix: top }, side]);
    apply(&mut engine, "viewports_3d.set", json!({ "viewports": [{ "name": "Bare" }] }));
    assert_eq!(viewports_3d(&engine.project.as_ref().unwrap().file), vec![Viewport3d { name: "Bare".into(), matrix: IDENTITY }]);
    let error = engine.apply_batch(&[Call { command: "viewports_3d.set".into(), args: json!({ "viewports": [{ "xx": 1.0 }] }) }]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `viewports`: is a list of objects with a name and the elements of a view matrix");
    engine.undo().unwrap();
    assert_eq!(viewports_3d(&engine.project.as_ref().unwrap().file).len(), 2);
}

#[test]
fn a_net_colour_is_stored_as_a_css_string_in_the_net_settings_and_an_empty_colour_clears_it() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "net-color") else { return };
    apply(&mut engine, "net_color.set", json!({ "net": "GND", "color": "rgb(230, 60, 60)" }));
    apply(&mut engine, "net_color.set", json!({ "net": "VCC", "color": "#3c78f0" }));
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    assert_eq!(file["net_settings"]["net_colors"]["GND"], "rgb(230, 60, 60)");
    assert_eq!(file["net_settings"]["net_colors"]["VCC"], "rgb(60, 120, 240)");
    apply(&mut engine, "net_color.set", json!({ "net": "GND", "color": "" }));
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    assert!(file["net_settings"]["net_colors"].get("GND").is_none());
    assert_eq!(file["net_settings"]["net_colors"]["VCC"], "rgb(60, 120, 240)");
    apply(&mut engine, "net_color.set", json!({ "net": "VCC", "color": "rgba(0,0,0,0)" }));
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    assert!(file["net_settings"]["net_colors"].is_null() || file["net_settings"]["net_colors"].as_object().is_some_and(|colors| colors.is_empty()));
    let error = engine.apply_batch(&[Call { command: "net_color.set".into(), args: json!({ "net": "", "color": "red" }) }]).unwrap_err();
    assert_eq!(error.error.to_string(), "argument `net`: names a net");
}

#[test]
fn layer_presets_write_kicads_keys_sorted_by_name_drop_unknown_render_layers_and_keep_the_first_of_a_name() {
    use crate::project::project_file::LayerPreset;
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "layer-presets") else { return };
    assert!(engine.project.as_ref().unwrap().file.layer_presets().is_empty());
    let list = json!([
        { "name": "Zed", "activeLayer": -2, "flipBoard": true, "layers": [0, 31], "renderLayers": ["tracks", "no_such_layer"] },
        { "name": "Alpha", "activeLayer": 0, "flipBoard": false, "layers": [], "renderLayers": [] },
        { "name": "Zed", "activeLayer": 3, "flipBoard": false, "layers": [3], "renderLayers": [] }
    ]);
    apply(&mut engine, "layer_presets.set", json!({ "presets": list }));
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    let written = file["board"]["layer_presets"].as_array().unwrap();
    assert_eq!(written.iter().map(|v| v["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Alpha", "Zed"]);
    assert_eq!(written[1]["renderLayers"], json!(["tracks"]), "a name that KiCad has no visibility layer for is not written");
    assert_eq!(written[1]["layers"], json!([0, 31]));
    assert_eq!(written[1]["flipBoard"], true);
    assert_eq!(written[1].as_object().unwrap().keys().collect::<Vec<_>>(), ["activeLayer", "flipBoard", "layers", "name", "renderLayers"]);
    let read = engine.project.as_ref().unwrap().file.layer_presets();
    assert_eq!(read[1], LayerPreset { name: "Zed".into(), active_layer: -2, flip_board: true, layers: vec![0, 31], render_layers: vec!["tracks".into()] });
    let error = engine.apply_batch(&[Call { command: "layer_presets.set".into(), args: json!({ "presets": [{ "layers": 1 }] }) }]).unwrap_err();
    assert!(error.error.to_string().starts_with("argument `presets`: is a list of objects"));
    assert_eq!(engine.project.as_ref().unwrap().file.layer_presets().len(), 2);
}

#[test]
fn viewports_2d_write_kicads_rectangle_keys_sorted_by_name_and_keep_the_first_of_a_name() {
    let Some((mut engine, pro, _)) = open_copy("pic_programmer", "viewports-2d") else { return };
    assert!(engine.project.as_ref().unwrap().file.viewports_2d().is_empty());
    let list = json!([
        { "name": "Right", "x": 150000000.0, "y": 20000000.0, "w": 40000000.0, "h": 30000000.0 },
        { "name": "Left", "x": 1.0, "y": 2.0, "w": 3.0, "h": 4.0 },
        { "name": "Right", "x": 9.0, "y": 9.0, "w": 9.0, "h": 9.0 }
    ]);
    apply(&mut engine, "viewports_2d.set", json!({ "viewports": list }));
    let file: Value = serde_json::from_str(&saved(&mut engine, &pro)).unwrap();
    let written = file["board"]["viewports"].as_array().unwrap();
    assert_eq!(written.iter().map(|v| v["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Left", "Right"]);
    assert_eq!(written[1], json!({ "name": "Right", "x": 150000000.0, "y": 20000000.0, "w": 40000000.0, "h": 30000000.0 }));
    assert_eq!(written[1].as_object().unwrap().keys().collect::<Vec<_>>(), ["h", "name", "w", "x", "y"]);
    let error = engine.apply_batch(&[Call { command: "viewports_2d.set".into(), args: json!({ "viewports": [{ "x": 1.0 }] }) }]).unwrap_err();
    assert!(error.error.to_string().starts_with("argument `viewports`: is a list of objects"));
    assert_eq!(engine.project.as_ref().unwrap().file.viewports_2d().len(), 2);
}

#[test]
fn the_assign_netclass_query_proposes_the_pattern_of_the_selected_nets_and_lists_the_matches() {
    use crate::core::design::DocId;
    use crate::sch::screen::SchItem;
    let Some((mut engine, _, _)) = open_copy("pic_programmer", "assignquery") else { return };
    apply(&mut engine, "net_classes.set", json!({ "classes": [{ "name": "Default" }, { "name": "Power" }], "patterns": [] }));
    let label = {
        let design = engine.design();
        design
            .documents()
            .into_iter()
            .filter(|doc| matches!(doc, DocId::Screen(_)))
            .find_map(|doc| {
                design.screen(doc).items.iter().find_map(|item| match item {
                    SchItem::Label(label) => Some(label.uuid),
                    _ => None,
                })
            })
            .expect("the demo has a label")
    };
    let answer = engine.query("schematic.netclass_assignment", &json!({ "ids": [label.to_string()] })).unwrap();
    assert_eq!(answer["netclasses"], json!(["Default", "Power"]));
    let proposed = answer["pattern"].as_str().unwrap().to_string();
    assert!(!proposed.is_empty());
    assert!(answer["matching"].as_array().unwrap().iter().any(|net| net.as_str().unwrap().len() > 0));
    let none = engine.query("schematic.netclass_assignment", &json!({ "pattern": "no_such_net_*" })).unwrap();
    assert_eq!(none["matching"], json!([]));
    let wildcard = engine.query("schematic.netclass_assignment", &json!({ "pattern": "*" })).unwrap();
    assert!(wildcard["matching"].as_array().unwrap().len() >= 2);
}

#[test]
fn the_board_assign_netclass_query_proposes_the_pattern_of_the_selected_nets_and_refuses_unlabeled_ones() {
    use crate::pcb::track::BoardTrack;
    let Some((mut engine, _, _)) = open_copy("pic_programmer", "assignboard") else { return };
    apply(&mut engine, "net_classes.set", json!({ "classes": [{ "name": "Default" }, { "name": "Power" }], "patterns": [] }));
    let (named, auto) = {
        let board = engine.design().pcb();
        let track_on = |wanted: &dyn Fn(&str) -> bool| {
            board.tracks.iter().find_map(|track| match track {
                BoardTrack::Track(track) => usize::try_from(track.net).ok().filter(|&code| wanted(&board.nets[code])).map(|code| (track.uuid, board.nets[code].clone())),
                BoardTrack::Via(_) => None,
            })
        };
        (track_on(&|name| !name.is_empty() && !name.contains("Net-(")), track_on(&|name| name.starts_with("Net-(")))
    };
    let (track, name) = named.expect("the board has a track on a named net");
    let answer = engine.query("board.netclass_assignment", &json!({ "ids": [track.to_string()] })).unwrap();
    assert_eq!(answer["patterns"], json!([name]));
    assert_eq!(answer["pattern"], json!(name));
    assert_eq!(answer["netclasses"], json!(["Default", "Power"]));
    assert!(answer["matching"].as_array().unwrap().iter().any(|net| net == &json!(name)));
    assert!(answer["candidates"].as_array().unwrap().len() > 3);
    let wildcard = engine.query("board.netclass_assignment", &json!({ "pattern": "*" })).unwrap();
    assert!(wildcard["matching"].as_array().unwrap().len() > 3);
    if let Some((track, _)) = auto {
        let refused = engine.query("board.netclass_assignment", &json!({ "ids": [track.to_string()] }));
        assert!(refused.unwrap_err().to_string().contains("no items with labeled nets"));
    }
    apply(&mut engine, "netclass.assign", json!({ "patterns": [answer["pattern"]], "netclass": "Power" }));
    let patterns = engine.project.as_ref().unwrap().file.net_settings().netclass_patterns;
    assert!(patterns.iter().any(|known| known.pattern == name && known.netclass == "Power"), "{} patterns", patterns.len());
}

#[test]
fn board_stackup_report_lists_the_items_and_the_finish_as_export_to_clipboard_does() {
    let Some((mut engine, _, _)) = open_copy("pic_programmer", "report") else { return };
    apply(&mut engine, "board_finish.set", json!({ "finish": "ENIG", "edge_connector": "bevelled", "edge_plating": true }));
    let sublayers = json!([{ "thickness": 1_510_000, "locked": true }, { "material": "PTFE", "thickness": 100_000, "epsilon_r": 2.1, "loss_tangent": 0.0002, "color": "PTFE natural" }]);
    let report = engine.query("board_stackup.report", &json!({ "impedance_controlled": true, "items": [{ "dielectric_id": 1, "sublayers": sublayers }] })).unwrap();
    let text = report["report"].as_str().unwrap();
    let expected = [
        "layer \"F.Silkscreen\" type \"Top Silk Screen\" Color \"White\" Material \"Not specified\"",
        "layer \"F.Paste\" type \"Top Solder Paste\"",
        "layer \"F.Mask\" type \"Top Solder Mask\" Color \"Green\" Thickness 0.01 mm Material \"Not specified\" EpsilonR 3.3 LossTg 0",
        "layer \"top_layer\" type \"copper\" Thickness 0.035 mm",
        "layer \"Dielectric 1\" type \"core\"",
        "  sublayer \"1/2\" Color \"Not specified\" Thickness 1.51 mm Locked Material \"FR4\" EpsilonR 4.5 LossTg 0.02",
        "  sublayer \"2/2\" Thickness 0.1 mm Material \"PTFE\" EpsilonR 2.1 LossTg 0.0002",
    ];
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(&lines[..expected.len()], expected, "the items, in the order of the panel");
    assert_eq!(lines.last(), Some(&"Finish \"ENIG\" Option \"Impedance Controlled\" Option \"Plated edges\" EdgeConnector \"yes,bevelled\""));
    let in_mils = engine.query("board_stackup.report", &json!({ "units": "mils" })).unwrap();
    assert!(in_mils["report"].as_str().unwrap().contains("Thickness 1.37795 mils"), "the unit of the dialog: {}", in_mils["report"]);
}

#[test]
fn the_rule_syntax_check_expands_the_text_variables_of_the_board_as_the_panel_of_kicad_does() {
    let Some((engine, _, _)) = open_copy("pic_programmer", "rulesvars") else { return };
    let check = |text: &str| engine.query("custom_rules.check", &json!({ "text": text })).unwrap()["messages"].clone();
    assert_eq!(check("(version 1)
(rule ${PROJECTNAME} (constraint clearance (min 1mm)))
"), json!([{ "severity": "info", "message": "No errors found." }]), "the project name stands for the rule name");
    let unknown = check("(version 1)
(rule ${NOT_A_VARIABLE} (constraint clearance (min 1mm)))
");
    assert_eq!(unknown.as_array().unwrap().last().unwrap()["severity"], "error", "a variable that nothing resolves stays an error");
}
