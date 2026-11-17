# Brief: pcb-edit

Stream name: `pcb-edit`. Build directory: `D:/kelvin/target-pcb-edit`. Needs `engine-core` and `connectivity` on `dev`. Build `-p kelvin-engine -p kelvin-cli -p xtask`.

## Goal

Every board edit that a KiCad user can make is one engine command with a name, a documentation line, a JSON Schema, and a default key. The app, the `kelvin` binary, and an agent over MCP call the same command. A board that Kelvin edited and saved is a board that KiCad opens without a warning and re-saves without a change.

Design the commands for an agent first: semantic arguments (references, net names, uuids, layers by name, lengths in nm), no pixel coordinates, no hidden tool state. The interactive tool in the app is then a thin loop that previews and applies the same command.

## What exists on your branch

Read the progress file of each:

- `crates/engine/src/core/` (`docs/progress/engine-core.md`): `Engine`, transactions that mirror KiCad's `COMMIT`, `Diff`, the command registry with generated JSON Schema, the first commands, queries, `kelvin mcp`, and `cargo xtask core-fuzz`. Its progress file says how a stream adds a command; follow it exactly.
- `crates/engine/src/action/` (`docs/progress/actions.md`): KiCad's 893 actions with names, labels, and default keys. A command that does what a KiCad action does binds to that action by `Action::name`.
- `crates/engine/src/pcb/` (`docs/progress/pcb-io.md`) and `crates/engine/src/pcb/connectivity/` (`docs/progress/connectivity.md`): the model, item shapes, nets, the incremental connectivity update.
- `crates/engine/src/properties/` (`docs/progress/properties.md`), if merged: every editable property with its getter and setter.
- `docs/parity/02-actions-pcb.md`, `04-actions-common.md`, `09-items.md`, and your 119 rows in `docs/parity/14-unassigned.md`: the list of what must exist.

State on `dev` since the engine-core merge (2026-11-17), from the orchestrator's review of the interface:

- `docs/progress/engine-core.md` has the types, a worked example (`item.move`), and the sections "How to add a command", "How to add a query", and "How to add an item kind". Follow them. A command is one function `fn noun_verb(commit: &mut Commit, args: &Args) -> Result<(), CommandError>` plus one row in `COMMANDS`; it changes the design only through `Commit`. `core/commands.rs` holds the four generic commands; put your commands in new files of `crates/engine/src/core/` (one file per command family) and add their rows to `COMMANDS`, so that two edit streams do not edit the same file. A new argument type is a new `ArgKind` variant in `core/args.rs`: add the kinds your commands need (layer, net name, reference, point, angle, length, enumeration) with a parse rule and a JSON Schema, so that an agent gets a typed schema and not free text.
- `Engine` hands out `&Design` through `Engine::design()`. Nothing outside a `Commit` gets `&mut Design`. Keep that.
- The four commands so far are generic: `item.add` and `item.replace` take the item as S-expression text. Your commands are the semantic ones that the plan asks for.
- Known limits that your stream meets: no cleanup after an edit (wire merge and junctions on the schematic side are not ported); no drag; `Design::find` scans the lists (the progress file gives the upgrade path: do it when a command needs many lookups); a group has no position; a teardrop zone has no uuid in the file, so it gets a new id at every open, and an agent cannot hold such an id across sessions.
- `Applied` holds the revision, a description, and the diff. It has no violation delta yet; the check streams add it. `apply_batch` takes no author and no label yet; the app-wire stream adds them when it builds the history and the proposals.
- `cargo xtask core-fuzz` runs in release and takes 35 minutes over the whole corpus; give it a filter while you work.
- Set `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`: the core tests write their fixtures to the temp directory.
- Board side: every board item kind already has a `Move` port in `core/pcb_item.rs`; build `Rotate`, `Flip`, and `Mirror` beside it. Removing an item from a group or a generator modifies that group, and a new net name is appended with undo (`Commit::set_nets`).

State on `dev` since the connectivity merge (2026-11-17):

