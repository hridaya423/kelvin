# Stream engine-core: the command core

Branch `t3/engine-command-core`. Build directory `D:/kelvin/target-engine-core`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p kelvin-cli -p xtask` only.

## Design

Every change to a design goes through one function: `Engine::apply_batch(&[Call])`. A call names a registry command and carries its arguments as JSON. The function finds each command, parses its arguments, runs the commands in one transaction, pushes one undo entry, and returns what changed.

### Main types (`crates/engine/src/core/`)

```rust
pub struct Engine {
    pub design: Design,            // the documents
    pub project: Option<Project>,  // None for a schematic or board opened without a project file
    undo: Vec<Entry>, redo: Vec<Entry>,
    revision: u64,                 // grows by one per apply, undo, and redo
    modified: BTreeSet<DocId>,     // documents that a save writes
}

pub struct Design {
    pub dir: PathBuf,                        // document names are relative to this directory
    pub schematic: Option<Schematic>,
    pub board: Option<(PathBuf, Board)>,     // the board file and its model
    sheet_links: BTreeMap<SheetLink, usize>,
}
pub enum DocId { Screen(usize), Board }
pub enum Item { Sch(SchItem), Board(BoardItem) }
pub enum BoardItem { Footprint, Drawing, Track, Zone, Point, Group, Generator }   // one per list of `Board`
pub enum List { Screen, Footprints, Drawings, Tracks, Zones, Points, Groups, Generators }
pub struct Slot { pub list: List, pub index: usize }                             // where an item sits

pub struct Call { pub command: String, pub args: serde_json::Value }
pub struct Applied { pub revision: u64, pub description: String, pub diff: Diff }
pub struct Diff { pub added: Vec<ItemChange>, pub removed: Vec<ItemChange>, pub modified: Vec<ItemChange> }
pub struct ItemChange { pub document: String, pub id: String, pub kind: &'static str }

pub struct Commit<'a> { design: &'a mut Design, pickers: Vec<Picker> }
enum Picker {                              // KiCad's ITEM_PICKER with its UNDO_REDO status
    New { doc, slot, id, kind },           // the item is in the document at `slot`
    Deleted { doc, slot, item },           // the item was at `slot`; the picker holds it
    Changed { doc, slot, item },           // the other state of the item at `slot`
    LibSymbol { doc, name, other },        // the other state of one entry of a screen's symbol cache
    Nets { other },                        // the other state of the board's net list
}

