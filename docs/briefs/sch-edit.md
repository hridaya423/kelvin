# Brief: sch-edit

Stream name: `sch-edit`. Build directory: `D:/kelvin/target-sch-edit`. Needs `engine-core` and `sch-connectivity` on `dev`. Build `-p kelvin-engine -p kelvin-cli -p xtask`.

## Goal

Every schematic edit that a KiCad user can make is one engine command with a name, a documentation line, a JSON Schema, and a default key. The app, the `kelvin` binary, and an agent over MCP call the same command. An agent must be able to build a schematic from an empty project: place symbols from the libraries, connect them, label nets, add sheets, annotate. The netlist of the saved schematic must be what the agent intended, and KiCad must read the file without a warning.

Design the commands for an agent first: `symbol.place { lib_id, at, unit }`, `wire.connect { from: pin, to: pin }` beside the plain `wire.add { points }`, references and pin numbers instead of coordinates wherever a user thinks in those terms. The interactive tool in the app is then a thin loop over the same commands.

## What exists on your branch

Read the progress file of each:

- `crates/engine/src/core/` (`docs/progress/engine-core.md`): `Engine`, transactions that mirror KiCad's `COMMIT`, `Diff`, the command registry, the first commands (they work on the schematic), queries, `kelvin mcp`, `cargo xtask core-fuzz`. Its progress file says how a stream adds a command; follow it exactly.
- `crates/engine/src/action/` (`docs/progress/actions.md`): KiCad's actions; a command that does what a KiCad action does binds to it by `Action::name`.
- `crates/engine/src/sch/` (`docs/progress/sch-io.md`), `crates/engine/src/sch/connectivity/`, `crates/engine/src/sch/netlist/` (`docs/progress/sch-connectivity.md`): model, hierarchy, post-load fix-ups, connection graph, netlist exporters, `cargo xtask netlist-compare`.
- `crates/engine/src/sch/erc/` (`docs/progress/erc.md`), if merged.
- `docs/parity/03-actions-sch.md`, `04-actions-common.md`, `09-items.md`, and your 103 rows in `docs/parity/14-unassigned.md`.

State on `dev` since the engine-core merge (2026-11-17), from the orchestrator's review of the interface:

