// Getters and setters of the schematic classes (eeschema/sch_item.cpp, sch_symbol.cpp, sch_field.cpp, sch_line.cpp, sch_junction.cpp, sch_sheet.cpp, sch_text.cpp, sch_textbox.cpp, sch_bitmap.cpp, sch_group.cpp, sch_pin.cpp and the library symbol).

use crate::geom::V2;
use crate::sch::common::Color;
use crate::sch::common::LineStyle;
use crate::sch::field::FieldId;
use crate::sch::items::Line;
use crate::sch::symbol::Symbol;

use super::access::*;
use super::core::Accessor;
use super::item::{ItemMut, ItemRef};
use super::value::{Rgba, Value};

pub fn accessor(class: &str, name: &str) -> Option<Accessor> {
    match class {
        "SCH_ITEM" => sch_item(name),
        "SCH_SYMBOL" => sch_symbol(name),
        "SCH_FIELD" => sch_field(name),
        "SCH_TEXT" | "SCH_TEXTBOX" if name == "Text Size" => text_size(),
        "SCH_TEXTBOX" => sch_textbox(name),
        "SCH_LINE" => sch_line(name),
        "SCH_JUNCTION" => sch_junction(name),
        "SCH_SHEET" => sch_sheet(name),
        "SCH_BITMAP" => sch_bitmap(name),
        "SCH_GROUP" | "EDA_GROUP" if name == "Name" => sch_group_name(),
        "SCH_PIN" => sch_pin(name),
        "LIB_SYMBOL" | "SYMBOL" => lib_symbol(name),
        _ => None,
    }
}

fn rgba(color: Color) -> Value {
    Value::Color(Rgba { r: color.r, g: color.g, b: color.b, a: color.a })
}

fn color(value: Value) -> Color {
    match value {
        Value::Color(c) => Color { r: c.r, g: c.g, b: c.b, a: c.a },
        _ => panic!("the property value is not a colour"),
    }
}

fn text_size() -> Option<Accessor> {
    partial(
        |_, i| match text_ref(i) {
            TextRef::Sch(t) => Ok(Value::Int(t.size.y)),
            TextRef::Pcb(_) => wrong_item(),
        },
        |i, v| {
            if let TextMut::Sch(t) = text_mut(i) {
                let size = int(v);
                t.size = V2 { x: size, y: size };
            }
            Ok(())
        },
        "SCH_ITEM text size: the minimum size clamp and the width of fields (the schematic text keeps one size per axis)",
    )
}

fn sch_item(name: &str) -> Option<Accessor> {
    match name {
        "Unit" => partial(
            |_, i| match i {
                ItemRef::SchSymbol(s) => Ok(Value::Int(s.unit)),
                ItemRef::SchText(t) => Ok(Value::Int(t.unit)),
                ItemRef::SchTextBox(t) => Ok(Value::Int(t.unit)),
                ItemRef::SchPin(p) => Ok(Value::Int(p.unit)),
                _ => unported("a unit for this item kind"),
            },
            |i, v| {
                match i {
                    ItemMut::SchSymbol(s) => s.unit = int(v),
                    ItemMut::SchText(t) => t.unit = int(v),
                    ItemMut::SchTextBox(t) => t.unit = int(v),
                    ItemMut::SchPin(p) => p.unit = int(v),
                    _ => {}
                }
                Ok(())
            },
            "the unit of lib shapes, which the model keeps in the library item",
        ),
        "Body Style" => partial(
            |_, i| match i {
                ItemRef::SchSymbol(s) => Ok(Value::Int(s.body_style)),
                ItemRef::SchText(t) => Ok(Value::Int(t.body_style)),
                ItemRef::SchTextBox(t) => Ok(Value::Int(t.body_style)),
                ItemRef::SchPin(p) => Ok(Value::Int(p.body_style)),
                _ => unported("a body style for this item kind"),
            },
            |i, v| {
                match i {
                    ItemMut::SchSymbol(s) => s.body_style = int(v),
                    ItemMut::SchText(t) => t.body_style = int(v),
                    ItemMut::SchTextBox(t) => t.body_style = int(v),
                    ItemMut::SchPin(p) => p.body_style = int(v),
                    _ => {}
                }
                Ok(())
            },
            "the body style of lib shapes, which the model keeps in the library item",
        ),
        "Private" => partial(
            |_, i| match i {
                ItemRef::SchText(t) => Ok(Value::Bool(t.private)),
                ItemRef::SchTextBox(t) => Ok(Value::Bool(t.private)),
                ItemRef::SchField(f) => Ok(Value::Bool(f.private)),
                ItemRef::SchShape(s) => Ok(Value::Bool(s.private)),
                _ => unported("a private flag for this item kind"),
            },
            |i, v| {
                match i {
                    ItemMut::SchText(t) => t.private = boolean(v),
                    ItemMut::SchTextBox(t) => t.private = boolean(v),
                    ItemMut::SchField(f) => f.private = boolean(v),
                    ItemMut::SchShape(s) => s.private = boolean(v),
                    _ => {}
                }
                Ok(())
            },
            "the private flag of pins and symbols, which the model does not keep",
        ),
        "Locked" => partial_read_only(|_, _| unported("the model keeps no locked flag on schematic items"), "the model keeps no locked flag on schematic items"),
        _ => None,
    }
}

