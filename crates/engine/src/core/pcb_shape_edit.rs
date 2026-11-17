// Port of KiCad 10.0.8 pcbnew/tools/edit_tool.cpp (HealShapes) as a command.

use crate::kiid::Kiid;
use crate::pcb::fix_board_shape::connect_board_shapes;
use crate::pcb::item::Drawing;
use crate::pcb::shape::{EdaShape, ShapeType};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::pcb_align::refuse_locked;
use super::pcb_item::BoardItem;
use super::CommandError;

pub(super) const HEAL_SHAPES: CommandDef = CommandDef {
    name: "board_item.heal_shapes",
    title: "Heal shapes",
    description: "Joins the ends of graphic segments, arcs and beziers that lie within a tolerance of each other, as \
                  KiCad's Heal Shapes does. Two segments meet where their lines cross when they cross or turn by more \
                  than 45 degrees; nearly straight segments with a gap of at most 0.01 mm meet in the middle of the \
                  gap. A segment takes the end of an arc or a bezier; two arcs or two beziers meet in the middle. \
                  Other items among the ids are left out. A locked shape makes KiCad do nothing, so it is refused.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The graphic shapes, on the board or in footprints.").required(),
        ArgDef::new("tolerance", ArgKind::Integer, "The largest distance between two ends that are joined, in nanometres.")
            .default("3000000"),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.healShapes"],
    run: heal_shapes,
};

/// A graphic shape and the top-level item that holds it: itself, or its footprint.
fn find_shape(design: &Design, id: Kiid) -> Option<(Kiid, &EdaShape)> {
    fn in_drawings(drawings: &[Drawing], id: Kiid) -> Option<&EdaShape> {
        drawings.iter().find_map(|drawing| match drawing {
            Drawing::Shape(shape) if shape.uuid == id => Some(&shape.base),
            _ => None,
        })
    }
    let board = design.pcb();
    if let Some(shape) = in_drawings(&board.drawings, id) {
        return Some((id, shape));
    }
    board.footprints.iter().find_map(|footprint| in_drawings(&footprint.drawings, id).map(|shape| (footprint.uuid, shape)))
}

fn set_shape(commit: &mut Commit, owner: Kiid, id: Kiid, base: EdaShape) -> Result<(), CommandError> {
    commit.modify(DocId::Board, owner, |item| {
        let drawings = match item {
            Item::Board(BoardItem::Drawing(drawing)) => std::slice::from_mut(drawing),
            Item::Board(BoardItem::Footprint(footprint)) => &mut footprint.drawings[..],
            _ => unreachable!("a graphic shape is a board drawing or a footprint's drawing"),
        };
        for drawing in drawings {
            if let Drawing::Shape(shape) = drawing
                && shape.uuid == id
            {
                shape.base = base;
                return;
            }
        }
    })
}

/// `EDIT_TOOL::HealShapes` after the tolerance dialog's OK. The selection filter keeps segments, arcs and beziers;
/// the ids keep their order, which stands for both the selection order and KiCad's pointer order.
fn heal_shapes(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let tolerance = i32::try_from(args.int("tolerance"))
        .ok()
        .filter(|&tolerance| tolerance > 0)
        .ok_or_else(|| CommandError::argument("tolerance", "KiCad heals with a positive tolerance only".to_string()))?;
    let mut found: Vec<(Kiid, Kiid, EdaShape)> = Vec::new();
    for &id in args.ids("ids") {
        if found.iter().any(|(_, seen, _)| *seen == id) {
            continue;
        }
        if let Some((owner, shape)) = find_shape(commit.design(), id)
            && matches!(shape.shape, ShapeType::Segment | ShapeType::Arc | ShapeType::Bezier)
        {
            found.push((owner, id, shape.clone()));
        }
    }
    if found.is_empty() {
        return Err(CommandError::argument("ids", "no graphic segment, arc or bezier among the ids".to_string()));
    }
    let ids: Vec<Kiid> = found.iter().map(|(_, id, _)| *id).collect();
    refuse_locked(commit, &ids, "heals")?;
    let mut shapes: Vec<EdaShape> = found.iter().map(|(_, _, shape)| shape.clone()).collect();
    connect_board_shapes(&mut shapes, tolerance);
    for ((owner, id, _), shape) in found.into_iter().zip(shapes) {
        set_shape(commit, owner, id, shape)?;
    }
    Ok(())
}
