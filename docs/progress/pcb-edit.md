# Stream pcb-edit

Branch `t3/pcb-edit-commands`. Build directory `D:/kelvin/target-pcb-edit`. Every cargo command: `CARGO_TARGET_DIR=D:/kelvin/target-pcb-edit TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp cargo ... -j 4 -p kelvin-engine -p kelvin-cli -p xtask`. Brief: `docs/briefs/pcb-edit.md`.

## Order of work

1. Live connectivity after a commit. In progress.
2. Item operations (`Rotate`, `Flip`, `Mirror`, hit tests, bounding boxes) and the commands move, rotate, flip, delete, duplicate, property edits.
3. Selection and connectivity queries.
4. Creation commands, footprint placement from a library first.
5. `cargo xtask pcb-edit-oracle`.
6. The rest of the brief.

## 1. Live connectivity

Design:

- `Design` owns one `ConnectivityData` for the board (`Design::connectivity()`). `Design::new` builds it as `BOARD::BuildConnectivity` after a load; net propagation at open may change track and via nets, and the board is not marked modified (KiCad does not mark it either).
- Identity: index fix-up, not stable handles. Every change of a board list goes through `Design::insert`, `Design::take`, or `Design::swap` (commits, undo, redo, revert). Each of the three updates the connectivity at once (`core/pcb_commit.rs`): `insert` shifts the `ItemRef`s of its list at and after the index up by one and adds the new item's connected items; `take` removes them and shifts the later ones down; `swap` is `CONNECTIVITY_DATA::Update` (remove the old item, which marks its net dirty, then add the new one). So an `ItemRef` always names the item at that index. Reason: the engine-core pickers already hold exact slots, and `ItemRef` indices are what every connectivity function reads; stable handles would rewrite the connectivity port.
- End of a commit (`Commit::finish`): `RecalculateRatsnest` with net propagation, when a picker touched the board. Each item whose net the propagation changes (and each via that the zone pass of `searchConnections` renames) gets a `Changed` picker with its old net unless the commit already holds a `New` or `Changed` picker for it, as `propagateConnections( aCommit )` stages `aCommit->Modify`. So undo gives back the exact nets.
- End of each undo, redo, and revert (`put_data_in_previous_state`, `Design::refresh_board`): `RecalculateRatsnest` with `ConnectivityAlgo::keep_nets` set, so neither propagation nor the zone pass changes a net. These calls give back a state that the board held before, nets included. KiCad's undo runs a full `BuildConnectivity` and its revert a `RecalculateRatsnest()`, both with propagation; where the incremental search and the full rebuild disagree (a via that touches zones of several nets: the zone pass sees only the zones that a dirty item reaches), they change nets, and undo is not exact. Four corpus boards showed it (`issue21739/topology_mismatch`, `issue24312`, `issue2904`, `notched_zones`).
- The net changes of the build at open are dropped (`Design::new`): the open applies them, as `BOARD::BuildConnectivity` does, and no commit records them. Kept, they named items by indices that the first commit with an insert or a removal made stale.
- `ConnectivityAlgo::build` triangulates zone fills on up to 8 scoped threads (`zone_layers_in_parallel`); the results are put in the job order, so the outcome does not depend on the thread count.
- Edge queries of `ConnectivityData` take `&self`: `RnNet::edges` returns a sorted copy, where KiCad sorts in place. The order is the same.

- Speed work in the connectivity port, each with the same result: `CnItem` keeps a copy of its parent's net (set at creation, updated by `ConnectivityAlgo::set_parent_net` where propagation changes a net; every other change is a remove and an add), so the cluster searches do not read the board; `CN_ZONE_LAYER` data is boxed (smaller `CnItem`); `collect_clusters` walks `order` (already ascending) instead of building a `BTreeSet`; `CN_CLUSTER` net ranks are a small vector; `updateJumperPads` skips footprints without jumper settings; `RemoveInvalidRefs` visits only the invalid items and their neighbours (connections are symmetric, `connect` adds both directions and nothing removes one side only). `Design::find` and `locate` scan without building the entry vector.
- Bench: `cargo xtask pcb-edit-bench <board>` (release). It opens the board through `Engine`, moves each of the first 20 footprints by 1 mm with an undo after each, then moves all 20 in one batch and compares the kept unconnected edges with a fresh `ConnectivityData::build` of the same board.

Numbers on `demos/jetson-agx-thor-baseboard` (private copy, release, other streams running, 30,336 connectivity items, 52,367 anchors): open (parse, project, full build with threaded triangulation) 1.74 to 1.91 s, was 14.2 s for the connectivity build alone; move of one footprint: median 10.6 ms, max 13.5 ms; undo: median 10.3 ms; kept and fresh unconnected edges equal (40 and 40). Of a commit, the cluster search for propagation takes about 3 ms, the ratsnest cluster search about 2 ms, the connection search 1 ms, and, when the footprint has a pad on a large net, `RN_NET::Update` of that net about 4.3 ms; KiCad's `RecalculateRatsnest` does the same work on every commit. Target was < 10 ms: not met by 0.6 ms at the median, under load.

Tests: `RemovedFootprintChildLeavesConnectivity` (`qa/tests/pcbnew/test_board_commit.cpp`) is ported as `core::pcb_tests::removed_footprint_child_leaves_connectivity` (the pad leaves the footprint through `item.replace`; undo brings it back).

## Decisions

- See section 1.
- KiCad's undo calls `BOARD::BuildConnectivity`; the port updates incrementally and propagates, and records any propagated net in the inverted pickers, so a redo undoes it again.

## Gate numbers

- `cargo test -j 4 -p kelvin-engine -p kelvin-cli -p xtask` (debug) after milestone 1: all pass (engine 548 unit tests, 12, 6, 3 integration; cli 14 + 1 + MCP e2e; xtask 2).
- `xtask core-fuzz kicad_pcb` (release) after milestone 1 with live connectivity, first run: 215 files, 10,646 steps, 4 failures (the four boards above). After the two fixes: boards: files 216, steps 10,800, rejected batches 193, previews 1,178, failures 0; not fuzzed: 28 without items, 54 not identical in pcb-roundtrip, 9 over 4,000,000 bytes. (engine-core's run had 216 files, 79 not identical: pcb-io-2 work since then changed which boards qualify.)
