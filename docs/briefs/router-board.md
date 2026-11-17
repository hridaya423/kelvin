# Brief: router-board

Stream name: `router-board`. Build directory: `D:/kelvin/target-router-board`. Needs `router-placers`, `router-tuning`, `engine-core`, `connectivity`, and `drc-engine` on `dev`. Build `-p kelvin-engine -p kelvin-cli -p xtask`.

## Goal

The push-and-shove router works on a real board, through engine commands. A user routes a track interactively and an agent routes a net with one call: `route { net, from, to, layer, width }`. Both go through the same ported router, with the board's real rules, and both leave a board that passes KiCad's DRC.

For the agent this is the most valuable command of the product. Its result must say what happened in the return value: the track that was laid, what was shoved, the violation delta, or the reason for a failure (blocked at a point, by which item).

## What exists on your branch

Read the progress file of each:

- `crates/engine/src/router/` (`docs/progress/router-world.md`, `docs/progress/router-placers.md`, `docs/progress/router-tuning.md`): the world model, walk-around, shove, the line placer, the draggers, the `Router` object, differential pairs, the meander placers, the replay of the `pns.log` regressions. The traits `RouterIface` and `RuleResolver` have only test mocks; the board adapter is your first task. Each progress file has a list "Remaining" with the functions it left for the board adapter (`AssembleTuningPath`, `inheritTrackWidth`, the QA cases that load a `BOARD`).
- `crates/engine/src/pcb/connectivity/` (`docs/progress/connectivity.md`): item shapes, nets, the ratsnest (the router asks for the nearest unconnected anchor and for the rat line).
- `crates/engine/src/pcb/drc/` (`docs/progress/drc-engine.md`): `EvalRules` and `GetWorstConstraint`; `PNS_PCBNEW_RULE_RESOLVER` calls them for clearance, width, differential-pair gap, hole clearance, and edge clearance, with its own caches.
- `crates/engine/src/pcb/length_delay/` (`docs/progress/router-tuning.md`): the length and delay calculation.
- `crates/engine/src/core/` (`docs/progress/engine-core.md`): commands, transactions, the preview of a batch. A routing session with a live head (start, move, fix, finish) must fit that model; see "Work", step 4.

State on `dev` since the engine-core merge (2026-11-17), from the orchestrator's review of the interface:

- `docs/progress/engine-core.md` has the types, a worked example (`item.move`), and the sections "How to add a command", "How to add a query", and "How to add an item kind". Follow them. A command is one function `fn noun_verb(commit: &mut Commit, args: &Args) -> Result<(), CommandError>` plus one row in `COMMANDS`; it changes the design only through `Commit`. `core/commands.rs` holds the four generic commands; put your commands in new files of `crates/engine/src/core/` (one file per command family) and add their rows to `COMMANDS`, so that two edit streams do not edit the same file. A new argument type is a new `ArgKind` variant in `core/args.rs`: add the kinds your commands need (layer, net name, reference, point, angle, length, enumeration) with a parse rule and a JSON Schema, so that an agent gets a typed schema and not free text.
- `Engine` hands out `&Design` through `Engine::design()`. Nothing outside a `Commit` gets `&mut Design`. Keep that.
- The four commands so far are generic: `item.add` and `item.replace` take the item as S-expression text. Your commands are the semantic ones that the plan asks for.
- Known limits that your stream meets: no cleanup after an edit (wire merge and junctions on the schematic side are not ported); no drag; `Design::find` scans the lists (the progress file gives the upgrade path: do it when a command needs many lookups); a group has no position; a teardrop zone has no uuid in the file, so it gets a new id at every open, and an agent cannot hold such an id across sessions.
- `Applied` holds the revision, a description, and the diff. It has no violation delta yet; the check streams add it. `apply_batch` takes no author and no label yet; the app-wire stream adds them when it builds the history and the proposals.
- `cargo xtask core-fuzz` runs in release and takes 35 minutes over the whole corpus; give it a filter while you work.
- Set `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`: the core tests write their fixtures to the temp directory.

