// Port of KiCad 10.0.8 GetBoundingBox and GetPenWidth of the schematic items: common/eda_shape.cpp (getBoundingBox,
// computeArcBBox), eeschema/pin_layout_cache.cpp (GetPinBoundingBox without the electrical type, recomputeExtentsCache,
// getUntransformedPinNameBox, getUntransformedPinNumberBox), eeschema/lib_symbol.cpp (GetBodyBoundingBox,
// GetUnitBoundingBox, GetDummy), eeschema/sch_symbol.cpp, sch_field.cpp, sch_text.cpp, sch_label.cpp, sch_sheet.cpp,
// sch_line.cpp, sch_junction.cpp, sch_no_connect.cpp, sch_bus_entry.cpp, sch_table.cpp, sch_group.cpp and
// common/reference_image.cpp.

use crate::font::text::pen_size_for_normal;
use crate::font::{Font, Metrics};
use crate::geom::box2::Box2I;
use crate::geom::eda_angle::{ANGLE_90, ANGLE_270};
use crate::geom::util::ki_round;
use crate::geom::{V2, V2L};
use crate::sch::common::{EdaText, FillType};
use crate::sch::items::LineLayer;
use crate::sch::label::{Label, LabelKind};
use crate::sch::lib_symbol::{LibItem, LibSymbol, Pin, PinOrientation, PinShape, PinType};
use crate::sch::screen::SchItem;
use crate::sch::shape::{Shape, ShapeKind, normalize_degrees};
use crate::sch::sheet::Sheet;
use crate::sch::symbol::{Symbol, Transform};
use crate::sch::text::TextBox;

use crate::sch::plot::eda_text::{self, effective_text_pen_width, rotate_point, text_angle};
use crate::sch::plot::field::field_bounding_box;
use crate::sch::plot::pin::{format_stacked_pin_for_display, pin_draw_orient, wx_string_split};
use crate::sch::plot::resolve::FieldOwner;
use crate::sch::plot::shape::bezier_points;
use crate::sch::plot::{DEFAULT_TEXT_OFFSET_RATIO, MILS, PlotContext, transform_coordinate};

pub const SCH_SHAPE_T: i32 = 51;
pub const SCH_MARKER_T: i32 = 56;
pub const SCH_LINE_T: i32 = 61;
pub const SCH_LABEL_T: i32 = 65;
pub const SCH_GLOBAL_LABEL_T: i32 = 66;
pub const SCH_HIER_LABEL_T: i32 = 67;
pub const SCH_DIRECTIVE_LABEL_T: i32 = 69;
pub const SCH_SYMBOL_T: i32 = 70;
pub const SCH_SHEET_T: i32 = 73;
const DEFAULT_NOCONNECT_SIZE: i32 = 48 * MILS;
const TARGET_PIN_RADIUS: i32 = 15 * MILS;

/// `int( aItem->Type() )`, the first coordinate of the screen's R-tree.
pub fn kicad_type(item: &SchItem) -> i32 {
    SCH_SHAPE_T + item.type_rank() as i32
}

fn by_corners(a: V2, b: V2) -> Box2I {
    Box2I::by_corners(a, b)
}

fn point_box(p: V2) -> Box2I {
    Box2I::new(p, V2L::new(0, 0))
}

