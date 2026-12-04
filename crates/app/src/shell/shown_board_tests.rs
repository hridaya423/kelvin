use std::path::Path;
use std::sync::Arc;

use kelvin_engine::core::Call;
use serde_json::json;

use super::keymap::Action;
use super::{BOARD, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board(in_background: bool) -> Option<State> {
    if !Path::new(PIC).is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    connect(&mut s);
    if in_background {
        s.waker = Some(Arc::new(|| {}));
        s.first_frame = true;
    }
    Some(s)
}

fn connect(s: &mut State) {
    while s.connecting.is_some() {
        s.take_connected();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

type Drawn = ((Vec<u64>, usize, usize), Vec<String>, Vec<u8>);

fn settled(s: &mut State) -> Drawn {
    s.finish_board_rebuild();
    connect(s);
    let scene = &mut s.canvases[BOARD].scene;
    let pcb = s.pcb.as_mut().unwrap();
    let drawn = pcb.drawn_digest(scene);
    (drawn, pcb.ratsnest_drawn(scene), s.doc.layers.iter().map(|row| row.opacity).collect())
}

#[test]
fn a_selection_and_a_net_highlight_made_while_the_rebuild_runs_draw_the_content_of_a_rebuild_on_the_frame() {
    let (Some(mut shown), Some(mut background)) = (board(false), board(true)) else { return crate::test_skip::skipped() };
    let pcb = shown.engine.as_ref().unwrap().design().pcb();
    let mut by_pads: Vec<_> = pcb.footprints.iter().collect();
    by_pads.sort_by_key(|f| std::cmp::Reverse(f.pads.len()));
    let (moved, picked) = (by_pads[0].uuid, by_pads[1].uuid);
    let net = by_pads[1].pads.iter().map(|pad| pad.net).find(|&net| net > 0).unwrap();
    let edits = [
        Call { command: "item.move".into(), args: json!({ "ids": [moved.to_string()], "dx": 1_270_000, "dy": -635_000 }) },
        Call { command: "board_item.rotate".into(), args: json!({ "ids": [moved.to_string()] }) },
    ];
    for (k, call) in edits.into_iter().enumerate() {
        for s in [&mut shown, &mut background] {
            s.set_selection([moved].into());
            s.engine_apply(call.clone()).unwrap();
        }
        assert!(background.rebuilding.is_some(), "{} rebuilds the board on a thread", call.command);
        for s in [&mut shown, &mut background] {
            s.set_selection([picked].into());
            s.set_net(if k == 0 { Some(net) } else { None });
        }
        assert_eq!(settled(&mut background), settled(&mut shown), "a selection made while {} rebuilds draws the same content", call.command);
    }
    for s in [&mut shown, &mut background] {
        s.history_apply(false).unwrap();
        s.set_selection([moved].into());
    }
    assert_eq!(settled(&mut background), settled(&mut shown), "a selection made while an undo rebuilds draws the same content");
}

#[test]
fn hidden_nets_stay_hidden_when_an_edit_rebuilds_the_board() {
    for in_background in [false, true] {
        let Some(mut s) = board(in_background) else { return crate::test_skip::skipped() };
        let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid.to_string();
        let shown = Call { command: "item.move".into(), args: json!({ "ids": [footprint], "dx": 5_270_000, "dy": -3_635_000 }) };
        s.engine_apply(shown).unwrap();
        settled(&mut s);
        assert!(s.pcb.as_ref().unwrap().ratsnest_lines() > 0, "the move leaves ratsnest lines");
        let names: Vec<String> = s.doc.nets.iter().map(|net| net.name.clone()).collect();
        s.appearance.hidden_nets.extend(names);
        s.show_appearance();
        settled(&mut s);
        assert_eq!(s.pcb.as_ref().unwrap().ratsnest_lines(), 0, "every net hidden, in the background {in_background}");
        s.engine_apply(Call { command: "item.move".into(), args: json!({ "ids": [footprint], "dx": 1_270_000, "dy": 635_000 }) }).unwrap();
        settled(&mut s);
        assert_eq!(s.pcb.as_ref().unwrap().ratsnest_lines(), 0, "the hidden nets stay hidden after the edit, in the background {in_background}");
    }
}

#[test]
fn a_view_change_made_in_the_background_draws_the_content_of_one_made_on_the_frame() {
    let (Some(mut shown), Some(mut background)) = (board(false), board(true)) else { return crate::test_skip::skipped() };
    let steps: [(&str, fn(&mut State)); 11] = [
        ("high contrast", |s| s.run(Action::HighContrastToggle)),
        ("next layer", |s| s.run(Action::LayerNext)),
        ("high contrast cycle", |s| s.run(Action::HighContrastCycle)),
        ("hide a layer", |s| {
            s.doc.layers.iter_mut().find(|row| row.visible).unwrap().visible = false;
            s.show_layers();
        }),
        ("net colours", |s| s.run(Action::NetColorMode)),
        ("two changes in a row", |s| {
            s.run(Action::HighContrastToggle);
            s.run(Action::NetColorMode);
        }),
        ("opacity", |s| s.run(Action::OpacityDown)),
        ("sketch pads", |s| s.run(Action::SketchPads)),
        ("zone outline", |s| s.run(Action::ZoneOutline)),
        ("sketch pads and high contrast", |s| {
            s.run(Action::SketchPads);
            s.run(Action::HighContrastToggle);
        }),
        ("zone filled", |s| s.run(Action::ZoneFilled)),
    ];
    for (name, step) in steps {
        step(&mut shown);
        step(&mut background);
        assert!(shown.rebuilding.is_none(), "{name} is drawn on the frame without a waker");
        assert_eq!(settled(&mut background), settled(&mut shown), "{name} draws the same content");
    }
    background.run(Action::HighContrastToggle);
    assert!(background.rebuilding.is_some(), "after an opacity step a high contrast change is drawn on a thread: the step stays in the view");
    background.finish_board_rebuild();
    background.run(Action::HighContrastToggle);
    assert!(background.rebuilding.is_some(), "a high contrast change is drawn on a thread");
    background.finish_board_rebuild();
    background.run(Action::ZoneOutline);
    assert!(background.rebuilding.is_some(), "a zone display change is drawn on a thread");
}