State on `dev` since the connectivity merge (2026-11-17):

- `docs/progress/connectivity.md` has the public API: `connectivity::build_connectivity(&mut Board)`, `ConnectivityData` with KiCad's queries and the incremental `add`, `remove`, `update`, `move_by`, the ratsnest and the local ratsnest, `FromToCache`, `topo_match`, and the item geometry (`pad_geom.rs`, `track_geom.rs`, `shape_geom.rs`: effective shapes, polygons, boxes, hit tests, `flash_layer`). Use them; do not port item geometry again.
- Gates on its branch: unconnected items equal the DRC oracle on 300 boards, and pad and via nets equal `kicad-cli pcb export ipcd356` on 303 boards. `cargo xtask connectivity-compare` and `ipc356-compare` are regression gates for you.
- An item is named by `ItemRef`, an index into the board's lists. A full build takes 14.2 s on `jetson-agx-thor-baseboard` in release (zone triangulation takes most of it); KiCad triangulates on a thread pool.

State on `dev` since the router-placers merge (2026-11-17). It changes your scope:

- The board adapter exists: `crates/engine/src/router/pns_kicad_iface/` (`KicadIface::new(&Board, &ProjectFile)`, the rule resolver, `import_sizes` with `inherit_track_width`, the pad shapes, `sync_world`). `docs/progress/router-placers.md` has its API and its decisions. Step 1 of "Work" shrinks to what that file lists as missing: the board features that the adapter rejects with `KicadIfaceError::Unsupported` (its section "Remaining", item 3; port every one, because a real board has them), the clearance caches if a profile asks for them, the regex netclass matcher and the bus-member netclass inheritance, `use_connected_track_width` from the local project settings, and `AddItem`, `RemoveItem`, `UpdateItem`, `Commit` into an engine transaction (they are no-ops now).
- The adapter holds a small port of `drc_engine.cpp` for a board without custom rules (`pns_kicad_iface/drc_engine.rs`, `net_settings.rs`). When the drc-engine stream is on `dev`, make `rule_resolver.rs` call the full engine in `crates/engine/src/pcb/drc/` and delete those two files.
- The log reader and player exist: `xtask/src/pns/`, `cargo xtask pns-regressions`. It passes 2 of 4 logs. The other two logs are in a KiCad 7 event format that KiCad 10 itself does not replay (KiCad 10 has `qa_pns_regressions` commented out of its build). So the first gate item changes: keep `pns-regressions` at 2 of 4 and do not spend time on the two old logs.
- The geometry of a new track has no KiCad 10 oracle: `kicad-cli` has no router command. Your `route-oracle` gate (KiCad's DRC on the routed board) is therefore the gate that counts. If you find a cheap way to record fresh KiCad 10 logs (a build of `qa/tools/pns` is not available on this machine), write it down; do not build KiCad.
- Remaining from this brief without change: steps 2 to 6, and both command levels.

State on `dev` since the router-tuning merge (2026-11-17):

- The diff-pair placer and the three meander placers are in the router (`pns_diff_pair_placer.rs`, `pns_meander_placer.rs`, `pns_meander_skew_placer.rs`, `pns_dp_meander_placer.rs`); `Router::start_routing` builds them by mode. The length and delay calculation is `crates/engine/src/pcb/length_delay/`; the adapter's length side is `pns_kicad_iface/length.rs`. `docs/progress/router-tuning.md` has the API and the kept KiCad behaviour.
- Left for you by that stream: composite netclasses in `pns_kicad_iface/net_settings.rs` (then remove the field-copy step in the test loader `load_issue23550`); a via that the router places has no length record, because `KicadIface::add_item` does not change the board yet; the adapter builds its tuning items without connectivity, so a caller that wants a whole-board length passes the connectivity; delay is tested on hand-made data only, because no fixture has a time-domain tuning profile (make one board with such a profile in KiCad's file format by hand and compare with `kicad-cli pcb drc` length results if a rule can show it).
- Lifted adapter rejections: netclass tuning profiles are read; the members of a generator are locked at sync.

State on `dev` since the drc-engine merge (2026-11-17):

- Run DRC: `DrcBoard::load(path)`, then `rebuild_connectivity()`, `expr_board()`, and `engine(&expr)`. `run::run_tests(&engine, &expr, &state, RunOptions)` returns the markers in report order. `job::run(&Job)` is the whole `kicad-cli pcb drc`.
- A provider is `pub fn run(&mut DrcRun) -> bool` in its own file, put into its existing slot of `registry::PROVIDERS`; `cargo xtask drc-compare` then covers its codes. It gets the rules (`engine.eval_rules`, `eval_hole_proxy_rules`, `query_worst_constraint`), the markers (`run.item(...)`, `report_violation` with the error limits), the messages (the `format_msg` family), `for_each_geometry_item`, the caches (`caches.copper_item_tree`, `copper_zone_tree`, `max_clearance`), `DrcRtree`, the geometry on `ExprBoard`, and `describe::{item_position, item_description}`.
- Read `docs/progress/drc-engine.md` first: it has the oracle type table (53 types with counts and boards), the tie rule for `unconnected_items`, the decisions, and the run history.
- Replace the adapter's small copy (`pns_kicad_iface/drc_engine.rs`, `net_settings.rs`) with the real engine. Build the `ExprBoard` and the engine once per board state. After an edit, call `engine.clear_clearance_cache()` and `ExprBoard::increment_time_stamp()`. Rebuild the `ExprBoard` when items move, because its shape caches hold the old geometry. Query clearance with `engine.eval_rules(board, DrcConstraintType::Clearance, Some(a), Some(b), layer)`. For collisions, insert the edited items into a `DrcRtree` and call `query_colliding` with `caches.max_clearance`.
- The pcb-edit stream is not merged yet (branch `t3/pcb-edit-commands`; it adds the board edit commands in `crates/engine/src/core/`). Read its progress file on that branch (`git show t3/pcb-edit-commands:docs/progress/pcb-edit.md`) before you add router commands, so that your commands follow its argument conventions; do not copy its code.
- Build directory (it replaces the one named above): `D:/kelvin/target-router-tuning`.

Machine state since the Windows restart at 16:27 on 2026-11-17: memory is no longer the tight resource (commit limit 79.7 GB, about 55 GB free with ten streams); **drive D is**: about 20 GB free. Therefore your build directory is not a new one. Use the directory that this block names; it holds the cache of a finished stream. Delete your own scratch output under `D:/kelvin/oracle/<stream>/` when a gate no longer needs it. Never use `cargo clean` on a directory that is not yours.


(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- new files in `crates/engine/src/router/` for the board adapter and the tool logic
- the router command files in the board command directory that `docs/progress/engine-core.md` names
- `crates/engine/src/pcb/generators/` (new module) for the tuning pattern
- `xtask/src/router.rs` (plus the smallest edit in `xtask/src/main.rs`)
- `docs/progress/router-board.md`

## Work

KiCad source is in `D:/kelvin/ref/kicad`.

1. `pcbnew/router/pns_kicad_iface.cpp` (3,242 lines), complete: `PNS_PCBNEW_RULE_RESOLVER` with its clearance caches and the hole and edge rules; `SyncWorld` and each `sync*` function (pads with every padstack shape, tracks, arcs, vias with their layer spans, zones as keepouts, graphics, text, board edge, barcodes); `AddItem`, `RemoveItem`, `UpdateItem`, `Commit` into an engine transaction; `ImportSizes` with `inheritTrackWidth` and the net class sizes; `IsFlashedOnLayer`, `GetNetCode`, `GetNetName`, the differential-pair net name rules (`DpCoupledNet`, `DpNetPolarity`, `DpNetPair`); `StackupHeight`; layer mapping.
2. The logic of `pcbnew/router/router_tool.cpp`, `pns_tool_base.cpp`, and `length_tuner_tool.cpp` without the event loop: start-point and end-point snapping (`pickSingleItem`, `snapToItem`, `updateStartItem`, `updateEndItem`), layer switch with via placement (`handleLayerSwitch` and the via type choice), width and via size selection from the board's lists, the mode switches, `finishInteractive`, `breakTrack`, `InlineDrag`, `InlineBreakTrack`, the footprint drag with `COMPONENT_DRAGGER`, `RouteSelected`, undo of the last segment, the posture and corner mode toggles.
3. `pcbnew/generators/pcb_tuning_pattern.cpp` and `pcbnew/tools/generator_tool.cpp`, `generator_tool_pns_proxy.cpp`: the tuning pattern generator item on the board (pcb-io reads and writes it), its regeneration through the meander placers, and its update on a board edit.
4. Commands. Two levels, both through the same router session object:
   - Session commands that mirror the interactive tool: `route.start { item or point, layer }`, `route.move { to }`, `route.fix`, `route.switch_layer`, `route.undo_segment`, `route.finish`, `route.cancel`, and the same for drag, differential pairs, and tuning. The head (the part not fixed yet) is preview state of the session, not board state; `route.fix` and `route.finish` make one transaction each, as KiCad commits. Decide with `docs/progress/engine-core.md` where a session lives, and write the decision down.
   - One-call commands for agents: `route { net, from, to, layer, width, mode }` routes from one anchor to another through the session commands with the walk-around or shove mode, following the rat line when `to` is absent; `route.diff_pair { ... }`; `tune.length { net or pair, target }`; `drag { item, to }`. Each returns the diff, the violation delta, and on failure the blocking item and point.
5. `router_preview_item.cpp` as data: the session exposes its head, its shoved items, and its collision markers as plain shapes, so that the pcb-scene builder and the app draw them. Do not touch `crates/render`; write down the data for the `app-tools` stream.
6. The QA cases that the earlier router streams left for a board (`test_pns_basics.cpp`: `PCBViaBackdrillCloneRetainsData`, `PNSInheritTrackWidthCursorProximity`, `PNSComponentDraggerBasicDrag`, `PNSDragArcRejectsNear180`, `PNSMarkViolationsKeepsPadstackViaShape`; `test_pns_diff_pair_tuning_width.cpp`, `test_pns_tuning_path_through_pad.cpp`, `test_tuning_pattern_layer.cpp`, `test_meander_corner_radius.cpp`).

A batch autorouter is a later stream. It builds on the one-call `route` command.

## Gate

- The four regression logs of `qa/data/pcbnew/pns_regressions/` (`tests.lst`) replayed through the real board adapter on their real boards, as `qa/tools/pns/qa_pns_regressions_main.cpp` and `pns_log_player.cpp` do: the resulting items equal the expected commit state of each log. Report per log.
- `cargo xtask route-oracle [seed] [count]`: on private copies of 10 routed demo boards (name them), remove one random two-pad connection (its tracks and vias), route it again with the one-call `route` command in shove mode, save, and run `kicad-cli pcb drc --format json --severity-all` on the saved board (under `D:/kelvin/oracle/router-board/`). Compare with the DRC JSON of the board before the removal: the re-route must add no violation and no unconnected item. Also `kicad-cli pcb upgrade --force` on the saved file must reproduce it byte for byte. Report routes attempted, routes completed, routes failed with the reason, routes that added a violation with its type. Target: 0 added violations; state the completion rate and study the first ten failures.
- World sync check: for each of the 19 demo boards, the number of router items per kind after `SyncWorld`, and 0 collisions reported by the router's own `check_colliding` between items that KiCad's DRC JSON shows as clean. A mismatch here means the adapter builds wrong shapes.
- `cargo xtask core-fuzz` with the one-call commands in its random set: undo and redo give exact bytes; 0 failures.
- Speed: `SyncWorld` time and the time of one `route.move` step on `demos/jetson-agx-thor-baseboard` in a release build. A move step must stay below one 120 Hz frame (8.33 ms) on a typical board; state the real number.
- `cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4` passes; `cargo xtask pcb-roundtrip` keeps its numbers.
