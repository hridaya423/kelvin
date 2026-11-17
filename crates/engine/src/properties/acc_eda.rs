// Getters and setters of EDA_ITEM, EDA_TEXT and EDA_SHAPE (common/eda_item.cpp, common/eda_text.cpp, common/eda_shape.cpp).

use crate::geom::V2;
use crate::pcb::shape::{EdaShape, FillType, LineStyle, ShapeType, StrokeColor};
use crate::pcb::trigo::EdaAngle;

use super::access::*;
use super::core::Accessor;
use super::item::{ItemMut, ItemRef};
use super::value::{Rgba, Value};

pub fn accessor(class: &str, name: &str) -> Option<Accessor> {
    match class {
        "EDA_ITEM" => eda_item(name),
        "EDA_TEXT" => eda_text(name),
        "EDA_SHAPE" => eda_shape(name),
        _ => None,
    }
}

fn eda_item(name: &str) -> Option<Accessor> {
    match name {
        "Type" => read_only(|_, i| Ok(Value::Enum(kicad_t(i)))),
        _ => None,
    }
}

/// `KICAD_T` of `EDA_ITEM::Type`, from `include/core/typeinfo.h`.
pub fn kicad_t(item: &ItemRef) -> i32 {
    use super::item::Kind::*;
    match item.kind() {
        Footprint => 3,
        Pad => 4,
        PcbShape => 5,
        ReferenceImage => 6,
        PcbField => 7,
        TuningPattern => 8,
        PcbText => 9,
        PcbTextBox => 10,
        PcbTable => 11,
        PcbTableCell => 12,
        PcbTrack => 13,
        PcbVia => 14,
        PcbArc => 15,
        Barcode => 18,
        DimAligned => 19,
        DimLeader => 20,
        DimCenter => 21,
        DimRadial => 22,
        DimOrthogonal => 23,
        Target => 24,
        Zone => 25,
        PcbGroup => 28,
        Point => 30,
        LibSymbol => 50,
        SchShape => 51,
        SchField => 52,
        SchText => 53,
        SchTextBox => 54,
        SchPin | SchSymbolPin => 55,
        SchJunction => 57,
        SchNoConnect => 58,
        SchBusWireEntry => 59,
        SchBusBusEntry => 60,
        SchLine => 61,
        SchBitmap => 62,
        SchTable => 63,
        SchTableCell => 64,
        SchLabel => 65,
        SchGlobalLabel => 66,
        SchHierLabel => 67,
        SchRuleArea => 68,
        SchDirectiveLabel => 69,
        SchSymbol => 70,
        SchGroup => 71,
        SchSheetPin => 72,
        SchSheet => 73,
    }
}

fn h_align(value: i32) -> crate::pcb::text::HAlign {
    match value {
        -1 => crate::pcb::text::HAlign::Left,
        1 => crate::pcb::text::HAlign::Right,
        _ => crate::pcb::text::HAlign::Center,
    }
}

fn v_align(value: i32) -> crate::pcb::text::VAlign {
    match value {
        -1 => crate::pcb::text::VAlign::Top,
        1 => crate::pcb::text::VAlign::Bottom,
        _ => crate::pcb::text::VAlign::Center,
    }
}

fn sch_h_align(value: i32) -> crate::sch::common::HAlign {
    match value {
        -1 => crate::sch::common::HAlign::Left,
        1 => crate::sch::common::HAlign::Right,
        _ => crate::sch::common::HAlign::Center,
    }
}

fn sch_v_align(value: i32) -> crate::sch::common::VAlign {
    match value {
        -1 => crate::sch::common::VAlign::Top,
        1 => crate::sch::common::VAlign::Bottom,
        _ => crate::sch::common::VAlign::Center,
    }
}

