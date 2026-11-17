# Stream router-placers

Branch: `t3/router-placement-algorithms`. Build directory: `D:/kelvin/target-router-placers`. Cargo runs with `TMP=D:/kelvin/tmp-router-placers TEMP=D:/kelvin/tmp-router-placers`, because drive C can be full.

## Done

These KiCad 10.0.8 files from `pcbnew/router` are ported under `crates/engine/src/router/`:

- `pns_algo_base`, `pns_walkaround`, `pns_shove` (directory `pns_shove/`), `pns_placement_algo`, `pns_line_placer` (directory `pns_line_placer/`, all modes), `pns_mouse_trail_tracer`.
- `pns_drag_algo`, `pns_dragger`, `pns_component_dragger`, `pns_multi_dragger`.
- `pns_router`: the state machine, settings and sizes, `isStartingPointRoutable`, and the logger hooks. `Router` is a caller-owned value.

Tests:

- `router/tests/pns_basics.rs`: the test_pns_basics cases that the mock interface can run.
- `router/tests/placers.rs`: 16 scenario tests on the mock interface. Each test names the C++ function that it derives and asserts that the mock resolver finds no DRC collision.
- The last full run (before commit e9a4284) passed. The test count must be measured again after the board adapter lands.

## Remaining

1. The board adapter: the parts of `pcbnew/router/pns_kicad_iface.cpp` that the regression player needs. The C++ is read; the Rust is not written. Plan:
   - `router/pns_kicad_iface/mod.rs`: `KicadIface` (SyncWorld, syncPad, syncTrack, syncArc, syncVia, syncGraphicalItem, ImportSizes, inheritTrackWidth, IsFlashedOnLayer, layer mapping, net handles).
   - `router/pns_kicad_iface/rule_resolver.rs`: `PNS_PCBNEW_RULE_RESOLVER` (Clearance, QueryConstraint, DpCoupledNet, DpNetPolarity, DpNetPair, IsDrilledHole, IsNonPlatedSlot, IsKeepout).
   - `router/pns_kicad_iface/drc_rules.rs`: the implicit-rule subset of `pcbnew/drc/drc_engine.cpp` (loadImplicitRules, EvalRules). The player calls `InitEngine( wxFileName() )`, so only implicit rules apply.
   - `router/pns_kicad_iface/pad_shapes.rs`: `PAD::BuildEffectiveShapes`, `PAD::TransformShapeToPolygon`, `PAD::FlashLayer`, and the segment and rectangle parts of `EDA_SHAPE::makeEffectiveShapes`.
2. The test_pns_basics case `PNSInheritTrackWidthCursorProximity`, which needs `inheritTrackWidth`.
3. The regression harness in xtask: `qa/tools/pns/pns_log_file.cpp`, `pns_log_player.cpp` and `qa_pns_regressions_main.cpp`, then a run of the four logs.
4. Split `pns_router.rs` (1,047 lines) below 1,000 lines.
5. A full `cargo test -p kelvin-engine -j 4` run with no warnings in `router/`.

## Facts found for the regression harness

- KiCad 10 does not run these regressions: `qa/tools/pns/CMakeLists.txt` line 171 has `kicad_add_boost_test( qa_pns_regressions ... )` commented out.
- The four logs use an older event format: `event x y type uuid [sizes]`. KiCad 10 `LOGGER::ParseEvent` reads `event x y type layer n_uuids uuids...`. A faithful port therefore reads these values:
  - `simple_shove1`: layer 0, no uuids. The route start has no start item in either format.
  - `simple_drag_shove1`: layer 9633 (from `wxAtoi("9633da32-...")`), no uuids. `StartDragging` receives an empty set and returns false.
  - `via_drag_walkaround1`: no uuids, so the drag also does not start.
  - `backspace1`: `n_uuids` = 250000 (the track-width field). The tokens give legacy-timestamp KIIDs and then random KIIDs. None match a board item, so the start has no item.
- `COMMIT_STATE::Compare` compares only the removed-UUID sets. `deduplicate` always returns an empty set, because its insert is inside a loop over the empty result set. This is a kept KiCad bug.
- The log reader reads the last line twice at end of file (`fgets` into a stack buffer and `feof`). This has no effect, because the last lines are `added` lines, which the compare ignores.

## Public API of the router value

`Router::new`, `set_mode`, `mode`, `get_state`, `get_dragger`, `sync_world`, `clear_world`, `routing_in_progress`, `query_hover_items`, `start_dragging`, `start_dragging_set`, `start_routing`, `move_to`, `get_nearest_ratnest_anchor`, `finish`, `continue_from_end`, `update_sizes`, `get_updated_items`, `commit_routing_node`, `fix_route`, `get_last_committed_leader_segments`, `undo_last_segment`, `commit_routing`, `stop_routing`, `clear_view_decorations`, `flip_posture`, `switch_layer`, `toggle_via_placement`, `get_current_nets`, `get_current_layer`, `logger`, `enable_router_dump`, `is_placing_via`, `toggle_corner_mode`, `set_ortho_mode`, `break_segment_or_arc`, `get_world`, `get_world_mut`, `get_rule_resolver`, `settings`, `settings_mut`, `load_settings`, `sizes`, `set_failure_reason`, `failure_reason`, `placer`, `get_interface`, `set_visible_view_area`, `visible_view_area`.

The caller owns the `Router` and supplies a `RouterIface` implementation. The free function `commit_routing(world, node)` commits a node through the interface.

## Open points for stream router-tuning

All go through `open_point_router_tuning` in `pns_router.rs`:

- `pns_router.rs:478`: `DIFF_PAIR_PLACER::FindDpPrimitivePair` in `ROUTER::isStartingPointRoutable`.
- `pns_router.rs:497`: `DIFF_PAIR_PLACER` for `RouterMode::RouteDiffPair`.
- `pns_router.rs:498`: `MEANDER_PLACER` for `RouterMode::TuneSingle`.
- `pns_router.rs:499`: `DP_MEANDER_PLACER` for `RouterMode::TuneDiffPair`.
- `pns_router.rs:500`: `MEANDER_SKEW_PLACER` for `RouterMode::TuneDiffPairSkew`.

## Kept KiCad bugs

- `startDragArc` uses a wrapping multiply.
- `ROUTER::StartDragging` unmarks `MK_LOCKED` on root items.
- The walk-mode restore adds a redundant line.
- A successful `DM_VIA` shove drag leaves the dragged-items set empty.
- `optimizeAndUpdateDraggedLine` clears the dragged-items set.
- The multi dragger `CORNER` case has a `continue` that skips a push.
- `postWalkLines` uses a mismatched index in attempt 1.
- `clipToOtherLine` can return an empty line.
- The `preWalkNode` branch stays alive until `KillChildren`.
- `COMMIT_STATE::Compare` with the empty `deduplicate` result (see above).

## Wall-clock limits

None is replaced. All are kept with `std::time::Instant`:

- `router/time_limit.rs`: `TIME_LIMIT`.
- `pns_shove/collide.rs:959`: the shove time limit, 1000 ms by default.
- `pns_walkaround.rs`: `PROCESS_CLUSTER_TIMEOUT_MS` = 100.
- `pns_topology.rs`: `FOLLOW_BRANCH_TIMEOUT_MS` (first stream).

## Changes to first-stream files

`ItemRef::collide_ctx`, `Line::via_item`, `BoardItemKind` and `BoardItemRef.kind`, the free function `commit_routing`, `pub(in crate::router)` drag constants, `RouterIface::get_zone_name`, and the `MockIface` fields `sync_items` and `displayed` with `MockIface::new`.
