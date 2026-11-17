use crate::geom::V2;
use crate::pcb::footprint::{FP_BOARD_ONLY, FP_DNP, Footprint};
use crate::pcb::pad::{Pad, PadAttrib};
use crate::pcb::text::Text;
use crate::pcb::trigo::EdaAngle;

use super::item::{Cx, ItemMut, ItemRef, Kind};
use super::value::{PropError, Value};
use super::{available, find, get, groups, properties, set};

fn names(kind: Kind) -> Vec<&'static str> {
    properties(kind).iter().map(|l| l.prop.name).collect()
}

fn position(names: &[&str], name: &str) -> usize {
    names.iter().position(|n| *n == name).unwrap_or_else(|| panic!("{name} is listed"))
}

#[test]
fn base_class_properties_come_before_own_properties() {
    let list = names(Kind::PcbTrack);
    assert!(position(&list, "Type") < position(&list, "Position X"));
    assert!(position(&list, "Position X") < position(&list, "Net"));
    assert!(position(&list, "Net") < position(&list, "Width"));
}

#[test]
fn a_masked_base_property_is_not_listed() {
    let pad = names(Kind::Pad);
    assert!(!pad.contains(&"Layer"));
    assert!(!pad.contains(&"Locked"));
    assert!(pad.contains(&"Net"));
    let shape = names(Kind::PcbShape);
    assert!(!shape.contains(&"Line Color"));
    assert!(!shape.contains(&"Fill Color"));
    let text = names(Kind::PcbText);
    assert!(!text.contains(&"Hyperlink"));
}

#[test]
fn a_replaced_property_keeps_its_name_in_the_derived_class_only() {
    let dimension = names(Kind::DimAligned);
    assert!(dimension.contains(&"Prefix"));
    assert!(dimension.contains(&"Crossbar Height"));
    assert!(!names(Kind::DimRadial).contains(&"Crossbar Height"));
}

#[test]
fn lookup_by_name_ignores_case() {
    assert!(find(Kind::PcbTrack, "width").is_some());
    assert!(find(Kind::PcbTrack, "WIDTH").is_some());
    assert!(find(Kind::PcbTrack, "no such property").is_none());
}

#[test]
fn groups_list_the_class_own_groups_first() {
    let list = groups(Kind::Footprint);
    assert!(!list.is_empty());
    let own = properties(Kind::Footprint).into_iter().find(|l| l.owner.name == "FOOTPRINT" && !l.prop.group.is_empty()).map(|l| l.prop.group);
    if let Some(own) = own {
        assert!(list.iter().position(|g| *g == own).unwrap() <= list.iter().position(|g| *g == "").unwrap_or(usize::MAX));
    }
}

#[test]
fn availability_follows_the_item() {
    let cx = Cx::default();
    let mut pad = Pad::new(V2 { x: 0, y: 0 }, 2);
    let listed = |pad: &Pad| -> Vec<&'static str> { available(&cx, &ItemRef::Pad(pad)).iter().map(|l| l.prop.name).collect() };
    assert!(listed(&pad).contains(&"Pad Number"));
    pad.set_attribute(PadAttrib::Npth);
    assert!(!listed(&pad).contains(&"Pad Number"));
    assert!(!listed(&pad).contains(&"Net"));
}

#[test]
fn an_unavailable_property_is_not_readable_or_writable() {
    let cx = Cx::default();
    let mut pad = Pad::new(V2 { x: 0, y: 0 }, 2);
    pad.set_attribute(PadAttrib::Npth);
    assert_eq!(get(&cx, &ItemRef::Pad(&pad), "Pad Number"), Err(PropError::NotAvailable));
    assert_eq!(set(&cx, &mut ItemMut::Pad(&mut pad), "Pad Number", Value::Str("1".into())), Err(PropError::NotAvailable));
}

#[test]
fn set_checks_the_type_and_the_validator() {
    let cx = Cx::default();
    let mut pad = Pad::new(V2 { x: 0, y: 0 }, 2);
    let mut item = ItemMut::Pad(&mut pad);
    assert!(matches!(set(&cx, &mut item, "Hole Size X", Value::Double(1.0)), Err(PropError::WrongType { .. })));
    assert!(matches!(set(&cx, &mut item, "Hole Size X", Value::Int(-5)), Err(PropError::TooSmall { .. })));
    assert_eq!(set(&cx, &mut item, "Hole Size X", Value::Int(400_000)), Ok(()));
    assert!(matches!(set(&cx, &mut item, "Pad Type", Value::Enum(9)), Err(PropError::NotAChoice(9))));
    assert!(matches!(set(&cx, &mut item, "No Such", Value::Int(1)), Err(PropError::NoSuchProperty(_))));
    assert_eq!(get(&cx, &item.as_ref(), "Hole Size X"), Ok(Value::Int(400_000)));
}

#[test]
fn a_pad_made_smd_loses_its_hole_and_back_layers() {
    let cx = Cx::default();
    let mut pad = Pad::new(V2 { x: 0, y: 0 }, 2);
    assert!(pad.padstack.drill.size.x > 0);
    set(&cx, &mut ItemMut::Pad(&mut pad), "Pad Type", Value::Enum(1)).unwrap();
    assert_eq!(pad.attribute, PadAttrib::Smd);
    assert_eq!(pad.padstack.drill.size, V2 { x: 0, y: 0 });
}

