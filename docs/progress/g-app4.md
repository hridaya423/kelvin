# Gardening lane g-app4: Papp-10 to Papp-13

Base: `t3/g-app` (`7e126f6ed`, Papp-01 + Papp-04), merged into `t3/g-app4` at `a4c256d0d`.
Builds on the Windows PC through `pc-sh g-app4` (target `C:/kelvin-build/target-v02-g-app4`).

## Pre-commit (before any package)

`a13fa8a03`: copied the three `NOT_IN_KELVIN` lists into `docs/parity/toolbar-gaps.md`
(board 5, schematic 3, footprint 1). The board test file was already deleted by Papp-04,
so its list was recovered from `9285f14db`.

## Bug-pin check (before deleting any test)

For every test the packages name, the oldest commit adding it was read
(`git log --reverse -S<name>`). Skipped, kept:

- Papp-10: `audit_fix_tests::the_selection_menu_is_a_row_of_small_groups_that_repeat_nothing_of_the_other_menus`
  and `the_empty_gerber_view_shows_no_tool_strip` stay, with helpers `picks` and `longest`.
  Both were added by `848140872` ("Polish audit 2 fixes") as pins for findings G5 and G20.
- Papp-11: two keyword hits were false positives on the word "repair" in feature commits
  (`2d247c568` sync-compare repair part; `c3ff7162c` Repair Footprint ledger notes).
  The tests walk through the features those commits add; deleted as packaged.
- Papp-12, Papp-13: no hits.

## Baseline (merged base, PC run)

- `cargo test -p kelvin-app -- --list`: 2073.
- `cargo check --workspace --all-targets`: exit 0. `cargo xtask comments`: 0. `cargo xtask action-audit`: 0.
- Full `cargo test -p kelvin-app`: 1994 passed, 1 failed, 51 ignored (bin target).
  Failure: `shell::tools::route::autoroute::tests::frames_run_under_16_ms_and_esc_stops_while_an_autoroute_routes_beside_them` (wall-clock test; Papp-13 removes its 16 ms assert).

## Packages

### Papp-10: shell tests part 1

- Deleted 67 tests (package names 69; 2 kept as bug pins above, with helpers `picks`/`longest`).
- Removed `println!` lines in 9 kept tests; variables only the prints used got `_` prefixes (RHS kept).
- `fn pic_path`/`fn board` replaced by `crate::test_ref` helpers in 5 files.
- `shell/mod.rs`: added missing `#[cfg(test)]` to `mod board_group_tests;` (the one file whose
  declaration lacked it; without it the shared helper does not resolve in the bin target).
- Unused imports the deletions orphaned removed per compiler warnings (checks/*_tests,
  chrome_feel_tests, board_display_tests, assign_tests).
- Removed whole test module in `shell/background_jobs.rs`.
- Verify (PC): list 2006 (2073 − 67); check exit 0, no new app warnings (diff vs base list shows
  only removals; one `pcb.rs` pair swap is an interleaved-output pairing artifact);
  comments 0; action-audit 0 (709 provable / 185 present-without-test / 14 absent).
- Full tests: 1926 passed, 2 failed, 51 ignored. Both failures are wall-clock flakes in files
  this package does not touch: `frames_run_under_16_ms...` (also failed on base) and
  `route_autoroute_tests::the_press_of_autoroute_and_the_frames_beside_the_route_stay_under_a_frame_of_work`
  (19.66 ms frame under full-suite load). Both pass isolated (4.57 s and 1.67 s reruns).

### Papp-11: shell tests part 2

- Deleted 41 tests, helpers (`names`, `MODEL`, `KICAD_TOOLBAR`, `NOT_IN_KELVIN`, `orientations`
  in footprint_toolbar_tests; `shown` in hierarchy.rs, found dead by the compiler), and the
  `println!` lines in focus_tests (2 tests). Shared pic helpers in 13 files.
- Strengthened `engine_away_tests` (both): count corpus projects that ran, assert > 0.
  Mutation: removed both `ran += 1;` lines; each test failed at its new assert
  (engine_away_tests.rs:375 and :426). Restored.
- Strengthened `import.rs` whole-path test: dropped the `read_dir().count() > 2` branch.
  The import writes no board file; it writes `Scanning T-easyedapro.kicad_sym` and
  `sym-lib-table` and overwrites `p.kicad_sch` (probe run listed the directory).
  Assert now names the `.kicad_sym` file. Mutation: inverted the `sch_id` filter
  (`!id.is_empty()` → `id.is_empty()`, import.rs:101); test failed at the assert. Restored.
- Engine note: the delete script's const handling stopped at the `;` inside `[&str; 51]`;
  fixed to track bracket depth, restored footprint_toolbar_tests.rs and re-applied.
- Verify (PC): list 1965 (2006 − 41); check exit 0; comments 0; action-audit 0
  (703 / 191 / 14). Full tests: 1885 passed, 2 failed, 51 ignored.
  Failures: the import test above (before the exact-file correction) and the known
  `frames_run_under_16_ms` flake.
- New warning left by design: `place_board_block` in shell/tools/mod.rs is now unused;
  Papp-03 owns its deletion (its text runs after Papp-10/Papp-11).

### Papp-12: shell tests part 3

- Deleted 69 tests, listed helpers, `println!` none in this package. Shared pic helpers in
  13 files (one per `fn pic_path`/`fn board` line; two files had two replacements).
- Compiler-found follow-ons in owned files: 9 dead scaffold fns in
  inspector/item_dialog_tests.rs (bus, global_label, junction, rectangle, rows, table,
  text, text_box, wire) and both `names` helpers in palette/menubar.rs deleted; unused
  imports removed (item_dialog_tests, models_panel_tests, language_tests).
- Strengthened net_navigator find-net test: exact one-net list instead of `len() < 40`.
  Mutation: cleared the filter in `find_net` (net_navigator.rs:208); test failed at the
  assert. Restored. Passes again.
- Strengthened board-statistics test: written file equals panel report. The file differs
  only by CRLF translation (`richio::write_text` on Windows), so the assert normalises
  `\r\n` → `\n` and compares exactly. Mutation: wrote empty bytes
  (board_statistics/mod.rs:91); test failed. Restored. Passes again.
- Kiway strengthen NOT landed: the scout's unconditional `assert!(!holds_other_unit)`
  fails on this corpus (first candidate U201 holds its other unit), and for the
  holds-nothing candidate (U301) `pin_of` still returns the other unit's pin through its
  unit-0 fallback (demo pins lack lib linkage). Probe output recorded in the lane log.
  Kept the original conditional assert; only dropped `let _ = symbol_id` (binding renamed
  `_symbol_id`). Fixing `pin_of` is a behaviour change outside this package.
- Verify (PC): list 1896 (1965 − 69); check exit 0; comments 0; action-audit 0
  (698 / 196 / 14). Full tests: 1814 passed, 4 failed, 51 ignored: the kiway and statistics
  strengthens above (fixed and re-verified individually), the known `frames_run_under_16_ms`
  flake, and `simulator_tests::the_plot_fills_while_the_run_goes...` (timing flake in an
  untouched file; passes isolated in 14.5 s; see Papp-13 note).
- Remaining new-vs-base warnings: `place_board_block` (Papp-03's) and the pcb.rs pairing
  artifact present since Papp-10.
