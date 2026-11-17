# Brief: drc (three streams)

KiCad's DRC is 25,000 lines in `pcbnew/drc/` plus the rule expression functions. It runs as three streams. Part 1 builds the engine. Parts 2 and 3 add the check providers and run in parallel after part 1 is merged.

## Goal

`kelvin pcb drc` reports exactly what `kicad-cli pcb drc` reports: the same violations, on the same items, at the same positions, with the same severities and the same text. The router, the zone filler, the live clearance halos in the app, and the agent's violation delta all read the constraint evaluation of this engine.

## What exists on your branch

Read the progress file of each:

- `crates/engine/src/pcb/` (`docs/progress/pcb-io.md`): the `Board` model, reader, writer.
- `crates/engine/src/pcb/connectivity/` (`docs/progress/connectivity.md`): item shapes (`GetEffectiveShape`, `FlashLayer`), net info, the connectivity data, the ratsnest, the unconnected items. Its gate already compares the unconnected list of the DRC JSON.
- `crates/engine/src/properties/` (`docs/progress/properties.md`): the property manager; rule expressions read item properties through it.
- `crates/engine/src/libeval/` (`docs/progress/libeval.md`): the expression compiler and virtual machine, `DRC_RULE`, `DRC_CONSTRAINT`, the `.kicad_dru` parser, and the `Resolver`, `VarRef`, `FuncCall`, and `ExprHost` traits that the board side must implement. Its section "What remains" is part 1's task list for expressions.
- `crates/engine/src/geom/` (`docs/progress/shapes.md`): the 2D kernel with collisions, polygon sets, and the R-tree.
- `crates/engine/src/project/` (`docs/progress/project-io.md`): `.kicad_pro` (board design settings, net classes, DRC severities and exclusions), library tables.
- `D:/kelvin/oracle/drc/`: for 301 of 307 corpus boards, the JSON that `kicad-cli pcb drc --format json --severity-all --schematic-parity` wrote. No zone refill was asked for, so KiCad checked the fills stored in each file.

State on `dev` since the connectivity merge (2026-11-17):

- `docs/progress/connectivity.md` has the public API: `connectivity::build_connectivity(&mut Board)`, `ConnectivityData` with KiCad's queries and the incremental `add`, `remove`, `update`, `move_by`, the ratsnest and the local ratsnest, `FromToCache`, `topo_match`, and the item geometry (`pad_geom.rs`, `track_geom.rs`, `shape_geom.rs`: effective shapes, polygons, boxes, hit tests, `flash_layer`). Use them; do not port item geometry again.
- Gates on its branch: unconnected items equal the DRC oracle on 300 boards, and pad and via nets equal `kicad-cli pcb export ipcd356` on 303 boards. `cargo xtask connectivity-compare` and `ipc356-compare` are regression gates for you.
- An item is named by `ItemRef`, an index into the board's lists. A full build takes 14.2 s on `jetson-agx-thor-baseboard` in release (zone triangulation takes most of it); KiCad triangulates on a thread pool.

State on `dev` since the router-placers merge (2026-11-17):

- The router's board adapter holds a small port of `drc_engine.cpp` for a board without custom rules: `crates/engine/src/router/pns_kicad_iface/drc_engine.rs` (`DesignSettings`, `NetClass`, implicit rules, `eval_rules`, `match_dp_suffix`, `query_worst_constraint`) and `net_settings.rs` (`get_effective_net_class`, wildcard patterns only). Read them before you write step 1 and step 3, and take what is correct. Write the full engine in `crates/engine/src/pcb/drc/` and the settings in `crates/engine/src/pcb/`; do not extend the router's copy and do not edit files under `crates/engine/src/router/` (the router-tuning stream works there now). The router-board stream later makes the adapter call your engine and deletes the copy; give it the interface it needs (`eval_rules` for one or two items by constraint type, the worst constraint, the biggest clearance) in your progress file.

State on `dev` since the properties and router-tuning merges (2026-11-17):

- `crates/engine/src/properties/` is on `dev` (`docs/progress/properties.md`). 216 getters or setters are not finished (`properties::incomplete()`); the stream `properties-2` finishes them. If a rule expression needs one of them, list the property in your progress file; do not port it in `drc`.
- `crates/engine/src/pcb/length_delay/` is on `dev` (the length and delay calculation with tuning profiles); `matched_length` of part 3 uses it.

State on `dev` since the drc-engine merge (2026-11-17, part 1 finished: `drc-compare` 300 boards equal, 0 different; all 300 boards take 381 s in release):

