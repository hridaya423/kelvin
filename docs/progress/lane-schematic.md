# Lane `schematic`

Brief: `docs/briefs/lane-schematic.md`. Branch `t3/schematic-lane-port`. Build directory `C:/kelvin-build/target-schematic`. Scratch data: `D:/kelvin/schematic`.

## State

Step 0 is done (lane base, 2026-11-18). The eight old branches are merged in the brief's order: library, sch-edit, text-vars, variants, symbol-editor, footprint-assignment, design-blocks, sim; then `dev-next` (`e13d6933`, documents only). Tests at the last code commit `715fe5a`: `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`: 1,193 passed, 0 failed. The app crate was not built (the lane builds the engine, the CLI, and xtask); no app code matches `DocId` exhaustively or builds a struct that the merges changed.

Round 1. Scope library: slices 1 to 3 reported at `431a00d` (gate numbers in `docs/progress/library.md`; tests 1,193 passed, 0 failed). The library no longer blocks the other scopes: its API is on the lane branch. Scope sch-edit: slices 3 (text conversions, justify, autoplace, label swaps, sheet pins, increment) and 4 (the clipboard) reported at `fd2aebd4` (gate numbers in `docs/progress/sch-edit.md`). Scope text-vars: slice 2 (the gate, 35 boards and 433 schematic roots) and the label tokens of slice 3 reported at `ccbdb8a3`. Scope variants: the gate and four fixes reported at `6251fe96` (gate numbers in `docs/progress/variants.md`). Scope symbol-editor: round 1 (symbol properties, library fields, update fields from the parent, save as, export, import, the symbol checker) reported at `13a72c19` (`cargo xtask symbol-edit`: 9 of 9 files equal). Scope footprint-assignment: slice 1 on the library crate reported at `ca4adbb1` (`cargo xtask fp-assign-gate`: 10 projects, 546 components, 0 differences). Scope design-blocks: round 1 (Draw Sheet from Design Block, the gate, the QA tests, two update fixes) reported at the head of the last report (`cargo xtask design-blocks`: equal 59, different 0, failed 0). The ledger rows of all seven scopes are set (rule 14, 122 rows). Scope sim: slice 2 (cursor values, `sim.workbook`,
`sim.update_tuner_value`, the multi-run tuner) reported at `51944ea3`; slice 3 (KIBIS: the IBIS parser, the drivers
and devices, the Ku/Kd extraction, the `<ref>.cache` files of the SPICE exporter) reported at `61b8d6fc`. The
sim rows of the ledger are set. Round 1 is done for all eight scopes.
Scope in work: round 2, sch-edit.


## Step 0: what each WIP commit held

- library (`e99efba`): one line in `crates/render/src/library.rs`: a symbol preview does not draw the page limits. Kept.
- variants (`eeec5ef`): the progress file only (test count 1,033 and "gate numbers: running"). Kept; the gate runs in the variants slice.
- footprint-assignment (`bacb2f4`): two test modules in `sch/cvpcb/associate.rs` (undo and redo of an association, auto-association without libraries, the footprint filter among equivalent footprints). Kept; they run with the tests.
- design-blocks (`c3892ec`): `cloned_footprint` in `core/design_block/pcb.rs` (the footprint copy constructor: fresh field identifiers, no unit information), and `xtask/src/design_blocks_oracle.py` (KiCad's `SaveSelectionAsDesignBlock` through KiCad's `pcbnew` Python module). `cloned_footprint` is kept. The script stays until the design-blocks slice decides whether its gate needs it.

## Merge fixes

