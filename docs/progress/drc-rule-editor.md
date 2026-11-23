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
| `issue20480` | KiCad mode only | two rules named `mains1` with one condition merge into one rule | the saver groups entries by name, condition and layer source; Kelvin mode adds the index of the source rule to the group key (`docs/deviations.md`) |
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

## Slice 2 plan and state

Builds `-p kelvin-app` in release. Snapshots go under `D:/kelvin/snaps/drc-rule-editor/`.

| Step | Content | State |
| --- | --- | --- |
| 1 | engine: `drc_rules.set` command, `drc_rules` query, the rules text in `Design.drc_rules` behind an undo picker, written by `Engine::save` | done (b1845fc) |
| 2 | engine: `rule_editor/condition.rs` (condition rows), `layer_choice.rs` (layer selector), `rule_tree.rs` (tree, group rows, add, copy, remove, validate, merge notice), `Mode` | done (b1845fc) |
| 3 | app: `crates/app/src/setup/rule_editor/` (`mod.rs` dialog actions, `draft.rs` panel values, `view.rs`, `scenes.rs`), palette command `pcbnew.DRETool.drcRuleEditor`, shell wiring | written (43afd7b), first build running |
| 4 | snapshots of every state, judged by eye; `--script` strips | to do |
| 5 | bench on `jetson-agx-thor-baseboard` | to do |
| 6 | tests, gate in both modes, `git merge dev-next`, report | to do |

Entry point: the palette command "DRC Rule Editor" (board scope) runs `State::open_rule_editor`, which reads the `drc_rules` query and opens the dialog over the shell. Scenes for `--snap --scene`: `rule-editor`, `rule-editor-group`, `rule-editor-first-rule`, `rule-editor-hole-size`, `rule-editor-filter`, `rule-editor-error`, `rule-editor-delete`, `rule-editor-unsaved`, and `rule-editor-new-<kind>` for clearance, width, diff-pair, via-style, length, matched-length, orientation, permitted-layers, vias-under-smd, text-height, spoke-count and custom.

Shell edits (append-only): `pub(crate)` on the `chrome` and `icons` modules and on `State::refresh` and `State::toast`; `List::RuleEditor`; the `rule_editor` field of `State`; `on_key` passes keys to the dialog while it is open; the dialog child of `view`; `Action::DrcRuleEditor` with its keymap row; the `ADD` and `REMOVE` glyphs (the same lines as setup-panels); the scenes; `Document::dirty` also reads `Engine::drc_rules_modified`. The `kit` function in `rule_editor/mod.rs` is a copy of the one in setup-panels' `setup/mod.rs`; after both merge, one of them goes.

## Slice 2 gate (head e3a8ce2)

`cargo xtask rule-editor` (run the binary with `KELVIN_REF=D:/kelvin/ref`) has a third pass, "Kelvin, as loaded": the text that Kelvin's dialog writes after it opens the file and saves (`RuleTree` in `Mode::Kelvin`).

| Pass | Same meaning | Different |
| --- | --- | --- |
| KiCad, as loaded | 50 | 4 (unchanged) |
| KiCad, every rule edited | 43 | 11 (unchanged) |
| Kelvin, as loaded | 53 | 1 |

Kelvin mode has no difference since 2026-11-23: `issue20480` (two `mains1` rules with one condition) saves as two rules, because each loaded entry keeps the index of its source rule (`source_rule`) and the saver groups by it too. `hole_size` (`issue6879`, `issue6945`) and the second `CASE_7` (`length_calculations`) keep their meaning.

## Slice 2 decisions (Kelvin differs from KiCad where the engine does better without a change of file meaning)

