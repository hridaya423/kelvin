use std::collections::HashSet;
use std::path::Path;

use super::keymap::Action;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

#[test]
fn the_net_highlight_toggles_between_the_last_two_nets_and_off_and_on_as_kicads_inspection_tool_does() {
    let Some(mut s) = opened() else { return };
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
    let Some(mut s) = opened() else { return };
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
fn show_ratsnest_flips_the_setting_and_the_visibility_of_the_ratsnest_layer_together() {
    use kelvin_engine::settings::layer_ids::LAYER_RATSNEST;
    let Some(mut s) = opened() else { return };
    assert!(s.ui.pcbnew.pcb_display_ratsnest_global);
    assert!(s.pcb.as_ref().unwrap().element_visible(LAYER_RATSNEST));
    s.run(Action::ShowRatsnest);
    assert!(!s.ui.pcbnew.pcb_display_ratsnest_global);
    assert!(!s.appearance.visible(LAYER_RATSNEST));
    assert!(!s.pcb.as_ref().unwrap().element_visible(LAYER_RATSNEST), "the board view hides the ratsnest");
    s.run(Action::ShowRatsnest);
    assert!(s.ui.pcbnew.pcb_display_ratsnest_global && s.pcb.as_ref().unwrap().element_visible(LAYER_RATSNEST));
}
