// Port of KiCad 10.0.8 eeschema/tools/sch_align_tool.cpp, with EE_GRID_HELPER::GetItemGrid and GetGridSize
// (eeschema/tools/ee_grid_helper.cpp) for the default grid settings of common/settings/app_settings.cpp, and
// GRID_HELPER::computeNearest (common/tool/grid_helper.cpp).

use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::util::ki_round;
use crate::kiid::Kiid;
use crate::sch::format::mils_to_iu;
use crate::sch::screen::SchItem;
use crate::sch::std_sort;
use crate::sch::wires;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::sch_edit::{Target, Work, apply, clean_up_selection, grid, move_by, selection};
use super::{CommandError, sch_item};

const EDGES: &[&str] = &["left", "center_x", "right", "top", "center_y", "bottom"];

pub(super) const ITEM_ALIGN: CommandDef = CommandDef {
    name: "item.align",
    title: "Align items",
    description: "Aligns schematic items by their bounding boxes, as KiCad's align commands do: each item moves so \
                  that its left, right, top, or bottom edge, or its centre, equals the target item's. Without a target, \
                  the target is the leftmost, rightmost, topmost, or bottommost item, or for a centre the item with \
                  the smallest centre. A symbol, sheet, label, no-connect, or rule area then snaps its position to \
                  the 50 mil grid; other items move by the exact difference. Connected wires do not follow; wires \
                  are trimmed, junctions added, and wires cleaned up. Sheet pins are refused.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The items to align, all on one sheet.").required(),
        ArgDef::new("edge", ArgKind::Text, "The edge or centre to align.").values(EDGES).required(),
        ArgDef::new("target", ArgKind::Id, "The item that keeps its place, as the item under KiCad's cursor."),
    ],
    kicad_actions: &[
        "eeschema.Align.alignLeft",
        "eeschema.Align.alignCenterX",
        "eeschema.Align.alignRight",
        "eeschema.Align.alignTop",
        "eeschema.Align.alignCenterY",
        "eeschema.Align.alignBottom",
    ],
    run: item_align,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Grid {
    Current,
    Connectable,
    Wires,
    Text,
    Graphics,
}

/// `EE_GRID_HELPER::GetGridSize` with the default overrides of the schematic editor: connectable items and wires
/// on 50 mils, text on 10 mils, graphics on the current grid.
fn grid_size(kind: Grid) -> i32 {
    match kind {
        Grid::Connectable | Grid::Wires => mils_to_iu(50.0),
        Grid::Text => mils_to_iu(10.0),
        Grid::Current | Grid::Graphics => grid(),
    }
}

/// `EE_GRID_HELPER::GetItemGrid`. A group takes its members in member order, where KiCad iterates an unordered set.
fn item_grid(work: &Work, item: &SchItem) -> Grid {
    match item {
        SchItem::Symbol(_) | SchItem::Sheet(_) | SchItem::NoConnect(_) | SchItem::Label(_) | SchItem::RuleArea(_) => Grid::Connectable,
        SchItem::Text(_) => Grid::Text,
        SchItem::Shape(_) | SchItem::TextBox(_) | SchItem::Bitmap(_) => Grid::Graphics,
        SchItem::Junction(_) | SchItem::BusEntry(_) => Grid::Wires,
        SchItem::Line(_) if wires::is_connectable(item) => Grid::Wires,
        SchItem::Line(_) => Grid::Graphics,
        SchItem::Group(group) => {
            let members: Vec<SchItem> = group.members.iter().filter_map(|&member| work.get(member)).collect();
            let Some(first) = members.first() else { return Grid::Current };
            let mut kind = item_grid(work, first);
            for member in &members {
                let member_kind = item_grid(work, member);
                if grid_size(member_kind) > grid_size(kind) {
                    kind = member_kind;
                }
            }
            kind
        }
        SchItem::Table(_) => Grid::Current,
    }
}

/// `SCH_ALIGN_TOOL::adjustDeltaForGrid`: a connectable item lands on the grid point nearest its moved position.
fn adjust_delta_for_grid(work: &Work, item: &SchItem, delta: V2) -> V2 {
    if delta == V2::ZERO || item_grid(work, item) != Grid::Connectable {
        return delta;
    }
    let position = match item {
        SchItem::Group(_) => work.bbox(item).centre(),
        _ => sch_item::position(item).unwrap_or(V2::ZERO),
    };
    let desired = position + delta;
    let size = grid_size(Grid::Connectable);
    let snapped = V2::new(ki_round(f64::from(desired.x) / f64::from(size)) * size, ki_round(f64::from(desired.y) / f64::from(size)) * size);
    snapped - position
}

fn edge_value(edge: &str, bbox: &Box2I) -> i32 {
    match edge {
        "left" => bbox.left(),
        "right" => bbox.right(),
        "top" => bbox.top(),
        "bottom" => bbox.bottom(),
        "center_x" => bbox.centre().x,
        _ => bbox.centre().y,
    }
}

/// `SCH_ALIGN_TOOL::AlignLeft` and its five siblings, with `GetSelections`, `selectTarget`, `moveItem`, and
/// `doAlignCleanup`.
fn item_align(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let edge = args.text("edge");
    let (doc, targets) = selection(commit, args.ids("ids"))?;
    let mut work = Work::new(commit.design(), doc);
    let mut boxes: Vec<(Kiid, Box2I)> = Vec::new();
    for target in targets {
        let Target::Item(id) = target else {
            return Err(CommandError::argument("ids", "a sheet pin is not aligned by this command".to_string()));
        };
        let item = work.get(id).ok_or(CommandError::UnknownItem(id))?;
        boxes.push((id, work.bbox(&item)));
    }
    let descending = matches!(edge, "right" | "bottom");
    std_sort::sort_by(&mut boxes, |a, b| {
        if descending { edge_value(edge, &a.1) > edge_value(edge, &b.1) } else { edge_value(edge, &a.1) < edge_value(edge, &b.1) }
    });
    let target_value = match args.opt_id("target") {
        Some(id) => boxes
            .iter()
            .find(|(item, _)| *item == id)
            .map(|(_, bbox)| edge_value(edge, bbox))
            .ok_or_else(|| CommandError::argument("target", format!("{id} is not one of the items")))?,
        None => edge_value(edge, &boxes[0].1),
    };
    let horizontal = matches!(edge, "left" | "center_x" | "right");
    for (id, bbox) in &boxes {
        let difference = target_value - edge_value(edge, bbox);
        let delta = if horizontal { V2::new(difference, 0) } else { V2::new(0, difference) };
        if delta == V2::ZERO {
            continue;
        }
        let Some(item) = work.get(*id) else { continue };
        let delta = adjust_delta_for_grid(&work, &item, delta);
        if delta != V2::ZERO {
            move_by(&mut work, *id, delta);
        }
    }
    let edited = std::mem::take(&mut work.edited);
    apply(commit, doc, edited)?;
    let aligned: Vec<Target> = boxes.iter().map(|(id, _)| Target::Item(*id)).collect();
    clean_up_selection(commit, doc, &aligned)
}
