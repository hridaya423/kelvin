# Stream connectivity

Branch: `t3/pcb-connectivity-port`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-connectivity`. Add `-j 4` to every cargo command. Build only `-p kelvin-engine -p xtask`. Run one cargo or kicad-cli process at a time.

Goal: Kelvin knows, exactly as KiCad does, which copper items connect, each item's net, and the ratsnest.

Gate: `cargo xtask connectivity-compare [path-filter]` (`xtask/src/connectivity.rs`). It parses each corpus board, runs `build_connectivity` (the load) and `ConnectivityData::build` (the DRC cache generator), takes the first 499 unconnected edges (`EXTENDED_ERROR_LIMIT`), and compares them as multisets with `unconnected_items` of `D:/kelvin/oracle/drc/<path>.json`. Positions decide. At equal positions, a different uuid counts as a tie when KiCad's item lies at the same position in our board (see Decisions); any other uuid change is a difference. Gate output: `D:/kelvin/connectivity-compare.txt`.

## State

Gate at 3c98dfc:

- Boards without zone fills: equal 181, different 0 (1426 expected edges, 352 co-located ties).
- Boards with zone fills: equal 119, different 0 (505 expected edges, 19 co-located ties).
- No oracle: 6. Errors: 1 (`ZoneFill-4.0.7`, rejected by the pcb parser: KiCad 5 dimension format).
- The DRC oracle did not refill zones (`pcb drc` without `--refill-zones`), so stored fills are what KiCad checked.
- History: the first run had 11 different boards. 10 were ties at a shared anchor whose two items have different `GetPosition` (the first tie test compared item positions; it now compares anchor positions). `issue5830` was a real bug: a via with `(zone_layer_connections)` is force-no-zone-connection on every copper layer it does not list (fixed in the via model, 3c98dfc).
- Tried and rejected: descending creation order as the stand-in for KiCad's pointer order. It gave 523 ties and 3 different boards.

pcb gate at 55e1512 (`pcb-roundtrip` runs `build_connectivity` after the parse, as kicad-cli's `LoadBoard` does):

- `demos`: 309 identical, 1 identical to the re-save only (`video`), 0 rejected, 4 different, 0 errors. Equal to the baseline; the 4 are `complex_hierarchy` (teardrop order) and three render caches.
- `qa/data/pcbnew`: 241 identical, 41 identical to the re-save only, 1 rejected (`fakeboard`), 3 different (`issue25580` teardrop order, `issue14549` and `issue22475` render caches), 0 errors. Against the baseline (239, 40, 1, 6): `VCU118` is now identical and `issue25670` is now equal to the re-save. `teardrop_spike` is identical in this run, but not because of connectivity: its two F.Cu teardrop zones have no uuid, and both KiCad and the port order them by a random uuid, so its class flips from run to run.
- The run used the filter `qa/data`, which also covers `qa/data/eeschema`, `fuzz`, `libraries` and `cli` boards outside the baseline: 29 different on the layer-table order of old-format boards (pcb-io stream), 2 rejected by both, 1 error (`ZoneFill-4.0.7`, KiCad 5 dimension format). Connectivity does not touch the layer table.
- Output: `D:/kelvin/pcb-gate-demos.txt`, `D:/kelvin/pcb-gate-qa.txt`.

## Done

- Item geometry: `pcb/shape_geom.rs` (EDA_SHAPE effective shapes, TransformShapeToPolygon, bbox), `pcb/pad_geom.rs` (pad effective shapes, hole, TransformShapeToPolygon, MergePrimitivesAsPolygon, bounding radius, HitTest, flashing, backdrill), `pcb/track_geom.rs` (tracks, arcs, vias: shapes, boxes, hit tests, layer spans, tenting), `pcb/board_connected_item.rs` (`ItemRef`, net get and set, layer sets, positions, uuids, hit tests, zone fill polygons).
- `pcb/connectivity/`: `delaunator.rs`, `items.rs` (CN_ANCHOR, CN_ITEM, CN_ZONE_LAYER, CN_LIST, CN_CLUSTER), `algo.rs` (CN_CONNECTIVITY_ALGO, CN_VISITOR, jumper pads, islands), `ratsnest.rs` (RN_NET), `mod.rs` (CONNECTIVITY_DATA queries, FlashLayer, `build_connectivity`).

Release timing (release build, `pcb-roundtrip`, 55e1512): `jetson-agx-thor-baseboard` connectivity 14.2 s (parse 1.9 s, write 2.9 s); `demos/vme-wren` 31.5 s on a loaded machine, 19.3 s on a second run; `qa/data/pcbnew/vme-wren` (no zone fills) 0.37 s; `VCU118` 1.7 s. A timer run on `demos/vme-wren` put 18.9 s of the 19.3 s in `ConnectivityAlgo::build`; search, clusters and ratsnest take 0.3 s together. A second timer run split the zone part: fill polygons 0.01 s, `cache_triangulation( true, false )` 21.8 s, `ZoneLayer::new` 0.39 s. Six fills of one outline with 123k to 167k points take 2.6 to 6.3 s each (geometry code: fracture, grid partition, triangulation). For comparison, `kicad-cli pcb export ipcd356` on a private copy of `demos/vme-wren` takes 31.3 s for load and export on this machine (32 logical CPUs, other streams running); the port takes 23.6 s for parse and connectivity on one thread. KiCad triangulates on a thread pool (`BOARD::CacheTriangulation`, one task per zone). Decision: no threads in the port for now, because the time is already below kicad-cli's. If a later stream needs it faster, triangulate the (zone, layer) fills on scoped threads and keep their order; the result does not depend on the thread count.

## Remaining

- Build and test the code written at the commit after 149e72f, which has not compiled yet: `pcb/connectivity/topo_match.rs` (port of topo_match.cpp, with 5 of KiCad's test_multichannel cases) and `xtask ipc356-compare` (the IPC-D-356 second oracle). Then run `cargo xtask ipc356-compare` (it runs kicad-cli once per board, one at a time, on private copies under `D:/kelvin/oracle/connectivity/`, and caches the `.d356` output).
- `cargo test -p kelvin-engine -p xtask -j 4`.
- Parity rows; final public API list.
- `length_delay_calculation` is not ported: connectivity does not use it. It is for the router-tuning stream; the two connectivity queries it calls (`GetConnectedPads`, `IsConnectedOnLayer`) exist as `connected_pads` and `is_connected_on_layer`.
- KiCad tests not ported: test_multichannel cases that need `MULTICHANNEL_TOOL` (rule areas, repeat layout, `IsolateDesignBlockAutoNets`); `RemovedFootprintChildLeavesConnectivity` needs `BOARD_COMMIT`. KiCad 10.0.8 has no other connectivity, ratsnest or net-tie unit tests.

## Ported since the gate

- `pcb/connectivity/from_to_cache.rs`: `FROM_TO_CACHE` (`rebuild`, `is_on_from_to_path`, `query_from_to_path`), with one test. The caller owns the cache and rebuilds it before use, as every KiCad caller does; KiCad keeps it in `CONNECTIVITY_DATA` and resets it on each build. Kept KiCad behaviour: a `to` wildcard that matches both "REF" and "REF-PIN" of one pad counts two matches, so that path is dropped.
- `pcb/connectivity/topo_match.rs`: `TMATCH::CONNECTION_GRAPH` (`build_from_footprint_set`, `find_isomorphism`). Single-threaded. The locked pairs are a `BTreeMap` by target component index, where KiCad uses an `unordered_map` keyed by pointer; the order matters only when two locked pairs map one net differently, where KiCad's own order depends on heap addresses. `ISOMORPHISM_PARAMS` (cancel, progress) is not ported: nothing sets it yet.
- `Footprint::reference()` and `Footprint::value()` in `pcb/footprint.rs`.
- `ConnectivityData`: `local_build` (`Build( global, local )` with `LocalBuild`), `move_by` (`Move`), `block_ratsnest_items`, `compute_local_ratsnest`, `clear_local_ratsnest`, `hide_local_ratsnest`, `local_ratsnest`, `mark_item_net_as_dirty`, `ratsnest_for_items`, `ratsnest_for_pad`, `ratsnest_for_component`, `connected_pads_and_vias`, `zone_island_connections`. `RN_NET::NearestBicoloredPair` now takes the anchor list of each net, because the dynamic net lives in the local data.
- Not ported, with the reason: `RefreshNetcodeMap`, `HasNetNameForNetCode`, `GetNetNameForNetCode` (the board's net list gives the name of a code); `GetNetSettings` (net classes are in the project file, which the board model does not hold); `GetLock`, `SetProgressReporter` (threads and UI). `PropagateNets( BOARD_COMMIT* )` changes the board directly; there is no commit object yet. KiCad's local data cleans the global data's invalid references (`m_isLocal`); here each query of the global data cleans itself.
- Kept KiCad bug: `GetRatsnestForComponent`'s `aSkipInternalConnections` has no effect, so the port has no such argument.

## Decisions

- Item identity is `ItemRef` (indices into the board's footprints/pads, tracks, zones, drawings). KiCad orders `std::set<CN_ITEM*>`, `CN_ITEM::m_connected`, deferred via nets, and anchor chains by heap address. The port uses creation order (item id) and cluster creation order (cluster serial). KiCad on Windows allocates from the low-fragmentation heap, which randomizes same-size allocations, so KiCad's own order is not reproducible; it shows up only where anchors share a position.
- Single-threaded: each parallel step runs in order; each sort after a parallel step is kept (MSVC `std::sort` through `geom::stl_sort`).
- The 2-D R-tree plus a layer-span filter replaces the 3-D `CN_RTREE`. Removed items stay in the R-tree and are skipped as invalid.
- `ItemRef` indices break if the board removes an item from its vectors. Incremental `remove` works only while the item is still at its index; after a deletion, rebuild.
- A copper `PCB_SHAPE` hit test uses its effective shape, not `EDA_SHAPE::hitTest`. The two differ only on the boundary. Hatched fills are not ported.
- `TestTrackEndpointDangling` tests a zone against its fill, as when DRC has not built its zone R-tree cache.
- `UpdateRatsnestExclusions` (marker exclusions hide edges) is not ported; `visible` is always true.

## KiCad behaviour kept

- `updateJumperPads` connects each pad with itself (the inner loop starts at 1 for every `i`).
- Tracks with solder mask connect on F.Mask/B.Mask through their mask expansion.
- `OptimizeRNEdges` zone-to-zone keeps the last pair that succeeds among the first three.
- Pad backdrill ordinals: an inner layer is `id / 2 + 1`, so the start of a B.Cu backdrill is 2 and the end of an F.Cu one is 1.
