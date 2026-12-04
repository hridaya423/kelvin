use std::path::Path;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::shape::ShapeType;
use serde_json::json;

use super::palette::menu::{Row, rows};
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const DOCUMENT: &str = "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm";
const ZONE: &str = "(zone (net 0) (net_name \"\") (layer \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-000000000001\") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (filled_areas_thickness no) (fill yes (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts (xy -1 -1) (xy 1 -1) (xy 1 1) (xy -1 1))))";

fn loaded() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint(DOCUMENT.into(), true);
    s.engine_apply(kelvin_engine::core::Call { command: "footprint_item.add".into(), args: json!({ "document": DOCUMENT, "text": ZONE }) }).unwrap();
    s.rebuild_footprint(false);
    Some(s)
}

fn footprint(s: &State) -> &kelvin_engine::pcb::footprint::Footprint {
    &s.footprint_editor.board.as_ref().unwrap().footprints[0]
}

fn shapes(s: &State, kind: ShapeType) -> Vec<Kiid> {
    footprint(s).drawings.iter().filter_map(|drawing| match drawing {
        Drawing::Shape(shape) if shape.base.shape == kind => Some(shape.uuid),
        _ => None,
    }).collect()
}

fn select(s: &mut State, ids: &[Kiid]) {
    s.set_selection(ids.iter().copied().collect());
}

fn entries(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::Item { label, .. } => label.clone(),
            Row::Separator => "-".to_owned(),
            Row::Submenu { title, .. } if *title == "Grid" || *title == "Zoom" => (*title).to_owned(),
            Row::Submenu { title, rows } => format!("{title} [{}]", entries(rows).join(" | ")),
        })
        .collect()
}

const ROTATE: [&str; 5] = ["Rotate Counterclockwise", "Rotate Clockwise", "Change Side / Flip", "Mirror Horizontally", "Mirror Vertically"];

#[test]
fn the_context_menu_of_the_footprint_editor_lists_the_entries_of_kicads_tools_in_kicads_order_for_each_kind_of_item() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    let pads: Vec<Kiid> = footprint(&s).pads.iter().map(|pad| pad.uuid).collect();
    let text = footprint(&s).fields[0].text.uuid;
    let zone = footprint(&s).zones[0].uuid;
    let segments = shapes(&s, ShapeType::Segment);

    let empty = entries(&rows(&s));
    assert_eq!(empty, ["Paste", "-", "Select All", "Unselect All", "-", "Pad Table...", "Renumber Pads...", "-", "Zoom", "Grid"], "the empty canvas: paste, select, the pad tools of the footprint editor, then the standard submenus");

    let after = ["Cut", "Copy", "Copy with Reference...", "Paste", "Duplicate", "Delete", "-", "Select All", "Unselect All", "-", "Pad Table...", "Renumber Pads..."];
    let create = |inner: &str| format!("Create from Selection [{inner}]");
    let line = |head: &[&str], middle: &[String], rest: &[&str]| -> Vec<String> {
        head.iter().map(|e| (*e).to_owned()).chain(middle.iter().cloned()).chain(["-".to_owned()]).chain(rest.iter().map(|e| (*e).to_owned())).collect()
    };

    select(&mut s, &[pads[0]]);
    assert_eq!(
        entries(&rows(&s)),
        line(
            &["Move", "Move with Reference...", "Rotate Counterclockwise", "Rotate Clockwise", "Change Side / Flip", "Mirror Horizontally", "Mirror Vertically", "Properties...", "-"],
            &["Position [Move Exactly... | Position Relative To... | Interactive Offset Tool]".to_owned(), create("Create Polygon from Selection... | Create Rule Area from Selection... | Create Outsets from Selection... | - | Create Array...")],
            &[&after[..], &["Edit Pad as Graphic Shapes", "Copy Pad Properties to Default", "Paste Default Pad Properties to Selected", "Push Pad Properties to Other Pads...", "-", "Zoom", "Grid"]].concat(),
        ),
        "one pad: the pad tool adds the settings entries and the explode entry, no net swap"
    );

    select(&mut s, &pads[..2]);
    let two_pads = entries(&rows(&s));
    assert_eq!(&two_pads[..11], ["Move", "Move with Reference...", "Move Individually", ROTATE[0], ROTATE[1], ROTATE[2], ROTATE[3], ROTATE[4], "Swap", "Swap Pad Nets", "Clearance Resolution"]);
    assert_eq!(two_pads[12], "Position [Move Exactly... | Position Relative To... | Interactive Offset Tool]");
    assert_eq!(two_pads[13], "Align/Distribute [Align to Left | Align to Horizontal Center | Align to Right | - | Align to Top | Align to Vertical Center | Align to Bottom]", "two items align and do not distribute");
    assert!(two_pads.contains(&"Paste Default Pad Properties to Selected".to_owned()) && !two_pads.contains(&"Copy Pad Properties to Default".to_owned()), "{two_pads:?}");

    select(&mut s, &pads[..3]);
    let three_pads = entries(&rows(&s));
    assert!(three_pads.contains(&"Align/Distribute [Align to Left | Align to Horizontal Center | Align to Right | - | Align to Top | Align to Vertical Center | Align to Bottom | - | Distribute Horizontally by Centers | Distribute Horizontally with Even Gaps | Distribute Vertically by Centers | Distribute Vertically with Even Gaps]".to_owned()), "three items distribute too");
    assert!(!three_pads.contains(&"Clearance Resolution".to_owned()), "the clearance entry is for exactly two items");

    select(&mut s, &[text]);
    assert_eq!(
        entries(&rows(&s)),
        [
            "Move", "Move with Reference...", "Rotate Counterclockwise", "Rotate Clockwise", "Change Side / Flip", "Mirror Horizontally", "Mirror Vertically", "Properties...", "-",
            "Position [Move Exactly... | Position Relative To... | Interactive Offset Tool]",
            "Create from Selection [Create Polygon from Selection... | Create Rule Area from Selection... | - | Create Array...]",
            "-", "Cut", "Copy", "Copy with Reference...", "Copy as Text", "Paste", "Duplicate", "Delete", "-", "Select All", "Unselect All", "-", "Pad Table...", "Renumber Pads...", "-", "Zoom", "Grid",
        ],
        "a text: Copy as Text, and no outsets"
    );

    select(&mut s, &[segments[0]]);
    let segment = entries(&rows(&s));
    assert_eq!(segment[8], "-");
    assert_eq!(segment[9], "Shape Modification [Heal Shapes | - | Fillet Lines... | Chamfer Lines... | Dogbone Corners... | - | Create Corner]");
    assert_eq!(segment[11], "Create from Selection [Create Polygon from Selection... | Create Rule Area from Selection... | Create Outsets from Selection... | - | Create Arc from Selection | - | Create Array...]");

    select(&mut s, &segments[..2]);
    let two_segments = entries(&rows(&s));
    assert!(two_segments.contains(&"Shape Modification [Heal Shapes | - | Fillet Lines... | Chamfer Lines... | Dogbone Corners... | Extend Lines to Meet]".to_owned()), "{two_segments:?}");
    assert!(two_segments.contains(&"Clearance Resolution".to_owned()) && two_segments.contains(&"Swap".to_owned()) && two_segments.contains(&"Move Individually".to_owned()));

    select(&mut s, &[zone]);
    let zone_menu = entries(&rows(&s));
    assert_eq!(zone_menu[9], "Shape Modification [Simplify Polygons | - | Create Corner | Chamfer Corner | Edit Corners...]");
    assert_eq!(zone_menu[11], "Create from Selection [Create Polygon from Selection... | Create Rule Area from Selection... | Create Lines from Selection... | - | Create Array...]");

}