fn eda_text(name: &str) -> Option<Accessor> {
    match name {
        "Orientation" => read_write(
            |_, i| {
                Ok(Value::Double(match text_ref(i) {
                    TextRef::Pcb(t) => t.angle.degrees(),
                    TextRef::Sch(t) => t.angle,
                }))
            },
            |_, i, v| {
                let degrees = double(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => t.set_text_angle(EdaAngle(degrees)),
                    TextMut::Sch(t) => t.angle = degrees,
                }
                Ok(())
            },
        ),
        "Text" => read_write(
            |_, i| {
                Ok(Value::Str(match text_ref(i) {
                    TextRef::Pcb(t) => t.text.clone(),
                    TextRef::Sch(t) => t.text.clone(),
                }))
            },
            |_, i, v| {
                let text = string(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        if t.text != text {
                            t.text = text;
                            t.render_cache = None;
                        }
                    }
                    TextMut::Sch(t) => t.text = text,
                }
                Ok(())
            },
        ),
        "Font" => partial(
            |_, i| {
                Ok(Value::Str(match text_ref(i) {
                    TextRef::Pcb(t) if t.font_name.is_empty() => "KiCad Font".to_string(),
                    TextRef::Pcb(t) => t.font_name.clone(),
                    TextRef::Sch(t) if t.font.is_empty() => "Default Font".to_string(),
                    TextRef::Sch(t) => t.font.clone(),
                }))
            },
            |_, i, v| {
                let font = string(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => t.font_name = if font == "KiCad Font" { String::new() } else { font },
                    TextMut::Sch(t) => t.font = if font == "Default Font" { String::new() } else { font },
                }
                Ok(())
            },
            "font lookup (KIFONT::FONT::GetFont) and the italic and bold flags a stroke font changes",
        ),
        "Auto Thickness" => partial(
            |_, i| {
                Ok(Value::Bool(match text_ref(i) {
                    TextRef::Pcb(t) => t.stroke_width == 0,
                    TextRef::Sch(t) => t.thickness == 0,
                }))
            },
            |_, i, v| {
                let auto = boolean(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        if (t.stroke_width == 0) != auto {
                            t.stroke_width = if auto { 0 } else { t.effective_pen_width() };
                            t.render_cache = None;
                        }
                    }
                    TextMut::Sch(t) => {
                        if (t.thickness == 0) != auto && auto {
                            t.thickness = 0;
                        }
                    }
                }
                Ok(())
            },
            "the schematic pen width that turning auto thickness off takes (GetEffectiveTextPenWidth with the default line width)",
        ),
        "Thickness" => read_write(
            |_, i| {
                Ok(Value::Int(match text_ref(i) {
                    TextRef::Pcb(t) if t.stroke_width == 0 => t.effective_pen_width(),
                    TextRef::Pcb(t) => t.stroke_width,
                    TextRef::Sch(t) => t.thickness,
                }))
            },
            |_, i, v| {
                let width = int(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        t.stroke_width = width;
                        t.render_cache = None;
                    }
                    TextMut::Sch(t) => t.thickness = width,
                }
                Ok(())
            },
        ),
        "Italic" => read_write(
            |_, i| Ok(Value::Bool(match text_ref(i) {
                TextRef::Pcb(t) => t.italic,
                TextRef::Sch(t) => t.italic,
            })),
            |_, i, v| {
                let flag = boolean(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        t.italic = flag;
                        t.render_cache = None;
                    }
                    TextMut::Sch(t) => t.italic = flag,
                }
                Ok(())
            },
        ),
        "Bold" => read_write(
            |_, i| Ok(Value::Bool(match text_ref(i) {
                TextRef::Pcb(t) => t.bold,
                TextRef::Sch(t) => t.bold,
            })),
            |_, i, v| {
                let flag = boolean(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        t.bold = flag;
                        t.render_cache = None;
                    }
                    TextMut::Sch(t) => t.bold = flag,
                }
                Ok(())
            },
        ),
        "Mirrored" => read_write(
            |_, i| Ok(Value::Bool(match text_ref(i) {
                TextRef::Pcb(t) => t.mirrored,
                TextRef::Sch(t) => t.mirrored,
            })),
            |_, i, v| {
                let flag = boolean(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        t.mirrored = flag;
                        t.render_cache = None;
                    }
                    TextMut::Sch(t) => t.mirrored = flag,
                }
                Ok(())
            },
        ),
        "Visible" => read_write(
            |_, i| Ok(Value::Bool(match text_ref(i) {
                TextRef::Pcb(t) => t.visible,
                TextRef::Sch(t) => t.visible,
            })),
            |_, i, v| {
                let flag = boolean(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        t.visible = flag;
                        t.render_cache = None;
                    }
                    TextMut::Sch(t) => t.visible = flag,
                }
                Ok(())
            },
        ),
        "Width" => read_write(
            |_, i| Ok(Value::Int(match text_ref(i) {
                TextRef::Pcb(t) => t.size.x,
                TextRef::Sch(t) => t.size.x,
            })),
            |_, i, v| {
                let width = int(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        t.size.x = crate::pcb::text::clamp_text_size(width);
                        t.render_cache = None;
                    }
                    TextMut::Sch(t) => t.size.x = width,
                }
                Ok(())
            },
        ),
        "Height" => read_write(
            |_, i| Ok(Value::Int(match text_ref(i) {
                TextRef::Pcb(t) => t.size.y,
                TextRef::Sch(t) => t.size.y,
            })),
            |_, i, v| {
                let height = int(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        t.size.y = crate::pcb::text::clamp_text_size(height);
                        t.render_cache = None;
                    }
                    TextMut::Sch(t) => t.size.y = height,
                }
                Ok(())
            },
        ),
        "Horizontal Justification" => read_write(
            |_, i| Ok(Value::Enum(match text_ref(i) {
                TextRef::Pcb(t) => t.h_align as i32,
                TextRef::Sch(t) => match t.h_align {
                    crate::sch::common::HAlign::Left => -1,
                    crate::sch::common::HAlign::Center => 0,
                    crate::sch::common::HAlign::Right => 1,
                },
            })),
            |_, i, v| {
                let value = int(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        t.h_align = h_align(value);
                        t.render_cache = None;
                    }
                    TextMut::Sch(t) => t.h_align = sch_h_align(value),
                }
                Ok(())
            },
        ),
        "Vertical Justification" => read_write(
            |_, i| Ok(Value::Enum(match text_ref(i) {
                TextRef::Pcb(t) => t.v_align as i32,
                TextRef::Sch(t) => match t.v_align {
                    crate::sch::common::VAlign::Top => -1,
                    crate::sch::common::VAlign::Center => 0,
                    crate::sch::common::VAlign::Bottom => 1,
                },
            })),
            |_, i, v| {
                let value = int(v);
                match text_mut(i) {
                    TextMut::Pcb(t) => {
                        t.v_align = v_align(value);
                        t.render_cache = None;
                    }
                    TextMut::Sch(t) => t.v_align = sch_v_align(value),
                }
                Ok(())
            },
        ),
        "Color" => partial(
            |_, i| match text_ref(i) {
                TextRef::Sch(t) => Ok(Value::Color(Rgba { r: t.color.r, g: t.color.g, b: t.color.b, a: t.color.a })),
                TextRef::Pcb(_) => Ok(Value::Color(Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 })),
            },
            |_, i, v| {
                let Value::Color(c) = v else { wrong_item() };
                if let TextMut::Sch(t) = text_mut(i) {
                    t.color = crate::sch::common::Color { r: c.r, g: c.g, b: c.b, a: c.a };
                }
                Ok(())
            },
            "board text colour: the board model keeps none",
        ),
        "Hyperlink" => partial(
            |_, i| Ok(Value::Str(match text_ref(i) {
                TextRef::Sch(t) => t.hyperlink.clone(),
                TextRef::Pcb(_) => String::new(),
            })),
            |_, i, v| {
                let link = string(v);
                if let TextMut::Sch(t) = text_mut(i) {
                    t.hyperlink = link;
                }
                Ok(())
            },
            "board text hyperlink: the board model keeps none",
        ),
        _ => None,
    }
}