- **Rules in the engine.** KiCad's dialog writes the `.kicad_dru` file on each Save. Kelvin's Save is the transaction `drc_rules.set` ("Edit design rules", human author): it is undoable, the title bar shows the board as modified, and `Engine::save` (ctrl+S) writes the file, or deletes it when the text is gone. A toast says that the file changes on save.
- **Mode::Kelvin in the dialog.** The dialog loads with `DrcRuleLoader::load_with(text, Mode::Kelvin)`. Each rule of a repeated name keeps its own original text (KiCad gives the second `CASE_7` the text of the first). `hole_size` and `via_diameter` rules that KiCad drops stay in the read-only nodes "Hole size" and "Minimum via diameter": the panel shows the values disabled with a notice, and the saver writes the rule unchanged. `Mode::KiCad` stays for the gate.
- **Merge notice.** When rules share a name, a condition and layers, KiCad's saver writes them as one rule without a word. The footer names them ("Rules named "x" share their condition and layers, so saving writes them as one rule.").
- **Drafts across selection.** KiCad's panel loses unsaved edits when the selection changes. Kelvin keeps a draft per rule until Save or Close; the tree marks a rule with a draft or a new rule with an accent dot.
- **Unsaved prompt.** The "Save Changes?" list holds the rules with drafts and the new rules. "Yes" applies the drafts, runs `ValidateAllRules`, and selects the first rule that fails with KiCad's message.
- **Condition values.** KiCad uses net, netclass and area selectors; Kelvin uses text inputs with placeholders, and the custom query a text area. The generated condition is the same.
- **Field labels.** KiCad shows bitmaps with value fields on them; Kelvin labels each field with KiCad's field name and the units text.
- **Escape and click outside.** The scrim closes the dialog as Close does; with a prompt open, it closes the prompt.

## Slice 2 not ported, with reason

- Move up and down and drag in the tree: KiCad does not save the order.
- "Show Matches": ported in round 10 (see below).
- Bitmaps of the overlay panels, and the syntax help window of the custom rule panel.

## Slice 2 merge with dev-next (blocked)

`dev-next` at 4032d06 ("Merge t3/implement-barcode-export … into dev-next") does not compile on its own:

```
error[E0428]: the name `text_to_poly_set` is defined multiple times
   --> crates\engine\src\pcb\text_polygons.rs:217:1
error[E0061]: this function takes 4 arguments but 8 arguments were supplied
   --> crates\engine\src\pcb\zone_fill\items.rs:115:17
```

The barcode-export merge added a 4-argument `text_to_poly_set(text, shown, rotation, max_error)` at line 192; zone-fill had added the 8-argument `PCB_TEXT::TransformTextToPolySet` port at line 217, which `zone_fill/items.rs:115` calls. Both are other streams' files, so this stream does not fix them.

The merge of dev-next into this branch, with its three conflicts resolved (`core/commands.rs` import list, `core/commit.rs` `is_drc_rules` beside the now `pub(super)` `target`, `core/mod.rs` `drc_rules` and `footprint_libraries` both loaded in `open`), is kept as branch `drc-rule-editor-merge-523f5ac`. The branch `t3/drc-rule-editor` stays at the pre-merge head; the tests, the gate and the snapshots below ran there. After dev-next compiles again, `git merge dev-next` gives the same three conflicts; take the resolution from 523f5ac.

## Lane checks, round 3 (2026-11-19)

The lane brief's slice 2 (`hole_size` rules read-only instead of dropped, no silent merge) is the stream's `Mode::Kelvin` and merge notice, on the lane since step 0. On the merged lane head:

- `cargo xtask rule-editor` at `d2aaaf0d`: 54 files, 54 load, 0 parse errors; KiCad as loaded 50 same meaning, 4 different; every rule edited 43, 11; Kelvin as loaded 53, 1 (`issue20480`, named by the footer); at the cure of 2026-11-23: Kelvin as loaded 54, 0.
- Snapshots (release app at `6ae3c562`, 1440 × 900), judged by eye: `D:/kelvin/snaps/checks/round3-rule-editor-hole-size.png` (`issue6879`: the rule text read-only, the name disabled, the notice), `round3-rule-editor-merge.png` (`issue20480`: the `mains1` rule with its conditions and the footer notice), `round3-rule-editor-group.png` (the Minimum clearance group header table).
- Polish items for the polish phase: a rule that a scene selects is not scrolled into view in the tree; the value fields of two condition rows have different widths.
- Ledger: `02-actions-pcb.md` DRC Rule Editor done; `11-dialogs.md` group header done, rule panel partial (syntax help), base dialog partial (move up and down); `06-drc.md` group header rows done, dialog partial (Show Matches); the overlay panel rows stay partial (bitmaps).

## Round 10: Show Matches (2026-11-20)

KiCad's `DIALOG_DRC_RULE_EDITOR::highlightMatchingItems` generates the rule text of the open panel, parses it with `(version 1)` in front, asks `DRC_ENGINE::GetItemsMatchingRule`, selects the matches and zooms to them. The button shows `Show Matches (n)`, or `Show Matches (error)`; an edit resets the label.

