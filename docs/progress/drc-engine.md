# Stream drc-engine

Branch: `t3/implement-drc-engine`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-drc-engine`. Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask` (plus `-p kelvin-cli` for the `pcb drc` arm).

Brief: `docs/briefs/drc.md`, part 1.

## Plan and state

| Step | Content | State |
| --- | --- | --- |
| 0 | libeval: `Context` carries a borrowed board (`EnvFamily`), value comparison overrides, geometry-dependent function hook, `VarRef::as_any`, `Context::throw` | done; libeval tests 19 passed |
| 1 | board design settings, net classes, net settings, component classes (`pcb/design_settings.rs`, `netclass.rs`, `net_settings.rs`, `component_class.rs`, `legacy_settings.rs`, `drc/code.rs`) | done |
| 2 | `pcb/expr`: item identity, resolver, context, all built-in functions, `EvaluateFor`; `pcb/drc/geometry.rs` (boxes, effective shapes, courtyards, zone outlines); dynamic component classes | done; 17 board-dependent libeval cases pass |
| 3 | `pcb/drc/engine.rs` (implicit rules, `.kicad_dru`, compile, queries, error limits), `eval.rs` (`EvalRules`, zone connection, clearance batch, assertions, net-tie exclusion, own-clearance cache), `item_props.rs` (item getters, net-tie cache) | done, builds |
| 4 | `describe.rs` (item descriptions, positions), `report.rs` (markers, exclusions, `DRC_ITEMS_PROVIDER`, text and JSON reports) | done, builds |
| 5 | `rtree.rs` (`DRC_RTREE`), `provider.rs` (`DRC_TEST_PROVIDER` base), `cache.rs` (`DRC_CACHE_GENERATOR`), `expr/memo.rs` (function memo caches, `FOOTPRINT_COURTYARD_INDEX`) | done, builds |
| 6 | `job.rs` (`JobExportDrc`, `LoadBoard`, schematic read for parity), CLI arm (`cli/mod.rs` `finish`) | done, builds |
| 7 | providers: track_width, via_diameter, annular_width, hole_size, text_dims, disallow, track_angle, track_segment_length, text_mirroring, footprint_checks, connectivity; `run.rs` (`RunTests`) | done; drc-compare 300 equal, 0 different |
| 8 | `registry.rs`: the 27 providers in link order, `run: None` for parts 2 and 3, `ported_codes()` | done |
| gate | `cargo xtask drc-compare [filter] [--types a,b]` (`xtask/src/drc.rs`) | see "Gate runs" |

## Gate runs

`drc-compare` runs `kicad-cli pcb drc --format json --severity-all --schematic-parity` through `kelvin_cli::cli::execute` on every corpus board with a stored oracle report, and compares the markers of the types in `ported_codes()` as multisets of (type, severity, description, excluded, items with description, position and uuid). Unconnected-items markers that differ only at an end where KiCad names another item with an anchor at the same point pair as ties, with the rule of `connectivity-compare` (KiCad orders co-located anchors by heap address).

Run 1 (b7f9072, before the tie rule): boards equal 250, different 50, no oracle 6, errors 1. Counts equal on both sides for every type except `annular_width` (ours 2336, kicad 318). Two causes:
- `BOARD_DESIGN_SETTINGS` sets `m_resetParamsIfMissing = false`: a key that the project lacks keeps its constructor value. The port reset it to the parameter default, so boards without a project got a minimum annular width of 0.5 mm instead of 0.1 mm. Fixed in 8659723.
- Unconnected-items ends at co-located anchors (tie rule above, f3f29a9).

Run 2 (f3f29a9): boards equal 299, different 1, no oracle 6, errors 1; 371 unconnected-items ties (connectivity-compare reports 352 + 19 = 371). Every type count equal on both sides. The difference: `qa/data/pcbnew/issue25580`, a teardrop zone without a stored uuid, which KiCad and the port each give a random uuid at load. The gate now leaves out a uuid that the board file does not store, as it did for the board itself (bbc325a).

