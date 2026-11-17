# Brief: zones

Stream name: `zones`. Build directory: `D:/kelvin/target-zones`. Needs `connectivity` and `drc-engine` on `dev`.

## Goal

Kelvin fills copper zones exactly as KiCad 10 does: the same polygons, vertex for vertex. A board that Kelvin edits and refills must be a board that KiCad would have written. The agent command `zone.fill` and the app's refill both call this code.

## What exists on your branch

Read the progress file of each:

- `crates/engine/src/pcb/` (`docs/progress/pcb-io.md`): the `Board` model with zones and their stored fills (`zone.rs`).
- `crates/engine/src/pcb/connectivity/` (`docs/progress/connectivity.md`): item shapes, `FlashLayer`, connectivity data, island detection for zone fills (`CN_ZONE_LAYER`, the isolated-island query).
- `crates/engine/src/pcb/drc/` (`docs/progress/drc-engine.md`): `EvalRules`, `EvalZoneConnection`, `GetWorstConstraint`; the zone filler asks it for clearances, thermal gaps, spoke widths, and connection styles.
- `crates/engine/src/geom/` (`docs/progress/shapes.md`, `docs/progress/clipper.md`): `ShapePolySet` with inflate, deflate, fracture, booleans; Clipper2. `progress.md` notes that Clipper2 offsets run at half the C++ speed on random input: profile here, where it matters.

State on `dev` since the connectivity merge (2026-11-17):

- `docs/progress/connectivity.md` has the public API: `connectivity::build_connectivity(&mut Board)`, `ConnectivityData` with KiCad's queries and the incremental `add`, `remove`, `update`, `move_by`, the ratsnest and the local ratsnest, `FromToCache`, `topo_match`, and the item geometry (`pad_geom.rs`, `track_geom.rs`, `shape_geom.rs`: effective shapes, polygons, boxes, hit tests, `flash_layer`). Use them; do not port item geometry again.
- Gates on its branch: unconnected items equal the DRC oracle on 300 boards, and pad and via nets equal `kicad-cli pcb export ipcd356` on 303 boards. `cargo xtask connectivity-compare` and `ipc356-compare` are regression gates for you.
- An item is named by `ItemRef`, an index into the board's lists. A full build takes 14.2 s on `jetson-agx-thor-baseboard` in release (zone triangulation takes most of it); KiCad triangulates on a thread pool.
- `fill_isolated_islands_map` and `zone_island_connections` are ported; the filler calls them.

State on `dev` since the drc-engine merge (2026-11-17):

- Run DRC: `DrcBoard::load(path)`, then `rebuild_connectivity()`, `expr_board()`, and `engine(&expr)`. `run::run_tests(&engine, &expr, &state, RunOptions)` returns the markers in report order. `job::run(&Job)` is the whole `kicad-cli pcb drc`.
- A provider is `pub fn run(&mut DrcRun) -> bool` in its own file, put into its existing slot of `registry::PROVIDERS`; `cargo xtask drc-compare` then covers its codes. It gets the rules (`engine.eval_rules`, `eval_hole_proxy_rules`, `query_worst_constraint`), the markers (`run.item(...)`, `report_violation` with the error limits), the messages (the `format_msg` family), `for_each_geometry_item`, the caches (`caches.copper_item_tree`, `copper_zone_tree`, `max_clearance`), `DrcRtree`, the geometry on `ExprBoard`, and `describe::{item_position, item_description}`.
- Read `docs/progress/drc-engine.md` first: it has the oracle type table (53 types with counts and boards), the tie rule for `unconnected_items`, the decisions, and the run history.
- The DRC job reads `refill_zones` and `save_board` but does not act on them. Your stream runs the fill on `DrcBoard.board` before `rebuild_connectivity()` and makes both options work in `kelvin pcb drc`.
- Clearance for the fill: `engine.eval_rules(board, DrcConstraintType::Clearance, Some(a), Some(b), layer)`; the other constraint types the filler asks for (thermal relief gap and spoke width, zone connection, hole clearance, edge clearance, physical clearance) go through the same call.
- The pcb-scene stream draws the stored fills, and connectivity triangulates them on one thread (23.9 s on `demos/vme-wren`); if the filler needs the triangulation, reuse `geom`'s, and list the time.
- Build directory (it replaces the one named above): `D:/kelvin/target-connectivity`.