- Run DRC: `DrcBoard::load(path)`, then `rebuild_connectivity()`, `expr_board()`, and `engine(&expr)`. `run::run_tests(&engine, &expr, &state, RunOptions)` returns the markers in report order. `job::run(&Job)` is the whole `kicad-cli pcb drc`.
- A provider is `pub fn run(&mut DrcRun) -> bool` in its own file, put into its existing slot of `registry::PROVIDERS`; `cargo xtask drc-compare` then covers its codes. It gets the rules (`engine.eval_rules`, `eval_hole_proxy_rules`, `query_worst_constraint`), the markers (`run.item(...)`, `report_violation` with the error limits), the messages (the `format_msg` family), `for_each_geometry_item`, the caches (`caches.copper_item_tree`, `copper_zone_tree`, `max_clearance`), `DrcRtree`, the geometry on `ExprBoard`, and `describe::{item_position, item_description}`.
- Read `docs/progress/drc-engine.md` first: it has the oracle type table (53 types with counts and boards), the tie rule for `unconnected_items`, the decisions, and the run history.
- Build directories (they replace the ones named in parts 2 and 3): `drc-clearance` uses `D:/kelvin/target-drc-engine`; `drc-misc` uses `D:/kelvin/target-erc`.
- For `drc-misc`: the footprint property "Component Class" reads only the classes stored in the file, not the ones that rules assign (`component_classes_drc.kicad_dru` needs them); `CheckNetTies` is not ported (it needs hit tests); the track-on-post-machined-layer check ignores counterbore and countersink depth (`pad_geom.rs`, `track_geom.rs`; the stackup distances are not ported); `schematic_parity` reads the schematic through `engine::sch::netlist` (on `dev`), and the `sync` stream (`docs/briefs/sync.md`) will call your provider for its `sync.status` query, so give it one public function that returns the differences as data.
- For both: the `zones` stream runs at the same time and owns the zone fill; `zone_connections` and `sliver_checker` are empty slots that need filled zones. Check the boards with the fills stored in the file, as the oracle did (no refill was asked for).
- Speed: `demos/vme-wren` takes 68.5 s because connectivity is built twice and triangulates the zone fills on one thread. Do not change connectivity code; list what you measure.

Machine state since the Windows restart at 16:27 on 2026-11-17: memory is no longer the tight resource (commit limit 79.7 GB, about 55 GB free with ten streams); **drive D is**: about 20 GB free. Therefore your build directory is not a new one. Use the directory that this block names; it holds the cache of a finished stream. Delete your own scratch output under `D:/kelvin/oracle/<stream>/` when a gate no longer needs it. Never use `cargo clean` on a directory that is not yours.


(The orchestrator adds here what changed since this brief was written.)

## Part 1: stream `drc-engine`

Build directory: `D:/kelvin/target-drc-engine`. Needs `connectivity` on `dev`. The `properties` stream still runs (branch `t3/kicad-property-registry`, `crates/engine/src/properties/`); it is not on `dev` at your start. Do the work that does not need it first: step 1, the parts of step 2 that are functions and the context, steps 3 to 8. For property lookup in rule expressions, read the API section of `docs/progress/properties.md` on that branch (`git show t3/kicad-property-registry:docs/progress/properties.md`) and write the resolver against it. The orchestrator tells you when properties is on `dev`; then merge `dev` and connect it. Do not write a second property table.

Owned paths:

- `crates/engine/src/pcb/drc/` (new module): everything except the provider files of parts 2 and 3
- `crates/engine/src/pcb/expr/` (new module): the board side of rule expressions
- new files in `crates/engine/src/pcb/` for board design settings, net classes, and component classes
- `xtask/src/drc.rs` (plus the smallest edit in `xtask/src/main.rs`), the `pcb drc` arm of `kelvin_cli::cli::run`
- `docs/progress/drc-engine.md`

Work:

