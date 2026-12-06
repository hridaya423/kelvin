// Port of KiCad 10.0.8 pcbnew/tools/array_tool.cpp (CreateArray, onDialogClosed and TransformItem in the board
// editor), common/array_options.cpp (the grid and circular transforms and item numbers) and pcbnew/tools/board_reannotate_tool.cpp
// (ReannotateDuplicates) with UTIL::GetRefDesNumber (common/refdes_utils.cpp) as a command.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::text::FieldId;
use crate::pcb::trigo::{EdaAngle, rotate_point_about};
use crate::sch::connectivity::design::ref_des_prefix;
use crate::sch::lib_symbol::str_num_cmp_ignore_case;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_align::{Children, hierarchy, parent_footprint, top_items};
use super::pcb_edit::{board_item, deep_duplicate, expanded, modify_board};
use super::pcb_item::{self, BoardItem, BoardRef};
use super::pcb_array_numbering::ArrayAxis;
use super::pcb_swap::{position, set_position};
use super::pcb_transform;
use super::CommandError;

pub(super) const CREATE_ARRAY: CommandDef = CommandDef {
    name: "board_item.create_array",
    effects: &[],
    title: "Create array",
    description: "Copies board items into a grid or around a circle, as KiCad's Create Array dialog in the board \
                  editor. The originals take the last place of the array and the copies the others; with arrange, \
                  the items themselves are placed one per place in id order instead. A footprint's own item stands \
                  for its footprint, an item in a group for its top group. Footprint copies get free references \
                  unless reannotate is false. The arguments are the dialog's fields with its first values; locked \
                  items are arrayed too, as in KiCad.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items.").required(),
        ArgDef::new("kind", ArgKind::Text, "The array: grid or circular.").values(&["grid", "circular"]).default("\"grid\""),
        ArgDef::new("nx", ArgKind::Integer, "Grid: the number of columns.").default("5"),
        ArgDef::new("ny", ArgKind::Integer, "Grid: the number of rows.").default("5"),
        ArgDef::new("dx", ArgKind::Integer, "Grid: the column spacing in nanometres.").default("2540000"),
        ArgDef::new("dy", ArgKind::Integer, "Grid: the row spacing in nanometres.").default("2540000"),
        ArgDef::new("offset_x", ArgKind::Integer, "Grid: the x shift of each row, in nanometres.").default("0"),
        ArgDef::new("offset_y", ArgKind::Integer, "Grid: the y shift of each column, in nanometres.").default("0"),
        ArgDef::new("stagger", ArgKind::Integer, "Grid: the stagger period; 1 is none.").default("1"),
        ArgDef::new("stagger_rows", ArgKind::Bool, "Grid: stagger rows, not columns.").default("true"),
        ArgDef::new("centred", ArgKind::Bool, "Grid: centre the array on the items instead of starting at them.").default("true"),
        ArgDef::new("horizontal_first", ArgKind::Bool, "Grid: fill rows first, not columns.").default("true"),
        ArgDef::new("reverse_alternate", ArgKind::Bool, "Grid: run every other row back.").default("false"),
        ArgDef::new("centre", ArgKind::Point, "Circular: the centre, [x, y] in nanometres; required for a circular array."),
        ArgDef::new("angle", ArgKind::Number, "Circular: the step in degrees; 0 spreads the items over the full circle.")
            .default("90"),
        ArgDef::new("angle_offset", ArgKind::Number, "Circular: the angle of the first place, in degrees.").default("0"),
        ArgDef::new("clockwise", ArgKind::Bool, "Circular: step clockwise on screen.").default("true"),
        ArgDef::new("count", ArgKind::Integer, "Circular: the number of places.").default("4"),
        ArgDef::new("rotate_items", ArgKind::Bool, "Circular: turn each copy with its step.").default("false"),
        ArgDef::new("arrange", ArgKind::Bool, "Place the items themselves instead of copying them.").default("false"),
        ArgDef::new("reannotate", ArgKind::Bool, "Give footprint copies free references.").default("true"),
    ],
    kicad_actions: &["pcbnew.Array.createArray"],
    run: create_array,
};

#[derive(Clone, Copy, Default)]
pub(super) struct ArrayNumbering {
    pub(super) should_number: bool,
    pub(super) start_is_specified: bool,
}

