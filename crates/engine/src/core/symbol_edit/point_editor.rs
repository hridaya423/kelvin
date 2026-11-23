// Port of KiCad 10.0.8 eeschema/tools/sch_point_editor.cpp as the symbol editor runs it (SCH_POINT_EDITOR with m_isSymbolEditor).

use serde_json::Value;

use crate::geom::V2;
use crate::sch::common::unescape_string;
use crate::sch::bounding_box::pin_root;
use crate::sch::lib_symbol::LibItem;
use crate::sch::point_editor;
use crate::sch::shape::ShapeKind;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::pcb_corner::{arc_mode, edited_handle};
use super::super::queries::QueryDef;
use super::super::sch_create::point_iu;
use super::super::sch_draw::text_box_min_size_shown;
use super::super::sch_point_editor::{ARC_MODE, LINE, POINT, TO, edit_points_value};
use super::super::{CommandError, Engine};
use super::{Edit, LIBRARY, SYMBOL, item_index, symbol_in};

const ID: ArgDef = ArgDef::new("id", ArgKind::Id, "A graphic shape or a text box of the symbol, as lib_symbol.items lists it.").required();

const DRAG_PINS: ArgDef = ArgDef::new(
    "drag_pins",
    ArgKind::Bool,
    "A side of a rectangle takes the pins that lie on it along (the symbol editor setting \"Drag pins along with edges of rectangle\").",
)
.default("true");

pub(in crate::core) const LIB_SHAPE_EDIT_POINTS: QueryDef = QueryDef {
    name: "lib_shape.edit_points",
    title: "Edit points of a symbol shape or text box",
    description: "The handles of KiCad's point editor on a rectangle, circle, arc, Bezier curve or polyline of a library \
                  symbol: the points, and the sides, each with its two points and the centre that lib_shape.move_point \
                  moves, in nanometres. An indicator side has no centre.",
    args: &[LIBRARY, SYMBOL, ID],
    run: lib_shape_edit_points,
};

pub(in crate::core) const LIB_SHAPE_MOVE_POINT: CommandDef = CommandDef {
    name: "lib_shape.move_point",
    title: "Move a point of a symbol shape",
    description: "One step of a drag of the point editor on a graphic shape of a library symbol: the edit point, or the \
                  centre of the side, goes to `to`, and the shape follows as KiCad's point editor updates it. \
                  lib_shape.edit_points lists the points and the sides.",
    args: &[LIBRARY, SYMBOL, ID, POINT, LINE, TO, ARC_MODE, DRAG_PINS],
    kicad_actions: &["pcbnew.PointEditor.arcKeepCenter", "pcbnew.PointEditor.arcKeepRadius", "pcbnew.PointEditor.arcKeepEndpoint"],
    run: lib_shape_move_point,
};

fn lib_shape_edit_points(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let lib = engine.design().library_view(args.text("library"))?;
    let symbol = symbol_in(&lib, args.text("symbol"))?;
    let id = args.id("id");
    match &symbol.items[item_index(symbol, id, "id")?] {
        LibItem::Shape(shape) => Ok(edit_points_value(&point_editor::edit_points(shape))),
        LibItem::TextBox(text_box) => Ok(edit_points_value(&point_editor::text_box_points(text_box))),
        _ => Err(CommandError::argument("id", format!("{id} is not a shape or a text box"))),
    }
}

fn lib_shape_move_point(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut edit = Edit::open_drawing(commit, args)?;
    let id = args.id("id");
    let index = item_index(&edit.symbol, id, "id")?;
    let to = point_iu("to", args.point("to"))?;
    let edited = edited_handle(args)?;
    let mut dragged_edge = None;
    let moved = match &mut edit.symbol.items[index] {
        LibItem::Shape(shape) => {
            let before = shape.clone();
            let moved = point_editor::move_point(shape, edited, to, arc_mode(args.text("arc_mode")));
            if moved && shape.kind == ShapeKind::Rectangle && args.bool("drag_pins") {
                dragged_edge = point_editor::rectangle_edge_drag(&before, shape, edited).map(|(edge, vector)| (edge, vector, shape.unit));
            }
            moved
        }
        LibItem::TextBox(text_box) => {
            let min_size = if text_box.text.text.is_empty() { V2::ZERO } else { text_box_min_size_shown(text_box, &unescape_string(&text_box.text.text)) };
            point_editor::move_text_box_point(text_box, edited, to, min_size)
        }
        _ => return Err(CommandError::argument("id", format!("{id} is not a shape or a text box"))),
    };
    if !moved {
        return Err(CommandError::argument("point", format!("{id} has no movable handle {edited:?}")));
    }
    if let Some((edge, vector, unit)) = dragged_edge {
        for item in &mut edit.symbol.items {
            let LibItem::Pin(pin) = item else { continue };
            let root = pin_root(pin);
            let on_unit = unit == 0 || pin.unit == 0 || pin.unit == unit;
            if on_unit && edge.contains(root) && root != edge.a && root != edge.b {
                pin.position = pin.position + vector;
            }
        }
    }
    edit.store(commit);
    Ok(())
}
