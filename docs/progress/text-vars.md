# Stream text-vars

Branch `t3/schematic-text-vars`. Build directory `C:/kelvin-build/target-text-vars`. Oracle data `D:/kelvin/oracle/text-vars/`.
Brief: `docs/briefs/wave6.md`, section `text-vars`.

## Plan

1. Slice 1: the full `@{...}` evaluator (`common/text_eval/`): strings, functions, units, SI prefixes, dates, E-series,
   VCS functions, the error state of `EXPRESSION_EVALUATOR`. Port of `qa/tests/common/text_eval/*.cpp`.
2. Slice 2: the gate `cargo xtask text-vars`: the shown text of every text item against `kicad-cli sch export svg` and
   `pcb export svg`. The full board resolvers (`pcb::text_vars`).
3. Slice 3: the missing schematic `${...}` variables (cross-references, pin functions, net names, operating points,
   the ERC and DRC markers), on the resolvers that exist.

## State

Slice 1 is done: commits a7fdd5d, b21a4d4, 17e9251, 8a09c79. Tests on 8a09c79 (before the merge of `dev-next`):
`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`: 804 passed, 0 failed.

Slice 2 is done in lane `schematic` (branch `t3/schematic-lane-port`, build directory
`C:/kelvin-build/target-schematic`), round 1, 2026-11-18. Gate numbers below. Slice 3 is done in round 2
(2026-11-19): the label tokens (round 1), the cross references, the pin functions, the attribute tokens and the
template field names (section "Round 2" below).

## Gate numbers (2026-11-19, round 2, release xtask at 1ead06fb)

- `cargo xtask text-vars sch`: 433 files, 0 failed; 104,496 KiCad texts, 104,496 Kelvin texts, 104,496 matched,
  0 KiCad only, 0 Kelvin only; 92 s while other lanes built (127 s in a run at e0b8d7b8; 46 s in round 1). The 4
  Kelvin-only texts of round 1 below are KiCad texts now: the plot oracle was made again on 2026-11-19 (01:31 to
  01:33) after `gen.sh` began to copy the legacy model files, and its plots of `legacy_pot` and `project_b` hold them.
- Tests at 1ead06fb: `cargo test -p kelvin-engine -p kelvin-cli -p xtask`: 1,487 passed, 0 failed, 2 ignored
  (engine library 1,363); 258 s. The 9 cases of `sch::plot::xref_tests` are among them.

## Gate numbers (2026-11-18, release xtask after the label tokens)

- `cargo xtask text-vars sch`: 433 files, 0 failed; 104,492 KiCad texts, 104,496 Kelvin texts, 104,492 matched,
  0 KiCad only, 4 Kelvin only; 46 s. The 4:
  - `qa/data/eeschema/spice_netlists/legacy_pot`: "pot" and "k=0.3 r=1k", the legacy `Spice_*` fields that KiCad
    migrates on load (`SCH_SCREENS::MigrateSimModels`). Open with scope sim.
  - `qa/data/eeschema/schematic_object_tests/shared_by_multiple_projects/project_b`, page of the shared sheet
    `../project_a/project_a.kicad_sch` (a KiCad 8 file, version 20231120): "R" and "R201". KiCad's plot of that page
    draws neither the resistor's body nor its fields, though KiCad's netlist of the same project holds R201 with its
    pins. `SCH_SCREEN::Plot` filters nothing that explains it. A plot difference, not a text variable one; for the
    plot owner.
  Before the label tokens: 8 KiCad only ("--" of `${OP}` on labels) and 12 Kelvin only.
- `cargo xtask text-vars pcb-oracle`: 35 of 35 boards plotted by `kicad-cli` (20 QA boards added; the jetson board,
  which failed on 2026-11-17 with a lock file left behind, plots in 21 s).
- `cargo xtask text-vars pcb`: 35 files, 0 failed; 11,299 KiCad texts, 11,299 Kelvin texts, 11,299 matched, 0 KiCad
  only, 0 Kelvin only; 25 s. Before the gate fixes: 34 files, 2 KiCad only, 11 Kelvin only.

## Done

- `text_eval/`: port of `text_eval_wrapper.cpp`, `text_eval_parser.cpp`, `text_eval.lemon` (as recursive descent),
  `text_eval_units.cpp`, `text_eval_vcs.cpp`. `evaluate` and `evaluate_expressions` are the entry points.
- `font::strings::resolve_text_vars` evaluates `@{...}` through `text_eval`.
- The plotters evaluate `@{...}` where KiCad does: `PLOTTER::Text`, `PlotText`, `PDF_PLOTTER::Text`, `GRTextWidth`,
  `DS_DRAW_ITEM_LIST::BuildFullText`.
- Tests: `text_eval_parser`, `text_eval_core`, `text_eval_datetime`, `text_eval_integration`,
  `text_eval_numeric_compat`, `text_eval_vcs` in `crates/engine/tests/`.
