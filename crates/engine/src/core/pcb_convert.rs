// Port of KiCad 10.0.8 pcbnew/tools/convert_tool.cpp (SegmentToArc, getStartEndPoints) as a command.

use crate::geom::seg::Seg;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::item::Drawing;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::shape::{Shape, ShapeType};
use crate::pcb::track::{BoardTrack, Track};
use crate::pcb::trigo::calc_arc_center;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::CommandError;

pub(super) const CONVERT_TO_ARC: CommandDef = CommandDef {
    name: "board_item.convert_to_arc",
    title: "Create arc from selection",
    description: "Converts the first selected graphic shape or track into an arc, as KiCad's Create Arc from Selection \
                  in the board editor. A graphic segment gives a graphic arc, a straight track gives an arc track with \
                  the same net and width, a graphic arc gives an arc track, and an arc track gives a graphic arc. The \
                  midpoint of a segment or a straight track is offset by a tenth of its length along its normal. The \
                  source stays. A graphic polygon or Bezier curve adds nothing. The first item that is a graphic shape \
                  or track must be a segment, an arc, a polygon or a Bezier curve with different ends, or a track.",
    args: &[ArgDef::new("ids", ArgKind::Ids, "The graphic shapes and tracks of the board; the first one is converted.").required()],
    kicad_actions: &["pcbnew.Convert.convertToArc"],
    run: convert_to_arc,
};

enum Source {
    Shape(Shape),
    Track(Track),
}

fn first_source(commit: &Commit, ids: &[Kiid]) -> Option<Source> {
    let board = commit.design().pcb();
    ids.iter().find_map(|&id| {
        let shape = board.drawings.iter().find_map(|drawing| match drawing {
            Drawing::Shape(shape) if shape.uuid == id => Some(Source::Shape(shape.clone())),
            _ => None,
        });
        shape.or_else(|| {
            board.tracks.iter().find_map(|item| match item {
                BoardTrack::Track(track) if track.uuid == id => Some(Source::Track(track.clone())),
                _ => None,
            })
        })
    })
}

fn start_end_points(source: &Source) -> Option<Seg> {
    match source {
        Source::Shape(shape) => match shape.base.shape {
            ShapeType::Segment | ShapeType::Arc | ShapeType::Poly | ShapeType::Bezier if shape.base.start != shape.base.end => {
                Some(Seg::new(shape.base.start, shape.base.end))
            }
            _ => None,
        },
        Source::Track(track) => Some(Seg::new(track.start, track.end)),
    }
}

fn new_arc_track(start: V2, mid: V2, end: V2, width: i32, layer: PcbLayerId, net: i32) -> BoardItem {
    BoardItem::Track(BoardTrack::Track(Track {
        start,
        mid: Some(mid),
        end,
        width,
        layer,
        has_solder_mask: false,
        local_solder_mask_margin: None,
        net,
        locked: false,
        uuid: Kiid::random(),
    }))
}

fn convert_to_arc(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let source = first_source(commit, args.ids("ids"))
        .ok_or_else(|| CommandError::Refused("select a graphic line, arc or track".to_string()))?;
    let seg = start_end_points(&source)
        .ok_or_else(|| CommandError::Refused("the selected item has no start and end to make an arc from".to_string()))?;
    let (start, end) = (seg.a, seg.b);
    let normal = (seg.b - seg.a).perpendicular().resize((0.1 * f64::from(seg.length())) as i32);
    let mid = seg.center() + normal;

    let item = match &source {
        Source::Shape(line) if line.base.shape == ShapeType::Segment => {
            let mut arc = Shape::new(ShapeType::Arc);
            arc.set_layer(line.layer);
            arc.base.stroke = line.base.stroke.clone();
            arc.base.arc_center = calc_arc_center(start, mid, end);
            arc.base.start = start;
            arc.base.end = end;
            BoardItem::Drawing(Drawing::Shape(arc))
        }
        Source::Shape(arc) if arc.base.shape == ShapeType::Arc => {
            new_arc_track(start, arc.base.arc_mid(), end, arc.base.width(), arc.layer, 0)
        }
        Source::Shape(_) => return Ok(()),
        Source::Track(Track { mid: None, width, layer, net, .. }) => new_arc_track(start, mid, end, *width, *layer, *net),
        Source::Track(Track { mid: Some(arc_mid), width, layer, .. }) => {
            let mut arc = Shape::new(ShapeType::Arc);
            arc.set_layer(*layer);
            arc.base.stroke.width = *width;
            arc.base.set_arc_geometry(start, *arc_mid, end);
            BoardItem::Drawing(Drawing::Shape(arc))
        }
    };
    commit.add(DocId::Board, Item::Board(item))
}
