# Stream drc-misc

Branch: `t3/implement-drc-misc-providers`. Build dir (orchestrator, 2026-11-17 19:08): `CARGO_TARGET_DIR=C:/kelvin-build/target-drc-misc`; run the gate binaries from there. Oracle output and scratch data stay on drive D (`D:/kelvin/oracle/drc-misc/`). Merge `dev-next` before a slice report. Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask` (the gate runs `kicad-cli pcb drc` through `kelvin_cli`, so `-p kelvin-cli` builds too).

Brief: `docs/briefs/drc.md`, part 3.

## Targets (oracle store, 301 reports)

| Provider | Type | Markers | Boards |
| --- | --- | --- | --- |
| schematic_parity | missing_footprint | 261 | 26 |
| | footprint_symbol_mismatch | 247 | 9 |
| | footprint_symbol_field_mismatch | 125 | 5 |
| | extra_footprint | 83 | 9 |
| | net_conflict | 49 | 11 |
| | duplicate_footprints | 1 | 1 |
| library_parity | lib_footprint_issues | 3714 | 176 |
| connection_width | connection_width | 214 | 5 |
| misc | invalid_outline | 90 | 88 |
| | unresolved_variable | 10 | 5 |
| | assertion_failure | 3 | 2 |
| | generic_error | 3 | 1 |
| | generic_warning | 2 | 1 |
| | missing_tuning_profile | 1 | 1 |
| creepage | creepage | 81 | 16 |
| matched_length | length_out_of_range | 34 | 1 |
| | skew_out_of_range | 10 | 3 |
| diff_pair_coupling | diff_pair_gap_out_of_range | 37 | 2 |
| | diff_pair_uncoupled_length_too_long | 6 | 1 |
| sliver_checker | copper_sliver | 7 | 4 |

## State

Gate of 2026-11-18 on the checks lane, head `2db36af4`: `drc-compare` (release, all 66 ported types) **301 boards equal, 0 different**, 6 without an oracle, 0 errors; 24,029 markers on each side (the rules it applies are listed in drc-clearance.md). Output: `D:/kelvin/tmp/drc-gate-2db36af4.txt`.

| Provider | Files | Types (ours = KiCad) | Not ported |
| --- | --- | --- | --- |
| schematic_parity | `drc/schematic_parity.rs`, `pcb/netlist_reader.rs` | missing_footprint 261, footprint_symbol_mismatch 247, footprint_symbol_field_mismatch 125, extra_footprint 83, net_conflict 49, duplicate_footprints 1, footprint_filters_mismatch 0 | |
| library_parity | `drc/library_parity.rs` | lib_footprint_issues 3714, lib_footprint_mismatch 0 | `FootprintNeedsUpdate`: the oracle has no `lib_footprint_mismatch`, its private copies hold no library folders |
| connection_width | `drc/connection_width.rs` | connection_width 214 | |
| misc | `drc/misc.rs`, `drc/misc_outline.rs`, `pcb/board_outline.rs` | invalid_outline 90, unresolved_variable 10, assertion_failure 3, generic_error 3, generic_warning 2, missing_tuning_profile 1 | |
| creepage | `drc/creepage.rs`, `drc/creepage_graph.rs`, `drc/creepage_shapes.rs` | creepage 81 | the groove code (`m_EnableCreepageSlot` is off) |
| matched_length | `drc/matched_length.rs` | length_out_of_range 34, skew_out_of_range 10, too_many_vias 0 | time-domain constraints, the `DRC_LENGTH_REPORT` names (no marker reads them) |
| diff_pair_coupling | `drc/diff_pair_coupling.rs` | diff_pair_gap_out_of_range 37, diff_pair_uncoupled_length_too_long 6 | |
| sliver_checker | `drc/sliver_checker.rs` | copper_sliver 7 | textbox, table and dimension copper |

## Gate `drc-rules` (checks lane, round 4)

`cargo xtask drc-rules [filter]` (`xtask/src/drc_rules.rs`) runs kicad-cli and the engine on fixtures and compares the markers as `drc-compare` does. A fixture is `xtask/fixtures/drc-rules/<name>.kicad_dru`: a `# board:` line (a corpus path, or a path under the fixture directory), `# severity: <type> <severity>` lines that go into the copy's `.kicad_pro`, and the rule file. The gate copies the board's directory to `TMP/drc-rules`, writes the rule file, and stores KiCad's report in `D:/kelvin/oracle/drc-rules/<name>.json`; kicad-cli runs again when the fixture text or the board changes. Each fixture prints its marker counts by type, so the output shows what it reaches.