/// `EDA_SHAPE::getBoundingBox` for a shape in its own coordinates.
pub fn shape_bbox(shape: &Shape) -> Box2I {
    let mut bbox = Box2I::default();
    match shape.kind {
        ShapeKind::Rectangle => {
            for p in [shape.start, V2::new(shape.end.x, shape.start.y), shape.end, V2::new(shape.start.x, shape.end.y)] {
                bbox.merge_point(p);
            }
        }
        ShapeKind::Circle => {
            bbox.set_origin(shape.start);
            let radius = shape.radius();
            bbox.inflate(radius, radius);
        }
        ShapeKind::Arc => {
            bbox.set_origin(shape.start);
            bbox.merge_point(shape.end);
            if shape.fill.kind != FillType::None {
                bbox.merge_point(shape.arc_center);
            }
            let radius = shape.radius();
            let (t1, t2) = shape.calc_arc_angles();
            let (t1, t2) = (normalize_degrees(t1), normalize_degrees(t2));
            let c = shape.arc_center;
            let (right, down, left, up) =
                (V2::new(c.x + radius, c.y), V2::new(c.x, c.y + radius), V2::new(c.x - radius, c.y), V2::new(c.x, c.y - radius));
            if t2 > t1 {
                if t1 < 0.0 && t2 > 0.0 {
                    bbox.merge_point(right);
                }
                if t1 < 90.0 && t2 > 90.0 {
                    bbox.merge_point(down);
                }
                if t1 < 180.0 && t2 > 180.0 {
                    bbox.merge_point(left);
                }
                if t1 < 270.0 && t2 > 270.0 {
                    bbox.merge_point(up);
                }
            } else {
                if t1 < 0.0 || t2 > 0.0 {
                    bbox.merge_point(right);
                }
                if t1 < 90.0 || t2 > 90.0 {
                    bbox.merge_point(down);
                }
                if t1 < 180.0 || t2 > 180.0 {
                    bbox.merge_point(left);
                }
                if t1 < 270.0 || t2 > 270.0 {
                    bbox.merge_point(up);
                }
            }
        }
        ShapeKind::Poly => {
            for &p in &shape.points {
                bbox.merge_point(p);
            }
        }
        ShapeKind::Bezier => {
            for p in bezier_points(shape.start, shape.bezier_c1, shape.bezier_c2, shape.end) {
                bbox.merge_point(p);
            }
        }
    }
    let half = shape.stroke.width.max(0) / 2;
    bbox.inflate(half, half);
    bbox.normalize();
    bbox
}

pub(super) fn text_box_bbox(text_box: &TextBox) -> Box2I {
    let mut shape = Shape::new(ShapeKind::Rectangle, text_box.uuid);
    shape.start = text_box.start;
    shape.end = text_box.end;
    shape.stroke = text_box.stroke;
    shape_bbox(&shape)
}

/// `SCH_TEXT::GetBoundingBox`.
pub(super) fn text_bbox(text: &EdaText, shown: &str, ctx: &PlotContext, metrics: &crate::font::Metrics) -> Box2I {
    let mut bbox = eda_text::text_box(text, shown, ctx.render.default_font(), -1, metrics);
    if text.angle != 0.0 {
        let pos = rotate_point(bbox.origin(), text.pos, text_angle(text));
        let end = rotate_point(bbox.end(), text.pos, text_angle(text));
        bbox.set_origin(pos);
        bbox.set_end(end);
    }
    bbox.normalize();
    bbox
}

/// `PIN_LAYOUT_CACHE::recomputeExtentsCache`.
fn pin_text_extents(text: &str, size: i32, font: &Font) -> V2 {
    let measure = |text: &str| {
        font.string_boundary_limits(text, V2::new(size, size), pen_size_for_normal(size), false, false, &Metrics::DEFAULT)
    };
    if text.starts_with('[') && text.ends_with(']') && text.contains('\n') {
        let lines = wx_string_split(&text[1..text.len() - 1], '\n');
        if lines.len() > 1 {
            let line_spacing = ki_round(size as f64 * 1.3);
            let max_width = lines.iter().map(|line| measure(line.trim_matches([' ', '\t', '\r', '\n'])).x).fold(0, i32::max);
            let total_height = size + (lines.len() as i32 - 1) * line_spacing;
            let brace_width = size / 3;
            return V2::new(max_width + brace_width * 4, total_height + size / 3);
        }
    }
    measure(text)
}

