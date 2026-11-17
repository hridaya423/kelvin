# Stream router-placers

Branch: `t3/router-placement-algorithms`. Build directory: `D:/kelvin/target-router-placers`. Cargo runs with `TMP=D:/kelvin/tmp-router-placers TEMP=D:/kelvin/tmp-router-placers`, because drive C can be full.

## Done

These KiCad 10.0.8 files from `pcbnew/router` are ported under `crates/engine/src/router/`:

- `pns_algo_base`, `pns_walkaround`, `pns_shove` (directory `pns_shove/`), `pns_placement_algo`, `pns_line_placer` (directory `pns_line_placer/`, all modes), `pns_mouse_trail_tracer`.
- `pns_drag_algo`, `pns_dragger`, `pns_component_dragger`, `pns_multi_dragger`.
- `pns_router` (directory `pns_router/`): the state machine, settings and sizes, `isStartingPointRoutable`, and the logger hooks. `Router` is a caller-owned value. `pns_router/router_iface.rs` holds the `ROUTER_IFACE` trait.

The board adapter is in `router/pns_kicad_iface/`:

- `mod.rs`: `PNS_KICAD_IFACE_BASE` (SyncWorld, syncPad, syncTrack, syncArc, syncVia, syncGraphicalItem, IsFlashedOnLayer, the layer mapping, net handles). Load-time checks reject the board features that the adapter does not support (see below).
- `sizes.rs`: `inheritTrackWidth` and `ImportSizes`.
- `rule_resolver.rs`: `PNS_PCBNEW_RULE_RESOLVER`.
- `drc_engine.rs`: `loadImplicitRules`, `EvalRules` and `MatchDpSuffix` from `pcbnew/drc/drc_engine.cpp`, for a board without custom rules. The regression player calls `InitEngine( wxFileName() )`, so only implicit rules apply.
- `net_settings.rs`: `NET_SETTINGS::GetEffectiveNetClass` for nets that resolve to one complete netclass.
- `pad_shapes.rs`: `PAD::ShapePos`, the pad part of `buildEffectiveShape`, the hole shape, `TransformShapeToPolygon` for round rectangles, and `FlashLayer`.
- `eda_shape.rs`: `EDA_SHAPE::makeEffectiveShapes` and `GetRectCorners` for segments and unfilled square-cornered rectangles, and `PCB_SHAPE::GetConnectionPoints`.

The regression harness is in `xtask/src/pns/`: `pns_log_file.rs`, `pns_log_player.rs` and `mod.rs` (`qa_pns_regressions_main.cpp`). Run it with `cargo xtask pns-regressions`.

## Gate numbers (2026-11-17)

- `cargo test -p kelvin-engine -j 4`: lib 540 passed, 0 failed; the other test binaries 12, 6, 3 and 0 passed. The lib count holds 68 router tests: `pns_basics` 23, `placers` 16, `optimizer` 10, `topology` 9, `world` 8, `walkaround_arcs` 2. The build gives no warnings, in `router/` or elsewhere.
- `cargo xtask pns-regressions`: 2 of 4 pass.

| Log | Faithful KiCad 10 replay | Diagnostic replay, events read as `event x y type uuid` |
| --- | --- | --- |
| `simple_shove1` | PASS (13 of 13 removed UUIDs) | not run |
| `simple_drag_shove1` | FAIL: the log removes `25bf4ef3-02a0-49ed-8a88-37cb95165926`, which the router does not remove. The drag does not start. | PASS (12 of 12 removed UUIDs) |
| `backspace1` | PASS (no removed UUIDs) | not run |
| `via_drag_walkaround1` | FAIL: the log removes `127d4286-3915-4448-8ea1-7331f719e9b4`, which the router does not remove. The drag does not start. | PASS (9 of 9 removed UUIDs) |

The two failures are what KiCad 10 itself does with these logs; see the facts below. KiCad's compare checks only the removed UUIDs. The harness also prints a strict count of the logged added items that equal a router item: `simple_shove1` 0 of 18, `simple_drag_shove1` 4 of 10 (diagnostic replay), `backspace1` 0 of 4, `via_drag_walkaround1` 0 of 12 (diagnostic replay). The logs come from a 2022 KiCad 7 build (board format 20221018). Thus they are not a KiCad 10 oracle for the added geometry. The observed differences:

