// Port of KiCad 10.0.8 eeschema/tools/sch_point_editor.cpp as the symbol editor runs it (SCH_POINT_EDITOR with m_isSymbolEditor).

use serde_json::Value;

use crate::sch::lib_symbol::LibItem;
use crate::sch::point_editor;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::pcb_corner::{arc_mode, edited_handle};
use super::super::queries::QueryDef;
use super::super::sch_create::point_iu;
use super::super::sch_point_editor::{ARC_MODE, LINE, POINT, TO, edit_points_value};
use super::super::{CommandError, Engine};
use super::{Edit, LIBRARY, SYMBOL, item_index, symbol_in};

const ID: ArgDef = ArgDef::new("id", ArgKind::Id, "A graphic shape of the symbol, as lib_symbol.items lists it.").required();

pub(in crate::core) const LIB_SHAPE_EDIT_POINTS: QueryDef = QueryDef {
    name: "lib_shape.edit_points",
    title: "Edit points of a symbol shape",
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
    args: &[LIBRARY, SYMBOL, ID, POINT, LINE, TO, ARC_MODE],
    kicad_actions: &["pcbnew.PointEditor.arcKeepCenter", "pcbnew.PointEditor.arcKeepRadius", "pcbnew.PointEditor.arcKeepEndpoint"],
    run: lib_shape_move_point,
};

fn lib_shape_edit_points(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let lib = engine.design().library_view(args.text("library"))?;
    let symbol = symbol_in(&lib, args.text("symbol"))?;
    let id = args.id("id");
    match &symbol.items[item_index(symbol, id, "id")?] {
        LibItem::Shape(shape) => Ok(edit_points_value(&point_editor::edit_points(shape))),
        _ => Err(CommandError::argument("id", format!("{id} is not a shape"))),
    }
}

fn lib_shape_move_point(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut edit = Edit::open_drawing(commit, args)?;
    let id = args.id("id");
    let index = item_index(&edit.symbol, id, "id")?;
    let to = point_iu("to", args.point("to"))?;
    let edited = edited_handle(args)?;
    let LibItem::Shape(shape) = &mut edit.symbol.items[index] else {
        return Err(CommandError::argument("id", format!("{id} is not a shape")));
    };
    if !point_editor::move_point(shape, edited, to, arc_mode(args.text("arc_mode"))) {
        return Err(CommandError::argument("point", format!("{id} has no movable handle {edited:?}")));
    }
    edit.store(commit);
    Ok(())
}
