use std::path::Path;

use rune::{AppSpec, Env};

use super::open::Opening;
use super::{State, inspector, open, space};
use crate::theme;

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}
const WIDTH: f32 = 1440.0;

fn right_width(rt: &rune::Runtime<State>) -> Option<f32> {
    rt.elements().iter().find(|e| e.key.as_deref() == Some("right")).map(|e| e.rect[2])
}

pub(super) fn runtime(width: f32, height: f32) -> rune::Runtime<State> {
    let spec = AppSpec {
        scenes: super::SCENES,
        fonts: theme::text::FONTS,
        families: theme::text::FAMILIES,
        setup: Some(super::setup),
        poll: Some(super::poll),
        on_key: Some(super::on_key),
        hold: Some(super::holds),
        hold_input: Some(super::holds_input),
        ..AppSpec::new("Kelvin", (width, height), super::init, super::view)
    };
    let mut rt = rune::App::new(spec).headless_runtime((width, height), Env::default());
    rt.frame(0.0);
    rt
}

pub(super) fn tab_and_return(rt: &mut rune::Runtime<State>, key: &str) {
    let press = |rt: &mut rune::Runtime<State>, pressed| {
        rt.key(rune::KeyEvent { key: pressed, mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
    };
    let reached = (0..200).any(|_| {
        press(rt, rune::Key::Tab);
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && e.focused)
    });
    assert!(reached, "Tab reaches {key}");
    press(rt, rune::Key::Enter);
}

pub(super) fn rect_of(rt: &rune::Runtime<State>, key: &str) -> [f32; 4] {
    rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("{key} is on screen")).rect
}

fn the_right_column_never_cuts_a_card(width: f32, height: f32, kind: &str, compact: bool) {
    let path = Path::new(pic_path());
    let mut rt = runtime(width, height);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        s.ui.checks_open = true;
        inspector::scene(s, kind, false);
    });
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    let [_, inspector_y, _, inspector_h] = rect_of(&rt, "inspector");
    let [_, checks_y, _, checks_h] = rect_of(&rt, "checks");
    let floor = height - space::STATUS_H;
    assert!(inspector_y + inspector_h + 8.0 <= checks_y + 0.5, "the Checks card starts at {checks_y}, under the inspector that ends at {}", inspector_y + inspector_h);
    assert!(checks_y + checks_h <= floor + 0.5, "the Checks card ends at {} and the status bar starts at {floor}", checks_y + checks_h);
    assert_eq!(checks_h == super::checks::COMPACT_H, compact, "the Checks card is {checks_h} points high");
    let right = rect_of(&rt, "right");
    let strip = rect_of(&rt, "board-tools");
    assert!(strip[2] <= super::board_strip::WIDTH, "the tool strip is {} points wide", strip[2]);
    let apart = strip[0] + strip[2] <= right[0] || strip[1] + strip[3] <= right[1];
    assert!(apart, "the tool strip {strip:?} lies over the right column {right:?}");
    let [_, list_y, _, list_h] = rect_of(&rt, "inspector-list");
    assert!(list_y + list_h <= inspector_y + inspector_h + 0.5, "the list ends at {} outside its card", list_y + list_h);
    for e in rt.elements() {
        let [x, y, w, h] = e.rect;
        let inside = x >= right[0] - 0.5 && x + w <= right[0] + right[2] + 0.5 && y >= checks_y - 0.5 && y < checks_y + checks_h;
        let [_, _, _, shown] = e.visible;
        if inside && h <= space::ROW_H * 2.0 && shown > 0.5 && shown < h - 0.5 && !e.virtual_extent {
            panic!("{} at {y} is cut: {shown} of {h} points show", e.key.as_deref().or(e.text.as_deref()).unwrap_or(e.role));
        }
    }
}

#[test]
fn the_right_column_never_cuts_a_card_at_1440_by_900() {
    the_right_column_never_cuts_a_card(1440.0, 900.0, "footprint", true);
    the_right_column_never_cuts_a_card(1440.0, 900.0, "track", false);
}

#[test]
fn the_right_column_never_cuts_a_card_at_960_by_640() {
    the_right_column_never_cuts_a_card(960.0, 640.0, "footprint", true);
    the_right_column_never_cuts_a_card(960.0, 640.0, "track", true);
}

#[test]
fn the_panels_stay_inside_the_window_while_a_project_opens() {
    let path = Path::new(pic_path());
    let mut rt = runtime(WIDTH, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
    });
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.update(|s: &mut State, _| s.opening = Opening::Empty);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
        assert_eq!(right_width(&rt), Some(inspector::WIDTH), "the right column has its width before the Checks card mounts");
    }
    rt.update(|s: &mut State, _| s.opening = Opening::Ready);
    let mut seen = false;
    for frame in 0..90 {
        rt.frame(1.0 / 60.0);
        for e in rt.elements() {
            let [x, _, w, _] = e.rect;
            let key = e.key.as_deref().unwrap_or("");
            if key.starts_with("checks") || key == "right" {
                seen |= key == "checks";
                assert!(x + w <= WIDTH - space::EDGE + 0.5, "frame {frame}: {key} ends at {}", x + w);
            }
        }
    }
    assert!(seen, "the Checks card is on screen");
}