fn pcb_shape<'a>(item: &'a ItemRef) -> Option<&'a EdaShape> {
    match item {
        ItemRef::PcbShape(s) => Some(&s.base),
        ItemRef::PcbTextBox(t) => Some(&t.shape),
        ItemRef::PcbTableCell(c) => Some(&c.textbox.shape),
        _ => None,
    }
}

fn pcb_shape_mut<'a>(item: &'a mut ItemMut) -> Option<&'a mut EdaShape> {
    match item {
        ItemMut::PcbShape(s) => Some(&mut s.base),
        ItemMut::PcbTextBox(t) => Some(&mut t.shape),
        ItemMut::PcbTableCell(c) => Some(&mut c.textbox.shape),
        _ => None,
    }
}

const SCH_SHAPES: &str = "schematic shapes: the schematic model has its own shape type";

fn stroke_color(color: StrokeColor) -> Rgba {
    if color.is_unspecified() {
        Rgba { r: -1.0, g: -1.0, b: -1.0, a: -1.0 }
    } else {
        Rgba { r: f64::from(color.r) / 255.0, g: f64::from(color.g) / 255.0, b: f64::from(color.b) / 255.0, a: color.a }
    }
}

fn to_stroke_color(color: Rgba) -> StrokeColor {
    if color.r < 0.0 {
        StrokeColor::default()
    } else {
        StrokeColor { r: (color.r * 255.0).round() as i32, g: (color.g * 255.0).round() as i32, b: (color.b * 255.0).round() as i32, a: color.a }
    }
}

fn line_style_value(style: LineStyle) -> i32 {
    if style == LineStyle::Default { LineStyle::Solid as i32 } else { style as i32 }
}

fn line_style_from(value: i32) -> LineStyle {
    match value {
        1 => LineStyle::Dash,
        2 => LineStyle::Dot,
        3 => LineStyle::DashDot,
        4 => LineStyle::DashDotDot,
        _ => LineStyle::Solid,
    }
}