#[test]
fn ctrl_e_in_the_footprint_editor_opens_a_selected_custom_pad_as_shapes_and_regroups_them() {
    use rune::{Key, KeyEvent, Mods, Tx};
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    s.keymap = super::keymap::Keymap::new(super::keymap::Preset::KiCad);
    let pad = footprint(&s).pads[0].uuid;
    let at = footprint(&s).pads[0].pos;
    let (x, y) = (at.x as f64 / 1e6, at.y as f64 / 1e6);
    let rectangle = format!("(fp_rect (start {} {}) (end {} {}) (stroke (width 0.1) (type solid)) (fill yes) (layer \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-000000000009\"))", x - 0.3, y - 0.2, x + 0.3, y + 0.2);
    s.engine_apply(kelvin_engine::core::Call { command: "footprint_item.add".into(), args: json!({ "document": DOCUMENT, "text": rectangle }) }).unwrap();
    s.engine_apply(kelvin_engine::core::Call { command: "footprint.recombine_pad".into(), args: json!({ "id": pad.to_string() }) }).unwrap();
    s.rebuild_footprint(false);
    let entered = |s: &State| footprint(s).pads.iter().find(|candidate| candidate.uuid == pad).unwrap().entered;
    assert!(!entered(&s));
    select(&mut s, &[pad]);
    let ctrl_e = KeyEvent { key: Key::Text("e".to_owned()), mods: super::test_keys::primary() };
    assert!(super::on_key(&mut s, &ctrl_e, &mut Tx::default()), "Ctrl+E is bound in the footprint editor");
    s.rebuild_footprint(false);
    assert!(entered(&s), "Ctrl+E on a selected custom pad opens it as graphic shapes");
    assert!(super::on_key(&mut s, &ctrl_e, &mut Tx::default()));
    s.rebuild_footprint(false);
    assert!(!entered(&s), "Ctrl+E again regroups the shapes into the pad");
}
