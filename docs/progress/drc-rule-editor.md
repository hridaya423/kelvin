# Stream drc-rule-editor

Branch: `t3/drc-rule-editor`. Build dir: `CARGO_TARGET_DIR=C:/kelvin-build/target-drc-rule-editor`. Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Slice 1 builds `-p kelvin-engine -p xtask`.

Brief: `docs/briefs/ui.md`, section `drc-rule-editor`. Slice 1 is the engine part; slice 2 is the dialog in `crates/app/src/setup/rule_editor/`.

## Slice 1 plan and state

| Step | Content | State |
| --- | --- | --- |
| 1 | `pcb/drc/rule_editor/`: enums, constraint data with validation and rule generation, panel matcher, loader, saver, utils, validators, the dialog's load and save conversion | written, not built |
| 2 | port `qa/tests/pcbnew/drc/test_drc_rule_editor.cpp` (`rule_editor/tests.rs`) | written, not run |
| 3 | gate `cargo xtask rule-editor` over the corpus `.kicad_dru` files | not started |
| 4 | merge `dev-next`, tests, gate, report | not started |

## Decisions

- **Rule parser.** The loader parses with the engine's `DrcRulesParser` and `PcbExprHost` (no second parser), without a reporter: the first error ends the parse, as `Parse( rules, nullptr )` throws in KiCad.
- **Claim order.** KiCad sorts the panel claims with `std::sort` by priority. 29 claims are fewer than 32, so MSVC sorts by insertion, which is stable; the port uses a stable sort. Claims of equal priority claim disjoint constraint sets.
- **Panel kinds.** The 19 numeric subclasses of `DRC_RE_NUMERIC_INPUT_CONSTRAINT_DATA` differ only in bitmap, field positions and `IsIntegerOnly`; they are one `NumericInput` with the panel that made it. Bitmaps and field positions belong to slice 2.
- **Code map duplicates.** `hole_size`, `silk_clearance` and `length` each name two panels. KiCad builds the reverse map from an `unordered_map`, whose order depends on the standard library. The port takes the first panel in the order of `sCodeMap` (`MINIMUM_DRILL_SIZE`, `SILK_TO_SILK_CLEARANCE`, `MATCHED_LENGTH_DIFF_PAIR`). Only `ParseRules` (tests) and the dialog's `buildRuleNodeFromKicadDrc` read it.
- **Rule converters.** KiCad keeps the converters of `ParseRules` in a static list. The port passes the list (`default_rule_converters()`, registration is an insert at the front); there is no global state.
- **Rule names.** `formatRuleName` uses `wxIsalnum` and `wxIsdigit`; the port uses `char::is_alphanumeric` and ASCII digits.
- **Numbers in validators.** `wxString::ToDouble` and `ToLong` and `std::stod` and `std::stol` are ported as C `strtod` and base-10 `strtol` on a 32-bit `long` (Windows). Hex floats are not read.
- **Dialog conversion.** `dialog_rules.rs` holds the non-GUI part of `LoadExistingRules` and `SaveRulesToFile`, so that the gate saves what the dialog saves.

## Kept KiCad behaviour

- The dialog's rule tree has no node for `HOLE_SIZE` or `MINIMUM_VIA_DIAMETER`. A rule that the matcher gives one of these panels is not shown in the dialog, and pressing OK writes the file without it.
- `ParseRules` keeps the rules parsed before an error in KiCad; the port's parser returns no rules after an error (only tests call `ParseRules`).

## Not ported, with reason

- `IsBoolInputType` returns false for every panel, so the bool branch of the generic converter is dead; neither is ported.
- KiCad tests not ported: `ConditionGroup*` (5 cases) and `ItemFilterExcludesNetInfoAndGenerator` test string literals and a local switch, no KiCad code. `test_drc_bitmap_overlay_panel` is a GUI test (slice 2).
