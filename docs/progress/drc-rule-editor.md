# Stream drc-rule-editor

Branch: `t3/drc-rule-editor`. Build dir: `CARGO_TARGET_DIR=C:/kelvin-build/target-drc-rule-editor`. Add `-j 4`, `CARGO_INCREMENTAL=0` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Without `CARGO_INCREMENTAL=0`, the test build fails on this machine with "failed to move dependency graph … Access is denied". Slice 1 builds `-p kelvin-engine -p xtask`.

Brief: `docs/briefs/ui.md`, section `drc-rule-editor`. Slice 1 is the engine part. Slice 2 is the dialog in `crates/app/src/setup/rule_editor/`. Slice 2 waits until `crates/app/src/shell/tools` or `crates/app/src/setup` exists on `dev-next`.

## Slice 1 plan and state

| Step | Content | State |
| --- | --- | --- |
| 1 | `pcb/drc/rule_editor/`: enums, constraint data with validation and rule generation, panel matcher, loader, saver, utils, validators, the dialog's load and save conversion | done |
| 2 | port `qa/tests/pcbnew/drc/test_drc_rule_editor.cpp` (`rule_editor/tests.rs`) | done: 99 cases pass |
| 3 | gate `cargo xtask rule-editor` over the corpus `.kicad_dru` files | done, every difference classified |
| 4 | merge `dev-next`, tests, gate, report | see "Merged head" |

## Public API (`kelvin_engine::pcb::drc::rule_editor`)

- `parse_rules_text`, `Rule`, `Constraint`.
- `rule_loader::{DrcRuleLoader, LoadedPanelEntry}`: `load_rule`, `load_from_string`, `load_file`.
- `rule_saver::DrcRuleSaver`: `generate_rules_text`, `save_file`.
- `dialog_rules::{load_existing_rules, rules_to_save, RuleNode, RULE_TREE_CONSTRAINTS}`: the non-GUI part of the dialog's load and save.
- `constraint_data::{ConstraintData, ConstraintKind, BaseConstraintData, …}`: validation, `generate_rule`.
- `panel_matcher::DrcPanelMatcher`, `utils` (code map, `parse_rules`, `save_rules`, layer category), `validators` (the wx validators as functions on text).

## Gate results before the merge (head 50023d0)

Tests: `cargo test -j 4 -p kelvin-engine --lib rule_editor`: 99 passed, 0 failed. 99 of the 105 KiCad cases are ported; the 6 skipped cases are listed under "Not ported".

`cargo xtask rule-editor`: 54 corpus files, 54 load, 0 parse errors.

| Pass | Same meaning | Different |
| --- | --- | --- |
| As loaded (the dialog opens the file, the user presses OK) | 50 | 4 |
| Every rule marked edited (each rule regenerated from the panel data) | 43 | 11 |

"Same meaning" means that the engine's parser reads the saved text into the same rule list as the original: name, severity, layers, condition, and constraints with values, flags, options and test.

Each difference was checked against KiCad's source. Each one is KiCad behaviour, and none is a port bug:

| File | Pass | Difference | KiCad cause |
| --- | --- | --- | --- |
| `issue6879`, `issue6945` | both | `hole_size` rules dropped | the rule tree has no `HOLE_SIZE` node, so `LoadExistingRules` drops the entry |
| `issue20480` | both | two rules named `mains1` with one condition merge into one rule | the saver groups entries by name, condition and layer source |
| `length_calculations` | as loaded | the second rule named `CASE_7` gets the text of the first | `extractRuleText` finds the first rule with that name |
| `length_calculations`, `via_off_center` | edited | `length` gets an `opt` at the midpoint | `ABS_LENGTH_TWO` writes min, opt and max |
| `jetson-agx-thor-baseboard` | edited | opt-only width and gap become min 0, max 2 × opt | the loader reads `Min()`, which is 0 when no min is set; tolerance = opt − min |
| `multinetclasses_drc` | edited | max-only `track_width` becomes min 0, opt 0, max 0; `(severity error)` dropped | `Min()` and `Opt()` are 0; the saver writes no severity for `ERROR` |
| `vme-wren` | edited | min-only `hole_size` and `via_diameter` get `max 2147.483647mm` | `MINOPTMAX::Max()` is `INT_MAX` when no max is set |
| `issue18045/test_proj` | edited | `skew` loses min and opt | `MATCHED_LENGTH_DIFF_PAIR` keeps only the max skew |
| `issue24264` | edited | `courtyard_clearance` with no value gets `min 0mm` | the numeric panel writes its value, which is 0 |
| `component_classes_drc` | edited | assertion rules lose their constraint | `PERMITTED_LAYERS` claims the assertion; with no `F.Cu` or `B.Cu` in the test it writes no clause |