- `docs/progress/engine-core.md` has the types, a worked example (`item.move`), and the sections "How to add a command", "How to add a query", and "How to add an item kind". Follow them. A command is one function `fn noun_verb(commit: &mut Commit, args: &Args) -> Result<(), CommandError>` plus one row in `COMMANDS`; it changes the design only through `Commit`. `core/commands.rs` holds the four generic commands; put your commands in new files of `crates/engine/src/core/` (one file per command family) and add their rows to `COMMANDS`, so that two edit streams do not edit the same file. A new argument type is a new `ArgKind` variant in `core/args.rs`: add the kinds your commands need (layer, net name, reference, point, angle, length, enumeration) with a parse rule and a JSON Schema, so that an agent gets a typed schema and not free text.
- `Engine` hands out `&Design` through `Engine::design()`. Nothing outside a `Commit` gets `&mut Design`. Keep that.
- The four commands so far are generic: `item.add` and `item.replace` take the item as S-expression text. Your commands are the semantic ones that the plan asks for.
- Known limits that your stream meets: no cleanup after an edit (wire merge and junctions on the schematic side are not ported); no drag; `Design::find` scans the lists (the progress file gives the upgrade path: do it when a command needs many lookups); a group has no position; a teardrop zone has no uuid in the file, so it gets a new id at every open, and an agent cannot hold such an id across sessions.
- `Applied` holds the revision, a description, and the diff. It has no violation delta yet; the check streams add it. `apply_batch` takes no author and no label yet; the app-wire stream adds them when it builds the history and the proposals.
- `cargo xtask core-fuzz` runs in release and takes 35 minutes over the whole corpus; give it a filter while you work.
- Set `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`: the core tests write their fixtures to the temp directory.
- Schematic side: every schematic item kind has a `Move` port in `core/sch_item.rs`. A commit that touches a sheet rebuilds the sheet links and the hierarchy. The connection graph of the merged sch-connectivity stream is not recalculated by a commit yet: that is your item 2. The sch-connectivity API is in `docs/progress/sch-connectivity.md`; `netlist-compare` on `dev` has kicadsexpr 209 equal and 30 different of 241 (causes: KiCad's R-tree item order, legacy simulation fields), so your netlist oracle must use schematics from the equal set.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- the schematic command directory that `docs/progress/engine-core.md` names, and new files in `crates/engine/src/sch/` for item operations that no merged stream ported
- `xtask/src/sch_edit.rs` (plus the smallest edit in `xtask/src/main.rs`)
- `docs/progress/sch-edit.md`

## Work

KiCad source is in `D:/kelvin/ref/kicad`. The files under `eeschema/tools/` mix the edit, the interactive loop, and dialogs. Port the edit as a command. Leave the loop and the dialogs to the `app-tools` stream, and write down for it, per tool, which commands the loop calls and which preview it shows.

1. Item operations on every schematic item class (`eeschema/sch_*.cpp`): `Move`, `Rotate`, `MirrorHorizontally`, `MirrorVertically`, `HitTest`, `GetBoundingBox`, `Duplicate`, with the field auto-placement (`eeschema/autoplace_fields.cpp`) that KiCad runs after a rotate or a mirror.
2. `eeschema/sch_commit.cpp`: what a commit does besides the diff: connectivity recalculation scope, the dangling-end update, symbol instance data per sheet path, shared sheets (one screen under several sheet paths). Confirm that the engine-core transaction does each of these; add what is missing through its hook.
3. Wire and bus editing with KiCad's cleanup: `sch_line_wire_bus_tool.cpp`, and in `eeschema/sch_screen.cpp`, `schematic.cpp`, and `sch_edit_frame.cpp` the functions `SchematicCleanUp`, `TrimWire`, `BreakSegment`, `BreakSegments`, `AddJunction`, `NeedsJunction`, `TestDanglingEnds`, bus unfolding, bus entries. After any command, the stored wires and junctions must be what KiCad would hold after the same edit.
4. Edit commands from `sch_edit_tool.cpp`, `sch_move_tool.cpp` (move and drag; drag keeps connections, with the label and pin rules of `sch_drag_net_collision.cpp`), `sch_align_tool.cpp`, `sch_group_tool.cpp`, `sch_edit_table_tool.cpp`, `sch_find_replace_tool.cpp` as a query plus a replace command, `sch_editor_control.cpp` (paste with its reference and instance handling, `Paste Special`, sheet duplicate, net highlight as a query, the change-symbol and update-symbol-from-library operations of `eeschema/dialogs/dialog_change_symbols.cpp`), `assign_footprints.cpp`, `sch_point_editor.cpp` (corner edits as commands): delete, rotate, mirror, duplicate, repeat with increment, swap, change unit, change body style, edit value, reference, footprint, and any field, convert label kinds, break wire, slice, set DNP and the exclude flags, pin table edits, sheet pin sync, rename sheet, text and graphic property edits.
5. Creation commands from `sch_drawing_tools.cpp` and `rule_area_create_helper.cpp`: symbol from a library (`sym-lib-table` through `engine::project`; the stock libraries are in `D:/KiCad/share/kicad/symbols`), power symbol, wire, bus, bus entry, no-connect, junction, each label kind, directive label, hierarchical sheet with its file, sheet pin, text, text box, table, each graphic shape, image, rule area, design block.
6. Annotation: `eeschema/annotate.cpp`, `eeschema/sch_reference_list.cpp`, complete with every option (scope, order, numbering scheme, reset, multi-unit handling, duplicate detection, the selection-only mode), and `SCHEMATIC`'s check-annotation function that ERC and netlisting use.
7. `eeschema/ee_grid_helper.cpp` and the snapping rules as a query.
8. Symbol field tables and bulk field edits (`eeschema/fields_data_model.cpp`) as commands, because an agent edits fields in bulk more often than one by one. The BOM job belongs to the stream that owns `sch export bom`; reuse its data model if it is merged.

`backannotate.cpp` and "update board from schematic" belong to the `sync` stream. `simulator_control.cpp` and the `symbol_editor_*` tools belong to later streams.

## Gate

No `kicad-cli` command edits a schematic, so the gate uses KiCad as a reader of what Kelvin wrote.

- `cargo xtask core-fuzz` with every new command in its random set: undo and redo give exact bytes; 0 failures.
- `cargo xtask sch-edit-oracle [seed] [count]`: on private copies of 30 corpus projects (name them; include hierarchical designs and designs with shared sheets), apply a random sequence of valid commands with the port, save, then under `D:/kelvin/oracle/sch-edit/`:
  1. `kicad-cli sch upgrade --force` on the saved files: the files that KiCad writes equal the files that Kelvin wrote, byte for byte.
  2. `kicad-cli sch export netlist` (KiCad S-expression format) on the saved project equals the netlist that the port computes from its in-memory document after the edits. This checks the incremental connectivity and the wire cleanup against a full KiCad load.
  3. When erc is merged: `kicad-cli sch erc --format json` on the saved project equals the port's ERC result as a set.
  Report sequences run, equal, different, with the first difference and the command that caused it. Target: 0 different over at least 2,000 sequences.
- A scripted build: from an empty project, one command batch places and wires a small design (a regulator, an MCU, a connector, two sheets), annotates it, and saves. `kicad-cli sch erc` reports what the port reports, and `kicad-cli sch export netlist` equals the port's netlist. Keep the script as `xtask` test data; the Phase 2 exit gate of the plan uses it.
- Annotation oracle: `kicad-cli` has no annotate command. Port `qa/tests/eeschema/test_sch_reference_list.cpp` and the annotation tests with their data in `qa/data/eeschema/` (they hold expected references per option set).
- Port the other KiCad tests that reach this code (`qa/tests/eeschema/` for item rotate and mirror, wire cleanup, junction logic, paste).
- The command table in `docs/progress/sch-edit.md`: every command with its KiCad action, and every action of `docs/parity/03-actions-sch.md` that has no command yet with its reason, with the two counts.
- `cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4` passes; `cargo xtask sch-roundtrip` and `cargo xtask netlist-compare` keep their numbers.
