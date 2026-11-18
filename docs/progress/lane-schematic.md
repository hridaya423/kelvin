# Lane `schematic`

Brief: `docs/briefs/lane-schematic.md`. Branch `t3/schematic-lane-port`. Build directory `C:/kelvin-build/target-schematic`. Scratch data: `D:/kelvin/schematic`.

## State

Step 0 is done (lane base, 2026-11-18). The eight old branches are merged in the brief's order: library, sch-edit, text-vars, variants, symbol-editor, footprint-assignment, design-blocks, sim; then `dev-next` (`e13d6933`, documents only). Tests at the last code commit `715fe5a`: `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`: 1,193 passed, 0 failed. The app crate was not built (the lane builds the engine, the CLI, and xtask); no app code matches `DocId` exhaustively or builds a struct that the merges changed.

Round 1. Scope library: slices 1 to 3 reported at `431a00d` (gate numbers in `docs/progress/library.md`; tests 1,193 passed, 0 failed). The library no longer blocks the other scopes: its API is on the lane branch. Scope in work: sch-edit.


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

1. sch-edit slice 2: duplicate and paste with re-annotation, sheet pin sync, text and label conversions, the rest of "Remaining" in `docs/progress/sch-edit.md`; report.
2. text-vars: run its gate (`cargo xtask text-vars sch|pcb`), report slice 1.
3. variants: run `cargo xtask variants`, report.

## Last report

Round 1, scope library, head `431a00d`: `library-load` 0 failures (223 symbol libraries, 22,911 symbols; 155 footprint libraries, 15,468 footprints); 40 searches, slowest 76 ms; 12 previews judged; one library path in the engine; tests 1,193 passed, 0 failed.