- `docs/progress/connectivity.md` has the public API: `connectivity::build_connectivity(&mut Board)`, `ConnectivityData` with KiCad's queries and the incremental `add`, `remove`, `update`, `move_by`, the ratsnest and the local ratsnest, `FromToCache`, `topo_match`, and the item geometry (`pad_geom.rs`, `track_geom.rs`, `shape_geom.rs`: effective shapes, polygons, boxes, hit tests, `flash_layer`). Use them; do not port item geometry again.
- Gates on its branch: unconnected items equal the DRC oracle on 300 boards, and pad and via nets equal `kicad-cli pcb export ipcd356` on 303 boards. `cargo xtask connectivity-compare` and `ipc356-compare` are regression gates for you.
- An item is named by `ItemRef`, an index into the board's lists. A full build takes 14.2 s on `jetson-agx-thor-baseboard` in release (zone triangulation takes most of it); KiCad triangulates on a thread pool.
- **Yours, and first, because every interactive edit and every agent edit depends on it:** connectivity after a commit. `ItemRef` indices break when a commit removes an item from a list (the progress file says: after a deletion, rebuild), and a rebuild takes seconds on a large board. Make the engine keep one `ConnectivityData` for the open board and update it per commit as `BOARD_COMMIT::Push` does (`Add`, `Remove`, `Update`, `PropagateNets` on the dirty clusters, the ratsnest of the dirty nets). Solve the identity problem at its root: either stable handles instead of list indices in `ItemRef`, or an index fix-up from the commit's pickers; choose with the engine-core slot design in view and record the choice. Keep the zone triangulation of an unchanged zone. Target: a move of one footprint on `jetson-agx-thor-baseboard` updates connectivity in less than 10 ms in release; report the real number. The full build at open may triangulate zone fills on scoped threads, in a fixed order, because the result does not depend on the thread count; say what the open time becomes.
- Port `RemovedFootprintChildLeavesConnectivity` (`qa/tests/pcbnew/test_board_commit.cpp`), which the connectivity stream left for a stream with a commit.
- Expose connectivity to agents and the app as queries: the nets with their pad counts, the items of a net, the unconnected edges, the ratsnest of a net and of a component.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- the board command directory that `docs/progress/engine-core.md` names for board commands, and new files in `crates/engine/src/pcb/` for item operations (`Move`, `Rotate`, `Flip`, `Mirror`, hit tests, bounding boxes) that no merged stream ported
- `xtask/src/pcb_edit.rs` (plus the smallest edit in `xtask/src/main.rs`)
- `docs/progress/pcb-edit.md`

## Work

KiCad source is in `D:/kelvin/ref/kicad`. The files under `pcbnew/tools/` mix three things: the edit itself, the interactive loop (mouse events, previews, cursors), and dialogs. Port the edit as a command. Leave the loop and the dialogs to the `app-tools` stream, and write down for it, per tool, which commands the loop calls and which preview it shows.