Machine state since the Windows restart at 16:27 on 2026-11-17: memory is no longer the tight resource (commit limit 79.7 GB, about 55 GB free with ten streams); **drive D is**: about 20 GB free. Therefore your build directory is not a new one. Use the directory that this block names; it holds the cache of a finished stream. Delete your own scratch output under `D:/kelvin/oracle/<stream>/` when a gate no longer needs it. Never use `cargo clean` on a directory that is not yours.


(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/engine/src/pcb/zone_fill/` (new module), `crates/engine/src/pcb/teardrop/` (new module)
- methods on the zone and item types in `crates/engine/src/pcb/` that the filler needs (`TransformShapeToPolygon` and `TransformSmoothedOutlineToPolygon` of each item class, where the connectivity stream did not port them)
- `xtask/src/zones.rs` (plus the smallest edit in `xtask/src/main.rs`)
- `docs/progress/zones.md`

## Work

KiCad source is in `D:/kelvin/ref/kicad`.

1. `pcbnew/zone_filler.cpp` (4,338 lines), complete: the fill order by priority, `fillCopperZone`, `fillNonCopperZone`, knockouts for pads, tracks, vias, holes, the board edge, keepouts and other zones, thermal reliefs and spokes (`buildThermalSpokes`, the spoke connection test), minimum width pruning, island removal by mode and area, hatch fills with their hole smoothing, the zone layer overrides for vias and pads (`ZONE_LAYER_OVERRIDE`, unconnected layer removal), the iterative refill option, `Fill` with its second pass for islands, and the fill version logic.
2. `pcbnew/zone.cpp` (the parts that the filler and the writer read: outline smoothing, `BuildSmoothedPoly`, `CalculateFilledArea`, the hash of the fill), `zone_settings.cpp`, `zone_utils.cpp`.
3. `pcbnew/teardrop/`: teardrop generation for vias, pads, and track-to-track joins, with the removal and update rules. Find out from `pcbnew/zone_filler.cpp`, `pcbnew/tools/zone_filler_tool.cpp`, and `pcbnew/pcbnew_jobs_handler.cpp` when KiCad rebuilds teardrops, and do the same.
4. KiCad fills zones on a thread pool, layer by layer. Keep every ordering step that follows it, so that the single-threaded result is the same.
5. Fill the zone part of the `kelvin` jobs that have `--refill-zones` (`pcb drc`, and the plot jobs when the board-plot stream is merged): one function `fill_all_zones(&mut Board, ...)` that the job calls.

## Gate

- The oracle: `kicad-cli pcb drc --refill-zones --save-board` (confirm the option names with `kicad-cli pcb drc --help`) on a private copy of each corpus board that has a zone, under `D:/kelvin/oracle/zones/`. KiCad then saves the refilled board. The stored fills of the corpus files come from many KiCad versions, so they are not the reference; the KiCad 10 refill is.
- `cargo xtask zones-compare [filter]`: refill each such board with the port and compare each zone's filled polygons per layer with the oracle board. Report boards equal, boards different, zones equal and different, and for a different zone the symmetric-difference area and the largest vertex distance. Target: every polygon equal vertex for vertex. Where a difference remains, state its size and its cause; a difference of rounding in one vertex is still a difference to explain.
- After the fills are equal: the saved board equals the oracle board byte for byte (`cargo xtask pcb-roundtrip` style comparison), which also checks islands, the fill flags, and teardrops.
- Second check with the unconnected list: after the refill, `cargo xtask connectivity-compare` on these boards equals the unconnected list of a DRC JSON that `kicad-cli pcb drc --refill-zones` wrote.
- Port KiCad's tests that reach this code (`qa/tests/pcbnew/test_zone_filler.cpp`, `test_zone*.cpp`, `test_teardrop*.cpp`, and the zone fill regression boards they name).
- Speed: the refill time in a release build for `demos/jetson-agx-thor-baseboard` and `demos/vme-wren`, with the time `kicad-cli` needs for the same job. KiCad uses all cores. If the single-threaded port is more than four times slower in wall time, profile it and say where the time goes; do not add threads in this stream.
- `cargo test -p kelvin-engine -p xtask -j 4` passes; `cargo xtask pcb-roundtrip` keeps its numbers.
