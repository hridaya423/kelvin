// Port of KiCad 10.0.8 pcbnew/tools/board_editor_control.cpp (PlaceFootprint), pcbnew/load_select_footprint.cpp
// (loadFootprint), pcbnew/footprint_library_adapter.cpp (LoadFootprintWithOptionalNickname) and the footprint cache
// of pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr.cpp (FP_CACHE::Load, FootprintLoad).

use crate::geom::V2;
use crate::geom::shape::FlipDirection;
use crate::pcb::footprint::{Footprint, LibId};
use crate::pcb::trigo::ANGLE_0;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::pcb_edit::reset_uuids;
use super::pcb_item::{BoardItem, move_item};
use super::pcb_transform::{FlipContext, flip_item, set_footprint_orientation};
use super::CommandError;

pub(super) const PLACE_FOOTPRINT: CommandDef = CommandDef {
    name: "board.place_footprint",
    title: "Place a footprint",
    description: "Places a footprint from a library of the footprint library tables, as KiCad's Place Footprint does: \
                  new ids for the footprint and everything in it, no nets, on the front side, at orientation 0, at the \
                  given position. The footprint is named Nickname:Name; a name without a nickname takes the first \
                  library, in nickname order, that holds it. The reference stays as the library has it, such as REF**.",
    args: &[
        ArgDef::new("footprint", ArgKind::Text, "The library footprint, as Nickname:Name.").required(),
        ArgDef::new("at", ArgKind::Point, "The position of the footprint's anchor, [x, y] in nanometres.").required(),
    ],
    kicad_actions: &["pcbnew.EditorControl.placeFootprint"],
    run: place_footprint,
};

/// `FP_CACHE::Load` of one footprint file: the parsed footprint with the file name as its name.
fn read_footprint(design: &Design, nickname: &str, name: &str) -> Result<Option<Footprint>, CommandError> {
    let Some((_, kind, dir)) = design.footprint_libraries.iter().find(|(library, _, _)| library == nickname) else {
        return Err(CommandError::Refused(format!("no footprint library table names the library {nickname:?}")));
    };
    if kind != "KiCad" {
        return Err(CommandError::Refused(format!("library {nickname:?} is of type {kind}; only KiCad .pretty libraries are ported")));
    }
    let file = dir.join(format!("{name}.kicad_mod"));
    if !file.is_file() {
        return Ok(None);
    }
    let source =
        std::fs::read_to_string(&file).map_err(|error| CommandError::Refused(format!("footprint {}: {error}", file.display())))?;
    let mut footprint =
        crate::pcb::parse_footprint(&source).map_err(|error| CommandError::Refused(format!("footprint {}: {error}", file.display())))?;
    footprint.fpid = LibId { library: nickname.to_string(), item: name.to_string() };
    Ok(Some(footprint))
}

/// `FOOTPRINT_LIBRARY_ADAPTER::LoadFootprintWithOptionalNickname`.
pub(super) fn load_footprint(design: &Design, id: &LibId) -> Result<Footprint, CommandError> {
    let found = if id.library.is_empty() {
        let mut nicknames: Vec<&str> = design.footprint_libraries.iter().map(|(nickname, _, _)| nickname.as_str()).collect();
        nicknames.sort_unstable();
        let mut found = None;
        for nickname in nicknames {
            if let Some(footprint) = read_footprint(design, nickname, &id.item)? {
                found = Some(footprint);
                break;
            }
        }
        found
    } else {
        read_footprint(design, &id.library, &id.item)?
    };
    found.ok_or_else(|| CommandError::argument("footprint", format!("no footprint library holds {:?}", id.format())))
}

pub(super) fn coordinate(value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::argument("at", format!("{value} is outside the board's coordinate range")))
}

/// `BOARD_EDITOR_CONTROL::PlaceFootprint` after the library choice, with the footprint put down at `at`.
fn place_footprint(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let [x, y] = args.point("at");
    let at = V2::new(coordinate(x)?, coordinate(y)?);
    let design = commit.design();
    let footprint = load_footprint(design, &LibId::parse(args.text("footprint")))?;
    let context = FlipContext::new(design.pcb());
    let mut item = BoardItem::Footprint(footprint);
    reset_uuids(&mut item);
    let BoardItem::Footprint(footprint) = &mut item else { unreachable!("the item is a footprint") };
    for pad in &mut footprint.pads {
        pad.net = 0;
    }
    if footprint.is_flipped() {
        let position = footprint.pos;
        flip_item(&mut item, position, FlipDirection::LeftRight, &context);
    }
    let BoardItem::Footprint(footprint) = &mut item else { unreachable!("the item is a footprint") };
    set_footprint_orientation(footprint, ANGLE_0, context.max_error);
    let delta = at - footprint.pos;
    move_item(&mut item, delta);
    commit.add(DocId::Board, Item::Board(item))
}