/// The name and number boxes of `GetPinBoundingBox` for a pin outside a schematic, before the pin orientation.
fn pin_text_boxes(pin: &Pin, lib: &LibSymbol, font: &Font) -> Vec<Box2I> {
    let mut boxes = Vec::new();
    if !pin.visible {
        return boxes;
    }
    let name_offset = if lib.show_pin_names { lib.pin_name_offset } else { 0 };
    let text_offset = ki_round(24.0 * DEFAULT_TEXT_OFFSET_RATIO) * MILS;
    if !pin.name.is_empty() && lib.show_pin_names {
        let extents = pin_text_extents(&pin.name, pin.name_text_size, font);
        let mut name_box;
        if name_offset > 0 {
            name_box = Box2I::by_center(V2::new(pin.length, 0), extents.to_v2l());
            name_box.move_by(V2::new(extents.x / 2 + name_offset, 0));
        } else {
            name_box = Box2I::by_center(V2::new(pin.length / 2, 0), extents.to_v2l());
            name_box.move_by(V2::new(0, -extents.y / 2 - text_offset));
        }
        boxes.push(name_box);
    }
    if !pin.number.is_empty() && lib.show_pin_numbers {
        let number = format_stacked_pin_for_display(&pin.number, pin.length, pin.number_text_size, font, &Metrics::DEFAULT);
        let extents = pin_text_extents(&number, pin.number_text_size, font);
        let mut number_box = Box2I::by_center(V2::new(pin.length / 2, 0), extents.to_v2l());
        let show_both = name_offset == 0 && !pin.name.is_empty() && lib.show_pin_names;
        let offset = extents.y / 2 + text_offset;
        number_box.move_by(V2::new(0, if show_both { offset } else { -offset }));
        boxes.push(number_box);
    }
    boxes
}

/// `PIN_LAYOUT_CACHE::GetPinBoundingBox( false, aIncludeNameAndNumber, false )` of a library pin, which is dangling.
/// `texts` holds the parent symbol and the font of the name and number when they count.
fn pin_bbox(pin: &Pin, texts: Option<(&LibSymbol, &Font)>) -> Box2I {
    let deco_size = pin.number_text_size / 2;
    let int_deco_size = if pin.name_text_size != 0 { pin.name_text_size / 2 } else { pin.number_text_size / 2 };
    let invert = || Box2I::by_center(V2::new(-deco_size, 0), V2L::new(2 * deco_size as i64, 2 * deco_size as i64));
    let low = || by_corners(V2::new(-deco_size * 2, -deco_size * 2), V2::ZERO);
    let clock = || by_corners(V2::new(0, -int_deco_size), V2::new(int_deco_size, int_deco_size));
    let deco = match pin.shape {
        PinShape::Inverted => Some(invert()),
        PinShape::Clock => Some(clock()),
        PinShape::InvertedClock => {
            let mut b = invert();
            b.merge(&clock());
            Some(b)
        }
        PinShape::InputLow => Some(low()),
        PinShape::FallingEdgeClock | PinShape::ClockLow => {
            let mut b = low();
            b.merge(&clock());
            Some(b)
        }
        PinShape::NonLogic => Some(Box2I::by_center(V2::ZERO, V2L::new(2 * deco_size as i64, 2 * deco_size as i64))),
        PinShape::Line | PinShape::OutputLow => None,
    };
    let mut bbox = by_corners(V2::ZERO, V2::new(pin.length, 0));
    if let Some(mut deco) = deco {
        deco.move_by(V2::new(pin.length, 0));
        bbox.merge(&deco);
    }
    if let Some((lib, font)) = texts {
        for text_box in pin_text_boxes(pin, lib, font) {
            bbox.merge(&text_box);
        }
    }
    match pin_draw_orient(pin.orientation, &Transform::IDENTITY) {
        PinOrientation::Up => {
            let c1 = rotate_point(V2::new(bbox.left(), bbox.top()), V2::ZERO, ANGLE_90);
            let c2 = rotate_point(V2::new(bbox.right(), bbox.bottom()), V2::ZERO, ANGLE_90);
            bbox = by_corners(c1, c2);
        }
        PinOrientation::Down => {
            let mut c1 = rotate_point(V2::new(bbox.left(), bbox.top()), V2::ZERO, ANGLE_270);
            let mut c2 = rotate_point(V2::new(bbox.right(), bbox.bottom()), V2::ZERO, ANGLE_270);
            c1.x = -c1.x;
            c2.x = -c2.x;
            bbox = by_corners(c1, c2);
        }
        PinOrientation::Left => {
            let shift = -bbox.center().x * 2;
            bbox.move_by(V2::new(shift, 0));
        }
        PinOrientation::Right => {}
    }
    bbox.move_by(pin.position);
    if !matches!(pin.kind, PinType::Nc | PinType::Nic) {
        bbox.merge(&Box2I::by_center(pin.position, V2L::new(2 * TARGET_PIN_RADIUS as i64, 2 * TARGET_PIN_RADIUS as i64)));
    }
    bbox.normalize();
    bbox.inflate(1, 1);
    bbox
}