pub(super) enum ArrayOptions {
    Grid {
        nx: i32,
        ny: i32,
        horizontal_then_vertical: bool,
        reverse_numbering_alternate: bool,
        delta: V2,
        offset: V2,
        stagger: i32,
        stagger_rows: bool,
        centred: bool,
        two_d_numbering: bool,
        pri_axis: ArrayAxis,
        sec_axis: ArrayAxis,
        numbering: ArrayNumbering,
    },
    Circular {
        n_pts: i32,
        angle: f64,
        angle_offset: f64,
        clockwise: bool,
        centre: V2,
        rotate_items: bool,
        axis: ArrayAxis,
        numbering: ArrayNumbering,
    },
}

impl ArrayOptions {
    pub(super) fn numbering_start_is_specified(&self) -> bool {
        let (ArrayOptions::Grid { numbering, .. } | ArrayOptions::Circular { numbering, .. }) = self;
        numbering.should_number && numbering.start_is_specified
    }

    pub(super) fn item_number(&self, n: i32) -> String {
        match self {
            ArrayOptions::Grid { two_d_numbering: true, pri_axis, sec_axis, .. } => {
                let (x, y) = self.grid_coords(n);
                format!("{}{}", pri_axis.item_number(x), sec_axis.item_number(y))
            }
            ArrayOptions::Grid { pri_axis, .. } => pri_axis.item_number(n),
            ArrayOptions::Circular { axis, .. } => axis.item_number(n),
        }
    }

    pub(super) fn array_size(&self) -> i32 {
        match self {
            ArrayOptions::Grid { nx, ny, .. } => nx * ny,
            ArrayOptions::Circular { n_pts, .. } => *n_pts,
        }
    }

    fn rotates(&self) -> bool {
        matches!(self, ArrayOptions::Circular { rotate_items: true, .. })
    }

    pub(super) fn transform(&self, n: i32, pos: V2) -> (V2, EdaAngle) {
        match *self {
            ArrayOptions::Grid { nx, ny, delta, offset, centred, .. } => {
                let mut point = self.item_pos_relative_to_item0(n);
                if centred {
                    let extent_x = (nx - 1) * delta.x + (ny - 1) * offset.x;
                    let extent_y = (ny - 1) * delta.y + (nx - 1) * offset.y;
                    point = point - V2::new(extent_x, extent_y) / 2.0;
                }
                (point, EdaAngle(0.0))
            }
            ArrayOptions::Circular { n_pts, angle, angle_offset, clockwise, centre, rotate_items, .. } => {
                let mut step = if angle == 0.0 { 360.0 * f64::from(n) / f64::from(n_pts) } else { angle * f64::from(n) };
                step += angle_offset;
                if clockwise {
                    step = -step;
                }
                let new_pos = rotate_point_about(pos, centre, EdaAngle(step));
                (new_pos - pos, EdaAngle(if rotate_items { step } else { 0.0 }))
            }
        }
    }

    fn grid_coords(&self, n: i32) -> (i32, i32) {
        let ArrayOptions::Grid { nx, ny, horizontal_then_vertical, reverse_numbering_alternate, .. } = *self else {
            unreachable!("grid coordinates belong to a grid")
        };
        let axis_size = if horizontal_then_vertical { nx } else { ny };
        let (mut x, y) = (n % axis_size, n / axis_size);
        if reverse_numbering_alternate && y % 2 != 0 {
            x = axis_size - x - 1;
        }
        (x, y)
    }

    fn item_pos_relative_to_item0(&self, n: i32) -> V2 {
        let ArrayOptions::Grid { horizontal_then_vertical, delta, offset, stagger, stagger_rows, .. } = *self else {
            unreachable!("grid positions belong to a grid")
        };
        let (mut x, mut y) = self.grid_coords(n);
        if !horizontal_then_vertical {
            std::mem::swap(&mut x, &mut y);
        }
        let mut point = V2::new(x * delta.x + y * offset.x, y * delta.y + x * offset.y);
        if stagger.abs() > 1 {
            let period = stagger.abs();
            let stagger_idx = (if stagger_rows { y } else { x }) % period;
            let stagger_delta = if stagger_rows { V2::new(delta.x, offset.y) } else { V2::new(offset.x, delta.y) };
            let factor = f64::from(stagger_idx).copysign(f64::from(stagger)) / f64::from(period);
            point = point + V2::new((f64::from(stagger_delta.x) * factor) as i32, (f64::from(stagger_delta.y) * factor) as i32);
        }
        point
    }
}