#[test]
fn a_pad_made_npth_loses_number_and_net() {
    let cx = Cx::default();
    let mut pad = Pad::new(V2 { x: 0, y: 0 }, 2);
    pad.number = "7".into();
    pad.net = 3;
    set(&cx, &mut ItemMut::Pad(&mut pad), "Pad Type", Value::Enum(3)).unwrap();
    assert_eq!(pad.number, "");
    assert_eq!(pad.net, 0);
}

#[test]
fn text_width_is_clamped_to_the_text_size_limits() {
    let cx = Cx::default();
    let mut text = Text::new_on_board();
    set(&cx, &mut ItemMut::PcbText(&mut text), "Width", Value::Int(0)).unwrap();
    assert_eq!(text.base.size.x, 1_000);
    set(&cx, &mut ItemMut::PcbText(&mut text), "Width", Value::Int(500_000_000)).unwrap();
    assert_eq!(text.base.size.x, 250_000_000);
}

#[test]
fn auto_thickness_stores_zero_and_back_the_effective_pen_width() {
    let cx = Cx::default();
    let mut text = Text::new_on_board();
    text.base.size = V2 { x: 1_000_000, y: 1_000_000 };
    text.base.stroke_width = 150_000;
    assert_eq!(get(&cx, &ItemRef::PcbText(&text), "Auto Thickness"), Ok(Value::Bool(false)));
    set(&cx, &mut ItemMut::PcbText(&mut text), "Auto Thickness", Value::Bool(true)).unwrap();
    assert_eq!(text.base.stroke_width, 0);
    assert_eq!(get(&cx, &ItemRef::PcbText(&text), "Auto Thickness"), Ok(Value::Bool(true)));
    set(&cx, &mut ItemMut::PcbText(&mut text), "Auto Thickness", Value::Bool(false)).unwrap();
    assert_eq!(text.base.stroke_width, text.base.effective_pen_width());
}

#[test]
fn footprint_attributes_are_flag_bits() {
    let cx = Cx::default();
    let mut footprint = Footprint::new();
    set(&cx, &mut ItemMut::Footprint(&mut footprint), "Do not Populate", Value::Bool(true)).unwrap();
    set(&cx, &mut ItemMut::Footprint(&mut footprint), "Not in Schematic", Value::Bool(true)).unwrap();
    assert_eq!(footprint.attributes & (FP_DNP | FP_BOARD_ONLY), FP_DNP | FP_BOARD_ONLY);
    set(&cx, &mut ItemMut::Footprint(&mut footprint), "Do not Populate", Value::Bool(false)).unwrap();
    assert_eq!(footprint.attributes & FP_DNP, 0);
    assert_eq!(footprint.attributes & FP_BOARD_ONLY, FP_BOARD_ONLY);
}

#[test]
fn footprint_orientation_rotates_its_fields_about_the_footprint() {
    let cx = Cx::default();
    let mut footprint = Footprint::new();
    footprint.pos = V2 { x: 10_000_000, y: 10_000_000 };
    footprint.fields[0].text.base.pos = V2 { x: 11_000_000, y: 10_000_000 };
    set(&cx, &mut ItemMut::Footprint(&mut footprint), "Orientation", Value::Double(90.0)).unwrap();
    assert_eq!(footprint.orient, EdaAngle(90.0));
    assert_eq!(footprint.fields[0].text.base.pos, V2 { x: 10_000_000, y: 9_000_000 });
}

#[test]
fn footprint_position_moves_its_fields() {
    let cx = Cx::default();
    let mut footprint = Footprint::new();
    footprint.fields[0].text.base.pos = V2 { x: 1_000_000, y: 2_000_000 };
    set(&cx, &mut ItemMut::Footprint(&mut footprint), "Position X", Value::Int(5_000_000)).unwrap();
    assert_eq!(footprint.pos.x, 5_000_000);
    assert_eq!(footprint.fields[0].text.base.pos, V2 { x: 6_000_000, y: 2_000_000 });
}

#[test]
fn teardrop_prefer_zone_connections_is_the_inverse_of_on_pads_in_zones() {
    let cx = Cx { has_board: true, legacy_teardrops: false, ..Cx::default() };
    let mut pad = Pad::new(V2 { x: 0, y: 0 }, 2);
    pad.teardrop.on_pads_in_zones = false;
    assert_eq!(get(&cx, &ItemRef::Pad(&pad), "Prefer Zone Connections"), Ok(Value::Bool(true)));
    set(&cx, &mut ItemMut::Pad(&mut pad), "Prefer Zone Connections", Value::Bool(false)).unwrap();
    assert!(pad.teardrop.on_pads_in_zones);
}

#[test]
fn net_name_comes_from_the_board_net_list() {
    let nets = vec![String::new(), "GND".to_string(), "VCC".to_string()];
    let cx = Cx { nets: &nets, has_board: true, ..Cx::default() };
    let mut pad = Pad::new(V2 { x: 0, y: 0 }, 2);
    pad.net = 2;
    assert_eq!(get(&cx, &ItemRef::Pad(&pad), "NetName"), Ok(Value::Str("VCC".into())));
}
