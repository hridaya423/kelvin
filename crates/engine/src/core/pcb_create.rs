// Port of KiCad 10.0.8 pcbnew/tools/board_editor_control.cpp (PlaceFootprint), pcbnew/load_select_footprint.cpp
// (loadFootprint) and pcbnew/footprint_library_adapter.cpp (LoadFootprint, LoadFootprintWithOptionalNickname).

use crate::geom::V2;
use crate::geom::shape::FlipDirection;
use crate::library::footprint::FOOTPRINT_EXTENSION;
use crate::library::{LibraryError, LibraryKind};
use crate::pcb::footprint::{Footprint, LibId};
use crate::pcb::trigo::ANGLE_0;
use crate::sch::lib_symbol::str_num_cmp_ignore_case;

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

/// `FOOTPRINT_LIBRARY_ADAPTER::LoadFootprint`: `None` when the library holds no footprint of that name.
fn read_footprint(design: &Design, nickname: &str, name: &str) -> Result<Option<Footprint>, CommandError> {
    let library = design.library_manager.footprint_library(nickname).map_err(|error| CommandError::Refused(error.to_string()))?;
    match library.footprint(name) {
        Ok(footprint) => Ok(Some(footprint)),
        Err(LibraryError::NoSuchItem { .. }) => Ok(None),
        Err(error) => Err(CommandError::Refused(error.to_string())),
    }
}

/// `FOOTPRINT_LIBRARY_ADAPTER::LoadFootprintWithOptionalNickname`: without a nickname, the first library in
/// `GetLibraryNames` order (natural name order without case) that holds the footprint. Only an enabled `.pretty`
/// directory that holds the file can hold it, so the other libraries are not loaded.
pub(super) fn load_footprint(design: &Design, id: &LibId) -> Result<Footprint, CommandError> {
    let found = if id.library.is_empty() {
        let file = format!("{}.{FOOTPRINT_EXTENSION}", id.item);
        let mut nicknames: Vec<&str> = design
            .library_manager
            .rows(LibraryKind::Footprint)
            .iter()
            .filter(|row| !row.disabled && row.path.join(&file).is_file())
            .map(|row| row.nickname.as_str())
            .collect();
        nicknames.sort_by(|a, b| str_num_cmp_ignore_case(a, b));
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