- `pcb::text_vars`: `BOARD::ResolveTextVar` (cross-references by UUID and reference, `FILENAME`, `FILEPATH`, `VARIANT`,
  `VARIANT_DESC`, `PROJECTNAME`, title block, project, properties), `FOOTPRINT::ResolveTextVar` (with the pad
  functions `SHORT_NET_NAME`, `NET_NAME`, `NET_CLASS`, `PIN_NAME`), `GetShownText` of `PCB_TEXT`, `PCB_FIELD` (with the
  variant value), `PCB_TEXTBOX`, `PCB_TABLECELL` (`ROW`, `COL`, `ADDR`). `set_project` is the project half of
  `LoadBoard`. `Board::synchronize_properties`, `set_current_variant`, `variant_description`.
  `Board` has the new fields `file_name`, `project`, `current_variant`.
- Gate `cargo xtask text-vars sch|pcb-oracle|pcb [filter]` in `xtask/src/text_vars.rs`:
  - `sch`: Kelvin `sch export svg` of every root of `D:/kelvin/oracle/plot_roots.txt` against the KiCad SVG files in
    `D:/kelvin/oracle/plot/default/svg`; the `<desc>` texts of each page compared as multisets.
  - `pcb-oracle`: `kicad-cli pcb export svg --mode-single --exclude-drawing-sheet --layers <enabled layers>` on a private
    copy of each board of `D:/kelvin/oracle/text-vars/pcb_boards.txt`.
  - `pcb`: the shown text of every text item that `BRDITEMS_PLOTTER` plots, against the `<desc>` texts.
- Lane `schematic`, round 1: `SCH_LABEL_BASE::ResolveTextVar` in the plotter's resolver (`sch::plot::resolve`): label
  operating points (`--` without simulation results, empty for a `gnd` or `0` net, `?` without a connection, as
  `SCHEMATIC::GetOperatingPoint` gives them), `CONNECTION_TYPE` of global and hierarchical labels, `SHORT_NET_NAME`,
  `NET_NAME`, `NET_CLASS` (`NETCLASS::GetName`, the constituents joined by commas). The plot's `NetInfo` has the
  connection's local name and the effective net class name. Test:
  `sch::plot::text_vars_tests::label_net_tokens_resolve_from_the_label_connection` (no corpus label uses the net
  tokens).
- Gate fixes: board texts split into lines as `wxStringSplit` does (no empty last line after a final newline); a
  footprint's dimension text counts twice, because `PlotFootprintTextItems` takes a dimension as a `PCB_TEXT`; the board
  gate writes Kelvin's texts to `kelvin-texts.txt` beside each oracle SVG.

## Round 2 (lane `schematic`, 2026-11-19): cross references, pin functions, attribute tokens

Done (in the plotter's resolver, `sch::plot::resolve` and `sch::plot::xref`; tests in `sch::plot::xref_tests`, 9
cases, because no corpus text uses these tokens):

- `SCHEMATIC::ResolveCrossReference` (`resolve_cross_reference`), reached from the symbol, label and sheet resolvers
  for a token with a colon, as KiCad reaches it: `${REF:FIELD}` and `${REF:FIELD:VARIANT}` of a symbol named by an
  identifier path (`SCH_SHEET_LIST::ResolveItem`, then `GetSheetPathByKIIDPath` of the path without its last step) or
  by its reference (the exact reference, else the last symbol whose reference is the name and one capital letter);
  `${ID:TOKEN}` of a sheet, resolved on the sheet's own path; the texts `<Unresolved: REF>`, `<Unresolved: REF:FIELD>`
  and `<Unknown reference: ID>` (an identifier of a pin, a sheet pin or a table cell).
- `SCH_SYMBOL::ResolveTextVar( aPath, token, aVariantName, aDepth )` (`resolve_symbol_token_in_variant`): a named
  variant gives the field values and the attributes of that variant.
- The pin functions of `SCH_SYMBOL::ResolveTextVar`: `SHORT_NET_NAME(n)` (`NC` for an unconnected net), `NET_NAME(n)`,
  `NET_CLASS(n)`, `PIN_NAME(n)` (the alternate when one is set), `PIN_BASE_NAME(n)`, `PIN_ALT_LIST(n)`,
  `REFERENCE(n)`, `SHORT_REFERENCE(n)`, `UNIT(n)`; a pin of another unit is looked up on the sheet that places that
  unit (`<Unit B not placed>` when none does); `<Unresolved: pin n>`. The plot connectivity (`plot_connectivity`) holds
  the connection of each symbol pin now, by pin identifier.