- `simple_shove1`: the shoved tracks sit 0.5 to 1 µm away from the logged positions (for example x = 164720000 against 164720998), and the corners are split differently.
- `backspace1`: after 9 unfixes the route keeps 4 fix stages, and the log keeps 2. The ported `FixRoute` and `UnfixRoute` agree with KiCad 10 line by line. The fix after the move from (134, 105.4) mm back to (134, 103.2) mm has a non-empty head, so it adds a stage.
- `via_drag_walkaround1`: the log uses the old 32-layer numbering (`layers 0 31`). The board has 8 copper layers, so the router writes `layers 0 7`.

## Remaining

1. The added geometry is not verified against KiCad 10. This needs a KiCad 10 build of `qa_pns_regressions` (or of the PNS log viewer) that records fresh logs. `kicad-cli` has no router command.
2. Two test_pns_basics cases are not router tests and are not ported: `PCBViaBackdrillCloneRetainsData` (the `PCB_VIA` board model) and `PCBExprGeometryDependentFunctionDetection` (the `PCBEXPR` compiler).
3. Board features that the adapter rejects with `KicadIfaceError::Unsupported`. A stream that needs one must port it:
   - NPTH pads, castellated pads, chamfered and custom pad shapes, and front/inner/back or custom padstacks on pads and vias.
   - PTH pads and vias whose unconnected-layer mode is not "keep all", back-drilled and post-machined pads and vias, and vias without an explicit drill.
   - Net-tie footprints, rule areas in footprints, keepout rule areas on the board, generators (tuning patterns), and netclass tuning profiles.
   - Text, tables, barcodes and dimensions on copper layers, text boxes on copper or edge layers, visible footprint fields on copper, and graphic shapes other than segments and unfilled square-cornered rectangles on copper or edge layers.
   - Composite netclasses (`KicadIfaceError::CompositeNetclass`) and a project without a `Default` netclass (`KicadIfaceError::NoDefaultNetclass`).
4. `drc_engine.rs` sits under `router/` because of this stream's path scope. It should move to a DRC module when a DRC stream needs it.

## Facts found for the regression harness

- KiCad 10 does not run these regressions: `qa/tools/pns/CMakeLists.txt` line 171 has `kicad_add_boost_test( qa_pns_regressions ... )` commented out.
- The four logs use an older event format: `event x y type uuid [sizes]`. KiCad 10 `LOGGER::ParseEvent` reads `event x y type layer n_uuids uuids...`. A faithful port therefore reads these values:
  - `simple_shove1`: layer 0, no uuids. The route start has no start item in either format.
  - `simple_drag_shove1`: layer 9633 (from `wxAtoi("9633da32-...")`), no uuids. `StartDragging` receives an empty set and returns false.
  - `via_drag_walkaround1`: no uuids, so the drag also does not start.
  - `backspace1`: `n_uuids` = 250000 for the first event and 155000 for the others (the track-width field). The tokens give legacy-timestamp KIIDs and then random KIIDs. None match a board item, so the start has no item.
- `COMMIT_STATE::Compare` compares only the removed-UUID sets. `deduplicate` always returns an empty set, because its insert is inside a loop over the empty result set. This is a kept KiCad bug.
- The C++ log reader reads the last line twice at end of file (`fgets` into a stack buffer and `feof`). The port reads each line once. All four logs end with an `added` line, so the difference reaches only the added list, which the compare ignores.
- There is no `.kicad_prl` file, so `m_UseConnectedTrackWidth` takes the `m_AutoTrackWidth` default, true.

## Decisions

