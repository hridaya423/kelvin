// Port of KiCad 10.0.8 pcbnew/tools/zone_create_helper.cpp (OnComplete, and commitZone for
// ZONE_MODE::GRAPHIC_POLYGON).

use crate::geom::V2;
use crate::geom::seg::Seg;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::pcb::item::Drawing;
use crate::pcb::layer::{B_CRTYD, EDGE_CUTS, F_CRTYD};
use crate::pcb::polyline::{LineChain, SHAPE_IS_PT};
use crate::pcb::shape::{FillType, LineStyle, Shape, ShapeType};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_draw::{checked_point, drawing_layer, line_thickness};
use super::pcb_item::BoardItem;
use super::CommandError;

pub(super) const ADD_POLYGON: CommandDef = CommandDef {
    name: "board.add_polygon",
    title: "Draw a graphic polygon",
    description: "Draws a graphic polygon through the corners, as KiCad's Draw Polygon tool commits it: the outline \
                  is closed and simplified (repeated corners and corners on a straight line between their neighbours \
                  go), the stroke is solid with the line width of the layer class in the board setup or the given \
                  width, and the polygon is filled except on Edge.Cuts and the courtyards. Fewer than three corners \
                  draw nothing and are refused.",
    args: &[
        ArgDef::new("layer", ArgKind::Text, "The layer of the polygon: a layer name of the board, such as F.SilkS.")
            .required(),
        ArgDef::new("points", ArgKind::Points, "The corners in order, [[x, y], ...] in nanometres.").required(),
        ArgDef::new("width", ArgKind::Integer, "The line width in nanometres; without it, the board setup's width."),
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.graphicPolygon"],
    run: add_polygon,
};

/// `OnComplete`: the locked-in points as one closed outline, simplified, without a start point on the line between
/// its neighbours. The corners stand for the locked-in points of a polygon drawn with the direct leader mode.
pub(super) fn outline(args: &Args, name: &str) -> Result<LineChain, CommandError> {
    let points: Vec<V2> = args.points(name).iter().map(|&point| checked_point(name, point)).collect::<Result<_, _>>()?;
    if points.len() < 3 {
        return Err(CommandError::argument(name, "a polygon needs three corners".to_string()));
    }
    let mut chain = ShapeLineChain::new();
    for point in points {
        chain.append(point, false);
    }
    chain.set_closed(true);
    chain.simplify(1);
    if chain.point_count() >= 3 {
        let seg = Seg::new(chain.clast_point(), chain.cpoint(1));
        if seg.line_distance(chain.cpoint(0), false) <= 1 {
            chain.remove_one(0);
        }
    }
    let points = chain.cpoints().to_vec();
    let mut outline = LineChain { shapes: vec![(SHAPE_IS_PT, SHAPE_IS_PT); points.len()], points, ..LineChain::default() };
    outline.set_closed(true);
    Ok(outline)
}

/// `commitZone` for `ZONE_MODE::GRAPHIC_POLYGON`.
fn add_polygon(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let layer = drawing_layer(commit, args)?;
    let outline = outline(args, "points")?;
    let width = match args.opt_int("width") {
        Some(width) => i32::try_from(width)
            .ok()
            .filter(|&width| width >= 0)
            .ok_or_else(|| CommandError::argument("width", format!("{width} is not a line width")))?,
        None => line_thickness(commit.project(), layer),
    };
    let mut poly = Shape::new(ShapeType::Poly);
    poly.base.fill = if layer != EDGE_CUTS && layer != F_CRTYD && layer != B_CRTYD {
        FillType::FilledShape
    } else {
        FillType::NoFill
    };
    poly.base.stroke.width = width;
    poly.base.stroke.style = LineStyle::Solid;
    poly.set_layer(layer);
    poly.base.poly = vec![vec![outline]];
    commit.add(DocId::Board, Item::Board(BoardItem::Drawing(Drawing::Shape(poly))))
}
