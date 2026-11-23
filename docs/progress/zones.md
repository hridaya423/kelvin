# Stream zones

Branch: `t3/implement-zone-fill`. Build dir: `CARGO_TARGET_DIR=C:/kelvin-build/target-zones` (the orchestrator's order of 2026-11-17 19:08 replaces `D:/kelvin/target-connectivity`; gate binaries run from there too). Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask` (xtask pulls in `kelvin-cli`).

Brief: `docs/briefs/zones.md`.

## Oracle

`cargo xtask zones-oracle [filter]` (`xtask/src/zones.rs`) runs `kicad-cli pcb drc --refill-zones --save-board --format json --severity-all` on a private copy of each corpus board that holds a `(zone`, smallest first (159 boards, 273 MB). Under `D:/kelvin/oracle/zones/<path>`: the saved copy is the oracle board, `<board>.json` the DRC report, `<board>.time` the wall time; `<board>.fail` records a failure. A board with a `.time` or `.fail` file is skipped on the next run. The run log is `D:/kelvin/oracle/zones-oracle.log`. Run the release binary with `KELVIN_REF`, `KELVIN_ORACLE` and `KICAD_CLI` set as `.cargo/config.toml` sets them.

`cargo xtask zones-compare [filter]` fills each board that has an oracle with the port (`fill_board_zones`, with the project files next to the corpus board) and compares every zone's fill per layer: equal outlines, else the area of the symmetric difference and the largest distance from a vertex that one side lacks to the other side. It also compares the island lists and `is_filled`, and prints the fill time against KiCad's.

## Public API

- `kelvin_engine::pcb::zone_fill::fill_all_zones(&mut Board, &FillRules) -> FillReport`: `ZONE_FILLER_TOOL::FillAllZones`: `update_teardrops`, then `fill` of every board zone.
- `kelvin_engine::pcb::teardrop::update_teardrops(&mut Board, &FillRules)`: `TEARDROP_MANAGER::UpdateTeardrops( commit, nullptr, nullptr, true )`. Removes every teardrop zone and builds them again at the end of `board.zones`, with KiCad's uuids (`KIID::Combine` of track and anchor, `Increment` per slot) and priorities.
- `fill(&mut Board, &FillRules, zones: &[u32])`: `ZONE_FILLER::Fill` on board zones by index.
- `fill_board_zones(&mut Board, path)`: the rules read next to the board file (`.kicad_pro`, `.kicad_dru`, `.kicad_prl`).
- `FillRules { design, net_settings, project, rules_path, prototype_zone_fill }`, `FillReport { refill_converged, unported_knockouts }`, `higher_priority`, `MAX_REFILL_ITERATIONS`.
- `kelvin pcb drc --refill-zones [--save-board]`: `DrcBoard::refill_zones` before the connectivity rebuild; the board is written after the report ("Saved board").
- Core command `zone.fill` (`crates/engine/src/core/commands.rs`): fills a copy of the board and stages every zone, via and footprint that changed.

## State

- 2026-11-17: reading done (`zone_filler.cpp` all, `zone.cpp` BuildSmoothedPoly and friends, `zone_filler_tool.cpp::FillAllZones`, `pcbnew_jobs_handler.cpp::JobExportDrc`).
- `pcb/zone_fill/` compiles: `mod.rs` (Fill, flashing passes, island removal, iterative refill), `zone_geom.rs` (HigherPriority, GetInteractingZones, BuildSmoothedPoly), `items.rs` (addKnockout, CanFlashLayer), `copper.rs` (fillCopperZone and its helpers, fillNonCopperZone), `spokes.rs` (buildThermalSpokes with custom spoke templates), `connect.rs` (VERTEX_CONNECTOR, connect_nearby_polys), `hatch.rs` (thermal rings, hatch holes, refillZoneFromCache), `tests.rs` (ports of `test_zone_filler.cpp`). `geom/vertex_set.rs` gained KiCad's user data, chained lists and `isEar( aMatchUserData )`.
- Oracle: 132 of 158 boards done (1411 s of KiCad time); the 26 largest remain (resume: `zones-oracle` skips boards with a `.time`).
- `zones-compare` matches zones by uuid, because KiCad's writer saves zones sorted, and compares island marks with `ZONE::IsIsland` (every outline of a zone without a net is an island).
- Fixes found by the compare, outside `zone_fill/`: `board_outline.rs`/`board_bbox.rs` infer the outline of a board without Edge.Cuts from the footprint boxes too (`board_polygon_outlines_inferred`; the island removal outside the board used an empty outline and deleted every fill); `pcb/net_settings.rs` reads a netclass assignment written as one string, as nlohmann iterates a JSON string once (`issue23339_zone_layer_rules`, a schema 4 file).
- Teardrops (2026-11-17, evening): `pcb/teardrop/` ports `teardrop.cpp` (`mod.rs`) and `teardrop_utils.cpp` (`utils.rs`, `polygon.rs`). Outside the stream's paths, small additions: `Kiid::combine`/`increment`, `Pad::hit_test_on_layer`, `BoardDesignSettings::teardrop_track` (read from `teardrop_options` and `teardrop_parameters`), `ExprBoard::into_caches`/`with_caches` (the rule view follows the board as teardrop zones are appended, without rebuilding courtyards). `zones-compare` pairs teardrop zones by their sorted place (KiCad saves them without a uuid) and compares outlines and priorities too. `zone.fill` removes the old teardrop zones and adds the new ones by uuid.
- Knockouts, lane `board` (2026-11-18): `add_graphic_knockout` takes the layer and builds text boxes (`PCB_TEXTBOX::TransformShapeToPolygon`: the box filled, its border as ovals), tables (each cell's box, grown by half the widest stroke the table draws), targets (two lines and a circle as graphic shapes, the lines at 45 degrees for an X) and barcodes (`GetBoundingHull`, as `addKnockout` calls it). The `unported_knockouts` count of 0 on the 132 boards was hollow: `ExprBoard::bounding_box` gave tables, targets and barcodes an empty box, so the filler's bounding-box test skipped them. `pcb/drc/geometry.rs` now gives them `PCB_TABLE::GetBoundingBox`, `PCB_TARGET::GetBoundingBox` and the barcode's box (`table_bbox`, `target_bbox` in `pcb/item_bbox.rs`); that file is lane `checks`' (reported). The corpus has boards with zones and text boxes (3), tables (1), targets (7), barcodes (1), dimensions (29), so `zones-compare` reaches the new code.
- Surprise for the orchestrator: `project/project_file.rs:394` reads `netclass_assignments` with the same array-only rule, so a schema 4 project with string assignments loses them on the schematic side too. Not in this stream's paths; not changed.

## Gate numbers

Slice 1, on the head after the `dev-next` merge of 2026-11-17 (release build in `C:/kelvin-build/target-zones`):

- `zones-compare` (all boards with an oracle): boards 121 equal, 11 different, 26 without oracle; zones 384 equal, 260 different; fill 129.7 s against KiCad's 1411.4 s (KiCad's time includes its start-up per board). No board reported an unported knockout.
- All 11 different boards hold teardrops: the port does not yet run `UpdateTeardrops`, so KiCad's regenerated teardrop zones (new uuids from `teardropUuid`) are missing: `issue24649`, `two_segment_teardrop`, `large_circle_teardrop`, `teardrop_spike`, `issue18142`, `teardrop_issue_JPC2`, `issue17967`, `teardrop_qfn_thermal_pad_zone`, `issue25580`, `demos/complex_hierarchy`, `issue14549`.
- `cargo test --release -j 4 -p kelvin-engine -p xtask`: 777 engine tests and 23 others pass, 0 fail.
- `pcb-roundtrip demos`: identical 310 (1 up to heap-address order), re-save only 1, rejected 0, different 3 (jetson-agx-thor-baseboard, RoyalBlue54L-Feather, tinytapeout-demo, at polygon points). `pcb-roundtrip qa/data/pcbnew`: identical 242 (2 up to heap-address order), re-save only 41, rejected 1, different 2. Both are no worse than the numbers in `engine-core.md` (309/1/0/4 and 239/40/1/6).

Lane `board`, 2026-11-18, head `e5788e1` plus the lifetime fix (release build in `C:/kelvin-build/target-board`), after the knockouts of text boxes, tables, targets and barcodes and the teardrop work on `dev-next`:

- `zones-compare` (all boards with an oracle): boards 143 equal, 4 different, 12 without oracle; zones 2,062 equal, 38 different; fill 82.8 s against KiCad's 5,319.4 s. Unported knockouts (dimensions): 0 on every board.
- The boards whose zones meet the new knockout kinds fill equal: `api_kitchen_sink` (2 barcodes, 2 text boxes), `issue21739/topology_mismatch` and `keepout_no_clearance` (a text box each), `issue7567` (a target).
- The 4 different boards: `teardrop_qfn_thermal_pad_zone` (22 zones on both sides, 21 paired: one zone without a partner; teardrops 21 and 21), `issue11814` (13 of 571 zones, one fill layer with xor 0.054539 mm2 and a vertex 55,007 nm away), `issue14559` (2 of 449 zones, xor 0.000101 mm2, 1 nm), `demos/openair-max/One-Air-Max` (1 of 37 zones, xor 0 mm2, 0 nm: the same area written another way). Not yet studied.

## Remaining

1. The 4 boards that `zones-compare` finds different at the merge `fd9ba41c` (2026-11-21: boards 155 equal, 4 different, 0 without oracle; zones 6,764 equal, 5 different): `issue14559` (2 zones, 1 nm), `One-Air-Max` (1 zone, the same area written another way) and the two `vme-wren` boards (1 zone each, 2 nm, xor 0.000001 mm2). `teardrop_qfn_thermal_pad_zone` and `issue11814` are equal now (a teardrop zone made in the running update has no triangulated fill, so `insideArea()` of a rule does not find it: `ExprBoard::untriangulated_teardrops`). Teardrops themselves are ported (State).
2. Done 2026-11-21: the 12 boards without oracle are refilled by `zones-oracle`, one at a time (4 s to 485 s each; the old `.fail` marks were not a limit of 30 minutes). The 64 minute wall time of the full `zones-compare` in the debug build is the gate time.
3. The knockout of dimensions: their lines and arrows (`updateGeometry`) are built only in `crates/render/src/pcb/paint/dimension.rs`, which the engine cannot import, and `ExprBoard::bounding_box` gives them an empty box, so the bounding-box test skips most of them before `FillReport::unported_knockouts` can count them. Needs the geometry in the engine (reported).
4. Byte comparison of the saved boards, the connectivity check after refill, `kelvin pcb drc --refill-zones` output against kicad-cli, the rest of `test_zone_filler.cpp` (1 of 60 cases ported), timing on jetson-agx-thor-baseboard and vme-wren.
5. `zone_settings.cpp`, `zone_utils.cpp`, and the parity rows of `docs/parity/14-unassigned.md` for stream `zones`.

### 1 nm investigation, 2026-11-21 (head `20f46199`, no fix)

Reproduction: `D:/kelvin/repro/z14559-min` holds a 4-zone reduction of `issue14559` (`ref/` and `orc/` are the `KELVIN_REF` and `KELVIN_ORACLE` roots; the board is `m2`). `zc.sh m2` runs `cargo xtask zones-compare m2` in the loop of one second per zone. The vertex that differs is near (76.0307, 105.7504) on In2.Cu.

Rejected, with evidence:
- `SimplifyPaths` after the offset: KiCad's `inflate2` with `aSimplify` calls `Clipper2Lib::SimplifyPaths` and discards the result, so it does nothing. Kelvin's `execute_offset` correctly omits it. Adding it made 436 of 449 zones differ.
- Fused multiply-add in `get_line_intersect_pt` and in the offset arithmetic: no change in the output.
- Negative `gap` guard in the deflate step: no change.
- `get_line_intersect_pt` (`geom/clipper/core.rs`) equals `GetLineIntersectPt` of the KiCad 10.0.8 `clipper.core.h` (the non-high-precision branch: `CLIPPER2_HI_PRECISION` is defined nowhere in `thirdparty/clipper2`), line by line; `offset.rs` has the same `Hypot` (`sqrt(x*x + y*y)`), `sin`, `cos` and `atan2` as `clipper.offset.cpp`.
- The oracle build has no contracted multiply-add: a byte scan of `D:/KiCad/bin/kicommon.dll` (9.7 MB) for VEX FMA3 opcodes finds 0, `kicad-cli.exe` 1, `_pcbnew.dll` (31 MB) 13, which is the noise level of a byte pattern in data (`libcrypto` has the same order; Kelvin's own FMA test of 2026-11-21 changed nothing). The build is MSVC (`wxmsw333u_core_vc_x64_custom.dll`), x64 SSE2 doubles, as Rust's `f64` on this machine.
- `zones-compare` lists the 5 zones by name since 2026-11-21 14:34 (`OPEN_ZONES` in `xtask/src/zones.rs`: uuid and board; a listed zone counts as open only if the difference is in the fill vertices, at most 2 nm from the other polygon; a listed zone that becomes equal is reported). The row is `Zone filler: the 5 zones whose fill differs from KiCad by 1 or 2 nm` in 13-core.md, size M.

The step left: the intersect with `preDeflate` of two near-parallel edges after the offset round trip in `post_knockout_min_width_prune`, or a 1 to 2 nm difference inside the deflate and inflate chain. Next test: log the polygon before and after each step of that function for the reduced board on both sides (KiCad needs a build with logging, so no oracle for the middle steps exists; compare only the end result).

### Cases of `test_zone_filler.cpp` (2026-11-21, 53 of 53 ported)

All 53 cases are ported and pass (`pcb/drc/tests_zone_filler.rs`: 66 tests, and one in `pcb/zone_fill/tests.rs`). Boards that the C++ builds in code are written as `.kicad_pcb` text in the test (`text_board`) and loaded through `DrcBoard::load`; `ZoneFillDependencyKnockoutMargin` needs a `.kicad_pro` copy with the default net class clearance 2 mm. Where the C++ test checks a thread race (`RegressionSameNetZoneFillScheduler`, `ZoneFillDependencyKnockoutMargin`), Kelvin fills on one thread, so the port checks the result instead: 4 passes with equal copper area, and the knocked-out gap above the threshold (measured: fill of zone A starts 2.5 um behind its outline, gap 2.0055 mm against the threshold 2.00425 mm).
The one-shot fill (`m_ZoneFillIterativeRefill` off) is ported: `FillRules::iterative_refill` (true for every caller; the tests set it through `fill_zones_with` in `pcb/drc/tests.rs`). The six branches of `fillCopperZone` and `Fill` follow the flag: the zone clearances go into `build_copper_item_clearances` (the `aIncludeZoneClearances` branch, with the rule area outlines and the different-net clearances), the keepout holes, the spoke-test zone clearances, the pre-knockout cache with the same-net apron, the pre-hatch solid cache, and the seeding and refill loop (`Refill::run` returns at once). The four cases with a mode loop (`RegressionZoneClearanceWithIterativeRefill`, `RegressionDiffNetOverlappingZones`, `RegressionKeepoutBoundaryMissingFill`, `RegressionHatchedZonePriorityRefill`) run both modes, and `SameNetBorderIdenticalAcrossFillModes` compares them on `issue23790` (4 zones checked, border band difference under 0.01 mm^2).
The port found one divergence in the iterative path: `buildDifferentNetZoneClearances` skips a zone pair whose clearance rule gives a negative value (`if( gap < 0 ) return;`), and Kelvin did not. It does now.

## Decisions

- KiCad fills on a thread pool by a dependency DAG; the port fills in `HigherPriority` order on one thread. A fill reads only the fills of its higher-priority dependencies, so the result is the same.
- `ADVANCED_CFG` values are constants: `m_ExtraClearance` 0.0005 mm, `m_ZoneFillIterativeRefill` on (the off path is ported and set only by the tests), `m_TriangulateSimplificationLevel` 50, `m_DebugZoneFiller` off.
- `BOARD_DESIGN_SETTINGS::m_ZoneLayerProperties` is never filled in KiCad, so the hatch offset comes from the zone's own layer properties only.
- The no-progress-reporter path of the CLI: `Fill` reports nothing. The non-convergence warning goes to the reporter as `wxLogWarning` text.

## KiCad behaviour kept

- `SetIsIsland` marks keep the indices they had before later deletions in the same pass; `SetFilledPolysList` does not clear the island marks; the outside-board island deletion does not renumber them.
- `TRACK_KNOCKOUT_KEY` ignores an arc's middle point, so an arc and a segment with the same ends and width deduplicate.
- `computeChordThroughShape` projects with `( hit.p - extStart ).Dot( dir )`, which converts the unit vector `dir` to `VECTOR2I` (toward zero): only an axis-parallel track gets real projections; for any other track the chord test keeps the teardrop. The port does the same (`dir_as_int`).
- `SHAPE_POLY_SET::Append` drops a point equal to the one before it, so a teardrop outline loses repeated corners.

## Known gaps

- `ExprBoard::effective_shape` gives `SHAPE_NULL` for text, so copper text does not stop a teardrop in `collidesWithOtherNets` (KiCad indexes the text shape).
- A teardrop mask whose expanded outline splits into several polygons keeps only the first polygon in `Zone::outline` (KiCad's writer saves only the first; the in-memory fill of KiCad uses all).
- `BOARD_COMMIT::Push` updates stale teardrops after every edit (`RemoveTeardrops` and `UpdateTeardrops` with dirty lists); the port has only the full rebuild.

## Lane checks, 2026-11-20 (engine side of zones since the order of 20:20)

- New commands in `core/pcb_zone_tools.rs` (lane board: these are the engine side of the zone context menu): `zone.merge` (`mergeZones`, `ZoneMerge`, `BOARD::TestZoneIntersection`), `zone.duplicate` (`ZoneDuplicate`; the dialog's layers, name and net are arguments), `zone.move_priority` (`ZonePriorityMoveToTop`, `Raise`, `Lower`, `MoveToBottom` with `getOverlappingZones`, `buildPriorityMap`, `findCascadeZones`), `zone.unfill` (`ZoneUnfill` and `ZoneUnfillAll`), `zone.fill_selected` (`ZoneFill`). Five tests pass. `merge_filled` in `core/commands.rs` leaves the teardrops alone when the filler did not change them.
- Not stored: `SetNeedRefill`. `zone.move_priority` lists the zones whose fill is stale (`needs_refill`); the caller decides when to fill again (KiCad's `BOARD_COMMIT::Push` marks stale zones dirty and the zone filler tool refills them later).
- `zones-compare` prints the vertices that only one side has (`xtask/src/zones.rs`). On `issue14559`: zone 383 In2.Cu differs by 1 nm on points with y = 105,750,000 (Kelvin x 76,020,217 and 76,030,681; KiCad 76,020,218 and 76,030,682); zone 373 has 241 vertices only in Kelvin and 87 only in KiCad with a largest distance of 1 nm. A rounding difference in an arc or offset step; not yet traced.


2026-11-23 18:25 (lane board): the 5 zones are equal. Cause: `knockout_thermal_reliefs` called `cache_triangulation` on the fill under construction (KiCad triangulates only after the fill and refill waves); the stored hash stayed valid and stale, so the iterative refill ran waves that KiCad does not run. Cure: the call is gone, and `remove_islands` updates the triangulation data and its hash as KiCad does. `zones-compare` on the whole corpus (rule 36 copy, 3,453 s): boards 159 equal, zones 6,769 equal, 0 open. `OPEN_ZONES` is empty.
