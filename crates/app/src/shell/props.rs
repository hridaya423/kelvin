use std::collections::{BTreeSet, HashSet};

use kelvin_engine::kiid::Kiid;
use kelvin_engine::libeval::layers::layer_name;
use kelvin_engine::libeval::units::format_g;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::layer::PcbLayerId;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::properties::core::{HIDE_DESIGN_EDITORS, HIDE_PROPERTIES_MANAGER, accessor_of, is_writable};
use kelvin_engine::properties::single::Surroundings;
use kelvin_engine::properties::symbol_view::Owner;
use kelvin_engine::properties::{self, Choices, Cx, Display, ItemRef, PropError, Property as Prop, Value, ValueKind};
use kelvin_engine::sch::common::{KiidPath, unescape_string};
use kelvin_engine::sch::erc::describe::{pin_shape_text, pin_type_text};
use kelvin_engine::sch::field::FieldParent;
use kelvin_engine::sch::lib_symbol::LibItem;
use kelvin_engine::sch::pin_numbers;
use kelvin_engine::sch::screen::{SchItem, Screen};
use kelvin_engine::settings::color4d::Color4d;

use super::model::{PropValue, Property, PropertyGroup, SymbolAction};

const BASIC_PROPERTIES: &str = "Basic Properties";

/// How the inspector edits a property, or why it cannot.
#[derive(Clone, Debug, PartialEq, Hash)]
pub enum Edit {
    /// Read-only; the reason when Kelvin lacks what KiCad's setter does.
    ReadOnly(Option<String>),
    /// Typed text: strings, numbers, lengths, areas, angles, times and ratios.
    Field,
    Toggle,
    Choice { list: ChoiceList, current: Option<i32> },
    Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub enum ChoiceList {
    Fixed(&'static [(i32, &'static str)]),
    /// `PCB_PROPERTIES_PANEL::updateLists`: the board's enabled layers, or its copper layers only.
    Layers { copper: bool },
    /// `FOOTPRINT_DESC`: a footprint sits on F.Cu or B.Cu.
    Sides,
    Nets,
}

/// One selected item with the context that `item.set` gives it.
pub struct Picked<'a> {
    pub item: ItemRef<'a>,
    around: Surroundings,
    owner: Owner,
}

impl Picked<'_> {
    pub fn cx(&self) -> Cx<'_> {
        self.around.cx(self.owner)
    }
}

/// The screen items with these ids on the sheet at `sheet_path`, as `core::item_properties::surroundings` places them.
pub fn screen_items<'a>(screen: &'a Screen, ids: &[Kiid], sheet_path: &KiidPath) -> Vec<Picked<'a>> {
    screen
        .items
        .iter()
        .filter(|item| ids.contains(&item.uuid()))
        .map(|item| {
            let (item, part, owner) = match item {
                SchItem::Symbol(symbol) => (
                    ItemRef::SchSymbol(symbol),
                    screen.lib_symbols.get(&symbol.sch_symbol_library_name()),
                    Owner { position: symbol.position, transform: symbol.transform },
                ),
                SchItem::Bitmap(i) => (ItemRef::SchBitmap(i), None, Owner::default()),
                SchItem::Sheet(i) => (ItemRef::SchSheet(i), None, Owner::default()),
                SchItem::Junction(i) => (ItemRef::SchJunction(i), None, Owner::default()),
                SchItem::NoConnect(i) => (ItemRef::SchNoConnect(i), None, Owner::default()),
                SchItem::BusEntry(i) => (ItemRef::SchBusEntry(i), None, Owner::default()),
                SchItem::Line(i) => (ItemRef::SchLine(i), None, Owner::default()),
                SchItem::Shape(i) => (ItemRef::SchShape(i), None, Owner::default()),
                SchItem::RuleArea(i) => (ItemRef::SchRuleArea(i), None, Owner::default()),
                SchItem::Text(i) => (ItemRef::SchText(i), None, Owner::default()),
                SchItem::Label(i) => (ItemRef::SchLabel(i), None, Owner::default()),
                SchItem::TextBox(i) => (ItemRef::SchTextBox(i), None, Owner::default()),
                SchItem::Table(i) => (ItemRef::SchTable(i), None, Owner::default()),
                SchItem::Group(i) => (ItemRef::SchGroup(i), None, Owner::default()),
            };
            Picked { item, around: Surroundings::of_screen(part, sheet_path.clone()), owner }
        })
        .collect()
}

