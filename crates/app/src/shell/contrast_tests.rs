use std::collections::BTreeMap;

use rune::{Color, ElementInfo};

use super::focus_tests::frames;
use super::right_drag_tests::board;
use super::{SCENES, State};
use crate::theme::Appearance;

const TEXT_FLOOR: f32 = 4.5;
const ICON_FLOOR: f32 = 3.0;

const SKIPPED_COLUMNS: [&str; 2] = ["#3", "#6"];

const SCENE_NAMES: [&str; 22] = [
    "default",
    "workspace-tabs",
    "workspace-split",
    "palette",
    "palette-commands",
    "selection",
    "control-states",
    "nets",
    "net-inspector",
    "search-pane",
    "layer-menu",
    "grid-menu",
    "board-tools-flyout",
    "schematic-tools-flyout",
    "update-notice",
    "background-jobs",
    "agent-bar-waiting",
    "plugin-form",
    "chooser-header",
    "find",
    "toast-long-title",
    "sheet-net-navigator",
];

fn over(top: Color, bottom: [f32; 3]) -> [f32; 3] {
    [top.r * top.a + bottom[0] * (1.0 - top.a), top.g * top.a + bottom[1] * (1.0 - top.a), top.b * top.a + bottom[2] * (1.0 - top.a)]
}

fn luminance([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub(crate) fn ratio(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn hex([r, g, b]: [f32; 3]) -> String {
    Color { r, g, b, a: 1.0 }.hex()
}

fn behind(elements: &[ElementInfo], at: usize, ground: [f32; 3]) -> Option<[f32; 3]> {
    let mut chain = vec![at];
    while let Some(parent) = elements[*chain.last().unwrap()].parent {
        chain.push(parent);
    }
    let mut seen = ground;
    for &i in chain.iter().rev() {
        if elements[i].path.contains("canvas") {
            return None;
        }
        seen = over(elements[i].fill, seen);
    }
    Some(seen)
}

struct Pair {
    ratio: f32,
    floor: f32,
    seen: usize,
    first: String,
}

fn pairs_of(rt: &rune::Runtime<State>, ground: [f32; 3], found: &mut BTreeMap<String, Pair>, scene: &str) {
    let elements = rt.elements();
    for (at, e) in elements.iter().enumerate() {
        let Some(ink) = e.text_color else { continue };
        if e.exiting || e.inert || e.opacity < 0.99 || e.visible[2] < 1.0 || e.visible[3] < 1.0 || ink.a < 0.05 {
            continue;
        }
        if e.path.contains("control-states") && e.path.split('/').nth(4).is_some_and(|column| SKIPPED_COLUMNS.contains(&column)) {
            continue;
        }
        let Some(ground) = behind(&elements, at, ground) else { continue };
        let text = e.text.as_deref().is_some_and(|text| !text.trim().is_empty());
        let floor = if text { TEXT_FLOOR } else { ICON_FLOOR };
        let drawn = over(ink, ground);
        let measured = ratio(drawn, ground);
        if measured < floor {
            let key = format!("{} on {} {}", hex(drawn), hex(ground), if text { "text" } else { "icon" });
            let pair = found.entry(key).or_insert_with(|| Pair { ratio: measured, floor, seen: 0, first: format!("{scene}: {} {:?}", e.path, e.text.as_deref().unwrap_or(&e.role)) });
            pair.seen += 1;
        }
    }
}

#[test]
#[ignore = "fails until the tokens of branch t3/pf-ux-contrast land: cold `ink_muted` lightness 0.756, cold `pressed` alpha 0.115, porcelain kit `text_faint` = `ink_muted`, the layer-count text at full `ink_muted`, the current sheet page number in `ink`, `plot::trace_on_light_ground`"]
fn text_and_icons_that_the_shell_draws_meet_the_contrast_floor_in_both_themes() {
    let mut faults = Vec::new();
    for appearance in Appearance::ALL {
        let mut found = BTreeMap::new();
        let (mut rt, _) = board();
        rt.update(|s: &mut State, _| s.show_appearance_of_app(appearance));
        frames(&mut rt, 5);
        for name in SCENE_NAMES {
            let Some((_, scene)) = SCENES.iter().find(|(scene, _)| *scene == name) else { panic!("no scene {name}") };
            rt.update(|s: &mut State, _| scene(s));
            frames(&mut rt, 30);
            let c = appearance.colors();
            let ground = [c.ground.r, c.ground.g, c.ground.b];
            pairs_of(&rt, ground, &mut found, name);
        }
        for (pair, found) in found {
            faults.push(format!("{}: {pair} is {:.2}:1 (floor {}), {} times, first {}", appearance.name(), found.ratio, found.floor, found.seen, found.first));
        }
    }
    assert!(faults.is_empty(), "{} pairs under the floor:\n{}", faults.len(), faults.join("\n"));
}
