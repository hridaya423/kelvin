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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    set_connection(&mut s, "/PC-DATA-OUT".into());
    assert_eq!(highlighted(&s), ("/PC-DATA-OUT".into(), false));
    set_connection(&mut s, "/PC-DATA-OUT".into());
    assert_eq!(highlighted(&s), ("/PC-DATA-OUT".into(), true));
    set_connection(&mut s, "/PC-DATA-IN".into());
    assert_eq!(highlighted(&s), ("/PC-DATA-IN".into(), false));
}

#[test]
fn a_highlight_of_the_sheet_highlights_the_net_of_the_board_and_a_clear_removes_both() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let net = s.doc.nets.iter().find(|net| net.code > 0 && net.name.starts_with('/')).map(|net| (net.code, net.name.clone()));
    let Some((code, name)) = net else { return crate::test_skip::skipped() };
    set_connection(&mut s, name);
    assert_eq!(s.net, Some(code));
    s.run(Action::SchClearHighlight);
    assert_eq!((s.net, highlighted(&s).0), (None, String::new()));
}

#[test]
fn the_board_follows_a_schematic_highlight_only_while_auto_highlight_of_the_board_is_on_and_a_clear_always_reaches_it() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let net = s.doc.nets.iter().find(|net| net.code > 0 && net.name.starts_with('/')).map(|net| (net.code, net.name.clone()));
    let Some((code, name)) = net else { return crate::test_skip::skipped() };
    s.ui.pcbnew.base.params.cross_probing_auto_highlight = false;
    set_connection(&mut s, name.clone());
    assert_eq!((s.net, highlighted(&s).0), (None, name.clone()), "the sheet highlights, the board does not");
    s.ui.pcbnew.base.params.cross_probing_auto_highlight = true;
    set_connection(&mut s, name.clone());
    assert_eq!(s.net, Some(code));
    s.ui.pcbnew.base.params.cross_probing_auto_highlight = false;
    set_connection(&mut s, String::new());
    assert_eq!(s.net, None, "the clear mail is not gated");
}

#[test]
fn the_clear_action_and_a_miss_remove_the_highlight_and_escape_does_too() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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

fn first_item_at(s: &State, net: &str) -> Option<[i64; 2]> {
    let current = s.sheets.as_ref()?.current;
    let reply = s.engine.as_ref()?.query("schematic.net_navigator", &serde_json::json!({ "net": net })).ok()?;
    reply["nets"][0]["sheets"].as_array()?.iter().flat_map(|node| node["items"].as_array().into_iter().flatten()).find(|item| item["sheet"].as_u64() == Some(current as u64)).map(|item| [item["at"][0].as_i64().unwrap(), item["at"][1].as_i64().unwrap()])
}

#[test]
fn the_highlight_tool_stays_active_after_a_click_and_each_click_picks_the_connection_under_it_until_escape() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    s.run(Action::SchHighlightNets);
    assert!(super::tools::highlighting_nets(&s));
    assert!(super::tools::status(&s).is_some_and(|hint| hint.contains("highlight its net")));
    s.canvases[super::SHEET].set_viewport([800.0, 600.0]);
    let at = first_item_at(&s, "/PC-DATA-OUT").expect("the net has an item on the current sheet");
    s.canvases[super::SHEET].jump_to(([at[0] as f64, at[1] as f64], 1e-3));
    super::sch_highlight::highlight_net_at(&mut s, [400.0, 300.0]);
    assert_eq!(highlighted(&s).0, "/PC-DATA-OUT");
    assert!(super::tools::highlighting_nets(&s), "the picker stays for the next click");
    s.canvases[super::SHEET].jump_to(([-9.0e9, -9.0e9], 1e-5));
    super::sch_highlight::highlight_net_at(&mut s, [400.0, 300.0]);
    assert_eq!(highlighted(&s).0, "", "a click on nothing clears the highlight");
    super::tools::cancel(&mut s);
    assert!(!super::tools::highlighting_nets(&s), "Escape ends the picker");
}

#[test]
fn the_highlight_tool_starts_only_in_the_schematic_editor() {
    let mut s = State::blank();
    s.ui.view = View::Board;
    s.run(Action::SchHighlightNets);
    assert!(!super::tools::highlighting_nets(&s));
}