fn symbol_of<'a>(item: &'a ItemRef) -> &'a Symbol {
    match item {
        ItemRef::SchSymbol(s) => s,
        _ => wrong_item(),
    }
}

fn symbol_mut<'a>(item: &'a mut ItemMut) -> &'a mut Symbol {
    match item {
        ItemMut::SchSymbol(s) => s,
        _ => wrong_item(),
    }
}

fn symbol_field<'a>(symbol: &'a Symbol, id: FieldId) -> Option<&'a crate::sch::field::Field> {
    symbol.fields.iter().find(|f| f.id == id)
}

const NO_LIB_SYMBOL: &str = "the cached library symbol of the schematic: the placed symbol holds its key only";

fn sch_symbol(name: &str) -> Option<Accessor> {
    macro_rules! flag {
        ($field:ident) => {
            read_write(|_, i| Ok(Value::Bool(symbol_of(i).$field)), |i, v| {
                symbol_mut(i).$field = boolean(v);
                Ok(())
            })
        };
    }
    match name {
        "Position X" => partial(|_, i| Ok(Value::Int(symbol_of(i).position.x)), |i, v| {
            symbol_mut(i).position.x = int(v);
            Ok(())
        }, "the move of the symbol's fields (SCH_SYMBOL::SetPosition)"),
        "Position Y" => partial(|_, i| Ok(Value::Int(symbol_of(i).position.y)), |i, v| {
            symbol_mut(i).position.y = int(v);
            Ok(())
        }, "the move of the symbol's fields (SCH_SYMBOL::SetPosition)"),
        "Reference" => partial(
            |_, i| Ok(Value::Str(symbol_field(symbol_of(i), FieldId::Reference).map(|f| f.text.text.clone()).unwrap_or_default())),
            |i, v| {
                if let Some(f) = symbol_mut(i).fields.iter_mut().find(|f| f.id == FieldId::Reference) {
                    f.text.text = string(v);
                }
                Ok(())
            },
            "the symbol instance reference of the current sheet path (SCH_SYMBOL::SetRef)",
        ),
        "Value" => read_write(
            |_, i| Ok(Value::Str(symbol_field(symbol_of(i), FieldId::Value).map(|f| f.text.text.clone()).unwrap_or_default())),
            |i, v| {
                if let Some(f) = symbol_mut(i).fields.iter_mut().find(|f| f.id == FieldId::Value) {
                    f.text.text = string(v);
                }
                Ok(())
            },
        ),
        "Unit" => sch_item("Unit"),
        "Body Style" => sch_item("Body Style"),
        "Exclude From Simulation" => flag!(excluded_from_sim),
        "Exclude From Bill of Materials" => flag!(excluded_from_bom),
        "Exclude From Board" => flag!(excluded_from_board),
        "Exclude From Position Files" => flag!(excluded_from_pos_files),
        "Do not Populate" => flag!(dnp),
        "Orientation" | "Mirror X" | "Mirror Y" => partial_read_only(
            |_, _| unported("the symbol transform: the model keeps a matrix, not the orientation enumeration"),
            "the symbol transform: the model keeps a matrix, not the orientation enumeration",
        ),
        "Library Link" | "Library Description" | "Keywords" => partial_read_only(|_, _| unported(NO_LIB_SYMBOL), NO_LIB_SYMBOL),
        _ => None,
    }
}

