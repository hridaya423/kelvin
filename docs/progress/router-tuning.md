# router-tuning stream

Branch `t3/router-diff-pair-tuning`. Owns the diff-pair and tuning files in `crates/engine/src/router/`, `crates/engine/src/pcb/length_delay/`, and this file.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-router-tuning TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp cargo test -p kelvin-engine -j 4`.

## Status

Part 1 and part 2 are done. `dev` (router-placers, connectivity, engine-core) is merged in (`4736d3a`).

Gate, 2026-11-17, end of part 2:
- `cargo test -p kelvin-engine -j 4`: 613 lib tests passed, 0 failed, 0 ignored; the other test binaries 12, 6, 3 and 0 passed; 0 warnings.
- This stream's lib tests: `router::tests::diff_pair` 13, `meander` 11, `tuning_path` 8, `tuning_placers` 9, `kicad_tuning` 6 (47).
- `cargo check -p xtask`: clean.
- `cargo xtask pns-regressions`: 2 of 4 pass, the same two failures that router-placers recorded (`simple_drag_shove1`, `via_drag_walkaround1`: the drag does not start, as in KiCad 10).

## Done

- `router/pns_diff_pair/`: `mod.rs` holds `RangedNum`, `DpGateway`, `DpPrimitivePair`, `DpGateways` (every builder); `diff_pair.rs` holds `DiffPair`, `CoupledSegments`, `common_parallel_projection`. The split keeps each file under 1,000 lines.
- `router/pns_meander.rs`: `MeanderType`, `MeanderStyle`, `MeanderSide`, `MeanderSettings`, `MeanderShape`, `MeanderedLine`.
- `router/pns_meander_placer_base.rs`: trait `MeanderPlacerBase` (the virtuals that `pns_meander` calls), `TuningStatus`, `find_amplitude_binary_search`, `find_amplitude_for_length`, `tune_line_length`, `get_snapped_start_point`.
- `router/pns_topology_dp.rs`: `Topology::assemble_diff_pair`, `Topology::assemble_tuning_path`, `walkTuningPath`, `findLinesFromVia`; `TuningBoardItems` (the board pads and vias that the C++ reads through `ITEM::Parent()`).
- `router/pns_optimizer_dp.rs`: `Optimizer::optimize_diff_pair`, `mergeDpSegments`, `mergeDpStep`, `find_coupled_vertices`, `verify_dp_bypass`, `coupled_bypass`, `check_dp_colliding`.
- `pcb/length_delay/`: `length_delay_calculation.rs` (`LengthDelayCalculation`, `LengthDelayStats`, `PathOptimisations`, `LengthBoard`, `stackup_height`, `get_layer_distance`, the optimise and merge passes), `length_delay_calculation_item.rs` (`LengthDelayCalculationItem`, `LengthPad`, `LengthVia`), `tuning_profiles.rs`, `tuning_profile_parameters_user_defined.rs`.
- `libeval/drc_rule.rs`: `MinOptMax` made generic over `i32` and `i64` (trait `MinOptMaxValue`), because `MEANDER_SETTINGS` holds `MINOPTMAX<long long>`. Existing `MinOptMax<i32>` users are unchanged.
- Shared-file edits: `pcb/track.rs` makes `is_copper_layer_lower_than` public; `router/pns_optimizer.rs` adds the getter `Optimizer::world()`.
- `MEANDER_PLACER_BASE::AmplitudeStep` is a provided method of the trait, because it reads only the settings.
- Tests: `router/tests/diff_pair.rs`, `router/tests/meander.rs`, `router/tests/tuning_path.rs`. Each expected value is derived from the named C++ function:
  - `DP_GATEWAYS::BuildFromPrimitivePair` and `BuildGeneric`: round pads (all 15 gateways), SMD rect pads at 0, 45 and 90 degrees (the four fan gateways with entry lines, then the generic tail), misaligned pads (no fan).
  - `DP_GATEWAYS::buildDpContinuation`: two parallel track ends (5 gateways).
  - `DIFF_PAIR::BuildInitial`: a straight pair, and a pair rejected by `checkGap`. `DP_GATEWAYS::FitGateways` skips a higher-priority target that fails.
  - `DIFF_PAIR::CoupledSegmentPairs`, `CoupledLength`, `Skew`, `TotalLength`, `CoupledLengthFactor` on a hand-made pair.
  - `TOPOLOGY::AssembleDiffPair`: gap, width and polarity; no coupled net; and the port of `test_pns_diff_pair_tuning_width.cpp` `DiffPairTuningStopsAtTrackWidthChanges` on a hand-built pair whose tracks widen.
  - `MEANDER_SHAPE::Fit` for `MT_SINGLE` (round and chamfer), `MT_START`, `MT_TURN`, `MT_FINISH`, `MT_CHECK_START`, `MT_CHECK_FINISH`; amplitude limits; spacing limits; amplitude lowered under an obstacle; rejected next to an obstacle. `MakeEmpty`. `MEANDERED_LINE::MeanderSegment` on a straight segment (Start, 4 Turns, Finish). The mock placer's `check_fit` is `MEANDER_PLACER::CheckFit`.
  - `test_meander_corner_radius.cpp` `DefaultSettings`. Its other two cases test arithmetic in the test file only and reach no ported code.
  - `TOPOLOGY::AssembleTuningPath` through a pad, a via and a pad: without board items, with board items (clipping into pads and via), and starting from the via. The port of `test_pns_tuning_path_through_pad.cpp` `TuningPathWalksThroughInlinePad` on the fixture board's three tracks and three pads, transcribed by hand.
  - `LENGTH_DELAY_CALCULATION` on a four-layer stackup: `StackupHeight` between layer pairs, length and delay of pad, track, via, track, pad with layer detail, a via override, a board without height, and length for delay.

## Part 2 (placers)

- `router/pns_meander_placer_base.rs`: free functions `amplitude_step`, `spacing_step`, `clearance`, `line_length`, `line_delay`, `pad_to_die`; `MeanderFit` implements `MeanderPlacerBase` for a placer during a move (settings, clearance, and `CheckFit` of `MEANDER_PLACER` or `DP_MEANDER_PLACER` through `FitLines::Single` or `FitLines::Pair`).
- `router/pns_meander_placer.rs`: `MeanderPlacer` (`MEANDER_PLACER`). `do_move` takes the original length and delay as a parameter, because `origPathLength` and `origPathDelay` are virtual in the C++ and the skew placer overrides them.
- `router/pns_meander_skew_placer.rs`: `MeanderSkewPlacer` wraps a `MeanderPlacer` in `base`.
- `router/pns_dp_meander_placer.rs`: `DpMeanderPlacer`.
- `router/pns_diff_pair_placer.rs`: `DiffPairPlacer`, with `find_dp_primitive_pair` as an associated function, and `get_dangling_anchor`.
- `router/pns_placement_algo.rs`: `Placer` has the variants `DiffPair`, `Meander`, `MeanderSkew`, `DpMeander`. `toggle_via`, `flip_posture` and `set_ortho_mode` take `ctx`, because the diff-pair placer calls `Move` in them. `current_layer` takes the world, because the meander placers read the layer of their start segment. New meander accessors: `meander_settings`, `update_settings`, `tuned_path`, `tuning_length_result`, `tuning_delay_result`, `tuning_status` (`None` for the line and diff-pair placers). The `PLACEMENT_ALGO` defaults apply where a placer does not override: `UnfixRoute` is `None`, `ToggleVia`, `SetLayer` and `IsPlacingVia` are false, `FlipPosture`, `SetOrthoMode` and `GetModifiedNets` do nothing.
- `router/pns_router/mod.rs`: `is_starting_point_routable` ports the diff-pair branch (`FindDpPrimitivePair`, the two dummy start lines, the minimum-width retry, `markViolations`). `start_routing` builds the four new placers. `open_point_router_tuning` is gone. New `Router::placer_mut`, the counterpart of the non-const `ROUTER::Placer()`.
- `router/pns_router/router_iface.rs`: default methods `get_effective_net_class` (`BOARD_CONNECTED_ITEM::GetEffectiveNetClass` of the source item, by name) and `tuning_board_items`.
- Tests `router/tests/tuning_placers.rs`, through `Router` on the mock interface: the diff-pair placer from two round pads in MarkObstacles, Walkaround and Shove (start, move, trace shape and gap, fix and commit); `find_dp_primitive_pair` messages and P-first ordering with the nearest coupled end; the meander placer to a target length (tuned, then the committed length equals the result); too long and a bad start item; the DP meander placer; the skew placer to a 2 mm skew.
- Shared test files: `router/tests/mocks.rs` gains `MockRuleResolver::diff_pair` (field `dp_nets`) and a mock `calculate_routed_path_length` that sums the line lengths. `router/tests/diff_pair.rs` uses it in place of its own resolver.

## Part 2 (board side)

- `router/pns_kicad_iface/length.rs`: `length_board` (`LengthBoard` from the board and `rules.use_height_for_length_calcs`, default true), `tuning_board_items` (a `LengthPad` per pad and a `LengthVia` per via; the via's `connected_pad` is the first of `ConnectivityData::connected_pads`), the five hooks (`StackupHeight`, `CalculateRoutedPathLength`, `CalculateRoutedPathDelay`, `CalculateLengthForDelay`, `CalculateDelayForShapeLineChain`) with `getLengthDelayCalculationItems`, and `KicadIface::get_length_calculation_item` (`LENGTH_DELAY_CALCULATION::GetLengthCalculationItem` with `CalculateViaLayers` over `ConnectivityData::is_connected_on_layer( …, { PCB_TRACE_T, PCB_ARC_T } )`).
- `KicadIface` implements `get_effective_net_class` and `tuning_board_items`, and has `length_calculation()` and `tuning_items()`.
- `pns_kicad_iface/pad_shapes.rs`: `effective_polygon` is now all of `PAD::TransformShapeToPolygon` without clearance for the accepted shapes (circle, oval, rectangle, trapezoid, round rectangle), with an `ErrorLoc` parameter. `sync_pad` passes `ErrorLoc::Outside` as before; the length records use `ErrorLoc::Inside`, as `GetEffectivePolygon` does.
- `pcb/length_delay/tuning_profiles.rs`: `read_tuning_profiles` reads `tuning_profiles.tuning_profiles_impedance_geometric` from the project (`common/project/tuning_profiles.cpp`). The adapter feeds it to `LengthDelayCalculation`, and no longer rejects netclass tuning profiles.
- The adapter no longer rejects generators. As `syncTrack`, `syncArc` and `syncVia` do for a generator that is not in edit, a generator member gets `MK_LOCKED`.
- Tests `router/tests/kicad_tuning.rs` on the KiCad fixture boards: `TuningPathWalksThroughInlinePad` (terminals TP1 and R1, path over 90 % of the net), the routed length hook on that path, the board length of the net through `get_length_calculation_item`, the meander placer on a fixture track through the adapter, `DiffPairTuningStopsAtTrackWidthChanges` and `DiffPairThroughViaSpansFullStack` on `issue23550`, and the tuning-profile reader.

## Left for router-board

- Composite netclasses in `pns_kicad_iface/net_settings.rs` (`NET_SETTINGS::makeEffectiveNetclass`). `issue23550` assigns its pair nets to class `DP`, which lacks fields, so KiCad builds a composite class and the adapter returns `CompositeNetclass`. The two `issue23550` tests copy the missing fields from `Default` into `DP` in their copy of the project, which gives the values of KiCad's composite class. Remove that step in `load_issue23550` when the adapter builds composite classes.
- A via that the router places and commits has no board item (`KicadIface::add_item` does not change the board), so it has no `LengthVia`. `getLengthDelayCalculationItems` skips such a via; the C++ would cast a null source item.
- `tuning_board_items` in the adapter is built without connectivity, so `LengthVia::connected_pad` is empty there. Only `optimiseVias` reads it, and the routed-path hooks turn `OptimiseVias` off. A caller that computes board lengths with `OptimiseVias` (for example `BOARD::GetTrackLength`) passes the connectivity, as the `kicad_tuning` board-length test does.
- `OPTIMIZER::Optimize( DIFF_PAIR* )` has no scenario test of its own; the diff-pair placer tests run it in Walkaround and Shove modes.
- `BuildDefaultStackupList` is ported only for copper and dielectric items, which is all that `GetLayerDistance` reads.
- Delay results are 0 on every fixture: none has a tuning profile with time-domain tuning. The reader and the profile maths are tested on hand-made data only.

## Decisions

- `DiffPair` is a plain struct with `base: ItemBase` and `links`, not a variant of `Item`: nothing stores a diff pair in a node.
- `DpPrimitivePair` owns clones (`Item::clone_item`), as the C++ clones. `assign` keeps the C++ `operator=` quirk: a null primitive in the source keeps the old one.
- `MeanderShape` and `MeanderedLine` hold no placer pointer. Methods that read settings, clearance, or `CheckFit` take `&dyn MeanderPlacerBase`; `MeanderSegment` takes `&mut` (it flips the initial side). `CheckFit` receives the meandered line under construction, which the C++ placers read as `m_result`.
- Length and delay read plain snapshot records (`LengthPad`, `LengthVia`, `LengthBoard`), because `pcb::Pad` has no effective polygon and `pcb::Via` no effective shape yet.
- `walkTuningPath` keeps the 500 ms branch timeout.
- `findCoupledVertices` returns a `Vec` in place of the fixed 1024-entry array.
- A missing net class in the delay-profile lookup counts as "no profile"; the C++ dereferences it.
- `inferViaInPad` is skipped on an empty item list; the C++ does not guard it.

## Surprise

- `router/tests/fixtures.rs` `round_pad` calls `set_shape` and then `set_pos`. `Solid::set_pos` moves the shape by the position change, as `SOLID::SetPos` does, so a pad whose centre is not the origin gets its circle at twice the centre. `router/tests/optimizer.rs` uses it at (500000, 500000). This stream's tests build their pads with `set_pos` first and leave the shared fixture unchanged for its owner to fix.

## Decisions (part 2)

- The meander placers compute the clearance once per move from the origin line at the current layer. The C++ `Clearance()` calls `Traces()` for its item; only the net and layer of that item reach the rule query, and the router calls `traces()` after every move anyway.
- The meander placers store the sizes from `update_sizes` and read them where the C++ reads `Router()->Sizes()`. The router calls `update_sizes` before `start` and on every size change.
- `MeanderedLine` is taken out of the placer for a move and stored back after it, so that `MeanderFit` can borrow the settings mutably beside the world.
- The C++ `CommitRouting` returns early when the router is in `ROUTE_TRACK` and the placer has placed nothing. The placers test `has_placed_anything` before `commit_routing`, as the line placer does.
- In `DP_MEANDER_PLACER::Move`, `getItem` on an index of -1 or on the last point reads past the chain in the C++ (undefined behaviour); only the start point is used. The port treats such an index as a segment and reads the start point of `GetSegment( index )`.
- Missing JSON fields in a tuning profile read as 0, false or empty. The C++ `nlohmann::json` const `operator[]` on a missing key is undefined.
- A pad's `LengthPad::effective_polygons` holds the one polygon for every enabled copper layer, because `GetEffectivePolygon` in the normal padstack mode returns the same polygon for any layer. A via's flashed shapes cover the layers of `PCB_VIA::GetLayerSet`.
- `getDanglingAnchor` and `AllItemsInNet` order: the C++ `std::set<ITEM*>` orders by pointer; the port uses creation order (`BTreeSet<ItemId>`).

## Kept KiCad bugs

- `DP_GATEWAYS::BuildGeneric` tests `st_p[i].Collinear( st_p[j] )` instead of `st_n[j]`.
- `FilterByOrientation` removes the gateways whose angle matches the mask.
- `buildDpContinuation` checks only one diagonal (`delta.x - delta.y`).
- `DIFF_PAIR` copy drops links, parent, and net of the item base.
- `MEANDER_SHAPE::MinAmplitude` chamfer correction is `width * tan( 1 - tan( 22.5 deg ) )`.
- `MakeArc` sets the type to `MT_CORNER`, not `MT_ARC`.
- `findAmplitudeForLength` resizes to `minAmp`, not to the initial guess, before it tests the guess.
- `CalculateLengthDetails` runs the optimisations only when `OptimiseVias` or `MergeTracks` is set (the C++ tests `MergeTracks` twice).
- `AssembleDiffPair` collects `pItems` and never reads them; the port leaves the loop out.
- `AssembleDiffPair` can couple a via whose distance stays at the maximum.
- `propagateDpHeadForces` returns `aP + force` (the last force), not the total force; the port drops the unused total.
- `tryWalkDp` starts `bestScore` at 1e14 and tests `bestScore > 0.0`, so it always succeeds: when every attempt fails, the pair takes the empty default shape.
- `DP_MEANDER_PLACER::origPathDelay` adds `m_padToDieDelayP` to both lanes.
- `DP_MEANDER_PLACER::Start` sets `m_netClass` but not `m_settings.m_netClass`, which `lineLength` reads; `MEANDER_PLACER::Start` does the same.
- `DP_MEANDER_PLACER::FixRoute` does not test `m_currentNode` (the port panics where the C++ dereferences null).
