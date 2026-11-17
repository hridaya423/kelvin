# Stream drc-engine

Branch: `t3/implement-drc-engine`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-drc-engine`. Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask` (plus `-p kelvin-cli` for the `pcb drc` arm).

Brief: `docs/briefs/drc.md`, part 1.

## Plan and state

| Step | Content | State |
| --- | --- | --- |
| 0 | libeval: `Context` carries a borrowed board (`EnvFamily`), value comparison overrides, geometry-dependent function hook, `VarRef::as_any`, `Context::throw` | done; libeval tests 19 passed |
| 1 | board design settings, net classes, net settings, component classes (`pcb/design_settings.rs`, `netclass.rs`, `net_settings.rs`, `component_class.rs`, `legacy_settings.rs`, `drc/code.rs`) | done |
| 2 | `pcb/expr`: item identity, resolver, context, all built-in functions, `EvaluateFor`; `pcb/drc/geometry.rs` (boxes, effective shapes, courtyards, zone outlines); dynamic component classes | done; 17 board-dependent libeval cases pass |
| 3 | `pcb/drc/engine.rs` (implicit rules, `.kicad_dru`, compile, queries, error limits), `eval.rs` (`EvalRules`, zone connection, clearance batch, assertions, net-tie exclusion, own-clearance cache), `item_props.rs` (item getters, net-tie cache) | written, builds; not yet run against the oracle |
| 4 | DRC codes, markers, report (text and JSON), item descriptions | not started |
| 5 | DRC R-tree, provider base, cache generator | not started |
| 6 | `pcb drc` job and CLI arm | not started |
| 7 | providers: track_width, via_diameter, annular_width, hole_size, text_dims, disallow, track_angle, track_segment_length, text_mirroring, footprint_checks, connectivity | not started |
| 8 | registry with empty slots for parts 2 and 3 | not started |
| gate | `cargo xtask drc-compare` | not started |

## Merges

- `t3/kicad-property-registry` at 801733e, merged (53e010b) so that the resolver reads properties through the property table.
- `dev` at 0c7aedd (properties final 7dd35c8, `length_delay`, plotters, fab exporters), merged (d51bb19). Conflict in `pcb/mod.rs` (module list), resolved with both lists. Build clean.
- `dev` at ec47bae, merged (82c3e8b) for `board_outline.rs` (ConvertOutlineToPolygon, used for courtyards), `item_polygons.rs`, `board_bbox.rs` and `text_polygons.rs`. Conflicts in `pcb/mod.rs` and `pcb/shape.rs`, resolved with both module lists and dev's arc fix.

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
- **Function caches left out.** `m_IntersectsAreaCache`, `m_IntersectsCourtyardCache`, `m_EnclosedByAreaCache` and the result memos are not ported. Known KiCad quirk that this leaves out: the area cache is keyed by (area, item, layer) and ignores the `HOLE_PROXY` flag and the silk-clearance layer that `SCOPED_LAYERSET` adds, so in KiCad a cached result can leak between constraints. The port computes every call.
- **Courtyard index.** `FOOTPRINT_COURTYARD_INDEX` is replaced by a scan of footprints in board order with the same box test; a hit stops the scan in both.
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
- **Tuning profile rules are not made in `TUNING_PROFILE` rules' clearance part:** KiCad does not set `m_hasDiffPairClearanceOverrides` for them, so the fast path can skip them.
- **Own-clearance cache** is keyed by (uuid, layer), as in KiCad; items with the same uuid share an entry.
- **Net-tie cache** is built per footprint on first use. KiCad builds it in `DRC_CACHE_GENERATOR`, so an `EvalRules` call before `RunTests` (zone refill) sees no net ties in KiCad.
- **`IsConnected`** is now ported (`item_props::is_connected`): a footprint's copper shape and a rule area are not connected. `hasNetclass`, `hasExactNetclass` and `inDiffPair` test it; the `NetClass` property and `isCoupledDiffPair` test the `BOARD_CONNECTED_ITEM` cast (`ItemId::is_connected_item`).

## Remaining in step 3

- Tuning profile implicit rules: no corpus project has a tuning profile entry with a width, so none is made. Needs the project's tuning profile parameters.
- Text variables in rule files (`ConvertCrossReferencesToKIIDs`, `ExpandTextVars`): no corpus `.kicad_dru` holds `$` or `@`.
- Rule layer clauses match the canonical layer names only (`libeval::layers::layers_matching`); KiCad also matches the board's layer names. The corpus uses `inner` and `outer` only.
