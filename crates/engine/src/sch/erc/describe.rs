// Port of KiCad 10.0.8 GetItemDescription and GetPosition of the schematic item classes (eeschema/sch_symbol.cpp,
// sch_pin.cpp, sch_line.cpp, sch_bus_entry.cpp, sch_label.cpp, sch_sheet.cpp, sch_sheet_pin.cpp, sch_text.cpp,
// sch_textbox.cpp, sch_field.cpp, sch_junction.h, sch_no_connect.h), ERC_ITEM::getItemDescription of
// eeschema/erc/erc_item.cpp, KIUI::EllipsizeMenuText of common/widgets/ui_common.cpp and
// EDA_UNIT_UTILS::UI::MessageTextFromValue of common/eda_units.cpp for schematic units.

use crate::font::strings::unescape_string;
use crate::geom::V2;
use crate::sch::connectivity::design::Design;
use crate::sch::connectivity::graph::ConnectionGraph;
use crate::sch::field::{Field, FieldId};
use crate::sch::items::LineLayer;
use crate::sch::label::LabelKind;
use crate::sch::lib_symbol::{LibItem, PinShape, PinType};
use crate::sch::screen::SchItem;

use super::item::{ItemRef, Part};
use super::label_text::LabelText;

pub const IU_PER_MM: f64 = 10000.0;
pub const IU_PER_MILS: f64 = 254.0;

/// `EDA_UNITS` of a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Mm,
    Mils,
    Inch,
}

impl Units {
    /// `EDA_UNIT_UTILS::UI::ToUserUnit`.
    pub fn to_user(self, iu: f64) -> f64 {
        match self {
            Units::Mm => iu / IU_PER_MM,
            Units::Mils => iu / IU_PER_MILS,
            Units::Inch => iu / (IU_PER_MILS * 1000.0),
        }
    }

    /// `EDA_UNIT_UTILS::GetLabel`.
    pub fn label(self) -> &'static str {
        match self {
            Units::Mm => "mm",
            Units::Mils => "mils",
            Units::Inch => "in",
        }
    }

    /// `MessageTextFromValue` with the short form of the schematic scale and the unit label.
    pub fn message_text(self, iu: f64) -> String {
        let value = self.to_user(iu);
        let mut text = match self {
            Units::Mm | Units::Inch => format!("{value:.3}"),
            Units::Mils => format!("{value:.0}"),
        };
        if value != 0.0 && !text.chars().any(|c| ('1'..='9').contains(&c)) {
            text = c_exponent(value);
        }
        if self == Units::Mm {
            let bytes = text.as_bytes();
            let length = bytes.len();
            if length > 4 && bytes[length - 4] == b'.' && bytes[length - 1] == b'0' {
                text.pop();
            }
        }
        format!("{text} {}", self.label())
    }
}

/// `printf( "%.3e" )`.
fn c_exponent(value: f64) -> String {
    let formatted = format!("{value:.3e}");
    let (mantissa, exponent) = formatted.split_once('e').expect("an exponent format has an e");
    let exponent: i32 = exponent.parse().expect("the exponent is a number");
    format!("{mantissa}e{}{:02}", if exponent < 0 { '-' } else { '+' }, exponent.abs())
}

/// `KIUI::EllipsizeMenuText`.
pub fn ellipsize_menu_text(text: &str) -> String {
    let msg = unescape_string(text).replace(['\n', '\r', '\t'], " ");
    let chars: Vec<char> = msg.chars().collect();
    if chars.len() > 36 { chars[..34].iter().collect::<String>() + "..." } else { msg }
}

/// `ElectricalPinTypeGetText`.
pub fn pin_type_text(kind: PinType) -> &'static str {
    match kind {
        PinType::Input => "Input",
        PinType::Output => "Output",
        PinType::Bidi => "Bidirectional",
        PinType::TriState => "Tri-state",
        PinType::Passive => "Passive",
        PinType::Nic => "Free",
        PinType::Unspecified => "Unspecified",
        PinType::PowerIn => "Power input",
        PinType::PowerOut => "Power output",
        PinType::OpenCollector => "Open collector",
        PinType::OpenEmitter => "Open emitter",
        PinType::Nc => "Unconnected",
    }
}

pub fn pin_shape_text(shape: PinShape) -> &'static str {
    match shape {
        PinShape::Line => "Line",
        PinShape::Inverted => "Inverted",
        PinShape::Clock => "Clock",
        PinShape::InvertedClock => "Inverted clock",
        PinShape::InputLow => "Input low",
        PinShape::ClockLow => "Clock low",
        PinShape::OutputLow => "Output low",
        PinShape::FallingEdgeClock => "Falling edge clock",
        PinShape::NonLogic => "NonLogic",
    }
}

