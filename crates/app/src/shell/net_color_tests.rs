use serde_json::json;

use super::dialog_tests::project_copy;
use super::keymap::Action;
use super::net_highlight_tests::unrouted;
use super::ratsnest::NetColorMode;

#[test]
fn the_net_colour_mode_cycles_and_the_ratsnest_of_a_net_with_a_colour_is_drawn_in_it_until_the_mode_is_off() {
    let Some(mut s) = unrouted() else { return };
    assert_eq!(s.appearance.net_color_mode, NetColorMode::Ratsnest);
    let colored = |s: &super::State| s.pcb.as_ref().unwrap().ratsnest_colors();
    assert!(colored(&s).is_empty(), "no net has a colour yet");

    let net = {
        let pcb = s.pcb.as_ref().unwrap();
        s.doc.nets.iter().find(|net| net.code > 0 && pcb.has_unconnected(net.code)).expect("an unrouted net").name.clone()
    };
    s.engine.as_mut().unwrap().project.as_mut().unwrap().file.set("net_settings.net_colors", json!({ net: "rgb(255, 0, 0)" }));
    s.refresh_net_colors();
    assert_eq!(colored(&s), [[1.0, 0.0, 0.0, 1.0]], "the lines of that net take its colour");
    let drawn = s.pcb.as_ref().unwrap().ratsnest_lines();

    s.run(Action::NetColorMode);
    assert_eq!(s.appearance.net_color_mode, NetColorMode::Off);
    assert!(colored(&s).is_empty(), "off: every line has the colour of the ratsnest layer");
    assert_eq!(s.pcb.as_ref().unwrap().ratsnest_lines(), drawn, "the colour changes no line");
    s.run(Action::NetColorMode);
    assert_eq!(s.appearance.net_color_mode, NetColorMode::All);
    assert_eq!(colored(&s), [[1.0, 0.0, 0.0, 1.0]]);
    s.run(Action::NetColorMode);
    assert_eq!(s.appearance.net_color_mode, NetColorMode::Ratsnest);
}

#[test]
fn the_net_colour_mode_is_kept_in_the_local_settings_of_the_project() {
    let Some((directory, mut s)) = project_copy("net-color-mode") else { return };
    s.appearance.net_color_mode = NetColorMode::Off;
    let layers = s.doc.layers.clone();
    let active = i32::from(s.doc.active_layer.0);
    super::layers_panel::save_local(s.engine.as_mut().unwrap(), &s.appearance, &layers, active).expect("the local settings are written");
    assert_eq!(super::layers_panel::Appearance::from_engine(s.engine.as_ref().unwrap()).net_color_mode, NetColorMode::Off);
    let _ = std::fs::remove_dir_all(directory);
}