fn lib_item_selected(unit: i32, body_style: i32, item_unit: i32, item_body_style: i32) -> bool {
    !(item_unit > 0 && unit > 0 && unit != item_unit) && !(item_body_style > 0 && body_style > 0 && body_style != item_body_style)
}

/// `LIB_SYMBOL::GetBodyBoundingBox( aUnit, aBodyStyle, true, false )`.
/// `SCH_PIN::GetPinRoot` of a library pin.
fn pin_root(pin: &Pin) -> V2 {
    match pin.orientation {
        PinOrientation::Right => pin.position + V2::new(pin.length, 0),
        PinOrientation::Left => pin.position + V2::new(-pin.length, 0),
        PinOrientation::Up => pin.position + V2::new(0, -pin.length),
        PinOrientation::Down => pin.position + V2::new(0, pin.length),
    }
}

/// `LIB_SYMBOL::GetBodyBoundingBox` without private items.
pub fn lib_body_bbox(lib: &LibSymbol, unit: i32, body_style: i32, include_pins: bool, ctx: &PlotContext) -> Box2I {
    let mut bbox = Box2I::default();
    let metrics = crate::font::Metrics::DEFAULT;
    for item in &lib.items {
        if !lib_item_selected(unit, body_style, item.unit(), item.body_style()) {
            continue;
        }
        match item {
            LibItem::Shape(shape) if !shape.private => {
                bbox.merge(&shape_bbox(shape));
            }
            LibItem::Text(text) if !text.private => {
                let shown = crate::font::strings::unescape_string(&text.text.text);
                bbox.merge(&text_bbox(&text.text, &shown, ctx, &metrics));
            }
            LibItem::TextBox(text_box) if !text_box.private => {
                bbox.merge(&text_box_bbox(text_box));
            }
            LibItem::Pin(pin) if pin.visible => {
                if include_pins {
                    bbox.merge(&pin_bbox(pin, None));
                } else {
                    bbox.merge_point(pin_root(pin));
                }
            }
            _ => {}
        }
    }
    bbox
}

/// `LIB_SYMBOL::GetUnitBoundingBox( aUnit, aBodyStyle, aIgnoreHiddenFields, true )` of a symbol that is not derived,
/// outside a schematic. `font` is the font that measures pin names and numbers.
pub fn lib_unit_bbox(lib: &LibSymbol, unit: i32, body_style: i32, ignore_hidden_fields: bool, font: &Font, ctx: &PlotContext) -> Box2I {
    let mut bbox = Box2I::default();
    for field in &lib.fields {
        if ignore_hidden_fields && !field.text.visible {
            continue;
        }
        let shown = ctx.field_shown_text(field, FieldOwner::LibSymbol(lib), true, 0);
        bbox.merge(&field_bounding_box(field, &shown, FieldOwner::LibSymbol(lib), ctx));
    }
    for item in &lib.items {
        if item.unit() > 0 && lib.unit_count > 1 && unit > 0 && unit != item.unit() {
            continue;
        }
        if item.body_style() > 0 && body_style > 0 && body_style != item.body_style() {
            continue;
        }
        let item_bbox = match item {
            LibItem::Shape(shape) => shape_bbox(shape),
            LibItem::Text(text) => text_bbox(&text.text, &ctx.lib_text_shown_text(&text.text.text, lib), ctx, &Metrics::DEFAULT),
            LibItem::TextBox(text_box) => text_box_bbox(text_box),
            LibItem::Pin(pin) => pin_bbox(pin, Some((lib, font))),
        };
        bbox.merge(&item_bbox);
    }
    bbox
}

