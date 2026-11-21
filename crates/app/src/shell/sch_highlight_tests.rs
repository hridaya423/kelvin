use std::path::Path;

use super::keymap::Action;
use super::sch_highlight::{clear, set_connection};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    Some(s)
}

fn highlighted(s: &State) -> (String, bool) {
    let sheets = s.sheets.as_ref().unwrap();
    (sheets.highlighted.clone(), sheets.bus_members)
}

#[test]
fn a_second_highlight_of_the_same_connection_toggles_the_bus_members_and_another_connection_resets_them() {
    let Some(mut s) = opened() else { return };
    set_connection(&mut s, "/PC-DATA-OUT".into());
    assert_eq!(highlighted(&s), ("/PC-DATA-OUT".into(), false));
    set_connection(&mut s, "/PC-DATA-OUT".into());
    assert_eq!(highlighted(&s), ("/PC-DATA-OUT".into(), true));
    set_connection(&mut s, "/PC-DATA-IN".into());
    assert_eq!(highlighted(&s), ("/PC-DATA-IN".into(), false));
}

#[test]
fn a_highlight_of_the_sheet_highlights_the_net_of_the_board_and_a_clear_removes_both() {
    let Some(mut s) = opened() else { return };
    let net = s.doc.nets.iter().find(|net| net.code > 0 && net.name.starts_with('/')).map(|net| (net.code, net.name.clone()));
    let Some((code, name)) = net else { return };
    set_connection(&mut s, name);
    assert_eq!(s.net, Some(code));
    s.run(Action::SchClearHighlight);
    assert_eq!((s.net, highlighted(&s).0), (None, String::new()));
}

#[test]
fn the_clear_action_and_a_miss_remove_the_highlight_and_escape_does_too() {
    let Some(mut s) = opened() else { return };
    set_connection(&mut s, "/PC-DATA-OUT".into());
    s.run(Action::SchClearHighlight);
    assert_eq!(highlighted(&s).0, "");
    set_connection(&mut s, "/PC-DATA-OUT".into());
    set_connection(&mut s, String::new());
    assert_eq!(highlighted(&s), (String::new(), false), "a point with no connection clears the highlight");
    set_connection(&mut s, "/PC-DATA-OUT".into());
    s.ui.eeschema.input_esc_clears_net_highlight = true;
    super::tools::cancel(&mut s);
    assert_eq!(highlighted(&s).0, "", "Escape clears the highlight when the setting is on");
    clear(&mut s);
}