#[test]
fn the_hatched_zone_scene_shows_the_hatch_pattern_and_every_hatch_field_whole() {
    let path = Path::new(pic_path());
    let mut rt = runtime(WIDTH, 900.0);
    let scene = super::SCENES.iter().find(|(name, _)| *name == "zone-properties-hatched").expect("the scene exists").1;
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        scene(s);
    });
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    for name in ["fill_mode", "hatch_orientation", "hatch_width", "hatch_gap", "smoothing_level", "smoothing_value"] {
        let key = format!("field-{name}");
        let element = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key.as_str())).unwrap_or_else(|| panic!("{key} is on screen"));
        assert!(element.visible[3] >= element.rect[3] - 0.5, "{key} shows {} of {} points", element.visible[3], element.rect[3]);
    }
}

#[test]
fn the_rule_area_scene_shows_the_keepouts_and_the_placement_source_whole() {
    let path = Path::new(pic_path());
    let mut rt = runtime(WIDTH, 900.0);
    let scene = super::SCENES.iter().find(|(name, _)| *name == "rule-area-properties-placement").expect("the scene exists").1;
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        scene(s);
    });
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    for name in ["name", "keepout_tracks", "keepout_vias", "keepout_pads", "keepout_footprints", "keepout_zone_fills", "placement", "component_class"] {
        let key = format!("field-{name}");
        let element = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key.as_str())).unwrap_or_else(|| panic!("{key} is on screen"));
        assert!(element.visible[3] >= element.rect[3] - 0.5, "{key} shows {} of {} points", element.visible[3], element.rect[3]);
    }
}

#[test]
fn a_toast_title_that_is_too_long_ends_in_an_ellipsis_and_keeps_undo_and_its_keys_whole() {
    let mut rt = runtime(WIDTH, 900.0);
    let scene = super::SCENES.iter().find(|(name, _)| *name == "toast-long-title").expect("the scene exists").1;
    rt.update(|s: &mut State, _| {
        s.manager.shown = false;
        scene(s);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let elements = rt.elements();
    let toast = elements.iter().find(|e| e.key.as_deref().is_some_and(|key| key.starts_with("toast") && !key.starts_with("toast-"))).expect("the toast is on screen");
    let undo = elements.iter().find(|e| e.key.as_deref().is_some_and(|key| key.starts_with("toast-undo"))).expect("the undo hint is on screen");
    assert!(undo.rect[0] + undo.rect[2] <= toast.rect[0] + toast.rect[2] + 0.5, "the Undo row ends at {} but the toast at {}", undo.rect[0] + undo.rect[2], toast.rect[0] + toast.rect[2]);
    assert!(undo.visible[2] >= undo.rect[2] - 0.5, "the Undo row shows {} of {} points", undo.visible[2], undo.rect[2]);
}

#[test]
fn a_dialog_taller_than_the_window_scrolls_its_fields_and_keeps_the_report_above_the_footer() {
    let path = Path::new(pic_path());
    let mut rt = runtime(WIDTH, 900.0);
    let scene = super::SCENES.iter().find(|(name, _)| *name == "cleanup-tracks").expect("the scene exists").1;
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        scene(s);
    });
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    let [_, report_y, _, report_h] = rect_of(&rt, "arg-messages");
    let [_, apply_y, _, apply_h] = rect_of(&rt, "dialog-apply");
    let [_, card_y, _, card_h] = rect_of(&rt, "arg-form");
    assert!(report_y + report_h <= apply_y + 0.5, "the report ends at {} and the footer starts at {apply_y}", report_y + report_h);
    assert!(apply_y + apply_h <= card_y + card_h + 0.5, "the footer ends at {} and the dialog at {}", apply_y + apply_h, card_y + card_h);
    assert!(card_y + card_h <= 900.0 - space::STATUS_H + 0.5, "the dialog ends at {}", card_y + card_h);
    assert!(((report_h - 8.0 + 4.0) / 20.0).fract() == 0.0, "the list of changes is {report_h} high: it ends on a whole row of 16 px with a 4 px gap, so that no row is cut");
    assert!(card_y + card_h - (apply_y + apply_h) <= (space::DIALOG_FOOTER_H - apply_h) / 2.0 + 0.5, "the footer ends at {} and the dialog at {}: the dialog has no empty band below the footer bar", apply_y + apply_h, card_y + card_h);
}

#[test]
fn a_command_form_with_many_parameters_scrolls_its_fields_and_keeps_the_footer_in_the_window() {
    let path = Path::new(pic_path());
    let mut rt = runtime(WIDTH, 900.0);
    let scene = super::SCENES.iter().find(|(name, _)| *name == "long-command-form").expect("the scene exists").1;
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        scene(s);
    });
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    let [_, card_y, _, card_h] = rect_of(&rt, "arg-form");
    let [_, fields_y, _, fields_h] = rect_of(&rt, "arg-fields");
    assert!(card_y + card_h <= 900.0 - space::STATUS_H + 0.5, "the form with its footer ends at {} and the window body at {}", card_y + card_h, 900.0 - space::STATUS_H);
    assert!(fields_y + fields_h <= card_y + card_h, "the fields end at {} and the form at {}", fields_y + fields_h, card_y + card_h);
}
