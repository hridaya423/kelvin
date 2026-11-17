// Port of KiCad 10.0.8 eeschema/tools/sch_drawing_tools.cpp (SingleClickPlace for a wire-to-bus entry, createNewText,
// DrawShape for a rectangle, circle, arc, or Bezier curve) with DIALOG_TEXT_PROPERTIES::TransferDataFromWindow for a
// text (eeschema/dialogs/dialog_text_properties.cpp), the drawing steps of EDA_SHAPE (common/eda_shape.cpp: beginEdit,
// calcEdit, continueEdit, SetArcGeometry), EDA_TEXT::SetBold (common/eda_text.cpp), and SCH_BUS_ENTRY_BASE::HitTest
// (eeschema/sch_bus_entry.cpp).

use crate::font::text::pen_size_for_bold;
use crate::geom::V2;
use crate::geom::trigo::test_segment_hit;
use crate::sch::bounding_box::bus_entry_bbox;
use crate::sch::common::{FillType, HAlign, LineStyle, Stroke, VAlign};
use crate::sch::format::mils_to_iu;
use crate::sch::items::BusEntry;
use crate::sch::screen::SchItem;
use crate::sch::shape::{Shape, ShapeKind};
use crate::sch::text::Text;

use super::CommandError;
use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::Item;
use super::sch_create::{DOCUMENT, NEW_ID, new_id, point_iu, screen_document, to_iu};
use super::sch_properties::convert_refs_to_kiids;

pub(super) const BUS_ENTRY_ADD: CommandDef = CommandDef {
    name: "bus_entry.add",
    title: "Add wire to bus entry",
    description: "Adds a wire-to-bus entry: a 100 mil diagonal from the point to the given side, as KiCad's entry tool \
                  places one after its rotations. Refused when an entry already passes through the point.",
    args: &[
        DOCUMENT.required(),
        ArgDef::new("at", ArgKind::Point, "One end of the entry, in nanometres.").required(),
        ArgDef::new("direction", ArgKind::Text, "The direction from `at` to the other end.")
            .values(&["down_right", "up_right", "down_left", "up_left"])
            .default("\"down_right\""),
        NEW_ID,
    ],
    kicad_actions: &["eeschema.InteractiveDrawing.placeBusWireEntry"],
    run: bus_entry_add,
};

pub(super) const TEXT_ADD: CommandDef = CommandDef {
    name: "text.add",
    title: "Add text",
    description: "Adds a graphic text, which no net reads, as KiCad's text tool and its dialog do: centred on the \
                  point unless justified otherwise, in the project's default text size unless a size is given. \
                  ${REF:FIELD} references become references by symbol identifier.",
    args: &[
        DOCUMENT.required(),
        ArgDef::new("text", ArgKind::Text, "The text; a line break starts a new line.").required(),
        ArgDef::new("at", ArgKind::Point, "The anchor in nanometres.").required(),
        ArgDef::new("size", ArgKind::Integer, "The text height and width in nanometres, from 0.01 mm to 1000 mm."),
        ArgDef::new("h_justify", ArgKind::Text, "The horizontal justification.").values(&["left", "center", "right"]).default("\"center\""),
        ArgDef::new("v_justify", ArgKind::Text, "The vertical justification.").values(&["top", "center", "bottom"]).default("\"center\""),
        ArgDef::new("vertical", ArgKind::Bool, "Turns the text by 90 degrees counterclockwise.").default("false"),
        ArgDef::new("bold", ArgKind::Bool, "Bold text.").default("false"),
        ArgDef::new("italic", ArgKind::Bool, "Italic text.").default("false"),
        NEW_ID,
    ],
    kicad_actions: &["eeschema.InteractiveDrawing.placeSchematicText"],
    run: text_add,
};

pub(super) const SHAPE_ADD: CommandDef = CommandDef {
    name: "shape.add",
    title: "Add graphic shape",
    description: "Draws a rectangle (two corners), a circle (the centre, then a point on the circle), an arc (start, \
                  a point on the arc, end), or a Bezier curve (start, first control point, second control point, end), \
                  as KiCad's shape tools draw them, with the stroke and fill given.",
    args: &[
        DOCUMENT.required(),
        ArgDef::new("kind", ArgKind::Text, "The shape.").values(&["rectangle", "circle", "arc", "bezier"]).required(),
        ArgDef::new("points", ArgKind::Points, "The points in nanometres, multiples of 100, as the kind takes them.").required(),
        ArgDef::new("stroke_width", ArgKind::Integer, "The line width in nanometres; 0 is the project's default line width.")
            .default("0"),
        ArgDef::new("line_style", ArgKind::Text, "The line style.")
            .values(&["default", "solid", "dash", "dot", "dash_dot", "dash_dot_dot"])
            .default("\"default\""),
        ArgDef::new("fill", ArgKind::Text, "The fill: none, the line colour, or the background colour.")
            .values(&["none", "outline", "background"])
            .default("\"none\""),
        NEW_ID,
    ],
    kicad_actions: &[
        "eeschema.InteractiveDrawing.drawRectangle",
        "eeschema.InteractiveDrawing.drawCircle",
        "eeschema.InteractiveDrawing.drawArc",
        "eeschema.InteractiveDrawing.drawBezier",
    ],
    run: shape_add,
};