At `6b0014ac` (debug xtask): **18 fixtures equal, 0 different, 0 errors**; every reported type is ported. KiCad's markers per fixture rule:

| Fixture | Board | What KiCad marks |
| --- | --- | --- |
| membership | issue22316 | memberOf 9, memberOfGroup 4, memberOfFootprint 10 and 21, memberOfSheet 10 and 9 (root), memberOfSheetOrChildren 10 |
| areas | issue22316 | insideArea 26, intersectsArea 1, enclosedByArea 25, intersectsKeepout 1 |
| courtyards | issue22316 | insideCourtyard 25, insideFrontCourtyard 24, intersectsCourtyard 10, intersectsFrontCourtyard 24 |
| back-courtyards | issue11814 | insideBackCourtyard 66, intersectsBackCourtyard 5 (J1 is the only corpus footprint with a courtyard on its own back side) |
| vias | padstacks | isPlated 16, isBuriedVia 3, isBlindBuriedVia 3, isMicroVia 4, microvia_drill_out_of_range 4 |
| blind-vias | issue10697 | isBlindVia 7, isBlindBuriedVia 7, via_diameter and annular_width rules on blind vias |
| nets | issue23550 | hasExactNetclass 8, hasNetclass 8, inDiffPair 4, fromTo in two length rules 2, isCoupledDiffPair 147 clearance, getField 3 courtyards_overlap |
| geometry | issue23550 | track_angle 54 (min and max), track_segment_length 68 (min and max), too_many_vias 2 (min and max) |
| component-classes | component_classes | hasComponentClass 26 over the 10 project assignments and 2 static classes |
| ignored-by-default (5 boards) | pic_programmer, microwave, issue23704 (no project), padstacks_complex, issue24340 | footprint_filters_mismatch 14, missing_courtyard 16, footprint_type_mismatch 6 |
| dormant | `boards/dormant.kicad_pcb` | tracks_crossing, item_on_disabled_layer, through_hole_pad_without_hole, pth_inside_courtyard, npth_inside_courtyard, track_not_centered_on_via, missing_courtyard: 1 each |
| unchecked-constraints | issue23550 | solder_mask_sliver and the two paste margins load and add no marker |
| rejected-intra-skew, rejected-paste-ratio | issue23550 | the rule file does not load on either side |
| net-ties (round 4 slice 4) | `boards/net-ties.kicad_pcb` | `FOOTPRINT::CheckNetTies`: NT1's copper polygon joins pads 1, 2 and 3 with only "1, 2" grouped, so 1 `shorting_items` (Polygon and Pad 1 of NT1, at 97.5, 99.7); NT2's polygon joins its grouped pads only, no marker. Also `invalid_outline` 1 and `lib_footprint_issues` 2. Equal, debug xtask at `1a618484`. |

KiCad behaviour that the fixtures show, and the engine has:

- A rule file that does not parse is dropped whole: `(min 170deg)` on `track_angle` (a unitless constraint), the keyword `diff_pair_intra_skew` (in the lexer, not in the constraint switch of `parseConstraint`), and a positive `solder_paste_rel_margin`.
- `fromTo()` is false in an assertion: the from-to cache is built by the length provider, after the assertions.
- A net with two classes has the composite class name: `hasExactNetclass('DP,Default')`.
- On load, a track that crosses a track of another net takes that net unless both nets reach a pad: the first version of the `dormant` board had no pads, and both sides named both crossing tracks `[A]`.
- `insideBackCourtyard` and `intersectsBackCourtyard` test the footprint's own back side: a flipped footprint's front.

`enclosedByArea` on a footprint includes the pad mask and paste margins and the footprint texts since round 17 (fixture `enclosed-by-area-margins`, equal).

## KiCad tests ported (checks lane, round 1)

`drc/tests_misc.rs`, all passing: `DRCCopperConn` (4 boards), `DRCCopperSliver` (5 boards), `InvalidOutlineBezierSlotIssue24078`, `DRCOrientation`, `DRCComponentClasses`, `DRCTextVarIssue24442`, `DRCLengths` (4 boards), `DRCSkew` (2 boards), `SkewMinimumNotTestedAgainstReferenceNet`, `SkewMinimumStillCatchesUnderSkewedPair`, `DRCTuningProfiles`. Each refills the zones where KiCad's test does.