/// The board's top-level items among `ids`, each with the context of `Surroundings::of_board`.
pub fn board_items<'a>(board: &'a Board, ids: &HashSet<Kiid>) -> Vec<Picked<'a>> {
    let footprints = board.footprints.iter().filter(|f| ids.contains(&f.uuid)).map(|f| (ItemRef::Footprint(f), f.uuid));
    let drawings = board.drawings.iter().filter(|d| ids.contains(&d.uuid())).map(|d| {
        let item = match d {
            Drawing::Shape(s) => ItemRef::PcbShape(s),
            Drawing::Text(t) => ItemRef::PcbText(t),
            Drawing::Dimension(d) => ItemRef::Dimension(d),
            Drawing::Target(t) => ItemRef::Target(t),
            Drawing::TextBox(t) => ItemRef::PcbTextBox(t),
            Drawing::ReferenceImage(i) => ItemRef::ReferenceImage(i),
            Drawing::Table(t) => ItemRef::PcbTable(t),
            Drawing::Barcode(b) => ItemRef::Barcode(b),
        };
        (item, d.uuid())
    });
    let tracks = board.tracks.iter().filter(|t| ids.contains(&t.uuid())).map(|t| match t {
        BoardTrack::Track(t) => (ItemRef::Track(t), t.uuid),
        BoardTrack::Via(v) => (ItemRef::Via(v), v.uuid),
    });
    let zones = board.zones.iter().filter(|z| ids.contains(&z.uuid)).map(|z| (ItemRef::Zone(z), z.uuid));
    let points = board.points.iter().filter(|p| ids.contains(&p.uuid)).map(|p| (ItemRef::Point(p), p.uuid));
    footprints
        .chain(drawings)
        .chain(tracks)
        .chain(zones)
        .chain(points)
        .map(|(item, id)| Picked { item, around: Surroundings::of_board(board, Vec::new(), id), owner: Owner::default() })
        .collect()
}