fn sch_field(name: &str) -> Option<Accessor> {
    match name {
        "Show Field Name" => read_write(
            |_, i| match i {
                ItemRef::SchField(f) => Ok(Value::Bool(f.show_name)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchField(f) = i {
                    f.show_name = boolean(v);
                }
                Ok(())
            },
        ),
        "Allow Autoplacement" => read_write(
            |_, i| match i {
                ItemRef::SchField(f) => Ok(Value::Bool(f.can_autoplace)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchField(f) = i {
                    f.can_autoplace = boolean(v);
                }
                Ok(())
            },
        ),
        "Text Size" => text_size(),
        _ => None,
    }
}

fn sch_textbox(name: &str) -> Option<Accessor> {
    match name {
        "Margin Left" => textbox_margin(0),
        "Margin Top" => textbox_margin(1),
        "Margin Right" => textbox_margin(2),
        "Margin Bottom" => textbox_margin(3),
        "Text Size" => text_size(),
        _ => None,
    }
}

fn textbox_margin(side: usize) -> Option<Accessor> {
    match side {
        0 => read_write(|_, i| margin_of(i, 0), |i, v| set_margin(i, 0, int(v))),
        1 => read_write(|_, i| margin_of(i, 1), |i, v| set_margin(i, 1, int(v))),
        2 => read_write(|_, i| margin_of(i, 2), |i, v| set_margin(i, 2, int(v))),
        _ => read_write(|_, i| margin_of(i, 3), |i, v| set_margin(i, 3, int(v))),
    }
}

fn margin_of(item: &ItemRef, side: usize) -> Result<Value, super::value::PropError> {
    match item {
        ItemRef::SchTextBox(t) => Ok(Value::Int(t.margins[side])),
        _ => wrong_item(),
    }
}

fn set_margin(item: &mut ItemMut, side: usize, value: i32) -> Done {
    if let ItemMut::SchTextBox(t) = item {
        t.margins[side] = value;
    }
    Ok(())
}

fn line_of<'a>(item: &'a ItemRef) -> &'a Line {
    match item {
        ItemRef::SchLine(l) => l,
        _ => wrong_item(),
    }
}

fn line_mut<'a>(item: &'a mut ItemMut) -> &'a mut Line {
    match item {
        ItemMut::SchLine(l) => l,
        _ => wrong_item(),
    }
}

fn wire_style(style: LineStyle) -> i32 {
    match style {
        LineStyle::Default => -1,
        LineStyle::Solid => 0,
        LineStyle::Dash => 1,
        LineStyle::Dot => 2,
        LineStyle::DashDot => 3,
        LineStyle::DashDotDot => 4,
    }
}

fn wire_style_from(value: i32) -> LineStyle {
    match value {
        0 => LineStyle::Solid,
        1 => LineStyle::Dash,
        2 => LineStyle::Dot,
        3 => LineStyle::DashDot,
        4 => LineStyle::DashDotDot,
        _ => LineStyle::Default,
    }
}

fn sch_line(name: &str) -> Option<Accessor> {
    match name {
        "Start X" => read_write(|_, i| Ok(Value::Int(line_of(i).start.x)), |i, v| {
            line_mut(i).start.x = int(v);
            Ok(())
        }),
        "Start Y" => read_write(|_, i| Ok(Value::Int(line_of(i).start.y)), |i, v| {
            line_mut(i).start.y = int(v);
            Ok(())
        }),
        "End X" => read_write(|_, i| Ok(Value::Int(line_of(i).end.x)), |i, v| {
            line_mut(i).end.x = int(v);
            Ok(())
        }),
        "End Y" => read_write(|_, i| Ok(Value::Int(line_of(i).end.y)), |i, v| {
            line_mut(i).end.y = int(v);
            Ok(())
        }),
        "Length" => partial_read_only(
            |_, i| {
                let l = line_of(i);
                let (dx, dy) = ((l.end.x - l.start.x) as f64, (l.end.y - l.start.y) as f64);
                Ok(Value::Double((dx * dx + dy * dy).sqrt()))
            },
            "the length setter of SCH_LINE moves the end point along the line",
        ),
        "Wire Style" | "Line Style" => partial(
            |_, i| Ok(Value::Enum(wire_style(line_of(i).stroke.style))),
            |i, v| {
                line_mut(i).stroke.style = wire_style_from(int(v));
                Ok(())
            },
            "the two style properties differ in how a default style reads: Line Style reports it as solid",
        ),
        "Line Width" => read_write(|_, i| Ok(Value::Int(line_of(i).stroke.width)), |i, v| {
            line_mut(i).stroke.width = int(v);
            Ok(())
        }),
        "Color" => read_write(|_, i| Ok(rgba(line_of(i).stroke.color)), |i, v| {
            line_mut(i).stroke.color = color(v);
            Ok(())
        }),
        _ => None,
    }
}