- The attribute tokens `EXCLUDE_FROM_BOM`, `EXCLUDE_FROM_BOARD`, `EXCLUDE_FROM_SIM`, `DNP`:
  - of a symbol: `SCH_SHEET_PATH::GetExcludedFromBOM( variant )` and the others (a sheet of the path has the
    attribute, in the variant when one is named), the symbol's own attribute in the variant, or that of a rule area
    that holds the symbol (`SCH_ITEM::ResolveExcludedFromBOM` with `m_rule_areas_cache`);
  - of a sheet (`SCH_SHEET::ResolveTextVar`): the same with the sheet's own attribute and the rule areas of the parent
    screen that hold the sheet;
  - of a directive label: the attribute of a rule area that the label is attached to (`GetConnectedRuleAreas`).
- The template field names of the project (`schematic.drawing.field_names`): a symbol without such a field resolves
  the token to an empty text. The parser `template_field_names` moved from `core/sch_fields.rs` to `sch/field.rs`, so
  that the plot job reads it too.

Decisions:

- A rule area holds a symbol when its outline collides with the symbol's body box with the pins. KiCad's box also
  covers the fields, and a field's shown text can hold the very token that asks for the rule areas; the port would
  recurse. A sheet's box is its body, as in the netlist exporter's component classes.
- `ResolveItem`, the reference search and the unit search take each screen in item order; KiCad takes the R-tree. The
  order matters for the last unit that matches a reference and one capital letter, and for duplicate pin numbers.
- A cross reference to a sheet whose path is not in the hierarchy (only a recursive sheet has none) stays unresolved.
- `${OP:pin}` of a symbol stays unresolved, as before: it needs the pins of the symbol's simulation model
  (`SIM_LIB_MGR::CreateModel`, `SIM_MODEL::GetPins`). Open, with scope sim.
- The other resolvers (`sch::connectivity::text_vars` for the netlist and ERC, `sch::erc::label_text`, the render
  crate's copy) do not have the cross references and pin functions yet.

## Remains

- `${OP:pin}` of a symbol: the pins of its simulation model (scope sim).
- The cross references and pin functions in the other schematic resolvers: `sch::connectivity::text_vars` (netlist,
  ERC), `sch::erc::label_text`, and the render crate's copy (`render/src/sch/context.rs`, outside this lane's paths).
- The ERC markers `${ERC_WARNING ...}` and `${ERC_ERROR ...}` are ported in `sch::erc::texts` (`TestTextVars`, stream
  erc), and `font::strings::expand_text_vars` hides them outside ERC and DRC; nothing remains for this scope.
- `test_variant_field_text_vars.cpp` goes with scope variants.
- The text variable tests of `qa/tests/eeschema` and `qa/tests/pcbnew`.
- `test_text_eval_render.cpp` (GRTextWidth).
- Rows of `docs/parity/14-unassigned.md`.

## Decisions

- `kicad-cli` takes 46 s to start on this machine, so the board oracle does not cover all 307 boards (5 hours). It
  covers the 19 demo boards and the 16 QA boards with a text variable other than `${REFERENCE}` and the 3D model
  paths: `D:/kelvin/oracle/text-vars/pcb_boards.txt`.
- The VCS functions run the `git` program; HEAD is read from the `.git` files. KiCad uses libgit2.
- The VCS context is a field of the evaluator (`set_vcs_context`), not a thread-local value.
- Dates and times are UTC: the port has no time zone database.
- A token longer than 255 bytes is cut at a character boundary.
- `NET_CLASS(pad)` reads the net class that `set_project` computes from the project's net settings; without a project
  it is `Default`.

## Kept KiCad behaviour

- `EXPRESSION_EVALUATOR` computes the expression ranges once and does not move them when variables before them are
  replaced.
- The tokenizer leaves line and column advanced after an invalid unit suffix.

## Shared functions

The resolvers that exist before this stream (each a partial port of the same KiCad functions):

- `font::strings::{expand_text_vars, resolve_text_vars}`: `ExpandTextVars`, `ResolveTextVars` (stream font).
- `sch::plot::resolve` (`PlotContext`): `SCH_SYMBOL`, `SCH_SHEET`, `SCHEMATIC`, `SCH_LABEL_BASE`, `SCH_FIELD` resolvers
  for the plotters (streams plot, plot-2 on `t3/plot-item-order`).
- `sch::connectivity::text_vars` (`Design`): the same resolvers for the netlist and ERC (stream sch-connectivity).
- `sch::erc::label_text` (`LabelText`): label resolvers with operating points (stream erc).
- `pcb::text_polygons::shown_text` moved to `pcb::text_vars::shown_text` and is now the full board resolver. Its callers
  (`board_bbox`, `drc::describe`, `drc::geometry`, `drc::text_dims`, `export_gencad_writer`) use it.
- The render crate keeps its own copies (`render/src/pcb/paint/text.rs`, `render/src/sch/context.rs`); they are outside
  this stream's paths.
