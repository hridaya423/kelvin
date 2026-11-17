# Stream engine-core: the command core

Branch `t3/engine-command-core`. Build directory `D:/kelvin/target-engine-core`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p kelvin-cli -p xtask` only.

## Design

Every change to a design goes through one function: `Engine::apply_batch(&[Call])`. A call names a registry command and carries its arguments as JSON. The function finds each command, parses its arguments, runs the commands in one transaction, pushes one undo entry, and returns what changed.

### Main types (`crates/engine/src/core/`)

```rust
pub struct Engine {
    pub design: Design,            // the documents
    pub project: Option<Project>,  // None for a schematic opened without a project file
    pub dir: PathBuf,              // document names are relative to this directory
    undo: Vec<Entry>, redo: Vec<Entry>,
    revision: u64,                 // grows by one per apply, undo, and redo
    modified: BTreeSet<DocId>,     // documents that a save writes
}

pub struct Design { pub schematic: Option<Schematic>, sheet_links: BTreeMap<SheetLink, usize> }
pub enum DocId { Screen(usize) }           // later: Board
pub enum Item { Sch(SchItem) }             // later: Board(BoardItem)

pub struct Call { pub command: String, pub args: serde_json::Value }
pub struct Applied { pub revision: u64, pub description: String, pub diff: Diff }
pub struct Diff { pub added: Vec<ItemChange>, pub removed: Vec<ItemChange>, pub modified: Vec<ItemChange> }
pub struct ItemChange { pub document: String, pub id: String, pub kind: &'static str }

pub struct Commit<'a> { design: &'a mut Design, pickers: Vec<Picker> }
enum Picker {                              // KiCad's ITEM_PICKER with its UNDO_REDO status
    New { doc, index, id, kind },          // the item is in the document at `index`
    Deleted { doc, index, item },          // the item was at `index`; the picker holds it
    Changed { doc, index, item },          // the other state of the item at `index`
    LibSymbol { doc, name, other },        // the other state of one entry of a screen's symbol cache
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

- A document is one schematic screen, and later the board. The API names a document by its file path relative to the project directory, with `/` separators.
- An item is addressed by its `Kiid`. A command looks the identifier up in every document. Zero matches and two matches are typed errors.
- A change inside a container (a pin or a field of a symbol, a pin of a sheet, a cell of a table) is a modification of the container.

### Transactions

A command changes the design only through its `Commit`: `add`, `remove`, `modify`, and `insert_lib_symbol`. Each method changes the model at once and records a picker, as KiCad's `COMMIT` with `CHT_DONE` does. The first `modify` of an item keeps a copy of it; a later `modify` of the same item in the same commit keeps nothing.

- `Ok` from every call: the pickers become one undo entry and one diff.
- `Err` from any call: `put_data_in_previous_state` runs on the pickers and the model is exactly as before. The error names the failing call.
- Undo and redo are the same function, a port of `SCH_EDIT_FRAME::PutDataInPreviousState` followed by `ReversePickersListOrder`: walk the pickers backwards, swap `New` with `Deleted` and each `Changed` copy with the model item, then reverse the list. Each picker keeps the index where the item was, so every step restores the exact item order.
- The diff nets the pickers per item: present before and after is `modified`, present only after is `added`, present only before is `removed`. Entries sort by document, then identifier.
- A commit that touches a sheet rebuilds the sheet links and the hierarchy, as `RefreshHierarchy` does. The links map each sheet (screen, identifier, file name) to the screen of its file. They are made at load and only grow, so undo and redo always find a sheet's screen again.

KiCad rules that the commit keeps:

- Removing an item from a group modifies the group (`COMMIT::Stage` and `pushSchEdit`).
- Removing the last symbol that uses a cached library symbol removes that cache entry (`SCH_SCREEN::Remove`). An added symbol needs its library symbol in the cache.
- A new item may not reuse an identifier of its document: the reader would change a repeated identifier on the next load (`parseKIID`), and the identifier would no longer address one item.
- A new sheet that names a file of its own ancestors is refused (`CheckSheetForRecursion`).

### Worked example: `item.move`

The table row:

```rust
CommandDef {
    name: "item.move",
    title: "Move items",
    description: "Moves items by an offset in nanometres. Moving a group moves its members.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The items to move.").required(),
        ArgDef::new("dx", ArgKind::Integer, "The horizontal offset in nanometres.").default("0"),
        ArgDef::new("dy", ArgKind::Integer, "The vertical offset in nanometres, positive down.").default("0"),
    ],
    kicad_actions: &["eeschema.InteractiveMove.move"],
    run: item_move,
},
```

The function:

```rust
fn item_move(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let targets = commit.expand_groups(args.ids("ids"))?;
    for (doc, id) in targets {
        let delta = doc_offset(doc, args.int("dx"), args.int("dy"))?;
        commit.modify(doc, id, |item| item.move_by(delta))?;
    }
    Ok(())
}
```

An agent sends `{"command": "item.move", "args": {"ids": ["…"], "dx": 1270000}}` and receives the revision and the diff with one `modified` entry per moved item.

## How to add a command

1. Write one function `fn noun_verb(commit: &mut Commit, args: &Args) -> Result<(), CommandError>` in `core/commands.rs`, or in a new file of `core/` when the file passes 1,000 lines. Read arguments with the typed getters (`args.ids`, `args.id`, `args.int`, `args.text`, `args.document`). Change the design only through `commit`.
2. Add one row to `COMMANDS`. The name has the form `noun.verb`. The description is one sentence for a person and for an agent. Name every KiCad action that the command replaces in `kicad_actions`; a test checks each name against `engine::action`.
3. If the command needs a new argument type, add a variant to `ArgKind` with its parse rule and its JSON Schema in `core/args.rs`.

The MCP server, the batch tools, and the schemas pick the new row up without another edit.

## How to add a query

1. Write one function `fn name(engine: &Engine, args: &Args) -> Result<Value, CommandError>` in `core/queries.rs`.
2. Add one row to `QUERIES`.

## How the board fits

The board arrives as a second document kind. These are the edits, all inside `core/`:

- `DocId::Board` and `Item::Board(BoardItem)`, where `BoardItem` has one variant per `Vec` of `Board` (footprint, drawing, track, point, zone, group, generator). A picker index is then the index inside the item's own `Vec`.
- A second arm in each function of `core/design.rs`: locate an item, insert, take, swap, iterate, render the document text, kind, position, label, `move_by`, and parse item text.
- `item.move` converts nanometres to board units (1 nm), so no conversion is needed.

## Done

(in progress)

## Remaining

(in progress)