/// `GetFillModeProp`: the UI offers none, solid, hatch, reverse hatch and cross-hatch.
fn fill_mode_prop(fill: FillType) -> i32 {
    match fill {
        FillType::NoFill => 0,
        FillType::Hatch => 2,
        FillType::ReverseHatch => 3,
        FillType::CrossHatch => 4,
        _ => 1,
    }
}

fn eda_shape(name: &str) -> Option<Accessor> {
    macro_rules! get {
        ($shape:ident => $e:expr) => {
            |_, i| match pcb_shape(i) {
                Some($shape) => Ok($e),
                None => unported(SCH_SHAPES),
            }
        };
    }
    macro_rules! set {
        ($shape:ident, $v:ident => $e:expr) => {
            |_, i, $v| {
                if let Some($shape) = pcb_shape_mut(i) {
                    $e
                }
                Ok(())
            }
        };
    }
    match name {
        "Shape" => partial_read_only(get!(s => Value::Enum(s.shape as i32)), SCH_SHAPES),
        "Start X" => partial(get!(s => Value::Int(s.start.x)), set!(s, v => s.start.x = int(v)), SCH_SHAPES),
        "Start Y" => partial(get!(s => Value::Int(s.start.y)), set!(s, v => s.start.y = int(v)), SCH_SHAPES),
        "End X" => partial(get!(s => Value::Int(s.end.x)), set!(s, v => s.end.x = int(v)), SCH_SHAPES),
        "End Y" => partial(get!(s => Value::Int(s.end.y)), set!(s, v => s.end.y = int(v)), SCH_SHAPES),
        "Center X" => partial(get!(s => Value::Int(s.start.x)), set!(s, v => s.start.x = int(v)), SCH_SHAPES),
        "Center Y" => partial(get!(s => Value::Int(s.start.y)), set!(s, v => s.start.y = int(v)), SCH_SHAPES),
        "Radius" => partial(
            get!(s => Value::Int(shape_radius(s))),
            set!(s, v => s.end = V2 { x: s.start.x + int(v), y: s.start.y }),
            SCH_SHAPES,
        ),
        "Width" => partial(get!(s => Value::Int(s.end.x - s.start.x)), set!(s, v => s.end.x = s.start.x + int(v)), SCH_SHAPES),
        "Height" => partial(get!(s => Value::Int(s.end.y - s.start.y)), set!(s, v => s.end.y = s.start.y + int(v)), SCH_SHAPES),
        "Corner Radius" => partial(get!(s => Value::Int(s.corner_radius)), set!(s, v => s.set_corner_radius(int(v))), SCH_SHAPES),
        "Line Width" => partial(get!(s => Value::Int(s.stroke.width)), set!(s, v => s.stroke.width = int(v)), SCH_SHAPES),
        "Line Style" => partial(
            get!(s => Value::Enum(line_style_value(s.stroke.style))),
            set!(s, v => s.stroke.style = line_style_from(int(v))),
            SCH_SHAPES,
        ),
        "Line Color" => partial(
            get!(s => Value::Color(stroke_color(s.stroke.color))),
            set!(s, v => if let Value::Color(c) = v { s.stroke.color = to_stroke_color(c) }),
            SCH_SHAPES,
        ),
        "Angle" => partial(get!(s => Value::Angle(s.arc_angle().degrees())), |_, _, _| Ok(()), "EDA_SHAPE::SetArcAngle and the schematic shapes"),
        "Fill" => partial(
            get!(s => Value::Enum(fill_mode_prop(s.fill))),
            set!(s, v => s.fill = match int(v) {
                0 => FillType::NoFill,
                2 => FillType::Hatch,
                3 => FillType::ReverseHatch,
                4 => FillType::CrossHatch,
                _ => FillType::FilledShape,
            }),
            SCH_SHAPES,
        ),
        "Fill Color" => partial_read_only(get!(_s => Value::Color(Rgba { r: -1.0, g: -1.0, b: -1.0, a: -1.0 })), "board shapes keep no fill colour"),
        _ => None,
    }
}

fn shape_radius(shape: &EdaShape) -> i32 {
    let (dx, dy) = match shape.shape {
        ShapeType::Arc => (f64::from(shape.start.x - shape.arc_center.x), f64::from(shape.start.y - shape.arc_center.y)),
        _ => (f64::from(shape.end.x - shape.start.x), f64::from(shape.end.y - shape.start.y)),
    };
    let radius = dx.hypot(dy).min(f64::from(i32::MAX) / 2.0);
    (radius + 0.5).floor().max(1.0) as i32
}
