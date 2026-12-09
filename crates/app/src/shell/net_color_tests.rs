
use super::dialog_tests::project_copy;






#[test]
fn the_net_colour_picker_stores_the_colour_of_the_net_in_the_project_and_the_menu_clears_it() {
    use super::inspector::color::{Host, Picker};
    use super::layers_panel::nets::{NetPick, pick};
    use kelvin_engine::settings::color4d::Color4d;
    let (directory, mut s) = project_copy("net-color-picker");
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