pub struct CommandDef {
    pub name: &'static str,                // "item.move"
    pub title: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgDef],
    pub kicad_actions: &'static [&'static str],
    pub run: fn(&mut Commit, &Args) -> Result<(), CommandError>,
}
pub struct QueryDef { pub name, pub title, pub description, pub args, pub run: fn(&Engine, &Args) -> Result<Value, CommandError> }
pub struct ArgDef { pub name, pub kind: ArgKind, pub required: bool, pub default: Option<&'static str>, pub description, pub values: &'static [&'static str] }
```

Files:

| File | Holds |
| --- | --- |
| `core/mod.rs` | `Engine`, `Call`, `Diff`, `Applied`, the error types, open and save |
| `core/design.rs` | `Design`, `DocId`, `Item`, `Slot`: the documents and the item lookup |
| `core/commit.rs` | `Commit`, `Picker`, undo and redo (`put_data_in_previous_state`), the diff |
| `core/args.rs` | `ArgDef`, `Args`: argument parsing and JSON Schema |
| `core/commands.rs` | `COMMANDS` and the command functions |
| `core/queries.rs` | `QUERIES` and the query functions |
| `core/sch_item.rs` | port of the schematic `Move` and `GetPosition` methods; kinds, labels, item text |
| `core/pcb_item.rs` | port of the board `Move` and `GetPosition` methods; kinds, labels, item text |
| `crates/cli/src/session.rs` | the MCP tools of `kelvin mcp` |
| `xtask/src/core.rs` | `cargo xtask core-fuzz` |

- A document is one schematic screen or the board. The API names a document by its file path relative to the project directory, with `/` separators.
- `Engine::open` takes a `.kicad_pro`, `.kicad_sch`, or `.kicad_pcb`. When a project file of the same name is beside the file, the project opens with its schematic and its board (`Project::board_file`). Otherwise the file opens alone.
- An item is a top-level item of its document, addressed by its `Kiid`. A command looks the identifier up in every document (`Design::find`, the board-wide lookup that KiCad's item cache gives). Zero matches and two matches are typed errors.
- An identifier inside an item (a pin of a symbol or sheet; a pad, field, graphic, zone, point, or group of a footprint; a cell of a table) gives `CommandError::InsideItem`, which names the container. A change inside a container is a modification of the container, through `item.replace`.
- Kind names are the file tokens: `wire`, `symbol`, `footprint`, `gr_line`, `segment`, `via`, `zone`, `generated`, and so on. `queries::ITEM_KINDS` lists the kinds of both formats once; a test checks it against `sch_item::KINDS` and `pcb_item::KINDS`.
- Offsets in the API are integer nanometres. A schematic unit is 100 nm, and an offset that is not a multiple of 100 nm is an argument error. A board unit is 1 nm.

### Transactions

A command changes the design only through its `Commit`: `add`, `remove`, `modify`, `insert_lib_symbol`, and `set_nets`. Each method changes the model at once and records a picker, as KiCad's `COMMIT` with `CHT_DONE` does. The first `modify` of an item keeps a copy of it; a later `modify` of the same item in the same commit keeps nothing.

- `Ok` from every call: the pickers become one undo entry and one diff.
- `Err` from any call: `put_data_in_previous_state` runs on the pickers and the model is exactly as before. The error names the failing call.
- Undo and redo are the same function, a port of `SCH_EDIT_FRAME::PutDataInPreviousState` followed by `ReversePickersListOrder`: walk the pickers backwards, swap `New` with `Deleted` and each `Changed` copy with the model item, then reverse the list. Each picker keeps the slot (list and index) where the item was, so every step restores the exact item order.
- The diff nets the pickers per item: present before and after is `modified`, present only after is `added`, present only before is `removed`. Entries sort by document, then identifier.
- A commit that touches a sheet rebuilds the sheet links and the hierarchy, as `RefreshHierarchy` does. The links map each sheet (screen, identifier, file name) to the screen of its file. They are made at load and only grow, so undo and redo always find a sheet's screen again.

KiCad rules that the commit keeps:

- Removing an item from a group or a generator modifies that group (`pushSchEdit`, `BOARD_COMMIT::Push`).
- Removing the last symbol that uses a cached library symbol removes that cache entry (`SCH_SCREEN::Remove`). An added symbol needs its library symbol in the cache.
- A new item may not reuse an identifier of its document, inside items too: the schematic reader would change a repeated identifier on the next load (`parseKIID`), and on a board two items would share one entry of the item cache.
- A new sheet that names a file of its own ancestors is refused (`CheckSheetForRecursion`).
- Board item text is read inside the board: the reader gets the board's header (version, general, layers, setup) and its net list (`pcb::parse_board_items`). A net name that the board lacks is appended, as `BOARD::MapNets` does for a paste; the `Nets` picker undoes that.

### Worked example: `item.move`

The table row:

```rust
CommandDef {
    name: "item.move",
    title: "Move items",
    description: "Moves items by an offset in nanometres; moving a group or a generator moves its members. …",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The items to move.").required(),
        ArgDef::new("dx", ArgKind::Integer, "The offset to the right, in nanometres.").default("0"),
        ArgDef::new("dy", ArgKind::Integer, "The offset down, in nanometres.").default("0"),
    ],
    kicad_actions: &["eeschema.InteractiveMove.move", "pcbnew.InteractiveMove.move"],
    run: item_move,
},
```

The function:

```rust
fn item_move(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    for (doc, id) in commit.expand_groups(args.ids("ids"))? {
        let delta = commit.design().offset(doc, args.int("dx"), args.int("dy"))?;
        commit.modify(doc, id, |item| item.move_by(delta))?;
    }
    Ok(())
}
```

`Item::move_by` calls the port of the kind's `Move`: `sch_item::move_item` or `pcb_item::move_item`. An agent sends `{"command": "item.move", "args": {"ids": ["…"], "dx": 1270000}}` and receives the revision and the diff with one `modified` entry per moved item.

## How to add a command

1. Write one function `fn noun_verb(commit: &mut Commit, args: &Args) -> Result<(), CommandError>` in `core/commands.rs`, or in a new file of `core/` when the file passes 1,000 lines. Read arguments with the typed getters (`args.ids`, `args.id`, `args.int`, `args.text`, `args.opt_text`, `args.opt_box`). Change the design only through `commit`.
2. Add one row to `COMMANDS`. The name has the form `noun.verb`. The description is one sentence for a person and for an agent. Name every KiCad action that the command replaces in `kicad_actions`; a test checks each name against `engine::action`.
3. If the command needs a new argument type, add a variant to `ArgKind` with its parse rule and its JSON Schema in `core/args.rs`.

The MCP server, the batch tools, and the schemas pick the new row up without another edit.

## How to add a query

1. Write one function `fn name(engine: &Engine, args: &Args) -> Result<Value, CommandError>` in `core/queries.rs`.
2. Add one row to `QUERIES`.

## How to add an item kind

A new schematic or board item type needs an arm in `sch_item.rs` or `pcb_item.rs` (kind, `move_item`, `position`, `label`, ids) and its token in `KINDS` and `queries::ITEM_KINDS`. A new board list also needs a `List` variant and an arm in each `Design` method that matches on `List`.

## Decisions

- Pickers keep exact indices, so undo restores the order of every list. The board writer sorts the items itself; core-fuzz checks that claim on every fuzzed board (it reverses each list and compares the text). See the gate numbers.
- `Design::find` scans the lists. It does not keep a map from identifier to slot, because every insert and remove moves the slots after it. A lookup costs one pass over the design (about 10 µs per 10,000 items). Upgrade path: a map from identifier to (document, list) that `insert` and `take` keep, with the index found by a scan of one list.
- `modify` checks identifiers against the document only when the change gives the item new identifiers, so a move costs no scan for duplicates.
- `item.delete` does not merge wires or remove junctions. KiCad's delete tool does both through `SCH_EDIT_FRAME::SchematicCleanUp`, which is not ported.
- `item.delete` of a generator deletes its tracks, as `EDIT_TOOL::DeleteItems` does when the selection holds other items. KiCad's `genRemove`, which puts back the straight track when only generators are selected, needs the router and is not ported.
- `item.move` moves no connected wire or track. KiCad's drag does that; the plain move does not.
- A generator's move is the `PCB_TUNING_PATTERN::Move` port: origin, end, members, and base lines move. KiCad's tool regenerates the meander after the move; that is not ported.
- A reference image's `SetPosition` refuses a position whose bitmap box leaves the integer range. The model holds no bitmap size, so that check is not ported.
- A group has no position in `items`: KiCad takes the centre of its bounding box, which needs the bounding boxes of every item kind.
- A group without members is not written, in both formats. `item.add` of a group whose members are not in the same text adds a group that the file does not hold (paste semantics).
- Deleting a sheet leaves its screen in `Schematic::screens`; the screen is no longer in the hierarchy and no save writes it again.
- Schematic files with CRLF line ends: the fuzz compares with LF text, as the writer writes LF.
- `Engine::open`: the file that the path names must read. A schematic or a board that only the project names and that does not read is a load error (`summary.load_errors`), and the project opens without it, as each KiCad editor opens without the other's file.
- A teardrop zone has no uuid in the file: KiCad's writer leaves it out (`if( !aZone->IsTeardropArea() ) FormatUuid`), so each read mints one. A copy of a teardrop zone therefore gets a new identifier at each `preview_batch` and `apply_batch`, and every teardrop zone gets a new identifier when the board is opened again. core-fuzz compares preview and apply diffs with the identifiers of such added items masked.
- core-fuzz runs in release (`cargo run --release -p xtask -- core-fuzz`). A debug build panics on an `i32` overflow in pcb-io's `EdaShape::calc_arc_angles` (`pcb/shape.rs:239`) on a corpus board; pcb-io runs its gate in release, where the subtraction wraps as it does in KiCad.

## Done

- Commands `item.add`, `item.delete`, `item.move`, `item.replace` for schematic screens and the board. Engine functions and MCP tools `undo`, `redo`, `save`, `open`, `apply_batch`, `preview_batch`. Queries `summary`, `items`, `item`.
- Board: `DocId::Board`, the seven board lists, the board-wide lookup, item text in and out (`pcb::parse_board_items`, `pcb_item::write_item`), net growth with undo, and the `Move` port for every board item kind: footprint (fields with render caches, pads, zones, graphics, points), segment, arc, via, every graphic shape, text, text box, dimension (with `Update`), target, reference image, table, barcode, point, zone (outline and fills), group, and tuning-pattern generator.
- pcb edits, kept small: `Out::format_board_header` (the start of `format_board`, split out), `Parser::parse_board_file` takes the board to fill, and `pcb::parse_board_items`.
- `kelvin mcp [project]` serves the engine over MCP (`crates/cli/src/session.rs`).
- Tests: unit tests in `core/tests.rs` (argument parser, schemas, registry and KiCad action names, batch atomicity, preview, undo and redo, refusals, queries, board move with pads and fields, inside-item error, net growth and its undo, the kind list); the end-to-end MCP test `crates/cli/tests/mcp.rs`.

## Gate numbers

At commit "core-fuzz: show the first line that depends on list order", in release, with `TMP` and `TEMP` on `D:` (drive C was full):

- `cargo run --release -p xtask -- core-fuzz`: schematics: files 47, steps 2350, rejected batches 27, previews 254, failures 0; not fuzzed: 3 without items, 17 current-format files not saved identical. Boards: files 216, steps 10800, rejected batches 195, previews 1179, failures 0; not fuzzed: 3 without items, 79 not identical in pcb-roundtrip, 9 over 4,000,000 bytes. 35 minutes.
- Board list order: 1 of 216 boards writes a different text when its lists are reversed (`qa/data/pcbnew/reverse_via.kicad_pcb`, line 1517: two items that tie in the writer's sort). So undo must restore the order inside the lists, and the pickers do.
- `sch-roundtrip`: identical 689, different 0, error 0, rejected as newer than KiCad 10: 2. 36 demo projects load.
- `pcb-roundtrip demos`: identical 309, re-save only 1, rejected 0, different 4, error 0. `pcb-roundtrip qa/data/pcbnew`: identical 239, re-save only 40, rejected 1, different 6, error 0. Both equal pcb-io's numbers, so the pcb edits change no output.
- `pcb-roundtrip qa` (all of `qa/data`, more than pcb-io's gate covers): identical 258, re-save only 41, rejected 3, different 34, error 1. The 28 extra differences are boards under `qa/data/eeschema`, `qa/data/fuzz`, and `qa/data/libraries` that differ at the layer list (line 13); the error is a KiCad 5 dimension (`ZoneFill-4.0.7`). These belong to pcb-io. `teardrop_spike.kicad_pcb` was identical in one run and different (`priority 30000` against `30001`) in the next, so its result is not stable between runs.
- `cargo test -j 4 -p kelvin-engine -p kelvin-cli -p xtask` (debug): all pass, no warnings. kelvin-engine 482 unit tests (11 of them in `core::tests`) and 12, 6, 3 in its integration tests; kelvin-cli 14 + 1 unit tests and the MCP e2e test (`tests/mcp.rs`: schematic and board changes, preview, a failing batch, undo, save of only the changed files, byte-identical after undo); xtask 2.

## Remaining

- Port KiCad's schematic cleanup after a delete or a move (wire merge, junctions: `SchematicCleanUp`) and the drag that moves connected wires and tracks. Neither is in the brief; each is a command of its own.
- Regenerate a tuning pattern after a move, and `genRemove` for a delete of generators alone. Both need the router.
- A group's position (bounding box of the members).
- The 9 corpus boards over 4 MB are not fuzzed: each step renders the whole board, and the 85 MB boards take seconds per render. A per-item check of the diff would allow them.
- pcb-io matters seen here, for that stream: the debug overflow in `pcb/shape.rs:239`, the layer list of the 28 `qa/data` boards, and the unstable teardrop priority.
