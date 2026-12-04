use std::path::Path;

use rune::TextEdit;
use serde_json::json;

use super::inspector::color::Channel;
use super::{State, open};
use crate::setup::Kind;

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn stackup_page() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.open_setup(Kind::Board);
    let dialog = s.setup.as_mut().unwrap();
    dialog.current = dialog.pages.iter().position(|page| page.title == "Physical Stackup").unwrap();
    Some(s)
}

#[test]
fn export_to_clipboard_builds_the_report_and_user_defined_opens_the_color_picker() {
    let Some(mut s) = stackup_page() else { return crate::test_skip::skipped() };
    let report = s.stackup_report().expect("the page builds its report");
    assert!(report.starts_with("layer \"F.Silkscreen\" type \"Top Silk Screen\""), "{report}");
    assert!(report.contains("layer \"Dielectric 1\" type \"core\"") && report.ends_with("\n"), "{report}");
    let page = s.engine.as_ref().unwrap().query("setup", &json!({ "page": "board_stackup" })).unwrap();
    let dielectric = page["items"].as_array().unwrap().iter().position(|item| item["type"] == "dielectric").unwrap();
    s.press_stackup_user_color(dielectric, 0, "#808080D4", "#808080D4");
    let picker = s.ui.layer_picker.as_mut().expect("the picker opens");
    *picker.field(Channel::Hex) = TextEdit::new("#336699");
    picker.edited(Channel::Hex);
    s.apply_stackup_color();
    assert!(s.ui.layer_picker.is_none());
    let report = s.stackup_report().unwrap();
    assert!(report.contains("layer \"Dielectric 1\" type \"core\"\n  sublayer \"1/1\" Color \"#336699"), "the chosen color reaches the stackup: {report}");
}