fn bus_entry_add(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let design = commit.design();
    let doc = screen_document(design, args.text("document"))?;
    let position = point_iu("at", args.point("at"))?;
    let covered = design.screen(doc).items.iter().any(|item| match item {
        SchItem::BusEntry(entry) => {
            let pen = if entry.stroke.width > 0 { entry.stroke.width } else { design.drawing.wire_width };
            bus_entry_bbox(entry, &design.drawing).contains(position)
                && test_segment_hit(position, entry.position, entry.position + entry.size, pen / 2 + 4)
        }
        _ => false,
    });
    if covered {
        return Err(CommandError::Refused("a bus entry already passes through the point".to_string()));
    }
    let reach = mils_to_iu(100.0);
    let (x, y) = match args.text("direction") {
        "up_right" => (1, -1),
        "down_left" => (-1, 1),
        "up_left" => (-1, -1),
        _ => (1, 1),
    };
    let mut entry = BusEntry::new();
    entry.position = position;
    entry.size = V2::new(x * reach, y * reach);
    entry.uuid = new_id(args);
    commit.add(doc, Item::Sch(SchItem::BusEntry(entry)))
}

fn text_add(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let design = commit.design();
    let doc = screen_document(design, args.text("document"))?;
    let size = match args.opt_int("size") {
        Some(nm) if !(10_000..=1_000_000_000).contains(&nm) => {
            return Err(CommandError::argument("size", format!("{nm} nm is outside 0.01 mm to 1000 mm")));
        }
        Some(nm) => to_iu("size", nm)?,
        None => design.drawing.default_text_size,
    };
    let mut text = Text::new(new_id(args));
    let item = &mut text.text;
    item.pos = point_iu("at", args.point("at"))?;
    item.text = convert_refs_to_kiids(design, args.text("text"));
    item.size = V2::new(size, size);
    if args.bool("bold") {
        item.thickness = pen_size_for_bold(size);
        item.bold = true;
    }
    item.italic = args.bool("italic");
    item.h_align = match args.text("h_justify") {
        "left" => HAlign::Left,
        "right" => HAlign::Right,
        _ => HAlign::Center,
    };
    item.v_align = match args.text("v_justify") {
        "top" => VAlign::Top,
        "bottom" => VAlign::Bottom,
        _ => VAlign::Center,
    };
    item.angle = if args.bool("vertical") { 90.0 } else { 0.0 };
    commit.add(doc, Item::Sch(SchItem::Text(text)))
}

fn shape_add(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = screen_document(commit.design(), args.text("document"))?;
    let points: Vec<V2> = args.points("points").iter().map(|&point| point_iu("points", point)).collect::<Result<_, _>>()?;
    let (kind, count) = match args.text("kind") {
        "circle" => (ShapeKind::Circle, 2),
        "arc" => (ShapeKind::Arc, 3),
        "bezier" => (ShapeKind::Bezier, 4),
        _ => (ShapeKind::Rectangle, 2),
    };
    if points.len() != count {
        return Err(CommandError::argument("points", format!("a {} takes {count} points, not {}", args.text("kind"), points.len())));
    }
    let width = args.int("stroke_width");
    if width < 0 {
        return Err(CommandError::argument("stroke_width", "the width is negative".to_string()));
    }
    let mut shape = Shape::new(kind, new_id(args));
    match kind {
        ShapeKind::Arc => {
            let (start, mid, end) = (points[0], points[1], points[2]);
            if (mid - start).cross(end - start) == 0 {
                return Err(CommandError::argument("points", "the three points of an arc lie on one line".to_string()));
            }
            shape.set_arc_geometry(start, mid, end);
        }
        ShapeKind::Bezier => {
            shape.start = points[0];
            shape.bezier_c1 = points[1];
            shape.bezier_c2 = points[2];
            shape.end = points[3];
        }
        _ => {
            shape.start = points[0];
            shape.end = points[1];
        }
    }
    let style = match args.text("line_style") {
        "solid" => LineStyle::Solid,
        "dash" => LineStyle::Dash,
        "dot" => LineStyle::Dot,
        "dash_dot" => LineStyle::DashDot,
        "dash_dot_dot" => LineStyle::DashDotDot,
        _ => LineStyle::Default,
    };
    shape.stroke = Stroke::new(to_iu("stroke_width", width)?, style);
    shape.fill.kind = match args.text("fill") {
        "outline" => FillType::Outline,
        "background" => FillType::Background,
        _ => FillType::None,
    };
    commit.add(doc, Item::Sch(SchItem::Shape(shape)))
}