Not ported yet: `test_drc_lengths.cpp` `ViaElectricalSpan`, `test_drc_length_item_order.cpp`, `test_drc_skew_arc.cpp`, `test_drc_tuner_agreement.cpp` (these call `LENGTH_DELAY_CALCULATION` directly), the 16 creepage test files, `test_drc_backdrill_postmachining.cpp` (needs the post-machining stackup distances).

## Public API

- `pcb::netlist_reader::{read_netlist, Netlist, Component, ComponentNet}`: `KICAD_NETLIST_PARSER` over the tree of `NETLIST_EXPORTER_KICAD`.
- `pcb::drc::job::schematic_netlist(path)`: `generateSchematicNetlist` and `LoadNetlist`, the netlist that the DRC job gives the engine.
- `pcb::drc::schematic_parity::test_netlist(&Board, &Netlist) -> Vec<Violation>`: every board-to-schematic difference as markers (code, message, item uuids, position), before the error limits. The `sync` stream's `sync.status` reads this.
- `BoardState.netlist`: `DRC_ENGINE::SetSchematicNetlist`.

## Decisions

- The netlist reader walks the `XNode` tree instead of formatting it and lexing the text again. The exporter quotes every value, so no value becomes a keyword token; the result is the same.
- Footprint filters match with `WildCompareString` (`libeval::units::wild_compare_string`), which gives the same result as `wxString::Matches` for `*` and `?`.
- `xtask drc-compare` runs our engine on a private copy of the project directory's files, as `xtask oracle` ran kicad-cli. Library and sub-sheet folders stay behind, so every project footprint library fails to load and the oracle reports each footprint as "not enabled". The copy is reused while consecutive boards share a directory (the 144 boards of `qa/data/pcbnew` share 71 MB).
- KiCad orders some item sets by heap address (`std::set<BOARD_ITEM*>`). The board parser allocates items in file order, footprints and their pads before tracks, so the port orders those sets by file order: matched length and diff-pair coupling (the oracle's length markers name the first pad in the file as the main item).
- `connection_width` takes its contributing items from `DRC_RTREE::GetObjectsAt`, an `unordered_set` of pointers. The port sorts them by item id, and the gate compares the items of `connection_width` markers as a set (`HASH_ORDERED_ITEMS` in `xtask/src/drc.rs`).
- The invalid-outline marker on the board item uses the board's uuid, which `BoardState.board_uuid` holds for the run; KiCad positions it at the board bounding box centre, the port at `board_physical_bbox`'s centre.
- `matched_length` builds its own pad and via length records (`LengthPad`, `LengthVia`) from the DRC geometry: the router adapter's `tuning_board_items` panics on custom and chamfered pads, and it uses the F.Cu shape on every layer.
- Creepage: `ADVANCED_CFG::m_EnableCreepageSlot` is off in KiCad 10.0.8, so the minimum groove width is 0 and the groove code (`ShortenChildDueToGV`, the intersection sorting of `SegmentIntersectsBoard`) is not ported. The marker path (`GRAPH_CONNECTION::GetShapes`, `PCB_MARKER::SetPath`) is not ported: the JSON report does not hold it.
- Creepage order: KiCad builds the graph on its thread pool and orders node connections, parents and sorted shapes by heap address. The port runs in one thread and orders by creation. Only the choice between paths of equal length can differ. The Dijkstra queue keeps MSVC's `push_heap`/`pop_heap` order, because KiCad's comparator reads distances that change while entries wait in the heap.
- Creepage items are not deterministic in KiCad. Three kicad-cli runs on a private copy of `qa/data/pcbnew/issue20480` (2026-11-17) named `Track [/N] ... length 16.0000 mm` twice and `... length 8.0000 mm` once; the stored oracle has the 8 mm track. The gate compares creepage markers by type, severity, description (rule, creepage, actual distance) and item count (`RACE_CHOSEN_ITEMS` in `xtask/src/drc.rs`). With full items, 13 of the 16 creepage boards matched in a debug run; the 3 others (issue20480, issue23389, issue21482: 1 + 1 + 3 markers) differ only in the item on a path of equal length.
- Creepage, `CU_SHAPE_SEGMENT::Paths( CU_SHAPE_ARC )`: KiCad keeps a pointer to an element of a temporary vector (`bestPath`) and reads it after the vector is freed. The port keeps a copy, the result that the code means.
- Creepage, `RemoveDuplicatedShapes`: KiCad sorts with `compareShapes`, which compares positions by length only, so equivalent shapes can end up apart and stay. The port sorts by length, then by position, so every duplicate goes.
- Creepage markers name an NPTH-hole edge (a `PCB_SHAPE` that the provider builds and that the board does not hold) with no item; KiCad names the temporary shape. No oracle marker names one.
- The length, skew, via count and uncoupled diff pair markers name the first items of a `std::set<BOARD_CONNECTED_ITEM*>`, so their order is the order of heap addresses. A second kicad-cli run on a private copy of `demos/vme-wren` (2026-11-18, `D:/kelvin/tmp/wrenrun-run2.json`) named different items in four of the six uncoupled diff pair markers; the length markers kept their items. The gate compares these four types by item count (`POINTER_ORDERED_ITEMS` in `xtask/src/drc.rs`).
- The from-to path of a `fromTo()` rule follows heap addresses: `uniquePathBetweenNodes` walks `CN_ITEM::ConnectedItems()`, which `CN_ITEM::Connect` keeps sorted by `CN_ITEM*`, and keeps the second path it finds. The port sorts by creation order. Three kicad-cli runs on a private copy of `demos/vme-wren` (2026-11-18) gave `length_DDR_CMD_IC13_To_IC5` (net `/DDR4-PS.WEN`) 16.2388, 16.2388 and 16.2074 mm (the port: 16.2074), and a second net 17.5883, 17.5883 and 17.6196 mm (the port: 17.5883). Reversing the port's order changed three length markers, so creation order is the nearer model. The gate keeps the other runs under `D:/kelvin/oracle/drc-runs/<board path>/` and pairs an extra marker of ours that another run holds with a missing marker of the same type that another run lacks (`pair_run_variance` in `xtask/src/drc.rs`); `issue24078` uses the same store.
- `fromTo()` reads `FROM_TO_CACHE`, which the matched length and diff pair coupling providers rebuild at the start of their run (`ExprBoard::rebuild_from_to_cache`). Before a rebuild `IsOnFromToPath` is false, as in KiCad.
- Drawing sheet text variables: the DRC job loads the project's board drawing sheet as `LoadBoard` does (the default sheet when the file is missing), and `testTextVars` builds its items with `FOR_ERC_DRC`, page 1 of 1 and KiCad's dummy file, sheet and layer names.
- The parity netlist comes from `readSchematicFromFile`, which makes the root file the one top-level sheet: the other top-level sheets of a project stay out (`qa/data/eeschema/issue23403`: KiCad reports C1 once). The load fix-ups are still those of `LoadSchematic`; `readSchematicFromFile` skips `UpdateSheetInstanceData`, `CheckForMissingSymbolInstances` and the page number repair, and no oracle board shows a difference from them.
- The DRC job gives the board its project, as `LoadBoard` does (`BOARD::SetProject`), and copies the project's text variables into the board properties, as `resolveJobOutputPath` does (`BOARD::SynchronizeProperties`). Before, a DRC run resolved no project variable: the drawing sheet comments of `qa/data/pcbnew/issue14549` (`${ProjectNumber}` and three more) gave 4 extra `unresolved_variable` markers.
- A project without a `.kicad_pro` reads the text variables of its legacy `.pro` file, as `JSON_SETTINGS::LoadFromFile` and `PROJECT_FILE::MigrateFromLegacy` do (`ProjectFile::migrate_from_legacy`): the `[text_variables]` entries `1`, `2`, ... up to the first missing one, each `name:value`. The other groups of a legacy file are not migrated; no oracle board needs them. `qa/data/pcbnew/issue4257` defines `stuff` there, and KiCad resolves `${stuff}` in the value of U1.
- `TestBoardOutlinesGraphicItems` chains the open Edge.Cuts shapes from a `std::set<PCB_SHAPE*>`, so a crossing marker names the chain's shape with the lowest heap address, and the gap in its message follows that shape. Three kicad-cli runs on a private copy of `qa/data/pcbnew/issue24078` (2026-11-18, `D:/kelvin/tmp/outline24078`) named each of the three curves of the slot once: `4f2a43e9` with "(gap 1.4000 mm)" (the port's answer, file order), `78b64bdc` and `95a055db` without a gap. The three runs are stored in `D:/kelvin/oracle/drc-runs/qa/data/pcbnew/issue24078/issue24078/`, and the gate pairs the port's marker with the oracle's through them (`pair_run_variance`).
- `LENGTH_DELAY_CALCULATION::GetLengthCalculationItem` is the router's port (`router::pns_kicad_iface::length_calculation_item`), now a free function that the router method and `matched_length` both call. `BoardState.length_calculation` is `BOARD::GetLengthCalculation`.

