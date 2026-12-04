use std::collections::HashSet;
use std::path::Path;

use super::keymap::Action;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn wait_for_connectivity(s: &mut State) {
    let started = std::time::Instant::now();
    while s.connecting.is_some() {
        assert!(started.elapsed().as_secs() < 60, "the connectivity was not built in time");
        s.take_connected();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub(super) fn opened() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    wait_for_connectivity(&mut s);
    Some(s)
}

pub(super) fn unrouted() -> Option<State> {
    let mut s = opened()?;
    let ids: Vec<String> = s.engine.as_ref()?.design().board.as_ref()?.1.tracks.iter().map(|track| track.uuid().to_string()).collect();
    s.engine_call(kelvin_engine::core::Call { command: "item.delete".into(), args: serde_json::json!({ "ids": ids }) });
    wait_for_connectivity(&mut s);
    Some(s)
}

#[test]
fn the_net_highlight_toggles_between_the_last_two_nets_and_off_and_on_as_kicads_inspection_tool_does() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let codes: Vec<i32> = s.doc.nets.iter().map(|net| net.code).filter(|&code| code > 0).take(2).collect();
    let [a, b] = codes[..] else { panic!("the board has two nets") };
    s.set_net(Some(a));
    s.set_net(Some(b));
    assert_eq!((s.net, s.last_net), (Some(b), Some(a)));
    s.run(Action::ToggleLastNetHighlight);
    assert_eq!((s.net, s.last_net), (Some(a), Some(b)), "the last net comes back and the present one is kept");
    s.run(Action::ToggleLastNetHighlight);
    assert_eq!(s.net, Some(b));
    s.run(Action::ToggleNetHighlight);
    assert_eq!(s.net, None, "the highlight goes off");
    s.run(Action::ToggleNetHighlight);
    assert_eq!(s.net, Some(b), "and comes back on the same net");
    s.run(Action::ClearHighlight);
    assert_eq!((s.net, s.last_net, s.current_net), (None, None, None));
    s.run(Action::ToggleNetHighlight);
    assert_eq!(s.net, None, "a cleared highlight has no net to bring back");
    s.run(Action::ToggleLastNetHighlight);
    assert_eq!(s.net, None);
}

#[test]
fn highlight_net_takes_the_net_of_the_selected_item() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (pad, net) = {
        let (_, board) = s.engine.as_ref().unwrap().design().board.as_ref().unwrap();
        board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).find(|pad| pad.net > 0).map(|pad| (pad.uuid, pad.net)).expect("a pad has a net")
    };
    s.set_selection(HashSet::from([pad]));
    s.run(Action::HighlightNetSelection);
    assert_eq!(s.net, Some(net));
    assert_eq!(s.current_net, Some(net));
}

#[test]
fn highlight_net_lights_every_net_of_a_selection_of_several_nets() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let pads: Vec<(kelvin_engine::kiid::Kiid, i32)> = {
        let (_, board) = s.engine.as_ref().unwrap().design().board.as_ref().unwrap();
        let mut seen = HashSet::new();
        board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).filter(|pad| pad.net > 0 && seen.insert(pad.net)).take(2).map(|pad| (pad.uuid, pad.net)).collect()
    };
    let [(first, a), (second, b)] = pads[..] else { panic!("the board has two nets") };
    s.set_selection(HashSet::from([first, second]));
    s.run(Action::HighlightNetSelection);
    let (low, high) = (a.min(b), a.max(b));
    assert_eq!((s.net, s.also_nets.clone()), (Some(low), vec![high]), "the lowest net is the one of the toggles and the other is lit with it");
    let lit = |s: &State| s.pcb.as_ref().unwrap().highlighted_count();
    let both = lit(&s);
    s.set_selection(HashSet::from([first]));
    s.run(Action::HighlightNetSelection);
    assert!(s.also_nets.is_empty() && lit(&s) < both, "one net lights fewer items than two");
    s.run(Action::ToggleNetHighlight);
    assert_eq!(s.net, None);
}