Run 3 (bbc325a), output not kept: **boards equal 300, different 0**, no oracle 6, errors 1; 371 unconnected-items ties.

| Type | Ours | KiCad |
| --- | --- | --- |
| annular_width | 318 | 318 |
| drill_out_of_range | 1247 | 1247 |
| footprint | 0 | 0 |
| footprint_type_mismatch | 6 | 6 |
| isolated_copper | 194 | 194 |
| items_not_allowed | 250 | 250 |
| microvia_drill_out_of_range | 0 | 0 |
| mirrored_text_on_front_layer | 5 | 5 |
| nonmirrored_text_on_back_layer | 226 | 226 |
| padstack | 222 | 222 |
| padstack_invalid | 205 | 205 |
| text_height | 296 | 296 |
| text_on_edge_cuts | 6 | 6 |
| text_thickness | 237 | 237 |
| through_hole_pad_without_hole | 0 | 0 |
| track_angle | 0 | 0 |
| track_dangling | 560 | 560 |
| track_not_centered_on_via | 6 | 6 |
| track_on_post_machined_layer | 0 | 0 |
| track_segment_length | 0 | 0 |
| track_width | 1090 | 1090 |
| unconnected_items | 1931 | 1931 |
| via_dangling | 1175 | 1175 |
| via_diameter | 786 | 786 |

Run 4 (7c3c646, after the item-by-uuid cache), output `D:/kelvin/tmp/drc-compare-4.txt`: **boards equal 300, different 0**, no oracle 6, errors 1; 371 ties; every type count as in run 3. Time in `pcb drc` per board (release, one thread, other streams building on the machine): `demos/vme-wren` 68.5 s, `demos/jetson-agx-thor-baseboard` 16.6 s, `qa/data/pcbnew/issue25089/odb_circle_edge_cases` 9.5 s, `demos/cm5_minima/CM5_MINIMA_3` 9.3 s, `demos/video` 8.5 s, `qa/data/pcbnew/vme-wren` 8.4 s, `issue22475` 8.1 s, `issue21482` 7.0 s; 381 s for all 300 boards.

The error is `qa/data/cli/artwork_generation_regressions/ZoneFill-4.0.7.kicad_pcb`: the board parser rejects the KiCad 5 dimension format (pcb-io stream). connectivity-compare lists the same error.

## Release timing

`demos/jetson-agx-thor-baseboard` (85 MB, 25,420 tracks and vias, 1,125 footprints, 604 zones, 34 keepouts), release `kelvin.exe pcb drc --format json --severity-all --schematic-parity`, phase times measured with temporary instrumentation (removed):

| Phase | Before 7c3c646 | After |
| --- | --- | --- |
| `DrcBoard::load` (parse, project, load-time connectivity) | 6.4 s | 8.2 s |
| schematic read for parity | 0.2 s | 0.2 s |
| `rebuild_connectivity` | 6.2 s | 7.3 s |
| `RunTests`: disallow | 864.3 s | 3.5 s |
| `RunTests`: all other providers | 0.4 s | 0.4 s |
| total to the report | 878 s | 20.3 s |

The cause was `intersectsArea('<uuid>')`, the condition of every keepout's implicit rule: the port found the area by building the list of all board items for each call (34 keepouts times about 35,000 items). KiCad 10.0.8 uses `BOARD::GetItemByIdCache`; `ExprBoard::item_by_uuid` is its port, a map built on first use, and the area lookup, the exclusion check and the group boxes use it. The load phases vary by about 2 s between runs with the other streams' builds on the machine.

## Tests

`cargo test -j 4 -p kelvin-engine -p kelvin-cli -p xtask` at f7ead44: 699 passed, 0 failed (engine 660, font tests 12, 6 and 3, kelvin-cli 14, the `kelvin` binary 1, `mcp` 1, xtask 2). The 10 tests of `pcb::drc::tests` pass. `cli::tests::a_parsed_job_is_not_implemented_yet` used `pcb drc` as its unimplemented job; it now uses `sch erc`. One warning, in `xtask/src/properties.rs` (unread fields of `Registration`), which came with the properties merge.