fn transform_item(commit: &mut Commit, options: &ArrayOptions, index: i32, id: Kiid) -> Result<(), CommandError> {
    let pos = match options {
        ArrayOptions::Circular { .. } => position(commit.design(), id)?,
        ArrayOptions::Grid { .. } => V2::default(),
    };
    let (offset, rotation) = options.transform(index, pos);
    let members = expanded(commit, &[id])?;
    for &member in &members {
        modify_board(commit, member, |item| pcb_item::move_item(item, offset))?;
    }
    let centre = if rotation.0 != 0.0 { position(commit.design(), id)? } else { position(commit.design(), id).unwrap_or_default() };
    let max_error = commit.design().pcb().design.max_error;
    for member in members {
        let item = board_item(commit, member)?;
        if pcb_transform::refusal(&item, Some(rotation)).is_none() {
            modify_board(commit, member, |item| pcb_transform::rotate_item(item, centre, rotation, max_error))?;
        }
    }
    Ok(())
}

fn ref_des_number(reference: &str) -> i32 {
    reference.find(|c: char| c.is_ascii_digit()).and_then(|first| reference[first..].parse::<i32>().ok()).unwrap_or(-1)
}

fn footprints_in(commit: &Commit, ids: &[Kiid]) -> Result<Vec<Kiid>, CommandError> {
    let items = top_items(commit.design());
    let mut footprints = Vec::new();
    for &id in ids {
        match items.get(&id) {
            Some(BoardRef::Footprint(_)) => footprints.push(id),
            Some(BoardRef::Group(_)) => {
                for (_, member) in commit.expand_groups(&[id])?.into_iter().skip(1) {
                    if matches!(items.get(&member), Some(BoardRef::Footprint(_))) {
                        footprints.push(member);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(footprints)
}

fn reference_and_position(commit: &Commit, id: Kiid) -> (String, V2) {
    let footprint = commit.design().pcb().footprints.iter().find(|footprint| footprint.uuid == id).expect("a footprint of the array");
    (footprint.reference().to_string(), footprint.pos)
}

pub(super) fn reannotate_duplicates(commit: &mut Commit, board_footprints: &[Kiid], selection: &[Kiid], additional: &[Kiid]) -> Result<(), CommandError> {
    if selection.is_empty() {
        return Ok(());
    }
    let mut on_board = board_footprints.to_vec();
    on_board.extend(footprints_in(commit, additional)?);
    let mut used: Vec<(String, Kiid)> = on_board.iter().map(|&id| (reference_and_position(commit, id).0, id)).collect();
    let mut in_selection: Vec<(Kiid, String, V2)> = footprints_in(commit, selection)?
        .into_iter()
        .map(|id| {
            let (reference, pos) = reference_and_position(commit, id);
            (id, reference, pos)
        })
        .collect();
    in_selection.sort_by(|(a_id, a_ref, a_pos), (b_id, b_ref, b_pos)| match str_num_cmp_ignore_case(a_ref, b_ref) {
        Ordering::Equal if a_pos.y == b_pos.y && a_pos.x == b_pos.x => a_id.cmp(b_id),
        Ordering::Equal if a_pos.y == b_pos.y => a_pos.x.cmp(&b_pos.x),
        Ordering::Equal => b_pos.y.cmp(&a_pos.y),
        order => order,
    });
    for (id, reference, _) in in_selection {
        let stem = ref_des_prefix(&reference).to_string();
        let mut value = ref_des_number(&reference);
        let mut duplicate = false;
        let mut current = reference.clone();
        while used.iter().any(|(used_ref, _)| *used_ref == current) {
            duplicate |= used.iter().any(|(used_ref, used_id)| *used_ref == current && *used_id != id);
            if !duplicate {
                break;
            }
            value = if value < 0 { 1 } else { value + 1 };
            current = format!("{stem}{value}");
        }
        if current != reference {
            let renamed = current.clone();
            modify_board(commit, id, |item| {
                if let BoardItem::Footprint(footprint) = item {
                    for field in footprint.fields.iter_mut().filter(|field| field.id == FieldId::Reference) {
                        field.text.base.text = renamed.clone();
                    }
                }
            })?;
        }
        if duplicate {
            used.push((current, id));
        }
    }
    Ok(())
}

fn options(commit: &Commit, args: &Args) -> Result<ArrayOptions, CommandError> {
    let int = |name: &str| {
        i32::try_from(args.int(name)).map_err(|_| CommandError::argument(name, "the value does not fit a coordinate".to_string()))
    };
    let count = |name: &str| match int(name)? {
        value if value >= 1 => Ok(value),
        _ => Err(CommandError::argument(name, "an array has at least one place".to_string())),
    };
    if args.text("kind") == "circular" {
        let [x, y] = args.opt_point("centre").ok_or_else(|| CommandError::argument("centre", "a circular array needs a centre".to_string()))?;
        return Ok(ArrayOptions::Circular {
            n_pts: count("count")?,
            angle: args.number("angle"),
            angle_offset: args.number("angle_offset"),
            clockwise: args.bool("clockwise"),
            centre: commit.design().offset(DocId::Board, x, y)?,
            rotate_items: args.bool("rotate_items"),
            axis: ArrayAxis::default(),
            numbering: ArrayNumbering::default(),
        });
    }
    let (nx, ny) = (count("nx")?, count("ny")?);
    nx.checked_mul(ny).ok_or_else(|| CommandError::argument("ny", "the array is too large".to_string()))?;
    Ok(ArrayOptions::Grid {
        nx,
        ny,
        horizontal_then_vertical: args.bool("horizontal_first"),
        reverse_numbering_alternate: args.bool("reverse_alternate"),
        delta: V2::new(int("dx")?, int("dy")?),
        offset: V2::new(int("offset_x")?, int("offset_y")?),
        stagger: int("stagger")?,
        stagger_rows: args.bool("stagger_rows"),
        centred: args.bool("centred"),
        two_d_numbering: false,
        pri_axis: ArrayAxis::default(),
        sec_axis: ArrayAxis::default(),
        numbering: ArrayNumbering::default(),
    })
}

fn arrayed(commit: &Commit, id: Kiid, footprints: &mut HashSet<Kiid>) -> Option<Kiid> {
    match parent_footprint(commit.design(), id) {
        Some(footprint) => footprints.insert(footprint.uuid).then_some(footprint.uuid),
        None => Some(id),
    }
}

fn arrange(commit: &mut Commit, options: &ArrayOptions, selection: &[Kiid]) -> Result<(), CommandError> {
    let mut footprints = HashSet::new();
    let mut items = selection.iter().filter_map(|&id| arrayed(commit, id, &mut footprints)).collect::<Vec<_>>().into_iter();
    let mut first = None;
    for array_index in 0..options.array_size() {
        let Some(item) = items.next() else { break };
        match first {
            None => first = Some(item),
            Some(first) => {
                let at = position(commit.design(), first)?;
                set_position(commit, item, at)?;
            }
        }
        transform_item(commit, options, array_index, item)?;
    }
    Ok(())
}

fn create_array(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let selection = hierarchy(commit.design(), args.ids("ids"), Children::Keep)?;
    if selection.is_empty() {
        return Err(CommandError::argument("ids", "no board item to array".to_string()));
    }
    let options = options(commit, args)?;
    if options.rotates() {
        let members = expanded(commit, &selection)?;
        for index in 0..options.array_size() {
            let (_, rotation) = options.transform(index, V2::default());
            for &id in members.iter().filter(|_| rotation.0 != 0.0) {
                if let Some(reason) = pcb_transform::refusal(&board_item(commit, id)?, Some(rotation)) {
                    return Err(CommandError::Refused(format!("{id}: {reason}")));
                }
            }
        }
    }
    if args.bool("arrange") {
        return arrange(commit, &options, &selection);
    }
    let board_footprints: Vec<Kiid> = commit.design().pcb().footprints.iter().map(|footprint| footprint.uuid).collect();
    let array_size = options.array_size();
    let mut all_added: Vec<Kiid> = Vec::new();
    for pt_n in (0..array_size).rev() {
        let mut block = Vec::new();
        let mut footprints = HashSet::new();
        for &id in &selection {
            let Some(item) = arrayed(commit, id, &mut footprints) else { continue };
            if pt_n == 0 {
                transform_item(commit, &options, array_size - 1, item)?;
                block.push(item);
                continue;
            }
            let mut copies = Vec::new();
            let copy = deep_duplicate(commit, item, V2::default(), &mut copies)?;
            for copy in copies {
                commit.add(DocId::Board, Item::Board(copy))?;
            }
            if let Some(group) = commit.design().parent_group(DocId::Board, item) {
                modify_board(commit, group, |group| group.members_mut().expect("a parent group has members").push(copy))?;
            }
            transform_item(commit, &options, array_size - pt_n - 1, copy)?;
            block.push(copy);
        }
        if args.bool("reannotate") && pt_n != array_size - 1 {
            reannotate_duplicates(commit, &board_footprints, &block, &all_added)?;
        }
        all_added.extend(block);
    }
    Ok(())
}