1. `pcbnew/board_design_settings.cpp`, `common/netclass.cpp`, `common/project/net_settings.cpp` (net class assignment by pattern, effective net classes), `pcbnew/component_classes/`: the settings that rules read, loaded from the project file.
2. `pcbnew/pcbexpr_evaluator.cpp` and `pcbnew/pcbexpr_functions.cpp`: the resolver for `A`, `B`, `L`, `AB`, property lookup through the property manager, all built-in functions, `PCBEXPR_CONTEXT`, `DRC_RULE_CONDITION::EvaluateFor` with its commutative second run, `HasGeometryDependentFunctions`. Port the 17 board-dependent cases of `qa/tests/pcbnew/test_libeval_compiler.cpp` with their values.
3. `pcbnew/drc/drc_engine.cpp`: implicit rules from the board settings and the net classes, loading of `.kicad_dru`, compilation, `EvalRules` for every constraint type, `EvalZoneConnection`, `GetWorstConstraint`, `QueryWorstConstraint`, `IsNetTieExclusion`, the clearance caches, `ProcessAssertions`, the violation reporting path with severities and exclusions. `drc_rule.cpp`, `drc_rule_condition.cpp`, `drc_rule_parser.cpp` where `libeval` does not hold them yet.
4. `drc_item.cpp` (every DRC code with title and default severity), `pcbnew/pcb_marker.cpp`, `common/rc_item.cpp`, `drc_report.cpp` (text report and JSON report), the item descriptions (`GetItemDescription` of every board item class) that the report prints.
5. `drc_rtree.h`, `drc_test_provider.cpp` (the base with its item iteration helpers), `drc_cache_generator.cpp`.
6. `pcbnew/pcbnew_jobs_handler.cpp`, `JobExportDrc`: what the job loads, the exit codes, the output file.
7. These providers, to prove the engine end to end: `track_width`, `via_diameter`, `annular_width`, `hole_size`, `text_dims`, `disallow`, `track_angle`, `track_segment_length`, `text_mirroring`, `footprint_checks`, and the connectivity provider on top of the connectivity stream's result.
8. One registry that lists every provider of parts 2 and 3 by name with an empty slot, so that those streams add one line each.

Gate:

- `cargo xtask drc-compare [filter] [--types a,b]`: for every board that has a JSON in `D:/kelvin/oracle/drc/`, run the port and compare as sets (type, severity, description, each item's description, uuid and position, excluded flag), over the violation types whose provider is ported. Report boards equal and different, the count per type on each side, and for a different board the first three differences. Target for the types of step 7: 0 different.
- The table of every DRC type that occurs in the oracle store with its total count, in the progress file, so that parts 2 and 3 see their targets.
- Port KiCad's tests that reach this code (`qa/tests/pcbnew/drc/`, `test_libeval_compiler.cpp`); list the ones that need a provider of part 2 or 3.
- Time of a full run on `demos/jetson-agx-thor-baseboard` in a release build.
- `cargo test -p kelvin-engine -p xtask -j 4` passes; `cargo xtask pcb-roundtrip` and `cargo xtask connectivity-compare` keep their numbers.

Interface for later streams (write it in the progress file): constraint evaluation for two items on a layer (`EvalRules`), used by zones, by the router's rule resolver, and by live clearance display; one entry point that runs all checks and returns violations as plain structs with a stable identifier; the per-provider function signature.

## Part 2: stream `drc-clearance`

Build directory: `D:/kelvin/target-drc-clearance`. Needs `drc-engine` on `dev`. Progress file: `docs/progress/drc-clearance.md`.

Owned paths: one new file per provider in `crates/engine/src/pcb/drc/`, and its line in the registry. Providers: `copper_clearance`, `physical_clearance`, `edge_clearance`, `hole_to_hole`, `courtyard_clearance` (with `drc_interactive_courtyard_clearance`), `silk_clearance`, `solder_mask`, `zone_connections`.

Gate: `cargo xtask drc-compare --types <your types>`: 0 boards different. Report the time of `copper_clearance` on `demos/jetson-agx-thor-baseboard` in a release build; KiCad runs it on a thread pool, so say how the single-threaded time compares.

## Part 3: stream `drc-misc`

Build directory: `D:/kelvin/target-drc-misc`. Needs `drc-engine` and `sch-connectivity` on `dev`. Progress file: `docs/progress/drc-misc.md`.

Owned paths: one new file per provider in `crates/engine/src/pcb/drc/`, and its line in the registry. Providers: `creepage` (with `drc_creepage_utils`), `connection_width`, `sliver_checker`, `diff_pair_coupling`, `matched_length` (with `drc_length_report`; the length calculation is in `crates/engine/src/pcb/length_delay/` if the router-tuning stream is merged, otherwise port `pcbnew/length_delay_calculation/` there), `misc`, `library_parity` (footprint libraries through the project's `fp-lib-table`; the stock libraries are in `D:/KiCad/share/kicad/footprints`), `schematic_parity` (the netlist comes from `engine::sch::netlist`; port the comparison of `drc_test_provider_schematic_parity.cpp` and the part of `pcbnew/netlist_reader/` that it calls).

Gate: `cargo xtask drc-compare --types <your types>`: 0 boards different. After both part 2 and part 3 are merged, the orchestrator runs `cargo xtask drc-compare` over all types and the byte comparison of the JSON and text reports.

## The six boards without an oracle JSON

`docs/handoff.md` names the corpus files on which `kicad-cli` fails. Part 1 finds out what `kicad-cli pcb drc` does with each of the six boards (exit code and message) and does the same.
