use std::collections::HashSet;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::libeval::layers::layer_name;
use kelvin_engine::libeval::units::format_g;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::properties::core::{HIDE_DESIGN_EDITORS, HIDE_PROPERTIES_MANAGER};
use kelvin_engine::properties::{self, Choices, Cx, Display, ItemRef, PropError, Property as Prop, Value, ValueKind};
use kelvin_engine::sch::common::unescape_string;
use kelvin_engine::sch::screen::{SchItem, Screen};
use kelvin_engine::settings::color4d::Color4d;

use super::model::{PropValue, Property, PropertyGroup};

const BASIC_PROPERTIES: &str = "Basic Properties";

/// The screen items with these ids, each with the context that `properties::walk::walk_screen` gives it.
pub fn screen_items<'a>(screen: &'a Screen, ids: &[Kiid]) -> Vec<(ItemRef<'a>, Cx<'static>)> {
    let cx = Cx::default();
    screen
        .items
        .iter()
        .filter(|item| ids.contains(&item.uuid()))
        .map(|item| match item {
            SchItem::Symbol(symbol) => {
                let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name());
                let cx = Cx {
                    has_lib_part: lib.is_some(),
                    parent_multi_unit: lib.is_some_and(|l| l.unit_count > 1),
                    parent_multi_body_style: lib.is_some_and(|l| l.is_multi_body_style()),
                    ..cx
                };
                (ItemRef::SchSymbol(symbol), cx)
            }
            SchItem::Bitmap(i) => (ItemRef::SchBitmap(i), cx),
            SchItem::Sheet(i) => (ItemRef::SchSheet(i), cx),
            SchItem::Junction(i) => (ItemRef::SchJunction(i), cx),
            SchItem::NoConnect(i) => (ItemRef::SchNoConnect(i), cx),
            SchItem::BusEntry(i) => (ItemRef::SchBusEntry(i), cx),
            SchItem::Line(i) => (ItemRef::SchLine(i), cx),
            SchItem::Shape(i) => (ItemRef::SchShape(i), cx),
            SchItem::RuleArea(i) => (ItemRef::SchRuleArea(i), cx),
            SchItem::Text(i) => (ItemRef::SchText(i), cx),
            SchItem::Label(i) => (ItemRef::SchLabel(i), cx),
            SchItem::TextBox(i) => (ItemRef::SchTextBox(i), cx),
            SchItem::Table(i) => (ItemRef::SchTable(i), cx),
            SchItem::Group(i) => (ItemRef::SchGroup(i), cx),
        })
        .collect()
}

/// The board's top-level items among `ids`, each with the context that `properties::walk::walk_board` gives it.
pub fn board_items<'a>(board: &'a Board, ids: &HashSet<Kiid>) -> Vec<(ItemRef<'a>, Cx<'a>)> {
    let cx = Cx { nets: &board.nets, has_board: true, legacy_teardrops: board.legacy_teardrops, ..Cx::default() };
    let footprints = board.footprints.iter().filter(|f| ids.contains(&f.uuid)).map(ItemRef::Footprint);
    let drawings = board.drawings.iter().filter(|d| ids.contains(&d.uuid())).map(|d| match d {
        Drawing::Shape(s) => ItemRef::PcbShape(s),
        Drawing::Text(t) => ItemRef::PcbText(t),
        Drawing::Dimension(d) => ItemRef::Dimension(d),
        Drawing::Target(t) => ItemRef::Target(t),
        Drawing::TextBox(t) => ItemRef::PcbTextBox(t),
        Drawing::ReferenceImage(i) => ItemRef::ReferenceImage(i),
        Drawing::Table(t) => ItemRef::PcbTable(t),
        Drawing::Barcode(b) => ItemRef::Barcode(b),
    });
    let tracks = board.tracks.iter().filter(|t| ids.contains(&t.uuid())).map(|t| match t {
        BoardTrack::Track(t) => ItemRef::Track(t),
        BoardTrack::Via(v) => ItemRef::Via(v),
    });
    let zones = board.zones.iter().filter(|z| ids.contains(&z.uuid)).map(ItemRef::Zone);
    let points = board.points.iter().filter(|p| ids.contains(&p.uuid)).map(ItemRef::Point);
    footprints.chain(drawings).chain(tracks).chain(zones).chain(points).map(|item| (item, cx)).collect()
}

