# Stream drc-clearance

Branch: `t3/drc-clearance-providers`. Build dir: `CARGO_TARGET_DIR=C:/kelvin-build/target-drc-clearance` (orchestrator, 2026-11-17 19:09). Commit before every build. Set `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`. Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask`; the gate runs through `kelvin-cli`, so `drc-compare` builds it too.

Brief: `docs/briefs/drc.md`, part 2.

## Oracle targets

Counts over the 301 oracle JSONs in `D:/kelvin/oracle/drc/` (violations, boards):

| Type | Count | Boards | Provider |
| --- | --- | --- | --- |
| clearance | 4282 | 44 | copper_clearance, physical_clearance |
| hole_clearance | 917 | 15 | copper_clearance, physical_clearance |
| shorting_items | 399 | 10 | copper_clearance, footprint_checks |
| tracks_crossing | 0 | 0 | copper_clearance |
| zones_intersect | 40 | 6 | copper_clearance |
| copper_edge_clearance | 265 | 25 | edge_clearance |
| silk_edge_clearance | 629 | 33 | edge_clearance |
| hole_to_hole | 202 | 4 | hole_to_hole |
| holes_co_located | 218 | 8 | hole_to_hole |
| courtyards_overlap | 188 | 17 | courtyard_clearance |
| malformed_courtyard | 23 | 2 | courtyard_clearance |
| missing_courtyard | 0 | 0 | courtyard_clearance |
| npth_inside_courtyard | 7 | 3 | courtyard_clearance |
| pth_inside_courtyard | 88 | 4 | courtyard_clearance |
| silk_overlap | 1431 | 29 | silk_clearance |
| silk_over_copper | 835 | 31 | silk_clearance, solder_mask |
| solder_mask_bridge | 703 | 21 | solder_mask |
| starved_thermal | 64 | 17 | zone_connections |

`clearance` and `hole_clearance` enter the gate only when both copper_clearance and physical_clearance are ported (`registry::ported_codes`), so the first slice is those two providers.

## State

Gate of 2026-11-18 on the checks lane, head `2db36af4`: `drc-compare` (release, all 66 ported types) **301 boards equal, 0 different**, 6 without an oracle, 0 errors; 24,029 markers on each side. Rules that the gate applies: 371 unconnected-item markers paired as co-located ties, 12 threaded types at their error limit compared by count, 2 markers paired with another stored kicad-cli run (`D:/kelvin/oracle/drc-runs`, see drc-misc.md). Output: `D:/kelvin/tmp/drc-gate-2db36af4.txt`.

| Provider | File | Types (ours = KiCad) |
| --- | --- | --- |
| copper_clearance | `copper_clearance.rs` | clearance 4282, hole_clearance 917 (with physical_clearance), shorting_items 399, tracks_crossing 0, zones_intersect 40 |
| physical_clearance | `physical_clearance.rs` | in clearance and hole_clearance above |
| edge_clearance | `edge_clearance.rs` | copper_edge_clearance 265, silk_edge_clearance 629 |
| hole_to_hole | `hole_to_hole.rs` | hole_to_hole 202, holes_co_located 218 |
| courtyard_clearance | `courtyard_clearance.rs` | courtyards_overlap 188, malformed_courtyard 23, missing_courtyard 0, npth_inside_courtyard 7, pth_inside_courtyard 88 |
| silk_clearance | `silk_clearance.rs` | silk_overlap 1431, silk_over_copper 835 (with solder_mask) |
| solder_mask | `solder_mask.rs` | solder_mask_bridge 703 |
| zone_connections | `zone_connections.rs` | starved_thermal 64 |

Time on `demos/jetson-agx-thor-baseboard` (release, 2026-11-19, `KELVIN_DRC_TRACE=1`, one thread): `copper_clearance` 8.16 s (`test_track_clearances` 7.35 s, `test_pad_clearances` 0.63 s, `test_zones_to_zones` 0.15 s), the whole engine run 30.46 s; the board is equal to the oracle. KiCad has no time per provider: kicad-cli on a private copy takes 50.7 s for the whole run with its thread pool (32 hardware threads) and 125.4 s with `MaximumThreads=1` (`D:/kelvin/tmp/kcfg1`); both runs give the same 578 markers, 357 of them clearance. The kicad-cli times include the process start and the library load.

Gate command (release; one run lasts about 30 minutes):

```
KICAD_CLI=D:/KiCad/bin/kicad-cli.exe TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp CARGO_TARGET_DIR=C:/kelvin-build/target-drc-clearance cargo run -j 4 --release -q -p xtask -- drc-compare --types <types>
```

## Step 0 of the checks lane (2026-11-18)

The branch ended with the commit "WIP: uncommitted work at the stop of 2026-11-17". It held `drc/tests_clearance.rs` (9 ports of KiCad tests for the providers of this part: copper graphics, physical clearance not inflated by conditional rules, arc-arc edge clearance, issue23469, issue24355, starved thermal, solder mask bridging, NPTH mask bridge, multi netclasses), `pub(super)` on the helpers of `drc/tests.rs`, and the state rows above. Kept as written: it built, and the 9 tests pass on the lane base.

## KiCad tests ported (lane round 1)

`drc/tests_clearance.rs`: copper graphics, physical clearance not inflated by conditional rules, arc-arc edge clearance, issue23469, issue24355, starved thermal, solder mask bridging, NPTH mask bridge, multi netclasses, `DRCIssue24211BothCustomRulesFire`, issue24264 (rule severity `exclusion` marks the marker excluded in both report formats), custom rule severities. `drc/tests.rs`: `DRCFalseNegativeRegressions` (23 boards), `DRCZoneFalsePositiveRegressions`, `DRCTeardropOverCopperField`, `DRCHoleToHoleReportsRuleValue`. Each refills the zones where KiCad's test does (`DrcBoard::refill_zones`). All pass.

Fixes that these tests found:

- `report.rs`: a marker whose violated rule has severity `exclusion` is reported as excluded, with its comment key (`MARKER_BASE::IsTreatedAsExcluded`). Before, only user exclusions were.
- `board_bbox.rs` `arc_bbox`: the four quadrant points add the radius in wrapping `i32`, as KiCad's `int` does; the port computed all four points eagerly and a near-straight arc overflowed in the debug build.

## Remaining

- `drc_interactive_courtyard_clearance`: not started; no gate reaches it.
- Effective shapes of text boxes, tables and dimensions: still `SHAPE_NULL`.
- `solder_mask`: `GetSolderMaskExpansion` with custom `solder_mask_expansion` rules is evaluated for the clearance terms, but track effective shapes on mask layers still use the expansion without rules.
- `test_drc_courtyard_invalid.cpp` and `test_drc_courtyard_overlap.cpp` (boards built in code) are ported as the fixture `courtyard-cases` (`boards/courtyard-cases.kicad_pcb`, 11 cases, one footprint group per case, rectangles with and without a corner radius, both sides, an unclosed, a disjoint and a missing courtyard): `drc-rules` equal against `kicad-cli`: courtyards_overlap 2/2, malformed_courtyard 3/3, missing_courtyard 1/1 (the first oracle marker of this type). The other KiCad tests of this part are ported: `test_footprint_courtyard_chaining.cpp` (`footprint_courtyard.rs`, `courtyard_closes_from_every_seed_shape`, `courtyard_closes_in_arbitrary_shape_order`; the shuffle is a fixed-seed LCG, not `std::mt19937`), `test_footprint_courtyard_index.cpp` (`tests_clearance.rs`, `courtyard_index_matches_a_brute_force_scan`), `test_drc_silk_rule_area_issue24177.cpp` (fixture `silk-rule-area`, equal against `kicad-cli`: no silk or mask marker; `invalid_outline` 1/1 and `track_dangling` 1/1), and the solder mask tests (earlier rounds, `tests_clearance.rs`). Not ported: the timing test `SolderMaskExpansionPerformance`. `test_drc_violation_layers_issue24941.cpp` tests `DRC_ITEM::GetViolationLayers`, which only the DRC dialog calls: it belongs to ui-checks.

## Shared code touched

- `pcb/text_polygons.rs`: `effective_text_shape` (`EDA_TEXT::GetEffectiveTextShape`) and `text_effective_shape` (`PCB_TEXT::GetEffectiveShape`). `PCB_TEXT::TransformTextToPolySet` is the zones stream's `text_to_poly_set` (it writes into a buffer and takes the knockout flag); this stream's own copy was dropped in the lane merge of 2026-11-18, and the solder mask provider calls the shared one.
- `pcb/drc/item_props.rs`: `has_hole`.
- `properties/acc_board.rs`: the zone arm of the shared `Layer` getter follows `ZONE::GetLayer` (the layer of a one-layer zone, else `UNDEFINED_LAYER`). Without it, the jetson rule `(A.Layer == B.Layer)` never matched (357 missing clearance markers). On `dev` the zone `Layer` accessor had come from the board item one with `first_layer()` and a setter; the lane merge kept that accessor and its setter and corrected the getter.
- `pcb/drc/cache.rs`: `DrcCaches::zone_bbox`, the zone boxes computed once (`BOARD::m_ZoneBBoxCache`).
- `xtask/src/drc.rs`: a type that KiCad reports from its thread pool (copper clearance, solder mask, zone connections) and that both reports hold at its error limit is compared by count: KiCad's thread order chose which markers fill the limit. The summary line counts these types. `qa/data/pcbnew/vme-wren` is such a board (499 clearance, 199 hole clearance).
- `xtask/src/drc.rs`: a report that is not JSON is an error line, not a panic; each process writes its own report file (`report-<pid>.json`). The drc-misc stream's gate and this one wrote the same `report.json` before.
- `pcb/drc/geometry.rs`: `ExprBoard::effective_shape` gives the text shape for texts and fields (it gave `SHAPE_NULL`). Text boxes, tables and dimensions give their ported shapes since round 10 (see "Round 10").

## Decisions

- Outline-font glyphs: the text's compound shape holds a `SHAPE_SIMPLE` per triangle of each glyph, as `GetEffectiveTextShape( true )` does. The DRC R-tree indexes each subshape, so the triangles shape the tree and its visit order: with a polygon per glyph, `demos/tiny_tapeout` (two multi-line FreeMono texts on F.Silkscreen) filled the silk overlap limit of 199 with two other markers. A glyph that the font draws again reuses its first triangulation in KiCad (`GLYPH_DATA::m_TriangulationData`); the port triangulates each copy. The glyphs of a stored render cache are triangulated one by one on both sides.
- Teardrop-to-teardrop pairs: KiCad tests a pair once by heap address order; the port uses the order of `m_DRCCopperZones`. No oracle marker names two teardrops.
- Marker paths (`reportTwoPointGeometry`, `reportTwoShapeGeometry`, `reportTwoItemGeometry`) are not written to the report; the port reports at the marker position and does not compute the shapes for the path.
- Solder mask: KiCad assigns an aperture its first net from thread order; the port visits the items in board order. The deferred report pass lists every item of the aperture, so the reported set depends little on that order.
- Solder mask: the full mask polygon is built only when the minimum web width is positive, the only case that reads it.
- Zone connections: `GetConnectedItems( pad, EXCLUDE_ZONES )` is a walk over the built connectivity (same net, no zones); the connectivity API's version needs a mutable board.
- Zone-to-zone clearance: KiCad scans every segment pair of two fills on its thread pool and stops at the first pair under the clearance. The port asks an R-tree of the second fill's segments for the segments within the clearance of each reference segment and tests them in KiCad's order. A segment outside that box cannot stop the scan, so the result is the same.
- Solder mask bridge items come from KiCad's thread pool. Three kicad-cli runs on each of seven boards (2026-11-18, `D:/kelvin/tmp/maskrace`) named different items in the same markers; one-thread runs (`KICAD_CONFIG_HOME` with `MaximumThreads=1`) equal the port on all seven. The gate compares solder mask bridge markers by item count (`RACE_CHOSEN_ITEMS`).
- A marker with an item whose uuid the board file does not store has its items sorted in the gate: copper clearance, physical clearance, hole-to-hole and silk clearance order a pair by `m_Uuid`, which KiCad draws at random for such an item at each load (`ZoneFill-4.0.7`, 35 silk overlap markers).
- Board items start on net 0, `NETINFO_LIST::OrphanedItem()`. The port started pads, tracks, vias, shapes, text boxes and zones at -1, so two zones without a net token were on different nets and `testZonesToZones` skipped them (`issue22983`). `SetNetCode` with a negative code, or with no board, gives net 0; only a code that the board does not have gives -1.
- Barcodes give their ported `GetEffectiveShape` and `GetBoundingBox` in the DRC geometry (`api_kitchen_sink`: the implicit barcode visual separation rule). Text boxes, tables and dimensions give their ported shapes since round 10 (see "Round 10").
- Malformed courtyards are reported through the error handler of `ConvertOutlineToPolygon` (`Courtyard::outline_errors`). The neighbour shape of an open end comes from nanoflann's `knnSearch` order (`geom::nanoflann::KdTree2`): KiCad takes the first other shape among the eight nearest end points, and ties follow the tree's search order, not the end point index (`qa/data/pcbnew/vme-wren` IC10: four reports).
- Machine memory: on 2026-11-17 near 20:45 the gate died with "memory allocation of 1048576 bytes failed" on vme-wren while other programs (a text-to-CAD app, a 33-process Python pool) held about 61 GB of commit. A rerun of vme-wren alone peaked at 654 MB.

## Round 10 (2026-11-20)

- Effective shapes: `textbox_effective_shape` (`pcb/textbox_geom.rs`: the text compound plus the border shapes when the stroke width is not negative), `table_effective_shape` (`pcb/table_geom.rs`: the table outline polygon plus the border segments) and `dimension_effective_shape` (`pcb/dimension_geom.rs`: the text compound plus the dimension's segments). `ExprBoard::effective_shape` and the bounding box in `pcb/drc/geometry.rs` use them; `effective_text_shape` delegates to `effective_shown_text_shape`.
- Mask expansion of tracks: `PCB_TRACK::GetSolderMaskExpansion` evaluates the `solder_mask_expansion` rules. `drc/run.rs` fills `ExprBoard::track_mask_margins` when the rules hold such a rule; tracks on mask layers take the clamped margin in `effective_shape` and `transform_shape_to_polygon` (`track_geom.rs`, `effective_shape_with_mask_margin`).
- Fixture `xtask/fixtures/drc-rules/mask-expansion.kicad_dru`: `cargo xtask drc-rules mask-expansion` equal.
- Gate at 88747828: `drc-compare` 301 boards equal, 0 different, 6 without an oracle, 0 errors; the per-type counts equal the record. Reference tree clean.
- Jobset DRC (orchestrator 01:30 and 02:10, items 1 to 3): `microwave`, `multichannel_mixer` and `One-Air-Max` `every-job` differ from KiCad only in the order of the violations. The sorted lists of violation blocks are equal (24, 103 and 477 blocks, none on one side only). `cli-jobs-compare` compared the report text in file order for a jobset run; it now treats `out/drc/*.rpt` of a jobset run as an order class, as the `pcb drc` job already did. Result: 70 cases, 66 equal, 4 equal apart from the order, 0 different.
- Nothing open in this scope (`enclosedByArea` margins done, see `drc-misc.md`).