/// What `PROPERTIES_PANEL::rebuildProperties` shows in a design editor: the properties that every selected item
/// offers, grouped in the group display order of the first item's class.
pub fn groups(items: &[Picked], board: Option<&Board>) -> Vec<PropertyGroup> {
    let Some(first) = items.first() else { return Vec::new() };
    let mut kinds = vec![first.item.kind()];
    for picked in items {
        if !kinds.contains(&picked.item.kind()) {
            kinds.push(picked.item.kind());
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
        if let Some((value, current)) = common_value(items, prop, board) {
            let edit = edit_of(items, prop, &value, current);
            shown.push((prop.group, Property { name: prop.name.into(), value, edit }));
        }
    }
    let fields = field_rows(items);
    if !fields.is_empty() && !group_order.contains(&FIELDS) {
        group_order.push(FIELDS);
    }
    shown.extend(fields.into_iter().map(|row| (FIELDS, row)));
    let pins = pin_rows(items);
    if !pins.is_empty() {
        group_order.push(PINS);
        shown.extend(pins.into_iter().map(|row| (PINS, row)));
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

const FIELDS: &str = "Fields";
const PINS: &str = "Pins";

/// The buttons of `DIALOG_SYMBOL_PROPERTIES` that run a command on the symbol: Update Symbol from Library and Change
/// Symbol, for one placed symbol.
pub fn symbol_actions(items: &[Picked]) -> Vec<SymbolAction> {
    match items {
        [one] if matches!(one.item, ItemRef::SchSymbol(_)) => vec![SymbolAction::UpdateFromLibrary, SymbolAction::Change],
        _ => Vec::new(),
    }
}

/// `SCH_PIN_TABLE_DATA_MODEL`: one row for each pin of one placed symbol, sorted by number, with the alternate
/// assignment where the library pin has alternates and the base name otherwise. KiCad leaves the table out for a symbol
/// with several body styles.
fn pin_rows(items: &[Picked]) -> Vec<Property> {
    let [Picked { item: ItemRef::SchSymbol(symbol), .. }] = items else { return Vec::new() };
    let Some(part) = items[0].cx().part.filter(|part| !part.is_multi_body_style()) else { return Vec::new() };
    let mut pins: Vec<_> = symbol.pins.iter().collect();
    pins.sort_by(|a, b| pin_numbers::compare(&a.number, &b.number).cmp(&0));
    pins.into_iter()
        .map(|pin| {
            let lib_pin = pin.lib_pin.and_then(|index| match part.items.get(index) {
                Some(LibItem::Pin(lib_pin)) => Some(lib_pin),
                _ => None,
            });
            let alternates = lib_pin.filter(|lib_pin| !lib_pin.alternates.is_empty());
            let shown = match alternates {
                Some(lib_pin) if pin.alt.is_empty() => lib_pin.name.clone(),
                Some(_) => pin.alt.clone(),
                None => pin.base_name.clone(),
            };
            let mut reason = lib_pin.map(|lib_pin| format!("Electrical type: {}. Graphic style: {}.", pin_type_text(lib_pin.kind), pin_shape_text(lib_pin.shape)));
            if let Some(lib_pin) = alternates {
                let names: Vec<&str> = std::iter::once(lib_pin.name.as_str()).chain(lib_pin.alternates.keys().map(String::as_str)).collect();
                let note = format!("Alternates: {}. Kelvin cannot set an alternate yet: no engine command sets the alternate of a placed pin.", names.join(", "));
                reason = Some(reason.map_or(note.clone(), |reason| format!("{reason} {note}")));
            }
            Property { name: format!("Pin {}", pin.number), value: PropValue::Text(unescape_string(&shown)), edit: Edit::ReadOnly(reason) }
        })
        .collect()
}

/// The name and text of each field of a footprint, symbol or sheet, as the panels' field properties read them; none for
/// another item. A symbol's or sheet's private fields stay out, as `SCH_PROPERTIES_PANEL::rebuildProperties` leaves them.
fn fields_of(item: &ItemRef) -> Option<Vec<(String, String)>> {
    let schematic = |fields: &[kelvin_engine::sch::field::Field], parent| fields.iter().filter(|f| !f.private).map(|f| (f.canonical_name(parent), f.text.text.clone())).collect();
    Some(match item {
        ItemRef::Footprint(footprint) => footprint.fields.iter().map(|f| (f.name(), f.text.base.text.clone())).collect(),
        ItemRef::SchSymbol(symbol) => schematic(&symbol.fields, FieldParent::Symbol),
        ItemRef::SchSheet(sheet) => schematic(&sheet.fields, FieldParent::Sheet),
        _ => return None,
    })
}

/// `PCB_FOOTPRINT_FIELD_PROPERTY`, `SCH_SYMBOL_FIELD_PROPERTY` and `SCH_SHEET_FIELD_PROPERTY`: one "Fields" row for each
/// field name of the selected items that their class has no property for, after a footprint's "Value", in name order.
/// The rows exist only when every item is of one class. An item without the field reads as `MISSING_FIELD_SENTINEL`,
/// so the row is mixed.
fn field_rows(items: &[Picked]) -> Vec<Property> {
    let Some(first) = items.first() else { return Vec::new() };
    let kind = first.item.kind();
    let per_item: Option<Vec<Vec<(String, String)>>> = items.iter().map(|p| if p.item.kind() == kind { fields_of(&p.item) } else { None }).collect();
    let Some(per_item) = per_item else { return Vec::new() };
    let footprint = matches!(first.item, ItemRef::Footprint(_));
    let named: BTreeSet<&String> = per_item.iter().flatten().map(|(name, _)| name).collect();
    let names = footprint.then(|| "Value".to_owned()).into_iter().chain(named.into_iter().filter(|n| !footprint || n.as_str() != "Value").cloned());
    names
        .filter(|name| properties::find(kind, name).is_none())
        .map(|name| {
            let mut texts = per_item.iter().map(|fields| fields.iter().find(|(n, _)| *n == name).map(|(_, text)| text));
            let first = texts.next().flatten();
            let value = match first {
                Some(text) if texts.all(|t| t == Some(text)) => PropValue::Text(unescape_string(text)),
                _ => PropValue::Mixed,
            };
            let edit = if footprint {
                Edit::ReadOnly(Some("Kelvin cannot set a footprint field by name yet: the engine has no setter for it.".into()))
            } else if per_item.iter().any(|fields| fields.iter().all(|(n, _)| *n != name)) {
                Edit::ReadOnly(Some("Some selected items have no field of this name; the engine adds a field to one item only through the symbol fields table.".into()))
            } else {
                Edit::Field
            };
            Property { name, value, edit }
        })
        .collect()
}

/// `extractValueAndWritability`: none when an item does not offer the property or offers other choices, mixed when
/// the items differ. The engine value comes with it when every item has it.
fn common_value(items: &[Picked], prop: &Prop, board: Option<&Board>) -> Option<(PropValue, Option<Value>)> {
    let mut common: Option<Value> = None;
    for picked in items {
        let own = properties::find_for(&picked.cx(), &picked.item, prop.name)?;
        if own.prop.is_hidden_from(HIDE_PROPERTIES_MANAGER) || choices(own.prop) != choices(prop) {
            return None;
        }
        match properties::get(&picked.cx(), &picked.item, prop.name) {
            Ok(value) if common.as_ref().is_some_and(|c| *c != value) => return Some((PropValue::Mixed, None)),
            Ok(value) => common = Some(value),
            Err(PropError::NotAvailable | PropError::NoSuchProperty(_)) => return None,
            Err(_) => return Some((PropValue::Unavailable, None)),
        }
    }
    let value = common?;
    let cx = items[0].cx();
    Some((shown(prop, value.clone(), &cx, board, board.is_none()), Some(value)))
}

/// `PROPERTY_BASE::GetChoices`. A footprint's layer is the same `PCB_LAYER_ID` enum as any other layer; the panel
/// narrows its list later, in `updateLists`.
fn choices(prop: &Prop) -> Option<Choices> {
    match prop.kind {
        ValueKind::Enum(Choices::FootprintLayers) => Some(Choices::AllLayers),
        ValueKind::Enum(choices) => Some(choices),
        _ => None,
    }
}

/// How every selected item takes a new value: read-only when one of them refuses it, as `IsWriteableFor` and the
/// accessors of `item.set` decide.
fn edit_of(items: &[Picked], prop: &'static Prop, value: &PropValue, current: Option<Value>) -> Edit {
    if *value == PropValue::Unavailable {
        return Edit::ReadOnly(Some("Kelvin cannot read this property yet.".into()));
    }
    for picked in items {
        let cx = picked.cx();
        let (Some(listed), Some(class)) = (properties::find_for(&cx, &picked.item, prop.name), properties::class_of(picked.item.kind())) else {
            return Edit::ReadOnly(None);
        };
        let accessor = accessor_of(&listed);
        if !listed.prop.read_only && accessor.is_some_and(|a| a.set.is_none()) {
            return Edit::ReadOnly(Some("Kelvin cannot set this property yet: the setter is not ported.".into()));
        }
        if listed.prop.read_only || !is_writable(class, &listed, &cx, &picked.item) {
            return Edit::ReadOnly(None);
        }
        if let Some(a) = accessor.filter(|a| !a.incomplete.is_empty()) {
            return Edit::ReadOnly(Some(format!("Kelvin cannot set this property yet: the setter needs {}.", a.incomplete)));
        }
    }
    let current = current.as_ref().and_then(Value::as_int);
    match (prop.kind, prop.display) {
        (_, Display::Net) | (ValueKind::Enum(Choices::Nets), _) => Edit::Choice { list: ChoiceList::Nets, current },
        (ValueKind::Enum(Choices::Fixed(list)), _) => Edit::Choice { list: ChoiceList::Fixed(list), current },
        (ValueKind::Enum(Choices::AllLayers), _) => Edit::Choice { list: ChoiceList::Layers { copper: copper_only(prop) }, current },
        (ValueKind::Enum(Choices::FootprintLayers), _) => Edit::Choice { list: ChoiceList::Sides, current },
        (ValueKind::Enum(Choices::Dynamic), _) => Edit::ReadOnly(Some("Kelvin has no list of fonts yet.".into())),
        (ValueKind::Bool, _) => Edit::Toggle,
        (ValueKind::Color, _) => Edit::Color,
        _ => Edit::Field,
    }
}

fn copper_only(prop: &'static Prop) -> bool {
    let owner = properties::all_classes().iter().find(|class| class.props.iter().any(|p| std::ptr::eq(p, prop))).map_or("", |class| class.name);
    properties::layer_limit(owner, prop.name) == Some(properties::LayerLimit::EnabledCopper)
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
fn shown(prop: &Prop, value: Value, cx: &Cx, board: Option<&Board>, schematic: bool) -> PropValue {
    let Some(n) = number(&value) else { return default(prop.kind, value, cx, board) };
    match prop.display {
        Display::Size | Display::Coord => PropValue::Distance { iu: n.round() as i64, schematic, area: false },
        Display::Area => PropValue::Distance { iu: n.round() as i64, schematic, area: true },
        Display::Time => PropValue::Time { iu: n.round() as i64 },
        Display::Degree | Display::Decidegree if matches!(value, Value::Angle(_)) => text(format!("{}\u{b0}", format_g(n, 6))),
        Display::Degree => text(format!("{}\u{b0}", format_g(n, 6))),
        Display::Decidegree => text(format!("{}\u{b0}", format_g(n / 10.0, 6))),
        Display::Ratio => text(format_g(n, 6)),
        Display::Net => text(cx.nets.get(n as usize).map(|net| unescape_string(net)).unwrap_or_default()),
        Display::Default => default(prop.kind, value, cx, board),
    }
}

fn default(kind: ValueKind, value: Value, cx: &Cx, board: Option<&Board>) -> PropValue {
    match (kind, value) {
        (ValueKind::Enum(Choices::AllLayers | Choices::FootprintLayers), Value::Enum(v)) => {
            PropValue::Layer { id: v, name: board.map_or_else(|| layer_name(v), |b| b.layer_name(PcbLayerId(v))) }
        }
        (ValueKind::Enum(choices), Value::Enum(v)) => text(match choices {
            Choices::Fixed(list) => list.iter().find(|(c, _)| *c == v).map_or_else(|| v.to_string(), |(_, label)| (*label).to_owned()),
            Choices::Nets => cx.nets.get(v as usize).map(|net| unescape_string(net)).unwrap_or_default(),
            _ => v.to_string(),
        }),
        (_, Value::Bool(b)) => PropValue::Flag(b),
        (_, Value::Str(s)) => text(unescape_string(&s)),
        (_, Value::Color(c)) => color_value(Color4d::new(c.r, c.g, c.b, c.a)),
        (_, Value::Double(v) | Value::OptDouble(Some(v))) => text(trimmed(v)),
        (_, Value::OptInt(None) | Value::OptDouble(None)) => text(String::new()),
        (_, Value::Int(v) | Value::Enum(v) | Value::OptInt(Some(v))) => text(v.to_string()),
        (_, Value::Long(v)) => text(v.to_string()),
        (_, Value::Uint(v)) => text(v.to_string()),
        (_, Value::Angle(v)) => text(format!("{}\u{b0}", format_g(v, 6))),
    }
}

/// A colour that is not set is `COLOR4D::UNSPECIFIED`, all four channels 0: it reads as the default, not as numbers.
fn color_value(color: Color4d) -> PropValue {
    let w = color.to_colour();
    let unset = color.r == 0.0 && color.g == 0.0 && color.b == 0.0 && color.a == 0.0;
    PropValue::Color { css: if unset { "Default".to_owned() } else { color.to_css_string() }, hex: format!("#{:02x}{:02x}{:02x}{:02x}", w.red, w.green, w.blue, w.alpha) }
}

/// `wxFloatProperty` text: `%f` without trailing zeros.
pub fn trimmed(v: f64) -> String {
    let text = format!("{v:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_that_is_not_set_reads_as_default_and_a_set_colour_as_css() {
        let PropValue::Color { css, .. } = color_value(Color4d::new(0.0, 0.0, 0.0, 0.0)) else { panic!("a colour") };
        assert_eq!(css, "Default");
        let PropValue::Color { css, .. } = color_value(Color4d::new(1.0, 0.0, 0.0, 1.0)) else { panic!("a colour") };
        assert!(css.starts_with("rgb(255, 0, 0"), "{css}");
    }
}
