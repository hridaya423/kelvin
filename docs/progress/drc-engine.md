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
| 7 | providers: track_width, via_diameter, annular_width, hole_size, text_dims, disallow, track_angle, track_segment_length, text_mirroring, footprint_checks, connectivity; `run.rs` (`RunTests`) | done, builds; gate not yet run |
| 8 | `registry.rs`: the 27 providers in link order, `run: None` for parts 2 and 3, `ported_codes()` | done |
| gate | `cargo xtask drc-compare [filter] [--types a,b]` (`xtask/src/drc.rs`) | written; not yet run |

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
- `enclosedByArea` on a footprint leaves out the mask and paste margins of pads and the footprint texts. No corpus rule uses `enclosedByArea`.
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
- Board geometry on `ExprBoard`: `bounding_box`, `effective_shape`, `effective_hole_shape`, `transform_shape_to_polygon`, `pad_shapes`, `courtyard`, `zone_outline`, `zone_fill`, `deflated_zone_outline`, `net_tie_cache`; `describe::{item_position, item_description}`.

**Zones.** `PcbDrc.refill_zones` and `save_board` are read but not acted on: the job needs `FillAllZones` on `DrcBoard.board` before `rebuild_connectivity()`. The `zone_connections` and `sliver_checker` slots are empty.

**Router-board and live clearance.** Build the `ExprBoard` and the `DrcEngine` once per board state (`DrcBoard::expr_board`, `DrcBoard::engine`). After an edit, call `engine.clear_clearance_cache()` (`ClearClearanceCache`) and `ExprBoard::increment_time_stamp()` (clears the function memo caches); the `ExprBoard`'s lazy shape caches hold the old geometry, so rebuild the `ExprBoard` when items move. Clearance queries are `engine.eval_rules(board, DrcConstraintType::Clearance, Some(a), Some(b), layer)`; a live checker inserts the edited items into a `DrcRtree` and calls `query_colliding` with `caches.max_clearance`.
