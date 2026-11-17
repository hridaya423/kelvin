# Brief: erc

Stream name: `erc`. Build directory: `D:/kelvin/target-erc`. Needs `sch-connectivity` on `dev`.

## Goal

`kelvin sch erc` reports exactly what `kicad-cli sch erc` reports: the same violations, on the same items, at the same positions, with the same severities and the same text. The app's checks panel and the agent's violation delta read the same result.

## What exists on your branch

Read the progress file of each:

- `crates/engine/src/sch/` (`docs/progress/sch-io.md`): schematic and symbol library model, reader, writer, hierarchy loader.
- `crates/engine/src/sch/connectivity/` and `crates/engine/src/sch/netlist/` (`docs/progress/sch-connectivity.md`): post-load fix-ups, the sheet list, the connection graph, the netlist exporters. Find out there which `ercCheck*` functions of `connection_graph.cpp` are ported already.
- `crates/engine/src/project/` (`docs/progress/project-io.md`): `.kicad_pro` with the ERC settings (severities, pin map, exclusions), the library tables.
- `crates/engine/src/jobs/` and `crates/cli/src/cli/` (`docs/progress/cli-surface.md`): the `sch erc` job and its command line.
- `D:/kelvin/oracle/erc/`: for 422 of 424 corpus schematics, the JSON that `kicad-cli sch erc --format json --severity-all` wrote (`xtask/src/main.rs`, subcommand `oracle erc`, has the exact command line).

State on `dev` since the sch-connectivity merge (2026-11-17):

- No `ercCheck*` function of `connection_graph.cpp` is ported. Port `RunERC` and all 11: `ercCheckMultipleDrivers`, `ercCheckBusToNetConflicts`, `ercCheckBusToBusConflicts`, `ercCheckBusToBusEntryConflicts`, `ercCheckNoConnects`, `ercCheckDanglingWireEndpoints`, `ercCheckFloatingWires`, `ercCheckLabels`, `ercCheckSingleGlobalLabel`, `ercCheckDirectiveLabels`, `ercCheckHierSheets`.
- The API to build on: `sch::eeschema_helpers::load_schematic(&Path)`, `sch::connectivity::design::Design::new`, `sch::connectivity::items::build_items`, `sch::connectivity::graph::ConnectionGraph::recalculate` (with `subgraphs`, `driver_subgraphs`, `net_map`, `conns`, `item(id)`, `connection(item, sheet)`), `sch::connectivity::rule_area::{RuleArea, screen_rule_areas}`, `sch::connectivity::netclass::{NetClasses, label_assignments}`, `sch::netlist::Netlist::new`.
- The text-variable resolver evaluates `@{...}` arithmetic (`crate::text_eval`).
- Not ported, and ERC may need each: KiCad's R-tree item order of a screen (the plot branch has it as `ScreenTree::items()`; it moves to `sch/` when that branch merges; until then compare as sets and do not port it again), `RecomputeIntersheetRefs`, the `SchematicCleanUp` part of `RecalculateConnections( GLOBAL_CLEANUP )`, and `MigrateSimModels` for the legacy `Spice_*` fields (a later stream `sim-models`; a schematic with such fields may differ in ERC for that reason: list those files).
- `netlist-compare` on `dev` is the regression gate for the connectivity code: kicadsexpr 209 equal and 30 different of 241, the other formats in `docs/progress/sch-connectivity.md`.

## Owned paths

- `crates/engine/src/sch/erc/` (new module)
- `xtask/src/erc.rs` (plus the smallest edit in `xtask/src/main.rs`)
- the `sch erc`, `sch export netlist`, and `sch export python-bom` arms of `kelvin_cli::cli::run`. The two export arms are a first small task: `sch::netlist::export_file` and `export_python_bom` return the text; port the output file name, the messages, and the exit codes from `JobExportNetlist` and `JobExportPythonBom` in `eeschema/eeschema_jobs_handler.cpp`, and check three files against `kicad-cli` end to end.
- `docs/progress/erc.md`
- You may add methods to `crates/engine/src/sch/connectivity/`; keep `cargo xtask netlist-compare` and `cargo xtask sch-roundtrip` at their numbers and say so in the progress file.

## Work

KiCad source is in `D:/kelvin/ref/kicad`.

1. `eeschema/erc/`: `erc.cpp` (`ERC_TESTER::RunTests` and every test it calls), `erc_item.cpp` (every ERC code with its title and default severity), `erc_settings.cpp` (the pin map, the severities, the exclusions, read from the project), `erc_sch_pin_context.cpp`, `erc_report.cpp` (the text report and the JSON report).
2. The ERC parts of `eeschema/connection_graph.cpp` (`RunERC` and every `ercCheck*` function) that the sch-connectivity stream did not port.
3. `eeschema/sch_marker.cpp` and `common/rc_item.cpp`, `common/rc_json_schema.h`: the marker, the item descriptions (`GetItemDescription` of every schematic item class, with the unit and message text that KiCad prints), the JSON layout.
4. `eeschema/eeschema_jobs_handler.cpp`, `JobSchErc`: what the job loads, which variant and units it sets, the exit codes, the output file name.
5. Rule areas (`eeschema/sch_rule_area.cpp`) and the directive labels that ERC reads, and the per-sheet and per-unit logic of the multi-unit checks.
6. `TestSimModelIssues` needs the SPICE model libraries. Find out whether any corpus JSON holds such a violation. If none does, leave it and say so.
7. KiCad wrote no JSON for 2 of the 424 schematics (`docs/handoff.md` names the 8 corpus files on which KiCad fails; `cargo xtask oracle erc` skips finished files, so a re-run shows the two). Find out what `kicad-cli` does with each, and do the same.

## Gate

- `cargo xtask erc-compare [filter]`: for every schematic that has a JSON in `D:/kelvin/oracle/erc/`, run the port and compare per sheet as a set (type, severity, description, each item's description, uuid and position, excluded flag). Report schematics equal and different, the count per ERC type on each side, and for a different schematic its first three differences. Target: 0 different.
- After the sets are equal: the JSON file and the text report (`--format report`) that `kelvin sch erc` writes equal the `kicad-cli` files byte for byte, apart from the date line and the version line. Report the number of files equal.
- Port KiCad's tests that reach this code (`qa/tests/eeschema/erc/`).
- `cargo test -p kelvin-engine -p xtask -j 4` passes.

## Interface for later streams

Keep one entry point that takes the loaded schematic with its connection graph and the ERC settings, and returns the violations as plain structs with a stable identifier (type, items, position), so that engine-core can compute a violation delta after each transaction. Put the incremental case (re-check after one edit) in the progress file as a note on what KiCad itself recomputes; do not invent an incremental algorithm.
