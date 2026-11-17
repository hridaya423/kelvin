# router-tuning stream

Branch `t3/router-diff-pair-tuning`. Owns the diff-pair and tuning files in `crates/engine/src/router/`, `crates/engine/src/pcb/length_delay/`, and this file.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-router-tuning TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp cargo test -p kelvin-engine -j 4`.

## Status

Part 1 is done and tested. Part 2 waits: `router-placers` is not on `dev` (checked 2026-11-17, `git log dev --oneline | grep -i placer` is empty).

Gate, 2026-11-17: `cargo test -p kelvin-engine -j 4` passes 552 lib tests and 21 integration tests, 0 failed, 0 warnings. 32 of the lib tests are this stream's: `router::tests::diff_pair` 13, `router::tests::meander` 11, `router::tests::tuning_path` 8.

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

## Waiting for router-placers

Each item names what it needs from `router-placers` (`pns_router`, `pns_line_placer`, `pns_shove`, `pns_walkaround`, `PLACEMENT_ALGO`).

- `MEANDER_PLACER_BASE` constructor, `Clearance`, `SpacingStep`, `lineLength`, `lineDelay`: `PLACEMENT_ALGO` (the base), `ROUTER` (`Router()->GetRuleResolver()`, `Router()->GetInterface()->CalculateRoutedPathLength` and `CalculateRoutedPathDelay`), and the placer's `Traces()` and `CurrentLayer()`. `SpacingStep` also needs `m_currentWidth`, which the placer sets in `Start`.
- `MEANDER_PLACER` (all of `pns_meander_placer.cpp`: `Start`, `Move`, `doMove`, `FixRoute`, `AbortPlacement`, `CommitPlacement`, `CheckFit`, `Traces`, `TunedPath`, `TuningStatus`, `calculateTimeDomainTargets`, `origPathLength`, `origPathDelay`): `PLACEMENT_ALGO`, `ROUTER` (`GetWorld`, `CommitRouting`, `GetInterface`), `NODE::Branch`. `CheckFit` is already the test mock's `check_fit`.
- `MEANDER_SKEW_PLACER` (all of `pns_meander_skew_placer.cpp`): `MEANDER_PLACER`, and `ROUTER` for the coupled-net lookup.
- `DP_MEANDER_PLACER` (all of `pns_dp_meander_placer.cpp`): `PLACEMENT_ALGO`, `ROUTER`, `NODE::Branch`; it calls the ported `assemble_diff_pair`, `assemble_tuning_path`, `MeanderedLine` and `tune_line_length`.
- `DIFF_PAIR_PLACER` (all of `pns_diff_pair_placer.cpp`): `PLACEMENT_ALGO`, `ROUTER`, `SHOVE` (`rhShoveOnly`), `WALKAROUND` (`attemptWalk`, `tryWalkDp`), `SIZES_SETTINGS` from the router, and `LINE_PLACER` helpers. It calls the ported `DpGateways`, `DiffPair` and `optimize_diff_pair`.
- `test_pns_diff_pair_tuning_width.cpp` `DiffPairThroughViaSpansFullStack`: `ROUTER::StartRouting`, `Move`, `ToggleViaPlacement`, and `DIFF_PAIR_PLACER`.

## Remaining (not router-placers)

- The board adapter that fills `LengthPad`, `LengthVia`, `LengthBoard` and `TuningBoardItems` from `pcb::Board` waits for the board streams that port `PAD::GetEffectivePolygon` and `PCB_VIA::GetEffectiveShape`. The two QA tests then run on their real fixture boards.
- `OPTIMIZER::Optimize( DIFF_PAIR* )` has no scenario test: no KiCad QA test reaches it and the brief lists none.
- The board adapter that fills `LengthPad`, `LengthVia`, `LengthBoard` and `TuningBoardItems` from `pcb::Board` waits for the board streams that port `PAD::GetEffectivePolygon` and `PCB_VIA::GetEffectiveShape`.
- `BuildDefaultStackupList` is ported only for copper and dielectric items, which is all that `GetLayerDistance` reads.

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