## Kept KiCad behaviour

- The value mismatch message has two `%s` and three arguments, so it prints the footprint reference and the footprint value: "Value (R1) doesn't match symbol value (10k)" names the footprint's value, not the symbol's.

## Round 10 (2026-11-20)

- Tuning profile implicit rules (`DRC_ENGINE::loadImplicitRules`, tuning profile part): `tuning_profile_rules` in `pcb/drc/engine.rs`, run after the netclass rules for the default, the named and the composite netclasses. A single-ended profile adds a `track_width` rule per signal layer; a differential profile adds `track_width`, `diff_pair_gap` and, when the gap is under the netclass clearance, a clearance rule for `AB.isCoupledDiffPair()`. The severity comes from `tuning_profile_track_geometries`; `BoardDesignSettings::tuning_profiles` is read from the project.
- Fixture `xtask/fixtures/drc-rules/tuning-profile.kicad_dru` with board and project: `cargo xtask drc-rules tuning` at 88747828 equal (invalid_outline 1/1, track_dangling 5/5, track_width 2/2, unconnected_items 3/3).
- `drc-compare` at 88747828: 301 boards equal, 0 different, 6 without an oracle, 0 errors.
- Show Matches engine side: `pcb/drc/show_matches.rs` (`get_items_matching_rule`, `get_items_matching_condition`, the show-match domains of each constraint) and the query `drc_rules.matches` (`index`, optional `text`, `units`). Test `a_rule_matches_the_items_of_its_constraint_that_its_condition_accepts`.
- Still open: time-domain length constraints, DRC marker items, length report.
- Rule file text variables: `expand_rules_text` in `pcb/drc/engine.rs` ports the loop of `DRC_ENGINE::loadRules` (each line: `ConvertCrossReferencesToKIIDs`, then `ExpandTextVars` with the resolver that skips `${Class:...}` and calls `BOARD::ResolveTextVar`, then a newline added to the line's own newline). `with_rules_text` expands; `with_unexpanded_rules_text` does not, because the dialog's Show Matches parses its draft text with no expansion (`highlightMatchingItems`). Fixtures `text-vars` (a project variable and a title block variable), `layer-clauses` (`F.Cu`, `In?.Cu`, `B.*`) and `rejected-layer-name` (a user layer name is unrecognised, the file is dropped): `drc-rules` 24 fixtures equal, 0 different.


## Round 17 (2026-11-20)

- `track_on_post_machined_layer`: `PAD::GetPostMachiningKnockout` and `PCB_VIA::GetPostMachiningKnockout` are ported once as `pcb/post_machining.rs` (`post_machining_knockout(board, padstack, layer)`), from the stackup distance of `board_stackup` (the board's stackup, or the default one that the parser builds when the file has none). `IsBackdrilledOrPostMachined` of pads and vias now includes the knockout, so connectivity, the zone filler and the DRC check see a counterbore or a countersink. `Via::is_backdrilled_or_post_machined` takes the board. The renderer's own copy of the function and of the stackup distance is gone; it calls the engine function (a board without a stackup section now gets the default stackup, as KiCad's parser does).
- Fixture `xtask/fixtures/drc-rules/post-machining.kicad_dru` with `boards/post-machining.kicad_pcb` (four copper layers; a via with a front counterbore of depth 0.5 mm, a via with a back countersink of 90 degrees without a depth, a via with a counterbore deeper than the board, tracks of the net on every layer): `cargo xtask drc-rules post-machining` equal (`track_on_post_machined_layer` 5/5, `track_dangling` 8/8, `unconnected_items` 1/1, `invalid_outline` 1/1). The corpus has no board with post-machining, so this fixture is the only oracle.
- Solder paste margin rules: `PAD::GetSolderPasteMargin` reads a rule only when `BOARD_DESIGN_SETTINGS::m_DRCEngine` is set. KiCad 10.0.8 sets it in `PCB_BASE_EDIT_FRAME::SetBoard`, in the scripting helpers and in the zone filler, never in a `kicad-cli` job, so the plot path of `kicad-cli` ignores the rule. No `kicad-cli` output can show the margin; the ledger rows `solder_paste_abs_margin` and `solder_paste_rel_margin` are done on that evidence (the rule parses, evaluates and is ignored by the CLI plot as in KiCad).
- `footprint` violation (`CheckNetTiePadGroups`): fixture `net-tie-groups` (copy of `net-ties` with the group "1, 9" and the groups "1, 2" "2, 3") equal: `footprint` 2/2, `shorting_items` 5/5, `lib_footprint_issues` 2/2, `invalid_outline` 1/1. `cargo xtask drc-rules` over every fixture: 26 equal (before the fixture: 25).
- `drc-compare` after the post-machining change (run through `cargo xtask`, whose alias builds in debug, so with overflow checks): 300 boards equal, 6 without an oracle, 1 error: the `VCU118` Allegro board panicked in `diff_pair_coupling.rs` (`attempt to add with overflow`: KiCad's `itemSet.totalCoupled` is an `int` that wraps, and the sum of the coupled lengths of the board is over 2^31 nm). The Rust sum and the difference to `totalLen` now wrap (`wrapping_add`, `wrapping_sub`), as the C++ `int` does; the board alone: equal. Together: 301 boards equal, 0 different, 6 without an oracle, 0 errors.
- Sliver checker copper of other item types: `ExprBoard::transform_shape_to_polygon` (`pcb/drc/geometry.rs`) had no arm for text boxes, table cells, tables, targets, dimensions and barcodes, so the sliver checker (and the mask, connection width and footprint providers) saw no copper from them. The arms call `textbox_shape_to_polygon` (`pcb/textbox_geom.rs`; the zone filler's own copy of it is gone), `table_to_polygon` and `target_to_polygon` (`zone_fill/items.rs`, now with the error location as a parameter), `dimension_to_polygon` and `Barcode::transform_shape_to_polygon`. Fixture `sliver-copper-items` (six-point polygons with a 10 degree tip: one free, one under a text box, one under a target, two along a dimension line): `copper_sliver` 2/2 equal and `shorting_items` 1/1 equal; the same board before the arms gave 5 slivers on the Kelvin side.
- Table cells (found with the table in the fixture): a polygon in a 2x2 table gave three `shorting_items` markers in Kelvin and one in KiCad; the two extra pairs were the polygon and the table cells A2 and B2 (a throwaway test listed the uuids). `textbox_shown_effective_shape` (`pcb/textbox_geom.rs`) tested `EdaShape::width() >= 0`, and `width()` is clamped to 0 or more, so a stroke width of -1 (table cells, text boxes without border) still added the rectangle outline. It tests `stroke.width >= 0` now, as `PCB_TEXTBOX::GetEffectiveShape` tests `GetStroke().GetWidth() >= 0`. The table is part of the committed fixture again: `copper_sliver` 2/2, `shorting_items` 2/2, `cargo xtask drc-rules` 27 fixtures equal.
- Time-domain `length` and `skew` constraints (`(option time_domain)` through values in ps): `Connection::total_delay` is `TrackDelay + ViaDelay + PadToDieDelay` of `CalculateLengthDetails`; `checkLengths` and `checkSkews` measure it when the constraint has `TIME_DOMAIN`; messages use `EDA_DATA_TYPE::TIME`, whose units are always ps (`UNITS_PROVIDER::GetUnitsFromType`; `DrcRun::message_text_of`, `format_msg_typed`). The first run gave 0 delay: the length items had no net class, so the tuning profile of the net was not found. KiCad's `GetLengthCalculationItem` sets `GetEffectiveNetClass()`; the provider now builds the item net class from the effective class of the net (name and tuning profile). Fixtures `time-domain` (the QA board `time_calculations` with its rules: no violations) and `time-domain-violations` (min 100 ps, max 20 ps and a skew rule: `length_out_of_range` 2/2, `skew_out_of_range` 1/1, messages equal). Gates: `drc-rules` 29 fixtures equal; `drc-compare` 301 equal, 0 different, 6 without an oracle, 0 errors; engine tests 1,655 pass; comments 0 forbidden.
- Via count constraint: fixture `via-count` (`qa/data/pcbnew/issue5830.kicad_pcb`; max 2 on `GND`, min 1 on the other nets) equal, `too_many_vias` 7/7 with the too-few messages. The `length` provider row is done.
- `enclosedByArea` on a footprint (`FOOTPRINT::TransformPadsToPolySet`, `TransformFPShapesToPolySet`): the DRC function reuses the plot port (`plot/layer_outlines.rs`: `footprint_pads_to_poly_set` takes a flash predicate; `transform_fp_shapes_to_poly_set` takes the board). The plot caller still stops on a hatched footprint shape with its `todo!`; the DRC path does not (it treats the shape as unhatched like the other DRC shape arms). Fixture `enclosed-by-area-margins` (`pad_to_mask_clearance` 0.05; areas `MaskExact`, `MaskWide`, `SilkWide`, `SilkSmall`) equal against `kicad-cli`: assertion_failure 2/2.
- Interactive courtyard clearance (`DRC_INTERACTIVE_COURTYARD_CLEARANCE`, used by the move tool with `m_ShowCourtyardCollisions` and by the router tool): `pcb/drc/interactive_courtyard_clearance.rs` ports `Run` and `testCourtyardClearances` as `interactive_courtyard_conflicts(engine, board, moving)`, which returns `ItemId`s (footprints and keepout zones). The clearance is 0 (KiCad leaves the rule query commented out), the largest courtyard clearance only widens the broad phase; the keepout `break` leaves the loop over the moved footprints after the first conflict, as in KiCad. `Init`, `UpdateConflicts` and `ClearConflicts` (flags and view updates) are not ported: the caller owns them. Tests: three in `tests_clearance.rs`.

- Sliver checker audit (2026-11-20): `sliver_checker.rs` read line by line against `drc_test_provider_sliver_checker.cpp` (advanced config defaults 0.08 mm width, 0.0008 mm minimum length, 20 degrees; the `ptCount <= 5` skip; the `offset` step that runs on `continue`; the second `offset >= ptCount` test, which KiCad writes with `offset` and not `forward_offset`; `isLocallyInside`; the cosine test). No difference found; the row is done.
- From-to length differs between `kicad-cli` runs (orchestrator finding, 2026-11-20; fixture `nets`, rules 'fromTo' and 'fromTo min'; actual 25.2856, 25.3058, 25.3105, 25.3395, 25.3813 mm seen). Cause: `FROM_TO_CACHE::uniquePathBetweenNodes` is a breadth-first search that skips a node already in any queued path, so on a loop of tracks it returns the first path that reaches the end; `CN_ITEM::m_connected` is sorted by `CN_ITEM*` (`CN_ITEM::Connect` uses `std::lower_bound` on pointers), so the first path follows heap addresses, and the path items (hence the merged length) change from run to run. Proof: a throwaway change that sorted the connected items by a seeded hash in `unique_path_between_nodes` gave 25.2856, 25.3058 and 25.3105 mm for six seeds; a shuffle of the item order passed to `calculate_length_details` changed nothing (the length calculation is order independent here). Decision: the fixture lists the rules with `# path-chosen: <rule>`; the gate masks `actual N mm` of those rules in both reports and still compares the rule, the items and the count. `calculate_length_details` and the BFS stay as ported (Kelvin uses `m_connected` in connection order). The gate compares violations as a set, so the changing report order (`microwave`, `multichannel`) does not matter.
- Length report log lines (2026-11-20, order of 20:20 asked for a log reporter): `REPORT_AUX` writes through `DRC_ENGINE::GetLogReporter()`. `SetLogReporter` is declared in `drc_engine.h` and has no caller in `pcbnew/`, `qa/tests/pcbnew` or `qa/pcbnew_utils` (grep -rl of 2026-11-20). No KiCad 10.0.8 program prints the lines, so the row is done without a reporter; port it when an app feature needs the log (the call sites are `drc_test_provider_matched_length.cpp` 475-490, `reportPhase`, `drc_engine.cpp` 2296-2312).
