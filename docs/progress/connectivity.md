# Stream connectivity

Branch: `t3/pcb-connectivity-port`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-connectivity`. Add `-j 4` to every cargo command. Build only `-p kelvin-engine -p xtask`. Run one cargo or kicad-cli process at a time.

Goal: Kelvin knows, exactly as KiCad does, which copper items connect, each item's net, and the ratsnest.

Gate: `cargo xtask connectivity-compare [path-filter]` (`xtask/src/connectivity.rs`). It parses each corpus board, runs `build_connectivity` (the load) and `ConnectivityData::build` (the DRC cache generator), takes the first 499 unconnected edges (`EXTENDED_ERROR_LIMIT`), and compares them as multisets with `unconnected_items` of `D:/kelvin/oracle/drc/<path>.json`. Positions decide. At equal positions, a different uuid counts as a tie when KiCad's item lies at the same position in our board (see Decisions); any other uuid change is a difference. Gate output: `D:/kelvin/connectivity-compare.txt`.

## State

First full run (commit after `xtask: count co-located anchor ties`):

- Boards without zone fills: equal 177, different 4 (1426 expected edges, 208 co-located ties). Different: `issue24758`, `issue8883`, `VCU118`, `vme-wren`.
- Boards with zone fills: equal 112, different 7 (505 expected edges, 6 ties). Different: `issue16182`, `issue21184`, `issue22010`, `issue25580`, `issue2568`, `issue5830`, `issue6039`.
- No oracle: 6. Errors: 1 (`ZoneFill-4.0.7`, rejected by the pcb parser: KiCad 5 dimension format).
- The DRC oracle did not refill zones (`pcb drc` without `--refill-zones`), so stored fills are what KiCad checked.

## Done

- Item geometry: `pcb/shape_geom.rs` (EDA_SHAPE effective shapes, TransformShapeToPolygon, bbox), `pcb/pad_geom.rs` (pad effective shapes, hole, TransformShapeToPolygon, MergePrimitivesAsPolygon, bounding radius, HitTest, flashing, backdrill), `pcb/track_geom.rs` (tracks, arcs, vias: shapes, boxes, hit tests, layer spans, tenting), `pcb/board_connected_item.rs` (`ItemRef`, net get and set, layer sets, positions, uuids, hit tests, zone fill polygons).
- `pcb/connectivity/`: `delaunator.rs`, `items.rs` (CN_ANCHOR, CN_ITEM, CN_ZONE_LAYER, CN_LIST, CN_CLUSTER), `algo.rs` (CN_CONNECTIVITY_ALGO, CN_VISITOR, jumper pads, islands), `ratsnest.rs` (RN_NET), `mod.rs` (CONNECTIVITY_DATA queries, FlashLayer, `build_connectivity`).

## Remaining

- Resolve the 11 different boards.
- IPC-D-356 second oracle; pcb gate for `issue25670` and `VCU118`; `from_to_cache`, `topo_match`; KiCad unit tests; release timing; parity rows.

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