fn sch_junction(name: &str) -> Option<Accessor> {
    match name {
        "Diameter" => read_write(
            |_, i| match i {
                ItemRef::SchJunction(j) => Ok(Value::Int(j.diameter)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchJunction(j) = i {
                    j.diameter = int(v);
                }
                Ok(())
            },
        ),
        "Color" => read_write(
            |_, i| match i {
                ItemRef::SchJunction(j) => Ok(rgba(j.color)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchJunction(j) = i {
                    j.color = color(v);
                }
                Ok(())
            },
        ),
        _ => None,
    }
}

fn sch_sheet(name: &str) -> Option<Accessor> {
    macro_rules! flag {
        ($field:ident) => {
            read_write(
                |_, i| match i {
                    ItemRef::SchSheet(s) => Ok(Value::Bool(s.$field)),
                    ItemRef::SchRuleArea(s) => Ok(Value::Bool(s.$field)),
                    _ => wrong_item(),
                },
                |i, v| {
                    match i {
                        ItemMut::SchSheet(s) => s.$field = boolean(v),
                        ItemMut::SchRuleArea(s) => s.$field = boolean(v),
                        _ => {}
                    }
                    Ok(())
                },
            )
        };
    }
    match name {
        "Sheet Name" => read_write(
            |_, i| match i {
                ItemRef::SchSheet(s) => Ok(Value::Str(s.fields.iter().find(|f| f.id == FieldId::SheetName).map(|f| f.text.text.clone()).unwrap_or_default())),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchSheet(s) = i {
                    if let Some(f) = s.fields.iter_mut().find(|f| f.id == FieldId::SheetName) {
                        f.text.text = string(v);
                    }
                }
                Ok(())
            },
        ),
        "Border Width" => read_write(
            |_, i| match i {
                ItemRef::SchSheet(s) => Ok(Value::Int(s.border_width)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchSheet(s) = i {
                    s.border_width = int(v);
                }
                Ok(())
            },
        ),
        "Border Color" => read_write(
            |_, i| match i {
                ItemRef::SchSheet(s) => Ok(rgba(s.border_color)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchSheet(s) = i {
                    s.border_color = color(v);
                }
                Ok(())
            },
        ),
        "Background Color" => read_write(
            |_, i| match i {
                ItemRef::SchSheet(s) => Ok(rgba(s.background_color)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchSheet(s) = i {
                    s.background_color = color(v);
                }
                Ok(())
            },
        ),
        "Exclude From Board" => flag!(excluded_from_board),
        "Exclude From Simulation" => flag!(excluded_from_sim),
        "Exclude From Bill of Materials" => flag!(excluded_from_bom),
        "Do not Populate" => flag!(dnp),
        _ => None,
    }
}

fn sch_bitmap(name: &str) -> Option<Accessor> {
    match name {
        "Position X" => read_write(
            |_, i| match i {
                ItemRef::SchBitmap(b) => Ok(Value::Int(b.position.x)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchBitmap(b) = i {
                    b.position.x = int(v);
                }
                Ok(())
            },
        ),
        "Position Y" => read_write(
            |_, i| match i {
                ItemRef::SchBitmap(b) => Ok(Value::Int(b.position.y)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::SchBitmap(b) = i {
                    b.position.y = int(v);
                }
                Ok(())
            },
        ),
        _ => None,
    }
}

fn sch_group_name() -> Option<Accessor> {
    read_write(
        |_, i| match i {
            ItemRef::SchGroup(g) => Ok(Value::Str(g.name.clone())),
            ItemRef::PcbGroup(g) => Ok(Value::Str(g.name.clone())),
            _ => wrong_item(),
        },
        |i, v| {
            match i {
                ItemMut::SchGroup(g) => g.name = string(v),
                ItemMut::PcbGroup(g) => g.name = string(v),
                _ => {}
            }
            Ok(())
        },
    )
}

fn sch_pin(name: &str) -> Option<Accessor> {
    match name {
        "Pin Name" => read_write(
            |_, i| match i {
                ItemRef::SchPin(p) => Ok(Value::Str(p.name.clone())),
                ItemRef::SchSymbolPin(p) => Ok(Value::Str(p.base_name.clone())),
                _ => wrong_item(),
            },
            |i, v| {
                match i {
                    ItemMut::SchPin(p) => p.name = string(v),
                    ItemMut::SchSymbolPin(p) => p.base_name = string(v),
                    _ => {}
                }
                Ok(())
            },
        ),
        "Pin Number" => read_write(
            |_, i| match i {
                ItemRef::SchPin(p) => Ok(Value::Str(p.number.clone())),
                ItemRef::SchSymbolPin(p) => Ok(Value::Str(p.number.clone())),
                _ => wrong_item(),
            },
            |i, v| {
                match i {
                    ItemMut::SchPin(p) => p.number = string(v),
                    ItemMut::SchSymbolPin(p) => p.number = string(v),
                    _ => {}
                }
                Ok(())
            },
        ),
        "Length" => partial(
            |_, i| match i {
                ItemRef::SchPin(p) => Ok(Value::Int(p.length)),
                _ => unported("the length of a placed pin comes from its library pin"),
            },
            |i, v| {
                if let ItemMut::SchPin(p) = i {
                    p.length = int(v);
                }
                Ok(())
            },
            "placed pins take their length from the library pin",
        ),
        "Visible" => partial(
            |_, i| match i {
                ItemRef::SchPin(p) => Ok(Value::Bool(p.visible)),
                _ => unported("the visibility of a placed pin comes from its library pin"),
            },
            |i, v| {
                if let ItemMut::SchPin(p) = i {
                    p.visible = boolean(v);
                }
                Ok(())
            },
            "placed pins take their visibility from the library pin",
        ),
        "Name Text Size" => partial(
            |_, i| match i {
                ItemRef::SchPin(p) => Ok(Value::Int(p.name_text_size)),
                _ => unported("the name size of a placed pin comes from its library pin"),
            },
            |i, v| {
                if let ItemMut::SchPin(p) = i {
                    p.name_text_size = int(v);
                }
                Ok(())
            },
            "placed pins take their text sizes from the library pin",
        ),
        "Number Text Size" => partial(
            |_, i| match i {
                ItemRef::SchPin(p) => Ok(Value::Int(p.number_text_size)),
                _ => unported("the number size of a placed pin comes from its library pin"),
            },
            |i, v| {
                if let ItemMut::SchPin(p) = i {
                    p.number_text_size = int(v);
                }
                Ok(())
            },
            "placed pins take their text sizes from the library pin",
        ),
        _ => None,
    }
}

/// `SCH_SYMBOL` answers the `SYMBOL` pin display properties from its library symbol, which `ItemRef::SchSymbol` does
/// not hold.
const PLACED_SYMBOL: &str = "the library symbol of the placed symbol";

fn lib_symbol(name: &str) -> Option<Accessor> {
    macro_rules! flag {
        ($field:ident) => {
            read_write(
                |_, i| match i {
                    ItemRef::LibSymbol(s) => Ok(Value::Bool(s.$field)),
                    ItemRef::SchSymbol(_) => unported(PLACED_SYMBOL),
                    _ => wrong_item(),
                },
                |i, v| {
                    if let ItemMut::LibSymbol(s) = i {
                        s.$field = boolean(v);
                    }
                    Ok(())
                },
            )
        };
    }
    match name {
        "Keywords" => read_write(
            |_, i| match i {
                ItemRef::LibSymbol(s) => Ok(Value::Str(s.keywords.clone())),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::LibSymbol(s) = i {
                    s.keywords = string(v);
                }
                Ok(())
            },
        ),
        "Exclude from Simulation" => flag!(excluded_from_sim),
        "Exclude from Board" => flag!(excluded_from_board),
        "Exclude from Bill of Materials" => flag!(excluded_from_bom),
        "Exclude from Position Files" => flag!(excluded_from_pos_files),
        "Show Pin Number" | "Pin numbers" => flag!(show_pin_numbers),
        "Show Pin Name" | "Pin names" => flag!(show_pin_names),
        "Pin Name Position Offset" => read_write(
            |_, i| match i {
                ItemRef::LibSymbol(s) => Ok(Value::Int(s.pin_name_offset)),
                ItemRef::SchSymbol(_) => unported(PLACED_SYMBOL),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::LibSymbol(s) = i {
                    s.pin_name_offset = int(v);
                }
                Ok(())
            },
        ),
        "Number of Symbol Units" => partial(
            |_, i| match i {
                ItemRef::LibSymbol(s) => Ok(Value::Int(s.unit_count)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::LibSymbol(s) = i {
                    s.unit_count = int(v);
                }
                Ok(())
            },
            "LIB_SYMBOL::SetUnitCount removes the pins and shapes of the removed units",
        ),
        _ => None,
    }
}