/// What `PROPERTIES_PANEL::rebuildProperties` shows in a design editor: the properties that every selected item
/// offers, grouped in the group display order of the first item's class.
pub fn groups(items: &[(ItemRef, Cx)], schematic: bool) -> Vec<PropertyGroup> {
    let Some((first, _)) = items.first() else { return Vec::new() };
    let mut kinds = vec![first.kind()];
    for (item, _) in items {
        if !kinds.contains(&item.kind()) {
            kinds.push(item.kind());
        }
    }
    let mut group_order = properties::groups(kinds[0]);
    for &kind in &kinds[1..] {
        for group in properties::groups(kind) {
            if !group_order.contains(&group) {
                group_order.push(group);
            }
        }
    }
    let common: Vec<&'static Prop> = properties::properties(kinds[0])
        .into_iter()
        .map(|listed| listed.prop)
        .filter(|prop| kinds[1..].iter().all(|&kind| properties::find(kind, prop.name).is_some()))
        .filter(|prop| !prop.is_hidden_from(HIDE_PROPERTIES_MANAGER) && !prop.is_hidden_from(HIDE_DESIGN_EDITORS))
        .collect();
    let mut shown: Vec<(&'static str, Property)> = Vec::new();
    for prop in common {
        if shown.iter().any(|(_, p)| p.name == prop.name) {
            continue;
        }
        if let Some(value) = common_value(items, prop, schematic) {
            shown.push((prop.group, Property { name: prop.name.into(), value }));
        }
    }
    group_order
        .into_iter()
        .filter_map(|group| {
            let props: Vec<Property> = shown.iter().filter(|(g, _)| *g == group).map(|(_, p)| p.clone()).collect();
            let title = if group.is_empty() { BASIC_PROPERTIES } else { group };
            (!props.is_empty()).then(|| PropertyGroup { title: title.into(), props })
        })
        .collect()
}

/// `extractValueAndWritability`: none when an item does not offer the property, mixed when the items differ.
fn common_value(items: &[(ItemRef, Cx)], prop: &Prop, schematic: bool) -> Option<PropValue> {
    let mut common: Option<Value> = None;
    for (item, cx) in items {
        let own = properties::find(item.kind(), prop.name)?;
        if own.prop.is_hidden_from(HIDE_PROPERTIES_MANAGER) {
            return None;
        }
        match properties::get(cx, item, prop.name) {
            Ok(value) if common.as_ref().is_some_and(|c| *c != value) => return Some(PropValue::Mixed),
            Ok(value) => common = Some(value),
            Err(PropError::NotAvailable | PropError::NoSuchProperty(_)) => return None,
            Err(_) => return Some(PropValue::Unavailable),
        }
    }
    let cx = &items[0].1;
    Some(shown(prop, common?, cx, schematic))
}

fn number(value: &Value) -> Option<f64> {
    match *value {
        Value::Int(v) | Value::Enum(v) => Some(f64::from(v)),
        Value::OptInt(v) => v.map(f64::from),
        Value::Long(v) => Some(v as f64),
        Value::Uint(v) => Some(f64::from(v)),
        Value::Double(v) | Value::Angle(v) => Some(v),
        Value::OptDouble(v) => v,
        _ => None,
    }
}

fn text(value: String) -> PropValue {
    PropValue::Text(value)
}

/// The text of `PGPropertyFactory`'s property for the display kind.
fn shown(prop: &Prop, value: Value, cx: &Cx, schematic: bool) -> PropValue {
    let Some(n) = number(&value) else { return default(prop.kind, value, cx) };
    match prop.display {
        Display::Size | Display::Coord => PropValue::Distance { iu: n.round() as i64, schematic, area: false },
        Display::Area => PropValue::Distance { iu: n.round() as i64, schematic, area: true },
        Display::Time => PropValue::Time { iu: n.round() as i64 },
        Display::Degree | Display::Decidegree if matches!(value, Value::Angle(_)) => text(format!("{}\u{b0}", format_g(n, 6))),
        Display::Degree => text(format!("{}\u{b0}", format_g(n, 6))),
        Display::Decidegree => text(format!("{}\u{b0}", format_g(n / 10.0, 6))),
        Display::Ratio => text(format_g(n, 6)),
        Display::Net => text(cx.nets.get(n as usize).cloned().unwrap_or_default()),
        Display::Default => default(prop.kind, value, cx),
    }
}

fn default(kind: ValueKind, value: Value, cx: &Cx) -> PropValue {
    match (kind, value) {
        (ValueKind::Enum(choices), Value::Enum(v)) => text(match choices {
            Choices::Fixed(list) => list.iter().find(|(c, _)| *c == v).map_or_else(|| v.to_string(), |(_, label)| (*label).to_owned()),
            Choices::AllLayers | Choices::FootprintLayers => layer_name(v),
            Choices::Nets => cx.nets.get(v as usize).cloned().unwrap_or_default(),
            Choices::Dynamic => v.to_string(),
        }),
        (_, Value::Bool(b)) => PropValue::Flag(b),
        (_, Value::Str(s)) => text(unescape_string(&s)),
        (_, Value::Color(c)) => {
            let color = Color4d::new(c.r, c.g, c.b, c.a);
            let w = color.to_colour();
            PropValue::Color { css: color.to_css_string(), hex: format!("#{:02x}{:02x}{:02x}{:02x}", w.red, w.green, w.blue, w.alpha) }
        }
        (_, Value::Double(v) | Value::OptDouble(Some(v))) => text(trimmed(v)),
        (_, Value::OptInt(None) | Value::OptDouble(None)) => text(String::new()),
        (_, Value::Int(v) | Value::Enum(v) | Value::OptInt(Some(v))) => text(v.to_string()),
        (_, Value::Long(v)) => text(v.to_string()),
        (_, Value::Uint(v)) => text(v.to_string()),
        (_, Value::Angle(v)) => text(format!("{}\u{b0}", format_g(v, 6))),
    }
}

/// `wxFloatProperty` text: `%f` without trailing zeros.
fn trimmed(v: f64) -> String {
    let text = format!("{v:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}