- `PNS_PCBNEW_RULE_RESOLVER::Clearance` evaluates the rules once when the layer ranges intersect, instead of once per common layer. The implicit rules do not depend on the layer, so the result is the same.
- The adapter has no clearance caches. The caches do not change results.
- `RemoveBoardConnected` stays the trait default, a no-op. It affects only the ratsnest display.
- Netclass patterns use the wildcard matcher only. The regex matcher and the bus-member netclass inheritance are not ported. No corpus project needs them.
- `use_connected_track_width` is true in the adapter. The editor will have to read it from the local project settings.
- The adapter has no debug decorator. `PNS_TEST_DEBUG_DECORATOR` only records.
- The display, commit and hide hooks of the adapter are no-ops, as in `PNS_LOG_PLAYER_KICAD_IFACE` minus its view tracker.
- `RouterIface::import_sizes` takes the world, because the C++ reads its `m_world` member. The router core has no caller of it.
- The board net code -1 (no net, KiCad's orphaned `NETINFO_ITEM`) maps to `NetHandle(1)`, the orphaned handle. Net code c maps to `NetHandle(c + 2)`. `NetHandle(0)` is the null handle.
- The harness keeps the event lines and parses each one at replay time. Parsing all `backspace1` events at load would hold about 20 million KIIDs (about 330 MB). `ParseEvent` has no state, so the result is the same.
- The harness compare returns the first difference instead of a bool. The strict added-items count and the old-format diagnostic replay are additions of the harness; they are not ports and do not change the pass or fail result.

## Public API of the router value

`Router::new`, `set_mode`, `mode`, `get_state`, `get_dragger`, `sync_world`, `clear_world`, `routing_in_progress`, `query_hover_items`, `start_dragging`, `start_dragging_set`, `start_routing`, `move_to`, `get_nearest_ratnest_anchor`, `finish`, `continue_from_end`, `update_sizes`, `get_updated_items`, `commit_routing_node`, `fix_route`, `get_last_committed_leader_segments`, `undo_last_segment`, `commit_routing`, `stop_routing`, `clear_view_decorations`, `flip_posture`, `switch_layer`, `toggle_via_placement`, `get_current_nets`, `get_current_layer`, `logger`, `enable_router_dump`, `is_placing_via`, `toggle_corner_mode`, `set_ortho_mode`, `break_segment_or_arc`, `get_world`, `get_world_mut`, `get_rule_resolver`, `settings`, `settings_mut`, `load_settings`, `sizes`, `set_failure_reason`, `failure_reason`, `placer`, `get_interface`, `set_visible_view_area`, `visible_view_area`.

The caller owns the `Router` and supplies a `RouterIface` implementation. The free function `commit_routing(world, node)` commits a node through the interface.

The board adapter: `KicadIface::new(&Board, &ProjectFile) -> Result<KicadIface, KicadIfaceError>`, `set_start_layer_from_pns`, `design_settings`, `import_sizes(world, sizes, start_item, start_position)`, `inherit_track_width(world, item, start_position)`, and the `RouterIface` implementation. The free functions `net_handle(code)` and `net_code(handle)` convert between board net codes and router net handles. A caller builds a router with `Router::new(&iface)` and then calls `sync_world`.

## Open points for stream router-tuning

All in `pns_router/mod.rs` go through `open_point_router_tuning`:

- `pns_router/mod.rs:385`: `DIFF_PAIR_PLACER::FindDpPrimitivePair` in `ROUTER::isStartingPointRoutable`.
- `pns_router/mod.rs:404`: `DIFF_PAIR_PLACER` for `RouterMode::RouteDiffPair`.
- `pns_router/mod.rs:405`: `MEANDER_PLACER` for `RouterMode::TuneSingle`.
- `pns_router/mod.rs:406`: `DP_MEANDER_PLACER` for `RouterMode::TuneDiffPair`.
- `pns_router/mod.rs:407`: `MEANDER_SKEW_PLACER` for `RouterMode::TuneDiffPairSkew`.

In the board adapter (`pns_kicad_iface/mod.rs`), these return 0 until router-tuning ports the length and delay code: `stackup_height`, `calculate_routed_path_length`, `calculate_routed_path_delay`, `calculate_length_for_delay` and `calculate_delay_for_shape_line_chain`. The adapter also rejects generators and netclass tuning profiles at load.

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
- The implicit netclass micro-via diameter rule calls `SetMin` twice and sets no opt, so its minimum is the netclass diameter (`drc_engine.rs`).

## Wall-clock limits

None is replaced. All are kept with `std::time::Instant`:

- `router/time_limit.rs`: `TIME_LIMIT`.
- `pns_shove/collide.rs:959`: the shove time limit, 1000 ms by default.
- `pns_walkaround.rs`: `PROCESS_CLUSTER_TIMEOUT_MS` = 100.
- `pns_topology.rs`: `FOLLOW_BRANCH_TIMEOUT_MS` (first stream).

The harness does not port the `PROF_TIMER` timings of the player; they only feed its report messages.

## Changes to first-stream files

- `ItemRef::collide_ctx`, `Line::via_item`, `BoardItemKind` and `BoardItemRef.kind`, the free function `commit_routing`, `pub(in crate::router)` drag constants, `RouterIface::get_zone_name`, and the `MockIface` fields `sync_items` and `displayed` with `MockIface::new`.
- `RouterIface::import_sizes` takes `world: &World<'_>`; the trait moved to `pns_router/router_iface.rs` and `pns_router` re-exports it.
- `Logger::parse_event` gives a random KIID for a missing uuid token, as `KIID( "" )` does. It gave the nil KIID before.
- `router/mod.rs` registers `pns_kicad_iface`; `xtask/src/main.rs` registers `pns-regressions`.
