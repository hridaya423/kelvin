# router-tuning stream

Branch `t3/router-diff-pair-tuning`. Owns the diff-pair and tuning files in `crates/engine/src/router/`, `crates/engine/src/pcb/length_delay/`, and this file.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-router-tuning TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp cargo test -p kelvin-engine -j 4`.

## Status

Part 1 in progress. `cargo check -p kelvin-engine` was clean after the meander commit.

## Done (builds, no tests yet)

- `router/pns_diff_pair.rs`: `RangedNum`, `DpGateway`, `DpPrimitivePair`, `DpGateways` (every builder), `DiffPair`, `common_parallel_projection`.
- `router/pns_meander.rs`: `MeanderType`, `MeanderStyle`, `MeanderSide`, `MeanderSettings`, `MeanderShape`, `MeanderedLine`.
- `router/pns_meander_placer_base.rs`: trait `MeanderPlacerBase` (the virtuals that `pns_meander` calls), `TuningStatus`, `find_amplitude_binary_search`, `find_amplitude_for_length`, `tune_line_length`, `get_snapped_start_point`.
- `libeval/drc_rule.rs`: `MinOptMax` made generic over `i32` and `i64` (trait `MinOptMaxValue`), because `MEANDER_SETTINGS` holds `MINOPTMAX<long long>`. Existing `MinOptMax<i32>` users are unchanged.

## In progress

- `pcb/length_delay/`: design decided, not written. `pcb::Pad` has no `GetEffectivePolygon` and `pcb::Via` no `GetEffectiveShape` (other board streams port them), so the calculation reads plain records: `LengthPad` (position, effective polygon per layer, flashed layers, layer set, attribute, footprint layer, pad-to-die length and delay) and `LengthVia` (position, layer, padstack start and end, always-flashed circle per layer, unique-layer widths, first connected pad). The board adapter fills them later.

## Remaining

- Part 1: `pcb/length_delay`, `pns_topology_dp` (`AssembleDiffPair`, `AssembleTuningPath`, `walkTuningPath`, `findLinesFromVia`), `pns_optimizer_dp`, all tests.
- Part 2: the placers, after `router-placers` merges into `dev`.

## Decisions

- `DiffPair` is a plain struct with `base: ItemBase` and `links`, not a variant of `Item`: nothing stores a diff pair in a node.
- `DpPrimitivePair` owns clones (`Item::clone_item`), as the C++ clones. `assign` keeps the C++ `operator=` quirk: a null primitive in the source keeps the old one.
- `MeanderShape` and `MeanderedLine` hold no placer pointer. Methods that read settings, clearance, or `CheckFit` take `&dyn MeanderPlacerBase`; `MeanderSegment` takes `&mut` (it flips the initial side). `CheckFit` receives the meandered line under construction, which the C++ placers read as `m_result`.

## Kept KiCad bugs

- `DP_GATEWAYS::BuildGeneric` tests `st_p[i].Collinear( st_p[j] )` instead of `st_n[j]`.
- `FilterByOrientation` removes the gateways whose angle matches the mask.
- `buildDpContinuation` checks only one diagonal (`delta.x - delta.y`).
- `DIFF_PAIR` copy drops links, parent, and net of the item base.
- `MEANDER_SHAPE::MinAmplitude` chamfer correction is `width * tan( 1 - tan( 22.5 deg ) )`.
- `MakeArc` sets the type to `MT_CORNER`, not `MT_ARC`.
- `findAmplitudeForLength` resizes to `minAmp`, not to the initial guess, before it tests the guess.