/// The text of an `EDA_TEXT` as `GetShownText` gives it on a sheet: unescaped, resolved, with the escaped `${` and `@{`
/// restored.
pub fn shown_text(design: &Design, text: &str, sheet: usize) -> String {
    design.field_shown_text(&unescape_string(text), sheet)
}

/// Writes item descriptions as the schematic's state changes under `ERC_ITEM::getItemDescription`: each screen holds the
/// references of one sheet path (`UpdateAllScreenReferences`), and the current sheet is the first top-level sheet.
pub struct Describer<'g, 'a> {
    pub graph: &'g ConnectionGraph<'a>,
    labels: LabelText<'g, 'a>,
    references: Vec<usize>,
    current: usize,
    units: Units,
}

/// `SCHEMATIC::CurrentSheet()` after `LoadSchematic`: the first top-level sheet.
pub fn current_sheet(design: &Design) -> usize {
    (0..design.sheets.len()).find(|&s| design.sheets[s].path.0.len() == 1 && design.sheets[s].top == 0).unwrap_or(0)
}

impl<'g, 'a> Describer<'g, 'a> {
    /// The state after `LoadSchematic`, whose last loop updates the references of every sheet in load order. A
    /// length is written in the report's units, as `ERC_REPORT` passes its units provider.
    pub fn new(graph: &'g ConnectionGraph<'a>, labels: LabelText<'g, 'a>, units: Units) -> Describer<'g, 'a> {
        let design = graph.design;
        let mut references = vec![0; design.schematic.screens.len()];
        for (sheet, info) in design.sheets.iter().enumerate() {
            references[info.screen] = sheet;
        }
        Describer { graph, labels, references, current: current_sheet(design), units }
    }

    fn design(&self) -> &'g Design<'a> {
        self.graph.design
    }

    /// `ERC_ITEM::getItemDescription`: the item's sheet, if it has one, is made current while the item is described.
    pub fn describe(&mut self, item: ItemRef, sheet: Option<usize>) -> String {
        let design = self.design();
        match sheet {
            Some(sheet) if sheet != self.current => {
                self.references[design.sheets[sheet].screen] = sheet;
                let text = self.description(item, sheet);
                let current = self.current;
                self.references[design.sheets[current].screen] = current;
                text
            }
            _ => self.description(item, self.current),
        }
    }

    /// `GetItemDescription( aUnitsProvider, true )` with `sheet` as the current sheet.
    fn description(&self, item: ItemRef, sheet: usize) -> String {
        let design = self.design();
        let screen = design.screen(item.screen);
        let schematic_item = &screen.items[item.index];
        let reference = |symbol| design.symbol_ref(item.screen, symbol, self.references[item.screen], false);
        match (schematic_item, item.part) {
            (SchItem::Symbol(symbol), Part::Whole) => {
                format!("Symbol {} [{}]", ellipsize_menu_text(&reference(symbol)), ellipsize_menu_text(&symbol.lib_id.item_name))
            }
            (SchItem::Symbol(symbol), Part::Pin(pin)) => {
                let lib = design.lib_symbol(item.screen, symbol);
                let lib_pin = symbol.pins[pin].lib_pin.and_then(|i| lib.and_then(|l| l.items.get(i))).and_then(|lib_item| match lib_item {
                    LibItem::Pin(p) => Some(p),
                    _ => None,
                });
                let Some(lib_pin) = lib_pin else {
                    return format!("Pin {}", symbol.pins[pin].number);
                };
                let alt = &symbol.pins[pin].alt;
                let (name, kind, shape) = match lib_pin.alternates.get(alt).filter(|_| !alt.is_empty()) {
                    Some(a) => (a.name.clone(), a.kind, a.shape),
                    None => (lib_pin.name.clone(), lib_pin.kind, lib_pin.shape),
                };
                let name = unescape_string(if name == "~" { "" } else { &name });
                let hidden = if lib_pin.visible { "Pin" } else { "Hidden pin" };
                let pin_text = if name.is_empty() {
                    format!("{hidden} {} [{}, {}]", lib_pin.number, pin_type_text(kind), pin_shape_text(shape))
                } else {
                    format!("{hidden} {} [{name}, {}, {}]", lib_pin.number, pin_type_text(kind), pin_shape_text(shape))
                };
                format!("Symbol {} {pin_text}", unescape_string(&reference(symbol)))
            }
            (SchItem::Symbol(symbol), Part::Field(field)) => {
                let field = &symbol.fields[field];
                field_description(design, field, &field.display_name(), sheet)
            }
            (SchItem::Sheet(sheet_item), Part::Whole) => {
                let name = sheet_item.field(FieldId::SheetName).map_or(String::new(), |f| shown_text(design, &f.text.text, sheet));
                format!("Hierarchical Sheet '{name}'")
            }
            (SchItem::Sheet(sheet_item), Part::SheetPin(pin)) => {
                format!("Hierarchical Sheet Pin '{}'", shown_text(design, &sheet_item.pins[pin].text.text, sheet))
            }
            (SchItem::Sheet(sheet_item), Part::Field(field)) => {
                let field = &sheet_item.fields[field];
                field_description(design, field, &field.display_name(), sheet)
            }
            (SchItem::Label(label), Part::Field(field)) => {
                let field = &label.fields[field];
                let content = self.labels.shown_text(item.screen, item.index, &field.text.text, sheet, 0);
                described_field(&content, &label_field_name(field))
            }
            (SchItem::Label(label), _) => {
                let text = self.labels.shown_text(item.screen, item.index, &label.text.text, sheet, 0);
                match label.kind {
                    LabelKind::Local => format!("Label '{text}'"),
                    LabelKind::Global => format!("Global Label '{text}'"),
                    LabelKind::Hierarchical => format!("Hierarchical Label '{text}'"),
                    LabelKind::Directive => match label.fields.first() {
                        None => "Directive Label".to_string(),
                        Some(field) => {
                            let content = self.labels.shown_text(item.screen, item.index, &field.text.text, sheet, 0);
                            if content.is_empty() {
                                format!("Directive Label [{} (empty)]", unescape_string(&label_field_name(field)))
                            } else {
                                format!("Directive Label [{} {content}]", unescape_string(&label_field_name(field)))
                            }
                        }
                    },
                }
            }
            (SchItem::Line(line), _) => {
                let kind = match line.layer {
                    LineLayer::Wire => "Wire",
                    LineLayer::Bus => "Bus",
                    LineLayer::Notes => "Graphic Line",
                };
                let direction = if line.start.x == line.end.x {
                    "Vertical "
                } else if line.start.y == line.end.y {
                    "Horizontal "
                } else {
                    ""
                };
                let length = f64::hypot(f64::from(line.end.x - line.start.x), f64::from(line.end.y - line.start.y));
                format!("{direction}{kind}, length {}", self.units.message_text(length))
            }
            (SchItem::BusEntry(_), _) => "Bus to wire entry".to_string(),
            (SchItem::Junction(_), _) => "Junction".to_string(),
            (SchItem::NoConnect(_), _) => "No Connect".to_string(),
            (SchItem::Text(text), _) => format!("Graphic Text '{}'", shown_text(design, &text.text.text, sheet)),
            (SchItem::TextBox(text), _) => format!("Text box '{}'", shown_text(design, &text.text.text, sheet)),
            _ => String::new(),
        }
    }

