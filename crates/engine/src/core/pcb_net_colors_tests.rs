use serde_json::json;

use super::pcb_tests::{board_with_project, footprint};

fn pad(id: &str, number: u32, x: i32, net: &str) -> String {
    format!("(pad \"{number}\" smd rect (at {x} 0) (size 1 1) (layers \"F.Cu\") (net \"{net}\") (uuid \"{id}\"))")
}

#[test]
fn a_net_takes_the_colour_of_the_project_and_else_the_pcb_colour_of_its_class_and_a_net_without_either_has_none() {
    let pads = format!(
        "{} {} {}",
        pad("dddddddd-0000-4000-8000-0000000000a1", 1, -5, "N1"),
        pad("dddddddd-0000-4000-8000-0000000000a2", 2, 5, "N2"),
        pad("dddddddd-0000-4000-8000-0000000000a3", 3, 12, "N3")
    );
    let mut engine = board_with_project("net-colors", &footprint(&pads));
    let file = &mut engine.project.as_mut().unwrap().file;
    file.set("net_settings.net_colors", json!({ "N1": "rgb(255, 0, 0)" }));
    file.set("net_settings.classes", json!([{ "name": "Default", "priority": 2147483647 }, { "name": "Fast", "priority": 0, "pcb_color": "rgb(0, 0, 255)" }]));
    file.set("net_settings.netclass_patterns", json!([{ "netclass": "Fast", "pattern": "N1" }, { "netclass": "Fast", "pattern": "N2" }]));
    let reply = engine.query("board.net_colors", &json!({})).unwrap();
    let nets = reply["nets"].as_array().unwrap();
    let find = |name: &str| nets.iter().find(|net| net["name"] == name);
    let n1 = find("N1").expect("N1 has a colour");
    assert_eq!((n1["source"].as_str(), n1["color"][0].as_f64(), n1["color"][2].as_f64()), (Some("net"), Some(1.0), Some(0.0)), "the colour of the net wins over its class");
    let n2 = find("N2").expect("N2 takes the colour of the class Fast");
    assert_eq!((n2["source"].as_str(), n2["color"][0].as_f64(), n2["color"][2].as_f64()), (Some("netclass"), Some(0.0), Some(1.0)));
    assert!(find("N3").is_none(), "a net in the Default class without a colour has none");
}

#[test]
fn the_items_without_a_net_take_the_pcb_colour_of_the_default_class() {
    let pads = pad("dddddddd-0000-4000-8000-0000000000b1", 1, -5, "N1");
    let mut engine = board_with_project("net-colors-default", &footprint(&pads));
    let file = &mut engine.project.as_mut().unwrap().file;
    file.set("net_settings.classes", json!([{ "name": "Default", "priority": 2147483647, "pcb_color": "rgb(0, 255, 0)" }]));
    let reply = engine.query("board.net_colors", &json!({})).unwrap();
    let nets = reply["nets"].as_array().unwrap();
    let none = nets.iter().find(|net| net["code"] == 0).expect("net 0 has the colour of the default class");
    assert_eq!((none["source"].as_str(), none["color"][1].as_f64()), (Some("netclass"), Some(1.0)));
    assert!(nets.iter().any(|net| net["name"] == "N1"), "a net of the default class takes it too");
}
