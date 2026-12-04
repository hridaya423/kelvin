use serde_json::json;

use super::dialog_tests::project_copy;
use super::keymap::Action;
use super::net_highlight_tests::unrouted;
use super::ratsnest::NetColorMode;

#[test]
fn the_net_colour_mode_cycles_and_the_ratsnest_of_a_net_with_a_colour_is_drawn_in_it_until_the_mode_is_off() {
    let Some(mut s) = unrouted() else { return crate::test_skip::skipped() };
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
    let Some((directory, mut s)) = project_copy("net-color-mode") else { return crate::test_skip::skipped() };
    s.appearance.net_color_mode = NetColorMode::Off;
    let layers = s.doc.layers.clone();
    let active = i32::from(s.doc.active_layer.0);
    super::layers_panel::save_local(s.engine.as_mut().unwrap(), &s.appearance, &layers, active).expect("the local settings are written");
    assert_eq!(super::layers_panel::Appearance::from_engine(s.engine.as_ref().unwrap()).net_color_mode, NetColorMode::Off);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn in_the_mode_all_the_copper_of_a_net_with_a_colour_is_drawn_in_it_and_the_other_modes_draw_the_layer_colour() {
    let Some((directory, mut s)) = project_copy("net-color-all-copper") else { return crate::test_skip::skipped() };
    s.set_view(super::View::Board);
    let name = {
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        let code = board.tracks.iter().find_map(|track| match track {
            kelvin_engine::pcb::track::BoardTrack::Track(t) if t.net > 0 => Some(t.net),
            _ => None,
        });
        let code = code.expect("the demo has a routed net");
        s.doc.nets.iter().find(|net| net.code == code).expect("the net is listed").name.clone()
    };
    s.engine.as_mut().unwrap().project.as_mut().unwrap().file.set("net_settings.net_colors", json!({ name: "rgb(255, 0, 0)" }));
    s.appearance.net_color_mode = NetColorMode::Ratsnest;
    s.refresh_net_colors();
    assert!(s.pcb.as_ref().unwrap().net_painted().is_empty(), "the mode ratsnest draws copper in the colour of its layer");
    s.appearance.net_color_mode = NetColorMode::All;
    s.refresh_net_colors();
    assert_eq!(s.pcb.as_ref().unwrap().net_painted(), [(1, [1.0, 0.0, 0.0])], "the copper of that net, and no other, takes the colour");
    s.appearance.net_color_mode = NetColorMode::Off;
    s.refresh_net_colors();
    assert!(s.pcb.as_ref().unwrap().net_painted().iter().all(|(_, color)| *color != [1.0, 0.0, 0.0]), "off: the layer colour again");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn while_a_net_is_highlighted_its_ratsnest_is_brighter_and_the_ratsnest_of_every_other_net_has_half_its_opacity() {
    let Some(mut s) = unrouted() else { return crate::test_skip::skipped() };
    let colored = |s: &super::State| s.pcb.as_ref().unwrap().ratsnest_colors();
    let (net, code) = {
        let pcb = s.pcb.as_ref().unwrap();
        let net = s.doc.nets.iter().find(|net| net.code > 0 && pcb.has_unconnected(net.code)).expect("an unrouted net");
        (net.name.clone(), net.code)
    };
    s.engine.as_mut().unwrap().project.as_mut().unwrap().file.set("net_settings.net_colors", json!({ net: "rgb(255, 0, 0)" }));
    s.refresh_net_colors();
    assert_eq!(colored(&s), [[1.0, 0.0, 0.0, 1.0]]);

    s.set_net(Some(code));
    let lit = colored(&s);
    let highlighted = match s.theme.c.appearance {
        crate::theme::Appearance::Cold => [1.0, 0.8, 0.8, 0.9],
        crate::theme::Appearance::Porcelain => [0.2, 0.0, 0.0, 0.9],
    };
    assert!(lit.contains(&highlighted), "the highlighted net: brighter by 0.8 on a dark board, darker by 0.8 on a light one, and the opacity 1 / 2 + 0.4: {lit:?}");
    let others = s.pcb.as_ref().unwrap().ratsnest_default_dimmed();
    assert_eq!(others.0, others.1 / 2.0, "the lines of the other nets draw with half the opacity of the ratsnest colour (a net without a colour: {others:?})");

    s.clear_highlight();
    assert_eq!(colored(&s), [[1.0, 0.0, 0.0, 1.0]], "the highlight ends: the colour of the net is back");

    assert_eq!(s.theme.c.appearance, crate::theme::Appearance::Porcelain);
    s.show_appearance_of_app(crate::theme::Appearance::Cold);
    s.set_net(Some(code));
    let lit = colored(&s);
    assert!(lit.contains(&[1.0, 0.8, 0.8, 0.9]), "on the dark board the highlighted net is brighter by 0.8: {lit:?}");
}

#[test]
fn in_the_mode_all_a_board_level_copper_shape_with_a_net_is_drawn_in_the_colour_of_that_net() {
    use kelvin_engine::core::Call;
    let Some((directory, mut s)) = project_copy("net-color-shape") else { return crate::test_skip::skipped() };
    s.set_view(super::View::Board);
    s.engine_call(Call { command: "board.delete_items".into(), args: json!({ "all": true }) });
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap();
    s.engine_call(Call { command: "board.add_line".into(), args: json!({ "layer": layer, "start": [0, 0], "end": [20_000_000, 0] }) });
    let line = std::mem::take(&mut s.last_added).into_iter().next().expect("the line is drawn");
    let net = s.doc.nets.iter().find(|net| net.code > 0).expect("the board lists nets").name.clone();
    s.engine.as_mut().unwrap().project.as_mut().unwrap().file.set("net_settings.net_colors", json!({ net.clone(): "rgb(255, 0, 0)" }));
    s.appearance.net_color_mode = NetColorMode::All;
    s.refresh_net_colors();
    assert!(s.pcb.as_ref().unwrap().net_painted().is_empty(), "a shape without a net takes the colour of its layer");
    s.engine_call(Call { command: "item.set".into(), args: json!({ "id": line.to_string(), "property": "Net", "value": net }) });
    s.refresh_net_colors();
    assert_eq!(s.pcb.as_ref().unwrap().net_painted().iter().map(|(_, color)| *color).collect::<Vec<_>>(), [[1.0, 0.0, 0.0]], "the copper line takes the colour of its net");
    s.appearance.net_color_mode = NetColorMode::Ratsnest;
    s.refresh_net_colors();
    assert!(s.pcb.as_ref().unwrap().net_painted().iter().all(|(_, color)| *color != [1.0, 0.0, 0.0]), "the other modes draw the layer colour");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn the_net_colour_picker_stores_the_colour_of_the_net_in_the_project_and_the_menu_clears_it() {
    use super::inspector::color::{Host, Picker};
    use super::layers_panel::nets::{NetPick, pick};
    use kelvin_engine::settings::color4d::Color4d;
    let Some((directory, mut s)) = project_copy("net-color-picker") else { return crate::test_skip::skipped() };
    s.set_view(super::View::Board);
    let (name, code) = s.doc.nets.iter().find(|net| net.code > 0 && !net.name.is_empty()).map(|net| (net.name.clone(), net.code)).expect("the board lists nets");
    let colors = |s: &super::State| s.engine.as_ref().unwrap().project.as_ref().unwrap().file.net_settings().net_colors;
    assert!(colors(&s).is_empty());

    s.press_net_color(code);
    assert!(matches!(s.ui.layer_picker.as_ref().map(|picker| picker.host), Some(Host::Net(open)) if open == code));
    s.ui.layer_picker = Some(Box::new(Picker::new(Color4d::from_string("rgb(230, 60, 60)"), Color4d::UNSPECIFIED, Host::Net(code))));
    s.apply_net_color();
    assert!(s.ui.layer_picker.is_none());
    assert_eq!(colors(&s).get(&name).map(String::as_str), Some("rgb(230, 60, 60)"));

    pick(&mut s, NetPick::ClearColor(code));
    assert!(colors(&s).is_empty(), "Clear Net Color removes the assignment");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(colors(&s).len(), 1, "the colour is one undo step");

    pick(&mut s, NetPick::HideOthers(code));
    assert!(!s.appearance.hidden_nets.contains(&name) && !s.appearance.hidden_nets.is_empty());
    pick(&mut s, NetPick::ShowAll);
    assert!(s.appearance.hidden_nets.is_empty());
    pick(&mut s, NetPick::Select(code));
    assert!(!s.selected.is_empty(), "Select Net Items selects the tracks of the net");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn the_net_display_options_set_the_net_colour_mode_and_the_ratsnest_display_as_kicads_radio_buttons_do() {
    use super::layers_panel::nets::{pick_net_colors, pick_ratsnest};
    use super::ratsnest::Mode;
    let Some((directory, mut s)) = project_copy("net-display-options") else { return crate::test_skip::skipped() };
    s.set_view(super::View::Board);
    pick_net_colors(&mut s, 0);
    assert_eq!(s.appearance.net_color_mode, NetColorMode::All);
    pick_net_colors(&mut s, 2);
    assert_eq!(s.appearance.net_color_mode, NetColorMode::Off);
    pick_net_colors(&mut s, 1);
    assert_eq!(s.appearance.net_color_mode, NetColorMode::Ratsnest);

    pick_ratsnest(&mut s, 1);
    assert!(s.ui.pcbnew.pcb_display_ratsnest_global);
    assert_eq!(s.appearance.ratsnest_mode, Mode::Visible);
    pick_ratsnest(&mut s, 2);
    assert!(!s.ui.pcbnew.pcb_display_ratsnest_global, "None hides the ratsnest and keeps the mode");
    assert_eq!(s.appearance.ratsnest_mode, Mode::Visible);
    pick_ratsnest(&mut s, 0);
    assert!(s.ui.pcbnew.pcb_display_ratsnest_global);
    assert_eq!(s.appearance.ratsnest_mode, Mode::All);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn the_colour_of_a_net_class_from_the_nets_tab_is_stored_in_the_class_and_colours_its_nets_without_a_colour_of_their_own() {
    use super::inspector::color::{Host, Picker};
    use super::layers_panel::nets::class_names;
    use kelvin_engine::settings::color4d::Color4d;
    let Some((directory, mut s)) = project_copy("net-class-color") else { return crate::test_skip::skipped() };
    s.set_view(super::View::Board);
    let at = class_names(&s).iter().position(|name| name == "Default").expect("the Default class is listed");
    s.press_class_color(at);
    assert!(matches!(s.ui.layer_picker.as_ref().map(|picker| picker.host), Some(Host::Class(open)) if open == at));
    s.ui.layer_picker = Some(Box::new(Picker::new(Color4d::from_string("rgb(60, 120, 240)"), Color4d::UNSPECIFIED, Host::Class(at))));
    s.apply_class_color();
    let stored = s.engine.as_ref().unwrap().project.as_ref().unwrap().file.net_settings().classes;
    let default = stored.iter().find(|class| class.name == "Default").expect("the Default class is stored");
    assert_eq!(default.pcb_color.as_deref(), Some("rgb(60, 120, 240)"));
    let reply = s.engine.as_ref().unwrap().query("board.net_colors", &json!({})).unwrap();
    assert!(reply["nets"].as_array().unwrap().iter().any(|net| net["source"] == "netclass"), "the nets of the class take its colour");
    let _ = std::fs::remove_dir_all(directory);
}