/// `LIB_SYMBOL::GetDummy()->GetBodyBoundingBox`: a 400 mil square and the text `??`.
fn dummy_body_bbox(ctx: &PlotContext) -> Box2I {
    let mut square = Shape::new(ShapeKind::Rectangle, crate::kiid::Kiid::NIL);
    square.start = V2::new(-200 * MILS, 200 * MILS);
    square.end = V2::new(200 * MILS, -200 * MILS);
    let mut bbox = shape_bbox(&square);
    let mut text = EdaText::new("??");
    text.size = V2::new(150 * MILS, 150 * MILS);
    bbox.merge(&text_bbox(&text, "??", ctx, &crate::font::Metrics::DEFAULT));
    bbox
}

/// `SCH_SYMBOL::doGetBoundingBox( aIncludePins, false )`. `lib` is `m_part`: `None` before the screen links library
/// symbols.
pub fn symbol_body_bbox(symbol: &Symbol, lib: Option<&LibSymbol>, unit: i32, include_pins: bool, ctx: &PlotContext) -> Box2I {
    let body = match lib {
        Some(lib) => lib_body_bbox(lib, unit, symbol.body_style, include_pins, ctx),
        None => dummy_body_bbox(ctx),
    };
    let mut bbox = Box2I::default();
    bbox.set_origin(transform_coordinate(&symbol.transform, body.origin()));
    bbox.set_end(transform_coordinate(&symbol.transform, body.end()));
    bbox.normalize();
    bbox.offset(symbol.position);
    bbox
}

/// `SCH_SYMBOL::GetBoundingBox`.
pub fn symbol_bbox(symbol: &Symbol, lib: Option<&LibSymbol>, unit: i32, ctx: &PlotContext) -> Box2I {
    let mut bbox = symbol_body_bbox(symbol, lib, unit, true, ctx);
    for field in &symbol.fields {
        if field.text.visible {
            let shown = ctx.field_shown_text(field, FieldOwner::Symbol(symbol), true, 0);
            bbox.merge(&field_bounding_box(field, &shown, FieldOwner::Symbol(symbol), ctx));
        }
    }
    bbox
}

/// `SCH_HIERLABEL::GetBodyBoundingBox`, which a sheet pin shares, with `text_box` from `EDA_TEXT::GetTextBox`.
pub(super) fn hier_body_bbox(text: &EdaText, text_box: Box2I, ctx: &PlotContext) -> Box2I {
    let pen = effective_text_pen_width(text, 0);
    let margin = ki_round(ctx.settings.text_offset_ratio * text.size.y as f64);
    let (mut x, mut y) = (text.pos.x, text.pos.y);
    let height = text.size.y + pen + margin;
    let length = text_box.width() as i32 + height;
    let dangling = 12 * MILS;
    let (dx, dy) = match crate::sch::label::spin_style(text) {
        crate::sch::label::SpinStyle::Left => {
            x += dangling;
            y -= height / 2;
            (-length, height)
        }
        crate::sch::label::SpinStyle::Up => {
            x -= height / 2;
            y += dangling;
            (height, -length)
        }
        crate::sch::label::SpinStyle::Right => {
            x -= dangling;
            y -= height / 2;
            (length, height)
        }
        crate::sch::label::SpinStyle::Bottom => {
            x -= height / 2;
            y -= dangling;
            (height, length)
        }
    };
    let mut b = Box2I::new(V2::new(x, y), V2L::new(dx as i64, dy as i64));
    b.normalize();
    b
}

/// `SCH_LABEL_BASE::GetBoundingBox`.
fn label_bbox(label: &Label, ctx: &PlotContext) -> Box2I {
    let mut bbox = label_body_bbox(label, ctx);
    for field in &label.fields {
        if field.text.visible && !field.text.text.is_empty() {
            let field_shown = ctx.field_shown_text(field, FieldOwner::Label(label), true, 0);
            let mut field_box = field_bounding_box(field, &field_shown, FieldOwner::Label(label), ctx);
            if matches!(label.kind, LabelKind::Local | LabelKind::Global) {
                field_box.offset(crate::sch::plot::label::schematic_text_offset(label, ctx));
            }
            bbox.merge(&field_box);
        }
    }
    bbox.normalize();
    bbox
}