## Merges

- `t3/kicad-property-registry` at 801733e, merged (53e010b) so that the resolver reads properties through the property table.
- `dev` at 0c7aedd (properties final 7dd35c8, `length_delay`, plotters, fab exporters), merged (d51bb19). Conflict in `pcb/mod.rs` (module list), resolved with both lists. Build clean.
- `dev` at ec47bae, merged (82c3e8b) for `board_outline.rs` (ConvertOutlineToPolygon, used for courtyards), `item_polygons.rs`, `board_bbox.rs` and `text_polygons.rs`. Conflicts in `pcb/mod.rs` and `pcb/shape.rs`, resolved with both module lists and dev's arc fix.

## Provider order

KiCad registers each provider from a static object, so they run in the link order of `pcbnew/CMakeLists.txt` (confirmed from the oracle's marker order): annular_width, disallow, creepage, connectivity, connection_width, copper_clearance, physical_clearance, courtyard_clearance, edge_clearance, footprint_checks, hole_to_hole, hole_size, library_parity, schematic_parity, misc, text_dims, track_angle, track_width, track_segment_length, zone_connections, via_diameter, solder_mask, silk_clearance, matched_length, diff_pair_coupling, sliver_checker, text_mirroring. `registry::PROVIDERS` keeps this order; a later stream fills its `run` slot.

## Public API so far

- `pcb::expr::ExprBoard::new(board, design, net_settings, connectivity)`: the board as rules see it. Holds net classes by net code, component classes by footprint, layer names, courtyards, and lazy caches of pad shapes, zone outlines, deflated rule-area outlines and zone fills.
- `pcb::expr::evaluate_for(condition, board, a, b, constraint, layer, hole_proxy) -> bool`: `DRC_RULE_CONDITION::EvaluateFor`.
- `pcb::expr::item::ItemId`: a board item by indices. `kicad_type`, `layer`, `layer_set`, `is_on_layer`, `uuid`, `net`, `parent_footprint`, `parent_group`, `view` (the property-table `ItemRef`); `all_items(board)` in board order.
- `ExprBoard` geometry: `bounding_box(item)`, `effective_shape(item, layer)`, `effective_hole_shape(item)`, `transform_shape_to_polygon(...)`, `courtyard(footprint, layer)`, `zone_outline(item)`, `deflated_zone_outline(item)`, `zone_fill(item, layer)`, `zones_named(pattern)`; `drc::geometry::flash_layer(board, item, layer)`.
- `pcb::drc::dp_suffix::match_dp_suffix(net) -> (polarity, complement, base)`.

## Decisions

- **Borrowed board in rule expressions.** libeval's `Context` gains a lifetime: `Context<'a, F>` where `F: EnvFamily` names the per-evaluation state `F::Env<'a>`. Compiled rules (`Ucode<F>`) hold no borrow, so the DRC engine outlives any one board borrow, and each evaluation passes the board.
- **Value subclasses.** KiCad overrides `VALUE::EqualTo` in `PCBEXPR_LAYER_VALUE`, `PCBEXPR_NETCLASS_VALUE`, `PCBEXPR_COMPONENT_CLASS_VALUE`, `PCBEXPR_NET_VALUE`, `PCBEXPR_PINTYPE_VALUE`. libeval's `Value` gets an optional comparison override for these.
- **Exceptions.** A property getter of the wrong C++ type throws in KiCad, and `UCODE::Run` catches it and gives 0. `Context::throw` stands for the throw; `Ucode::run` then gives 0.
- **Deferred values.** KiCad defers function results with `SetDeferredEval`; the port computes them when the function runs. Every caller reads the value, so the result is the same.
- **Function caches ported** (`expr/memo.rs`). `m_IntersectsCourtyardCache` (per side), `m_IntersectsAreaCache`, `m_EnclosedByAreaCache` and their result memos are kept, keyed as KiCad keys them. Kept KiCad behaviour: the keys ignore the `HOLE_PROXY` flag, so a result cached for an item leaks into the disallow provider's hole-proxy evaluation of the same item. `ExprBoard::increment_time_stamp` (`BOARD::IncrementTimeStamp`) clears them at the start of `RunTests`. The disallow provider's precompute of `m_IntersectsAreaCache` uses the key layer `UNDEFINED_LAYER`, which no lookup uses, so it is not ported.
- **Courtyard index ported.** `FOOTPRINT_COURTYARD_INDEX`: an R-tree of the footprints that have a courtyard, inserted in board order with the merged box of both courtyards. The query order decides which per-footprint cache entries exist.
- **Footprint bounding box.** `FOOTPRINT::GetBoundingBox` reads layer visibility from the project's local settings; the port treats every layer as visible. The box only pre-filters tests whose exact part reads courtyards, pads or shapes, so a larger box gives the same results.
- **Composite net classes.** `loadImplicitRules` calls `SynchronizeNetsAndNetClasses( false )` itself, so the composite classes of the board's nets get implicit rules: the default class, then `GetNetclasses()` by name, then `GetCompositeNetclasses()` by joined name (`engine::composite_net_classes`).
- **Tuning pattern name.** The board parser drops the `(name)` of a generator; `memberOfGroup` reads "Tuning Pattern", the name that KiCad writes for every tuning pattern.

## Remaining in step 2

- Text items have no effective shape (`EDA_TEXT::GetEffectiveTextShape` is not ported); area and courtyard functions see `SHAPE_NULL` for texts, fields, text boxes and table cells. Barcodes are left out of `FOOTPRINT::GetEffectiveShape`.
- `enclosedByArea` on a footprint: done in round 17 (`footprint_to_poly_set` in `expr/functions.rs` calls `footprint_pads_to_poly_set` and `transform_fp_shapes_to_poly_set` of `plot/layer_outlines.rs`; fixture `enclosed-by-area-margins`). The hatched-fill `todo!` of the plot path moved to its caller.
- `fromTo` gives 0. `FROM_TO_CACHE` exists in kicad-cli but stays empty until the matched-length or diff-pair-coupling provider calls `Rebuild`; a rule evaluated before those providers sees 0. The port of `FROM_TO_CACHE` belongs to part 3 (matched length).

## Step 3 decisions and kept KiCad behaviour

- **Engine without a board borrow.** `DrcEngine::new(board, rules_path)` compiles the rules; every query takes the `ExprBoard`. A rule file that does not parse or compile leaves the implicit rules and returns the error with the engine (`InitEngine` rethrows it, `LoadBoard` drops it).
- **Fast path of netclass clearance.** With no explicit clearance rule and no diff-pair override, `EvalRules( CLEARANCE )` takes the clearance from the net classes without a rule, so the constraint has no name. The oracle shows it: 3167 clearance messages read "Clearance violation ( clearance ...)".
- **Clearance rule sort.** KiCad sorts the netclass clearance and track width rules with `std::sort` by minimum. MSVC sorts 32 or fewer elements by insertion, which is stable; the port uses a stable sort. A board with more than 16 net classes (with composites) can order rules of equal minimum differently; only the rule name of a tie can differ.
- **`DRC_DISALLOW_VIAS` is `DRC_DISALLOW_THROUGH_VIAS`** (drc_rule.h). A keepout that does not allow vias makes a disallow constraint for through vias only.
- **Micro-via diameter rule.** `makeNetclassRules` sets the minimum twice (board minimum, then the class value) and sets no optimum; the port keeps that.
- **Courtyard implicit rule.** It has no value: KiCad sets the minimum of the hole-to-hole copy after adding it.
- **`ProcessAssertions`** reports a layer mismatch but still tests the assertion.
- **Tuning-profile diff-pair clearance rules** do not set `m_hasDiffPairClearanceOverrides` in KiCad, so the clearance fast path skips them. No corpus project makes one.
- **Own-clearance cache** is keyed by (uuid, layer), as in KiCad; items with the same uuid share an entry.
- **Net-tie cache** is built per footprint on first use. KiCad builds it in `DRC_CACHE_GENERATOR`, so an `EvalRules` call before `RunTests` (zone refill) sees no net ties in KiCad.
- **`IsConnected`** is now ported (`item_props::is_connected`): a footprint's copper shape and a rule area are not connected. `hasNetclass`, `hasExactNetclass` and `inDiffPair` test it; the `NetClass` property and `isCoupledDiffPair` test the `BOARD_CONNECTED_ITEM` cast (`ItemId::is_connected_item`).

## Remaining in step 3

- Tuning profile implicit rules: no corpus project has a tuning profile entry with a width, so none is made. Needs the project's tuning profile parameters.
- Text variables in rule files (`ConvertCrossReferencesToKIIDs`, `ExpandTextVars`): no corpus `.kicad_dru` holds `$` or `@`.
- Rule layer clauses match the canonical layer names only (`libeval::layers::layers_matching`); KiCad also matches the board's layer names. The corpus uses `inner` and `outer` only.

## Parity rows of docs/parity/14-unassigned.md with nearest stream "drc"

- **Component classes: assignment rules, cache and manager** (1 row): ported. `component_class::combined_component_classes` (`SyncDynamicComponentClassAssignments`, `GetCombinedComponentClass`) runs in `DrcBoard::expr_board`, as `LoadBoard` calls `SynchronizeComponentClasses`. Rules that test `hasComponentClass` see the assigned classes.
- **DRC rule editor** (35 rows: the action, the dialogs and panels, the overlay panels, validators, rule loader and saver, utils): not ported. It is a wxWidgets dialog that writes `.kicad_dru` text; `kicad-cli` never reaches it. Its non-GUI parts (`drc_re_rule_loader.cpp`, `drc_re_rule_saver.cpp`, `drc_rule_editor_utils.cpp`, tested by `test_drc_rule_editor.cpp`) serve only the dialog. They belong with the app stream that builds the dialog.

## Interface for later streams

Everything below is `kelvin_engine::pcb::drc::*` unless named otherwise.

**Running DRC.** `job::DrcBoard::load(path)` does `LoadBoard` (board, project, design settings, net settings, visible layers, load-time connectivity). `rebuild_connectivity()` is the connectivity step of `DRC_CACHE_GENERATOR` (fresh build, isolated-island map, unconnected edges in `state`). `expr_board()` gives the `ExprBoard` with dynamic component classes; `engine(&expr)` gives the `DrcEngine` with the project's `.kicad_dru`. `run::run_tests(&engine, &expr, &state, RunOptions)` returns the markers in report order. `report::{effective_exclusions, resolve_exclusions, Providers, ReportContext}` turn them into the job's output. `job::run(&Job)` is the whole `kicad-cli pcb drc`.

**Writing a provider** (drc-clearance, drc-misc, zones): add a module with `pub fn run(run: &mut provider::DrcRun) -> bool` and put it in its slot of `registry::PROVIDERS` (`run: Some(module::run)`); the slot already lists the codes it reports, and `ported_codes()` then adds them to the gate. `DrcRun` gives:
- `engine.eval_rules(board, ty, Some(a), b, layer)`, `engine.eval_hole_proxy_rules`, `has_rules_for_constraint_type`, `query_worst_constraint`; `Constraint::{name, severity}`; `run.violating_rule(&constraint)`, `run.rule_of(rule)`.
- `run.item(code, &[items], position, layer)` makes a marker; `set_error_detail`; `run.report_violation(v)` applies the error limit; `run.is_error_limit_exceeded(code)`.
- `run.format_msg`, `format_msg_with`, `format_msg_angle`, `message_text`, `string_from_value` (`formatMsg` and the units provider).
- `run.for_each_geometry_item(types, layers, f)` (`forEachGeometryItem`), `run.is_invisible_text(item)`, `run.via_drill_value(via, item)`, `provider::extract_layer(lset)`.
- `run.caches` (`DrcCaches`): `max_clearance`, `max_physical_clearance`, `zones`, `copper_zones`, `copper_item_tree(board)` (`m_copperTree`, built on first use), `copper_zone_tree(board, zone)` (`m_CopperZoneRTreeCache`).
- `run.state` (`BoardState`): `isolated_islands`, `unconnected`, `visible_layers`.
- `rtree::DrcRtree`: `insert`, `insert_on`, `check_colliding`, `check_colliding_resolved`, `query_colliding`, `query_colliding_actual`, `query_colliding_box`, `query_colliding_pairs`, `on_layer`, `overlapping`, `overlapping_point`.
- Board lookups and geometry on `ExprBoard`: `item_by_uuid` (`GetItemByIdCache`), `bounding_box`, `effective_shape`, `effective_hole_shape`, `transform_shape_to_polygon`, `pad_shapes`, `courtyard`, `zone_outline`, `zone_fill`, `deflated_zone_outline`, `net_tie_cache`; `describe::{item_position, item_description}`.

**Zones.** `PcbDrc.refill_zones` and `save_board` are read but not acted on: the job needs `FillAllZones` on `DrcBoard.board` before `rebuild_connectivity()`. The `zone_connections` and `sliver_checker` slots are empty.

**Router-board and live clearance.** Build the `ExprBoard` and the `DrcEngine` once per board state (`DrcBoard::expr_board`, `DrcBoard::engine`). After an edit, call `engine.clear_clearance_cache()` (`ClearClearanceCache`) and `ExprBoard::increment_time_stamp()` (clears the function memo caches); the `ExprBoard`'s lazy shape caches hold the old geometry, so rebuild the `ExprBoard` when items move. Clearance queries are `engine.eval_rules(board, DrcConstraintType::Clearance, Some(a), Some(b), layer)`; a live checker inserts the edited items into a `DrcRtree` and calls `query_colliding` with `caches.max_clearance`.

## Boards without oracle JSON

kicad-cli writes no report for six corpus boards. Their stdout, stderr and exit code are in `D:/kelvin/oracle/drc-engine/fail/1..6`; ours (release `kelvin.exe`, same command, same private copies) in `D:/kelvin/oracle/drc-engine/ours/1..6`.

| Case | Board | kicad-cli | Ours |
| --- | --- | --- | --- |
| 1, 2 | `eeschema/issue24201*/issue24201.kicad_pcb` | "Failed to load board: KiCad was unable to open this file … version 10.99 or later (file format dated 20260410 or later).", exit 3 | equal |
| 3 | `eeschema/netlists/legacy_power4` | "HH:MM:SS: Error: Expecting ''('' in '<abs path>\legacy_power4.sch', line 1, offset 1.", exit -1 (127 in Git Bash) | equal after 27680b3 |
| 4, 5 | `pcbnew/issue24543`, `issue24544` | future-format schematic, dated 20260508 and 20260512, exit -1 | equal |
| 6 | `pcbnew/plugins/fakeboard.kicad_pcb` | "Failed to load board: Expecting ''('' in 'fakeboard.kicad_pcb', line 1, offset 1.", exit 3 | equal after b7f9072 |

The time stamp of cases 3–5 is `wxLog`'s local time; the port prints UTC (no time zone database). The exit code -1 comes from `APP_KICAD_CLI::OnRun`, which catches the `IO_ERROR` of the schematic read.

## Needs properties-2

Corpus rule files use these properties: `Type`, `NetClass`, `NetName`, `ComponentClass` (KiCad's special references, not properties), and the properties `Net`, `Reference`, `Pad_Type`, `Orientation`, `Layer`, `Position_X`, `Pad_Shape`, `Name`, `Layer_Bottom`, `Component_Class`. Every getter is complete except one:

- `FOOTPRINT` "Component Class" (`properties::incomplete()`: "the component classes that the board's component class rules assign"). The getter reads the classes stored in the file. `qa/data/pcbnew/component_classes_drc.kicad_dru` tests `A.Component_Class` in three assertion rules. Assertions belong to drc-misc (part 3), and the test `test_drc_component_classes.cpp` is not ported.

The other incomplete notes on these properties name setters only.

## KiCad tests

Ported in `pcb/drc/tests.rs` (and `pcb/expr` for libeval): `DRCFalsePositiveRegressions` (20 boards, error-severity markers of the ported providers), `test_drc_via_dangling`, `test_drc_error_limit`, the 3 cases of `test_drc_keepout_disallow`, `test_drc_incorrect_text_mirror`, `test_drc_annular_overlap_issue24340`, `test_drc_issue24525`, `DRCIssue24211ComponentClassesAfterLoad`; `test_libeval_compiler` (17 board-dependent cases, step 2).

GUI tests, not ported: `test_drc_rule_editor` (105 cases), `test_drc_bitmap_overlay_panel` (22).

Need part 2 (drc-clearance) or zone fill: the checks lane ported most of these on 2026-11-18; `docs/progress/drc-clearance.md`, section "KiCad tests ported", lists them and the ones that remain.
- `DRCFalseNegativeRegressions`, `DRCZoneFalsePositiveRegressions` (zone fill), `DRCTeardropOverCopperField` (shorting items), `DRCHoleToHoleReportsRuleValue`.
- `DRCIssue24211BothCustomRulesFire` (clearance), `test_drc_issue24264` (courtyard overlap), `test_drc_issue23469` (edge and hole clearance).
- creepage (16 files), `test_drc_copper_conn`, `test_drc_copper_graphics`, `test_drc_courtyard_*`, `test_footprint_courtyard_*`, `test_drc_hole_clearance_issue24355`, `test_drc_physical_clearance`, `test_drc_arc_arc_edge_clearance`, `test_drc_multi_netclasses`, solder mask (5 files), `test_drc_silk_rule_area_issue24177`, `test_drc_starved_thermal`, `test_custom_rule_severities` (edge clearance, zone fill), `test_drc_violation_layers_issue24941`.

Need part 3 (drc-misc and the rest):
- `test_drc_copper_sliver`, `test_drc_invalid_outline_issue24078`, `test_drc_orientation` (assertions, zone fill), `test_drc_component_classes` (assertions), `test_drc_text_var_issue24442`, `test_drc_lengths`, `test_drc_length_item_order`, `test_drc_skew`, `test_drc_skew_arc`, `test_drc_tuning_profiles`, `test_drc_tuner_agreement`.
- `test_drc_backdrill_postmachining` (14 cases: post-machining needs the stackup distances of `PAD::GetPostMachining*`).
- `test_drc_writedrcreport`, `test_drc_unconnected_save`, `test_drc_unconnected_items_exclusion_loss`: the GUI marker frame and project save.

## Kept KiCad behaviour in the providers

- `checkNetTiePadGroups`: the duplicate-pad test compares a set with itself after insertion and never fires; the port keeps it.
- Annular width fast path reads `PAD::GetSizeX()`, the size of `F_Cu` (`PADSTACK::ALL_LAYERS`), for every layer.
- Function memo keys ignore `HOLE_PROXY` (see step 2 decisions).
- `reportTwoPointGeometry` only adds a marker path, which the report does not write; the port reports the marker at the given position.

## Remaining items

- `CheckNetTies` (footprint checks): not ported. No corpus marker or ported test reaches its report branch (every oracle `shorting_items` marker names nets, and `net_tie_drc` expects 0). It needs `EDA_SHAPE::hitTest`, `TextHitTest` and `ZONE::HitTest`.
- `refill_zones` and `save_board` of the DRC job: read, not acted on (zones stream).
- `track_on_post_machined_layer`: `PAD::IsBackdrilledOrPostMachined` and `PCB_VIA::IsBackdrilledOrPostMachined` (`pad_geom.rs`, `track_geom.rs`) test the backdrills only; their `GetPostMachiningKnockout` branch needs the stackup distances, which are not ported. No oracle marker of this type exists.
- Report time stamps in UTC.
- Speed: `demos/vme-wren` takes 68.5 s. Connectivity is built twice, as KiCad does (`LoadBoard`, then `DRC_CACHE_GENERATOR`), and each build triangulates the zone fills on one thread (the connectivity stream measured 21.8 s of triangulation per build). KiCad triangulates on a thread pool. Not changed here: the triangulation is the connectivity stream's code.
