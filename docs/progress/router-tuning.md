# router-tuning stream

Branch `t3/router-diff-pair-tuning`. Owns the diff-pair and tuning files in `crates/engine/src/router/`, `crates/engine/src/pcb/length_delay/`, and this file.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-router-tuning TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp cargo test -p kelvin-engine -j 4`.

## Status

Part 1 source is complete and passes `cargo check`. The gate tests are written; the first test run is next.

## Done

- `router/pns_diff_pair.rs`: `RangedNum`, `DpGateway`, `DpPrimitivePair`, `DpGateways` (every builder), `DiffPair`, `common_parallel_projection`.
- `router/pns_meander.rs`: `MeanderType`, `MeanderStyle`, `MeanderSide`, `MeanderSettings`, `MeanderShape`, `MeanderedLine`.
- `router/pns_meander_placer_base.rs`: trait `MeanderPlacerBase` (the virtuals that `pns_meander` calls), `TuningStatus`, `find_amplitude_binary_search`, `find_amplitude_for_length`, `tune_line_length`, `get_snapped_start_point`.
- `router/pns_topology_dp.rs`: `Topology::assemble_diff_pair`, `Topology::assemble_tuning_path`, `walkTuningPath`, `findLinesFromVia`; `TuningBoardItems` (the board pads and vias that the C++ reads through `ITEM::Parent()`).
- `router/pns_optimizer_dp.rs`: `Optimizer::optimize_diff_pair`, `mergeDpSegments`, `mergeDpStep`, `find_coupled_vertices`, `verify_dp_bypass`, `coupled_bypass`, `check_dp_colliding`.
- `pcb/length_delay/`: `length_delay_calculation.rs` (`LengthDelayCalculation`, `LengthDelayStats`, `PathOptimisations`, `LengthBoard`, `stackup_height`, `get_layer_distance`, the optimise and merge passes), `length_delay_calculation_item.rs` (`LengthDelayCalculationItem`, `LengthPad`, `LengthVia`), `tuning_profiles.rs`, `tuning_profile_parameters_user_defined.rs`.
- `libeval/drc_rule.rs`: `MinOptMax` made generic over `i32` and `i64` (trait `MinOptMaxValue`), because `MEANDER_SETTINGS` holds `MINOPTMAX<long long>`. Existing `MinOptMax<i32>` users are unchanged.
- Shared-file edits: `pcb/track.rs` makes `is_copper_layer_lower_than` public; `router/pns_optimizer.rs` adds the getter `Optimizer::world()`.
- Tests (written, not yet run): `router/tests/diff_pair.rs`, `router/tests/meander.rs`, `router/tests/tuning_path.rs`.

## Remaining

- Run the tests, fix failures and warnings, record the numbers here.
- Part 2: the placers, after `router-placers` merges into `dev`.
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