/// `EDA_TEXT::GetTextBox` of a label's text.
pub(crate) fn label_text_box(label: &Label, shown: &str, ctx: &PlotContext) -> Box2I {
    eda_text::text_box(&label.text, shown, ctx.render.default_font(), -1, &ctx.settings.font_metrics)
}

/// `GetBodyBoundingBox` of a label: the label without its fields.
fn label_body_bbox(label: &Label, ctx: &PlotContext) -> Box2I {
    let shown = crate::sch::plot::label::label_shown_text(label, ctx);
    label_body_bbox_of(label, label_text_box(label, &shown, ctx), ctx)
}

/// `GetBodyBoundingBox` of a label whose text box is `text_box`.
pub(super) fn label_body_bbox_of(label: &Label, text_box: Box2I, ctx: &PlotContext) -> Box2I {
    let text = &label.text;
    match label.kind {
        LabelKind::Local => {
            let mut rect = text_box;
            rect.offset(V2::new(0, -ki_round(ctx.settings.text_offset_ratio * text.size.y as f64)));
            let pen = effective_text_pen_width(text, 0);
            rect.inflate(pen, pen);
            if text.angle != 0.0 {
                let pos = rotate_point(rect.origin(), text.pos, text_angle(text));
                let end = rotate_point(rect.end(), text.pos, text_angle(text));
                rect.set_origin(pos);
                rect.set_end(end);
                rect.normalize();
            }
            rect.merge_point(text.pos);
            rect
        }
        LabelKind::Hierarchical => hier_body_bbox(text, text_box, ctx),
        LabelKind::Global | LabelKind::Directive => {
            let mut b = Box2I::default();
            for p in crate::sch::plot::label::label_shape_points(label, text_box, ctx) {
                b.merge_point(p);
            }
            let half = effective_text_pen_width(text, 0) / 2;
            b.inflate(half, half);
            b.normalize();
            b
        }
    }
}

/// `SCH_SHEET::GetBodyBoundingBox`.
pub(super) fn sheet_body_bbox(sheet: &Sheet, ctx: &PlotContext) -> Box2I {
    let mut bbox = Box2I::new(sheet.position, V2L::new(sheet.size.x as i64, sheet.size.y as i64));
    bbox.set_end(sheet.position + V2::new(sheet.size.x.max(0), sheet.size.y));
    let half = crate::sch::plot::sheet::sheet_pen_width(sheet, ctx) / 2;
    bbox.inflate(half, half);
    bbox
}

/// `SCH_SHEET::GetBoundingBox`.
pub(super) fn sheet_bbox(sheet: &Sheet, ctx: &PlotContext) -> Box2I {
    let mut bbox = sheet_body_bbox(sheet, ctx);
    for field in &sheet.fields {
        let shown = ctx.field_shown_text(field, FieldOwner::Sheet(sheet), true, 0);
        bbox.merge(&field_bounding_box(field, &shown, FieldOwner::Sheet(sheet), ctx));
    }
    bbox
}