## Merged head

Merge of `dev-next` (0570520) at 654d1c8, without conflicts.

- `cargo test -j 4 --no-fail-fast -p kelvin-engine -p xtask`: 898 passed, 0 failed (engine lib 875; the other test binaries 12, 6, 3, 2, 0).
- `cargo xtask rule-editor`: 54 files, 54 load, 0 parse errors. As loaded: 50 same meaning, 4 different. Every rule edited: 43 same meaning, 11 different. These are the same files as before the merge, and the table above classifies each one.
- Slice 2: neither `crates/app/src/shell/tools` nor `crates/app/src/setup` exists on `dev-next` at 0570520, so slice 2 waits.

## Decisions

- **Rule parser.** The loader parses with the engine's `DrcRulesParser` and `PcbExprHost` (no second parser), without a reporter: the first error ends the parse, as `Parse( rules, nullptr )` throws in KiCad.
- **Claim order.** KiCad sorts the panel claims with `std::sort` by priority. 29 claims are fewer than 32, so MSVC sorts by insertion, which is stable; the port uses a stable sort. Claims of equal priority claim disjoint constraint sets.
- **Panel kinds.** The 19 numeric subclasses of `DRC_RE_NUMERIC_INPUT_CONSTRAINT_DATA` differ only in bitmap, field positions and `IsIntegerOnly`; they are one `NumericInput` with the panel that made it. Bitmaps and field positions belong to slice 2.
- **Code map duplicates.** `hole_size`, `silk_clearance` and `length` each name two panels. KiCad builds the reverse map from an `unordered_map`, whose order depends on the standard library. The port takes the first panel in the order of `sCodeMap` (`MINIMUM_DRILL_SIZE`, `SILK_TO_SILK_CLEARANCE`, `MATCHED_LENGTH_DIFF_PAIR`). Only `ParseRules` (tests) and the dialog's `buildRuleNodeFromKicadDrc` read it.
- **Rule converters.** KiCad keeps the converters of `ParseRules` in a static list. The port passes the list (`default_rule_converters()`, registration is an insert at the front); there is no global state.
- **Rule names.** `formatRuleName` uses `wxIsalnum` and `wxIsdigit`; the port uses `char::is_alphanumeric` and ASCII digits.
- **Numbers in validators.** `wxString::ToDouble` and `ToLong` and `std::stod` and `std::stol` are ported as C `strtod` and base-10 `strtol` on a 32-bit `long` (Windows). Hex floats are not read.
- **Dialog conversion.** `dialog_rules.rs` holds the non-GUI part of `LoadExistingRules` and `SaveRulesToFile`, so that the gate saves what the dialog saves.
- **Gate board.** The gate saves with `Board::default()`, so that the saver writes layer clauses as the dialog does with a board open.

## Kept KiCad behaviour

- The table under "Gate results" lists every change of meaning that the dialog's save makes on the corpus.
- `ParseRules` keeps the rules parsed before an error in KiCad; the port's parser returns no rules after an error (only tests call `ParseRules`).

## Not ported, with reason

- `IsBoolInputType` returns false for every panel, so the bool branch of the generic converter is dead; neither is ported.
- KiCad tests not ported: `ConditionGroup*` (5 cases) and `ItemFilterExcludesNetInfoAndGenerator` test string literals and a local switch, no KiCad code. `test_drc_bitmap_overlay_panel` is a GUI test (slice 2).

## Parity rows

`docs/parity/14-unassigned.md` lines 91–125: the engine rows (loader, saver, matcher, constraint data, utils, validators) are done in slice 1. The GUI rows (dialog, overlay panels, condition panels, group header) belong to slice 2.