1. Item operations on every board item class (`pcbnew/pcb_*.cpp`, `pad.cpp`, `footprint.cpp`, `zone.cpp`, `pcb_track.cpp`, `pcb_group.cpp`, `pcb_generator.cpp`): `Move`, `Rotate`, `Flip`, `Mirror`, `HitTest` (point and box, with accuracy), `GetBoundingBox`, `GetSelectMenuText`, `Duplicate` with new uuids, `SetLayer` and layer-set changes. Footprint flip moves every child to the paired layer and mirrors text as KiCad does.
2. `pcbnew/board_commit.cpp`: what a commit does besides storing the diff: connectivity update, the footprint child handling, group membership, teardrop and generator update triggers. Confirm that the engine-core transaction does each of these for boards; add what is missing through the hook that engine-core gives.
3. Selection as a query, not as state: `pcb_selection_tool.cpp` logic for hit candidates and their order (`GuessSelectionCandidates`), the selection filter, `expandConnection`, select net, select same sheet, select by box with window and crossing modes, group entry. A command takes explicit item ids; the selection query returns ids. The app keeps the selected set.
4. Edit commands from `edit_tool.cpp`, `edit_tool_move_fct.cpp`, `item_modification_routine.cpp`, `position_relative_tool.cpp`, `align_distribute_tool.cpp`, `array_tool.cpp` with `common/array_options.cpp`, `pcb_group_tool.cpp`, `convert_tool.cpp`, `global_edit_tool.cpp`, `pad_tool.cpp`, `board_reannotate_tool.cpp`, `pcb_edit_table_tool.cpp`, `pcb_control.cpp` (paste, append board, delete, layer changes, origin setting), `board_editor_control.cpp` (track and via size changes, zone merge and duplicate, lock and unlock, footprint placement helpers): move, move exact, rotate, flip, mirror, delete with KiCad's rules for locked items and footprint children, duplicate, array, align, distribute, swap, fillet, chamfer, extend, heal, outline boolean operations, change track width, drag-free track endpoint moves, group and ungroup, lock, pack and move footprints, renumber pads, reannotate.
5. Creation commands from `drawing_tool.cpp`, `zone_create_helper.cpp`, `pcb_point_editor.cpp` (the corner edits as commands: move corner, add corner, remove corner, chamfer zone corner), and footprint placement from a library (`fp-lib-table` through `engine::project`; the stock libraries are in `D:/KiCad/share/kicad/footprints`): line, arc, circle, rectangle, polygon, bezier, text, text box, table, dimension of each kind, image, barcode, zone, rule area, via, track segment and arc without shove (a plain segment with the net of what it touches, as KiCad's `DRAWING_TOOL::DrawVia` and the non-routing paths resolve nets), footprint, design block.
6. `pcb_grid_helper.cpp` and the snapping rules as a query (`snap(point, context) -> point`), because an agent that places by coordinates wants the same snapping as the user.
7. `board_inspection_tool.cpp` as queries: clearance resolution and constraint reports when `drc-engine` is merged (otherwise list them), net inspection, measure, compare footprint with library.

`multichannel_tool.cpp`, `generator_tool.cpp`, and `zone_filler_tool.cpp` belong to later streams (`sync`, `router-board`, `zones`); list anything of theirs that you needed.

## Gate

No `kicad-cli` command edits a board, so the gate uses KiCad as a reader of what Kelvin wrote.

- `cargo xtask core-fuzz` with every new command in its random set: undo and redo give exact bytes; 0 failures.
- `cargo xtask pcb-edit-oracle [seed] [count]`: on private copies of 30 corpus boards (name them), apply a random sequence of valid commands with the port, save, then run `kicad-cli pcb upgrade --force` on the saved file (under `D:/kelvin/oracle/pcb-edit/`). The file that KiCad writes must equal the file that Kelvin wrote, byte for byte. This proves that every edit leaves a board in the state KiCad itself would save: sorted, with valid nets, uuids, and group membership. Report sequences run, files equal, files different with the first differing line and the command that caused it. Target: 0 different over at least 2,000 sequences.
- For the same saved files, `cargo xtask connectivity-compare` style: Kelvin's unconnected list after the edits equals the list in the JSON that `kicad-cli pcb drc` writes for the saved file. This checks the incremental connectivity update against a full KiCad rebuild.
- Port KiCad's tests that reach this code: `qa/tests/pcbnew/` for item `Move`, `Rotate`, `Flip`, `Mirror` (`test_board_item.cpp` and the per-item files), `test_array*.cpp`, `test_pad_numbering.cpp`, `test_item_modification_routine*`, `test_shape_corner*`, group tests, and `qa/tests/libs/kimath` tests that the shapes stream left for an edit stream.
- The command table in `docs/progress/pcb-edit.md`: every command with its KiCad action, and every action of `docs/parity/02-actions-pcb.md` that has no command yet with its reason. `cargo xtask parity` or a check in `xtask/src/pcb_edit.rs` prints the count of board actions with a command and without.
- `cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4` passes; `cargo xtask pcb-roundtrip` keeps its numbers.