/// `SCH_ITEM::GetPenWidth` when the parser appends the item. A new item's connectivity is clean and it has no
/// connection yet, so a wire, bus or bus entry without a stroke width takes the width of the default net class, -1 when
/// that class has none.
pub fn load_pen_width(item: &SchItem, ctx: &PlotContext) -> i32 {
    match item {
        SchItem::Line(line) => {
            if line.stroke.width > 0 {
                return line.stroke.width;
            }
            match line.layer {
                LineLayer::Wire => ctx.connectivity.default_net_class.wire_width,
                LineLayer::Bus => ctx.connectivity.default_net_class.bus_width,
                LineLayer::Notes => ctx.settings.default_line_width,
            }
        }
        SchItem::BusEntry(entry) => {
            if entry.stroke.width > 0 {
                entry.stroke.width
            } else {
                ctx.connectivity.default_net_class.wire_width
            }
        }
        SchItem::NoConnect(_) => ctx.settings.default_line_width.max(1),
        SchItem::Shape(shape) => shape.stroke.width,
        SchItem::RuleArea(area) => area.polyline.stroke.width,
        SchItem::TextBox(text_box) => text_box.stroke.width,
        SchItem::Text(text) => effective_text_pen_width(&text.text, 0),
        SchItem::Label(label) => crate::sch::plot::label::label_pen_width(label, ctx),
        SchItem::Sheet(sheet) => crate::sch::plot::sheet::sheet_pen_width(sheet, ctx),
        SchItem::Table(table) => table.border_stroke.width,
        _ => 0,
    }
}

/// `GetBoundingBox` of a screen item. `linked` is false while symbols have no library symbol, as when the parser
/// appends them.
pub fn item_bbox(item: &SchItem, linked: bool, ctx: &PlotContext) -> Box2I {
    match item {
        SchItem::Line(line) => {
            let width = load_pen_width(item, ctx) / 2;
            let xmin = line.start.x.min(line.end.x) - width;
            let ymin = line.start.y.min(line.end.y) - width;
            let xmax = line.start.x.max(line.end.x) + width + 1;
            let ymax = line.start.y.max(line.end.y) + width + 1;
            Box2I::new(V2::new(xmin, ymin), V2L::new((xmax - xmin) as i64, (ymax - ymin) as i64))
        }
        SchItem::Junction(junction) => {
            let diameter = if junction.diameter != 0 { junction.diameter } else { ctx.settings.junction_size(&ctx.connectivity.default_net_class) };
            let radius = (diameter / 2).max(1);
            let mut b = point_box(junction.position);
            b.inflate(radius, radius);
            b
        }
        SchItem::NoConnect(no_connect) => {
            let delta = (load_pen_width(item, ctx) + DEFAULT_NOCONNECT_SIZE) / 2;
            let mut b = point_box(no_connect.position);
            b.inflate(delta, delta);
            b
        }
        SchItem::BusEntry(entry) => {
            let mut b = point_box(entry.position);
            b.set_end(entry.position + entry.size);
            b.normalize();
            let delta = load_pen_width(item, ctx) / 2 + 1;
            b.inflate(delta, delta);
            b
        }
        SchItem::Bitmap(bitmap) => {
            let size = crate::drawing_sheet::PngHeader::read(&bitmap.data).map_or(V2L::new(0, 0), |header| {
                let factor = (1000 * MILS) as f64 / bitmap.ppi as f64 * bitmap.scale;
                V2L::new(ki_round(header.width as f64 * factor) as i64, ki_round(header.height as f64 * factor) as i64)
            });
            Box2I::by_center(bitmap.position, size)
        }
        SchItem::Shape(shape) => shape_bbox(shape),
        SchItem::RuleArea(area) => shape_bbox(&area.polyline),
        SchItem::Text(text) => {
            let shown = ctx.text_shown_text(&text.text.text, None);
            text_bbox(&text.text, &shown, ctx, &ctx.settings.font_metrics)
        }
        SchItem::TextBox(text_box) => text_box_bbox(text_box),
        SchItem::Table(table) => match (table.cells.first(), table.cells.last()) {
            (Some(first), Some(last)) => {
                let mut b = text_box_bbox(first);
                b.merge(&text_box_bbox(last));
                b
            }
            _ => Box2I::default(),
        },
        SchItem::Label(label) => label_bbox(label, ctx),
        SchItem::Sheet(sheet) => sheet_bbox(sheet, ctx),
        SchItem::Symbol(symbol) => {
            let lib = if linked { ctx.lib_symbol(symbol) } else { None };
            symbol_bbox(symbol, lib, symbol.unit, ctx)
        }
        SchItem::Group(_) => {
            let mut b = Box2I::default();
            b.inflate(10 * MILS, 10 * MILS);
            b
        }
    }
}
