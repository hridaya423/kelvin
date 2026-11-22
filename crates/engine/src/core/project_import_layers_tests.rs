use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::project::project_op;

fn reference(relative: &str) -> PathBuf {
    PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/qa/data").join(relative)
}

fn private_directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("kelvin-import-layers-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("the private folder is created");
    directory
}

fn layers_of(input: &PathBuf) -> Vec<Value> {
    let result = project_op("project.import_board_layers", &json!({ "input": input })).expect("the layers are listed");
    result["layers"].as_array().expect("the result lists the layers").clone()
}

#[test]
fn the_layer_dialog_lists_the_layers_of_an_altium_board_and_a_format_without_the_dialog_lists_none() {
    let altium = reference("pcbnew/plugins/altium/eDP_adapter_dvt1_source/eDP_adapter_dvt1.PcbDoc");
    let layers = layers_of(&altium);
    let top = layers.iter().find(|layer| layer["name"] == "Top Layer").expect("the top copper layer is listed");
    assert_eq!((top["auto"].as_str(), top["required"].as_bool()), (Some("F.Cu"), Some(true)));
    assert!(top["permitted"].as_array().expect("the permitted layers are listed").iter().any(|layer| layer == "User.9"));
    assert!(layers.iter().any(|layer| layer["required"] == false), "a mechanical layer need not be matched");

    let cadstar = reference("pcbnew/plugins/cadstar/route_offset/minimal_route_offset_curved_track.cpa");
    assert!(layers_of(&cadstar).iter().all(|layer| layer["required"] == true), "the CADSTAR importer requires every layer");

    let eagle = reference("pcbnew/plugins/eagle/issue18515_managed_lib.brd");
    assert!(layers_of(&eagle).is_empty());
}

#[test]
fn the_chosen_layer_mapping_decides_which_kicad_layer_takes_each_imported_layer_and_which_layers_are_dropped() {
    let directory = private_directory("chosen");
    let project = directory.join("target.kicad_pro");
    fs::write(&project, "{}\n").expect("the project is written");
    let altium = reference("pcbnew/plugins/altium/eDP_adapter_dvt1_source/eDP_adapter_dvt1.PcbDoc");
    let layers = layers_of(&altium);

    let mut chosen = serde_json::Map::new();
    for layer in &layers {
        chosen.insert(layer["name"].as_str().expect("a layer has a name").to_owned(), layer["auto"].clone());
    }
    let optional: Vec<String> = layers.iter().filter(|layer| layer["required"] == false && layer["auto"] != "").map(|layer| layer["name"].as_str().unwrap().to_owned()).collect();
    assert!(optional.len() >= 2, "{optional:?}");
    chosen.insert(optional[0].clone(), json!("User.9"));
    chosen.remove(&optional[1]);

    let run = |mapping: Option<Value>, keep: bool| {
        let mut args = json!({ "project": project, "input": altium, "keep_kicad_layer_names": keep });
        if let Some(mapping) = mapping {
            args["layer_mapping"] = mapping;
        }
        project_op("project.import_board", &args).expect("the board imports");
        fs::read_to_string(project.with_extension("kicad_pcb")).expect("the board is written")
    };
    let guessed = run(None, false);
    let mapped = run(Some(Value::Object(chosen.clone())), false);
    assert_ne!(guessed, mapped, "the mapping changes the board");
    assert!(mapped.contains("\"User.9\""), "the layer that takes the optional layer is enabled");
    let user_name = |text: &str| text.lines().any(|line| line.trim_start().starts_with("(") && line.contains("\"User.9\"") && line.contains(&format!("\"{}\"", optional[0])));
    assert!(user_name(&mapped), "{} names the layer User.9 in the layer list", optional[0]);

    let kept = run(Some(Value::Object(chosen)), true);
    assert!(!user_name(&kept), "the layer keeps its KiCad name");
    let refused = project_op("project.import_board", &json!({ "project": project, "input": altium, "layer_mapping": { "Top Layer": "No.Such" } })).expect_err("a layer name that KiCad does not know is refused");
    assert!(refused.to_string().contains("not a KiCad layer"), "{refused}");
    let _ = fs::remove_dir_all(&directory);
}