#[test]
fn show_ratsnest_flips_the_setting_and_the_flags_of_the_items_and_keeps_the_ratsnest_layer_for_the_local_ratsnest() {
    use kelvin_engine::settings::layer_ids::LAYER_RATSNEST;
    let Some(mut s) = unrouted() else { return crate::test_skip::skipped() };
    assert!(s.ui.pcbnew.pcb_display_ratsnest_global);
    let lines = |s: &State| s.pcb.as_ref().unwrap().ratsnest_lines();
    let drawn = lines(&s);
    assert!(drawn > 0, "the board has unconnected items");
    s.run(Action::ShowRatsnest);
    assert!(!s.ui.pcbnew.pcb_display_ratsnest_global);
    assert!(!s.appearance.visible(LAYER_RATSNEST), "the objects list shows the ratsnest off");
    assert!(s.pcb.as_ref().unwrap().element_visible(LAYER_RATSNEST), "the layer stays on: the local ratsnest draws on it");
    assert_eq!(lines(&s), 0, "no item shows its ratsnest");
    s.run(Action::ShowRatsnest);
    assert!(s.ui.pcbnew.pcb_display_ratsnest_global);
    assert_eq!(lines(&s), drawn);
}

#[test]
fn the_ratsnest_mode_cycles_all_layers_visible_layers_none_and_the_local_tool_shows_one_footprint_with_the_global_ratsnest_off() {
    use super::ratsnest::Mode;
    let Some(mut s) = unrouted() else { return crate::test_skip::skipped() };
    s.ui.view = super::View::Board;
    let lines = |s: &State| s.pcb.as_ref().unwrap().ratsnest_lines();
    let all = lines(&s);
    s.run(Action::RatsnestMode);
    assert_eq!((s.ui.pcbnew.pcb_display_ratsnest_global, s.appearance.ratsnest_mode), (true, Mode::Visible));
    assert_eq!(lines(&s), all, "every copper layer is visible");
    s.run(Action::RatsnestMode);
    assert!(!s.ui.pcbnew.pcb_display_ratsnest_global);
    assert_eq!(lines(&s), 0);
    s.run(Action::RatsnestMode);
    assert_eq!((s.ui.pcbnew.pcb_display_ratsnest_global, s.appearance.ratsnest_mode), (true, Mode::All));

    s.run(Action::ShowRatsnest);
    assert_eq!(lines(&s), 0);
    s.run(Action::LocalRatsnest);
    assert!(super::tools::local_ratsnest_active(&s));
    let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().max_by_key(|footprint| footprint.pads.len()).unwrap().uuid;
    s.local_ratsnest_click(&[footprint]);
    let one = lines(&s);
    assert!(one > 0 && one < all, "only the lines that end at the footprint: {one} of {all}");
    s.local_ratsnest_click(&[footprint]);
    assert_eq!(lines(&s), 0, "a second click on the same footprint hides its ratsnest again");
    s.local_ratsnest_click(&[footprint]);
    s.local_ratsnest_click(&[]);
    assert_eq!(lines(&s), 0, "a click on nothing restores the state of the global ratsnest");
    s.local_ratsnest_click(&[footprint]);
    super::tools::cancel(&mut s);
    assert!(!super::tools::local_ratsnest_active(&s));
    assert_eq!(lines(&s), 0, "the end of the tool restores all");
}

#[test]
fn the_curved_ratsnest_draws_more_segments_and_hide_and_show_net_take_the_nets_of_the_selection() {
    let Some(mut s) = unrouted() else { return crate::test_skip::skipped() };
    s.ui.view = super::View::Board;
    let lines = |s: &State| s.pcb.as_ref().unwrap().ratsnest_lines();
    let straight = lines(&s);
    s.run(Action::RatsnestCurved);
    assert!(s.ui.pcbnew.pcb_display_ratsnest_curved);
    assert!(lines(&s) > straight);
    s.run(Action::RatsnestCurved);
    assert_eq!(lines(&s), straight);
    let pad = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().flat_map(|footprint| footprint.pads.iter()).find(|pad| pad.net > 0 && s.pcb.as_ref().unwrap().has_unconnected(pad.net)).map(|pad| (pad.uuid, pad.net));
    let Some((pad, net)) = pad else { return crate::test_skip::skipped() };
    s.set_selection([pad].into_iter().collect());
    s.run(Action::HideNetInRatsnest);
    let name = s.doc.nets.iter().find(|candidate| candidate.code == net).unwrap().name.clone();
    assert!(s.appearance.hidden_nets.contains(&name));
    assert!(lines(&s) < straight, "the net draws nothing");
    s.run(Action::ShowNetInRatsnest);
    assert!(!s.appearance.hidden_nets.contains(&name));
    assert_eq!(lines(&s), straight);
}
