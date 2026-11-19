# Lane `schematic`

Brief: `docs/briefs/lane-schematic.md`. Branch `t3/schematic-lane-port`. Build directory `C:/kelvin-build/target-schematic`. Scratch data: `D:/kelvin/schematic`.

## State

Step 0 is done (lane base, 2026-11-18). The eight old branches are merged in the brief's order: library, sch-edit, text-vars, variants, symbol-editor, footprint-assignment, design-blocks, sim; then `dev-next` (`e13d6933`, documents only). Tests at the last code commit `715fe5a`: `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`: 1,193 passed, 0 failed. The app crate was not built (the lane builds the engine, the CLI, and xtask); no app code matches `DocId` exhaustively or builds a struct that the merges changed.

Round 1. Scope library: slices 1 to 3 reported at `431a00d` (gate numbers in `docs/progress/library.md`; tests 1,193 passed, 0 failed). The library no longer blocks the other scopes: its API is on the lane branch. Scope sch-edit: slices 3 (text conversions, justify, autoplace, label swaps, sheet pins, increment) and 4 (the clipboard) reported at `fd2aebd4` (gate numbers in `docs/progress/sch-edit.md`). Scope text-vars: slice 2 (the gate, 35 boards and 433 schematic roots) and the label tokens of slice 3 reported at `ccbdb8a3`. Scope variants: the gate and four fixes reported at `6251fe96` (gate numbers in `docs/progress/variants.md`). Scope symbol-editor: round 1 (symbol properties, library fields, update fields from the parent, save as, export, import, the symbol checker) reported at `13a72c19` (`cargo xtask symbol-edit`: 9 of 9 files equal). Scope footprint-assignment: slice 1 on the library crate reported at `ca4adbb1` (`cargo xtask fp-assign-gate`: 10 projects, 546 components, 0 differences). Scope design-blocks: round 1 (Draw Sheet from Design Block, the gate, the QA tests, two update fixes) reported at the head of the last report (`cargo xtask design-blocks`: equal 59, different 0, failed 0). The ledger rows of all seven scopes are set (rule 14, 122 rows). Scope sim: slice 2 (cursor values, `sim.workbook`,
`sim.update_tuner_value`, the multi-run tuner) reported at `51944ea3`; the sim rows of the ledger are set (23 rows).
Scope in work: sim slice 3, kibis.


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

1. sim slice 3: port `eeschema/sim/kibis/ibis_parser.h` and `.cpp` (the IBIS types and checks, then `IbisParser`) to
   `crates/engine/src/sim/kibis/`, with `Severity::Action` for `RPT_SEVERITY_ACTION`; the QA test
   `qa/tests/spice/test_kibis.cpp` (Load_v1_1, Load_v5_1, Load_v4_1_SeriesPinMapping) becomes the unit test.
2. sim slice 3: port `kibis.h` and `kibis.cpp` (KIBIS, the drivers; the Ku/Kd extraction runs ngspice through
   `sim/simulator/ngspice.rs`), then `sim_model_ibis.cpp` into `sim/ibis.rs`; the sim-compare cases issue16223 and
   `demos/simulation/ibis` are the gate.
3. Round 2: the remaining lists of sch-edit, text-vars and symbol-editor, in that order.

## Last report

Round 1, scope sim, slice 2, head `51944ea3`. `dev-next` (`8ec3e9ef`) is merged; it has no newer commit.
`cargo run --release -p xtask -- sim-compare` at `526a8cfe`: KiCad QA simulation tests 18 passed (94 values), 1 failed
(issue16223, IBIS: slice 3); export checks 5 of 5; corpus 30 projects equal (469 vectors identical, 49 within 1e-9, 16
within ngspice tolerances, 6 that two runs of KiCad's own netlist give differently), 1 different (ibis: slice 3);
workbooks 13 of 13 saved as KiCad saves them; 29 projects ran every workbook tab. Tests at `51944ea3`: 1,315 passed, 0
failed, 2 ignored (engine library 1,196). New: `sim.update_tuner_value` (the port of `UpdateTunerValue`), the
multi-run tuner with `kelvin sch sim --multi-run`, the gate rule for TRNOISE (ngspice-46 seeds it from the clock).
Ledger (rule 14): 23 sim rows set (5 done, 18 partial); the GUI-only rows and the IBIS parser row (slice 3) are unchanged.

Found on the way (sim and text-vars): the `legacy_pot` texts "pot" and "k=0.3 r=1k" that Kelvin plots and KiCad does
not come from the plot oracle, not from the migration. `D:/kelvin/oracle/plot/gen.sh` copies only `.kicad_sch`,
`.kicad_pro`, `.kicad_prl`, `.kicad_wks`, `.kicad_sym` and `sym-lib-table` files into its private mirror, so KiCad does
not find `pot.lib`, `SIM_LIB_MGR::CreateModel` reports an error, and `MigrateSimModel` falls back to a raw SPICE model
with hidden fields. Kelvin reads the corpus folder, finds `pot.lib`, and makes the library model with visible
`Sim.Name` and `Sim.Params`, as KiCad does when the library is there: `kicad-cli sch export svg` on a full private copy (`D:/kelvin/schematic/legacy-pot-check`) plots both texts. For the plot owner: copy the SPICE library files
(`*.lib`, `*.sub`, `*.mod`, `*.cir`, `*.inc`) into the mirror too, and regenerate that root.