Kelvin: `State::show_matches` in `setup/rule_editor/mod.rs` applies the draft to a copy of the rule, generates its text with `DrcRuleSaver`, calls the query `drc_rules.matches` with that text, and runs `set_selection` and `zoom_to_selection` on the ids. A rule with no text selects nothing and shows 0. The button sits in the footer next to Close and is disabled for a read-only rule. Scene `rule-editor-matches`. Not done: the brighten effect of `FocusOnItems`.

Snapshot `D:/kelvin/snaps/checks/r10-rule-editor-matches.png` (release app, 1440 x 900, `issue16566`), judged by eye: the button reads "Show Matches (1)", the board zoomed to the oval pad (the properties panel names Pad 2 of R1), the dialog is unchanged otherwise. Faults against `docs/design-bar.md`: Show Matches and Close are both ghost buttons side by side, so Show Matches reads as plain text; a secondary variant is a polish item. The app tests pass (149).

To judge Show Matches with results: project `issue16566` (`D:/kelvin/ref/kicad/qa/data/pcbnew/issue16566.kicad_pro`, copy it to a private folder first), rule `oval_clearance` (`A.Pad_Shape=='Oval'`), which matches 1 pad: `kelvin-app <copy>/issue16566.kicad_pro --snap out.png --scene rule-editor-matches`. On a project with no custom rule (`pic_programmer`), the scene adds a new Minimum clearance rule with the condition `A.Type == 'Pad'` and shows its matches. The empty-state sentences name the plus button below the tree ("Press the plus button below the tree to add one."), because the button shows an icon and its name is a tooltip.

Snapshots at fd65f905 (release app, 1440 x 900, `pic_programmer` copy), judged by eye: `D:/kelvin/snaps/checks/r10b-rule-editor-matches-pic.png` (the scene's new Minimum clearance rule with the condition `A.Type == 'Pad'`: `Show Matches (240)`, the properties panel reads "240 objects selected") and `r10b-rule-editor-group-pic.png` (the empty state: "pic_programmer.kicad_dru has no custom rules yet. Choose a constraint in the tree, then press the plus button below the tree."; Show Matches disabled, as no rule is open). Fault left: Show Matches and Close are both ghost buttons.

The footer fault is corrected: Show Matches uses the Outline variant, Close stays Ghost. Snapshot `D:/kelvin/snaps/checks/r11-rule-editor-matches-outline.png` (`pic_programmer`, 1440 x 900), judged: the bordered Show Matches (240) button is distinct from Close and Save.



## Lane checks, audit of 2026-11-21 (order of 22:43)

App tests (`crates/app/src/setup/rule_editor/tests.rs`, run with the app test command of lane rule 6 and the filter `rule_editor::tests`, 4 passed on `be77860c`): `every_panel_kind_saves_the_values_that_were_typed_and_reads_them_back_from_the_rules_file` (11 panel kinds: the typed values are saved, the file holds the rule, a reopened dialog reads the same values), `a_custom_rule_is_saved_as_typed_and_a_rule_with_a_condition_keeps_its_condition`, `a_value_that_is_not_a_number_is_refused_with_a_message_and_nothing_is_written`, `the_tree_adds_copies_removes_and_filters_rules_and_close_asks_about_unsaved_edits`.

Snapshots (kelvin-app debug at `16c39655`, 1440 x 900, `pic_programmer` copy, scenes `rule-editor-new-<kind>`), judged by eye: `D:/kelvin/snaps/checks/audit/re-new-{clearance,width,diff-pair,via-style,length,matched-length,orientation,permitted-layers,vias-under-smd,text-height,custom}.png`. Each panel shows KiCad's field names with the units text, the condition rows and the layer choice. Faults against `docs/design-bar.md`: a new rule is not scrolled into view in the tree (the `matched-length`, `via-style` and `text-height` shots show the selected rule outside the list), and the layer choice of the longer panels sits at the edge of the scroll area. Both are polish items.

Ledger: `done` 12 overlay panel rows, the base panel row, the bool input row (dead in KiCad) and the row `Rule editor dialog`. Open, with sizes in the rows: the condition group, condition row and object selector panels (1. [M] the net, net class and area selectors), the bitmap panel (1. [M] the bitmaps), the panel `Drc rule editor` (1. [S] the syntax help window).