    /// `GetPosition`.
    pub fn position(&self, item: ItemRef) -> V2 {
        item_position(self.graph, item)
    }
}

/// `SCH_ITEM::GetPosition` of an item or a part of it.
pub fn item_position(graph: &ConnectionGraph, item: ItemRef) -> V2 {
    let screen = graph.design.screen(item.screen);
    let first = graph.table.first[item.screen][item.index];
    match (&screen.items[item.index], item.part) {
        (_, Part::Pin(pin) | Part::SheetPin(pin)) => graph.table.items[first.expect("a pin has an item") + pin].start,
        (SchItem::Symbol(symbol), Part::Field(field)) => symbol.fields[field].text.pos,
        (SchItem::Sheet(sheet), Part::Field(field)) => sheet.fields[field].text.pos,
        (SchItem::Label(label), Part::Field(field)) => label.fields[field].text.pos,
        (SchItem::Symbol(symbol), _) => symbol.position,
        (SchItem::Sheet(sheet), _) => sheet.position,
        (SchItem::Label(label), _) => label.text.pos,
        (SchItem::Line(line), _) => line.start,
        (SchItem::BusEntry(entry), _) => entry.position,
        (SchItem::Junction(junction), _) => junction.position,
        (SchItem::NoConnect(nc), _) => nc.position,
        (SchItem::Text(text), _) => text.text.pos,
        (SchItem::TextBox(text), _) => text.start,
        _ => V2::ZERO,
    }
}

/// `SCH_FIELD::GetItemDescription`.
fn field_description(design: &Design, field: &Field, name: &str, sheet: usize) -> String {
    described_field(&shown_text(design, &field.text.text, sheet), name)
}

fn described_field(content: &str, name: &str) -> String {
    if content.is_empty() {
        format!("Field {} (empty)", unescape_string(name))
    } else {
        format!("Field {} '{content}'", unescape_string(name))
    }
}

/// `SCH_FIELD::GetName` for a field of a label: `SCH_LABEL_BASE::GetDefaultFieldName`.
pub(super) fn label_field_name(field: &Field) -> String {
    match field.name.as_str() {
        "Intersheetrefs" => "Sheet References".to_string(),
        "Netclass" => "Net Class".to_string(),
        "" => "Field".to_string(),
        name => name.to_string(),
    }
}