- text-vars and variants both ported `BOARD::SetCurrentVariant`, `GetVariantDescription`, and the field `Board::current_variant`. The variants port stays (`pcb/variants/mod.rs`, KiCad's case comparison); `pcb/text_vars.rs` calls it.
- design-blocks annotates power symbols through `annotate_filtered`; sch-edit moved the body of the annotate command to `annotate_symbols` with `AnnotateOptions`. `AnnotateOptions` has the symbol filter now.
- text-vars made a project file without a numeric `meta.version` keep its top-level sheet list as read (empty for `{}`), as `JSON_SETTINGS::LoadFromFile` does. `Engine::open` then opened no schematic for such a project. KiCad's `SCH_EDIT_FRAME::OpenProjectFiles` loads the project's own `.kicad_sch` as the single root when the list is empty; `Engine::open` does the same now. Six sch-edit and design-blocks tests that write `{}` as the project file pass again.
- symbol-editor's `ids` argument had the default `[]`, which `ArgKind::Ids` refuses (a list holds at least one id). The argument is optional now.
- The library manager (`library::LibraryManager`) and sch-edit's and pcb-edit's library lists (`Design::symbol_libraries`, `Design::footprint_libraries`) both exist. The cvpcb port has its own footprint list and pattern matcher (`sch/cvpcb/footprints.rs`, `pattern_match.rs`), which duplicate `library::footprint` and `library::pattern`. The library and footprint-assignment slices replace the duplicates.

## Next three steps

1. Round 2, sch-edit: read the Remaining list of `docs/progress/sch-edit.md` and the sch-edit rows of `docs/parity/`
   that are open or partial; port the next engine actions in KiCad's order, with their gate cases.
2. Round 2, text-vars: the Remaining list of `docs/progress/text-vars.md` (the label tokens left from slice 3).
3. Round 2, symbol-editor: the Remaining list of `docs/progress/symbol-editor.md`.

Orchestrator task for the round 2 sim slice (04:01 on 2026-11-19): settle the `legacy_pot` plot difference (the one
different file of each schematic plot format in lane output's gates), state which side is wrong with the evidence, and
correct it or name the lane that must. Found at 04:10: `D:/kelvin/oracle/plot/gen.sh` copies `*.lib` and `*.mod` since
01:29, and the `default` oracle of all four formats was written again at 01:31 to 01:33; the oracle SVG now holds
"pot" and "k=0.3 r=1k" twice each. The texts are no longer the cause: run the plot comparison of that one file and read
the difference that remains.

## Last report

Round 1, scope sim, slice 3, head `61b8d6fc`. `dev-next` (`8ec3e9ef`) is merged; it has no newer commit.
`cargo run --release -p xtask -- sim-compare` at `61b8d6fc`: KiCad QA simulation tests 19 passed (96 values), 0 failed
(issue16223 passes); the 7 cases that KiCad disables: 4 pass, 3 fail; export checks 5 of 5; workbooks 13 of 13 saved as
KiCad saves them; corpus 31 projects equal (481 vectors identical, 49 within 1e-9, 16 within ngspice tolerances, 6 that
two runs of KiCad's own netlist give differently), 0 different, 1 without a plot, 3 without a KiCad netlist; 30
projects ran every workbook tab, 2 failed (no command, no workbook); IBIS cache files 18 equal to KiCad's, 0 different
(the IBIS demo, issue16223, and a copy of the demo on `ibis_v5_1.ibs` with two waveform pairs and a dynamic clamp
submodel). `netlist-compare spice` and `spicemodel`: 227 equal, 8 different (order only, as before), 6 that KiCad does
not export, 0 that Kelvin fails (was 1). Tests at `61b8d6fc`: 1,319 passed, 0 failed, 2 ignored (engine library
1,200; `test_kibis.cpp` is 4 unit tests). KiCad 10.0.8 ships the ngspice-46 DLL; the console ngspice-46 gives Ku/Kd
tables equal byte for byte. Ledger (rule 14): 21 sim rows set (7 done, 14 partial); the IBIS parser row and the model
library row are done. Open in sim: the GUI rows, and the model dialog's IBIS paths (`ChangePin`, `isPinDiff`).

A stray empty file `D:/kelvin<TAB>mp` (a tab in its name) was made by a shell test; the removal check blocked its
deletion. It holds nothing.

Found on the way (sim and text-vars): the `legacy_pot` texts "pot" and "k=0.3 r=1k" that Kelvin plots and KiCad does
not come from the plot oracle, not from the migration. `D:/kelvin/oracle/plot/gen.sh` copies only `.kicad_sch`,
`.kicad_pro`, `.kicad_prl`, `.kicad_wks`, `.kicad_sym` and `sym-lib-table` files into its private mirror, so KiCad does
not find `pot.lib`, `SIM_LIB_MGR::CreateModel` reports an error, and `MigrateSimModel` falls back to a raw SPICE model
with hidden fields. Kelvin reads the corpus folder, finds `pot.lib`, and makes the library model with visible
`Sim.Name` and `Sim.Params`, as KiCad does when the library is there: `kicad-cli sch export svg` on a full private copy (`D:/kelvin/schematic/legacy-pot-check`) plots both texts. For the plot owner: copy the SPICE library files
(`*.lib`, `*.sub`, `*.mod`, `*.cir`, `*.inc`) into the mirror too, and regenerate that root.
