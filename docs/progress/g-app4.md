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

### Papp-13: shell tests part 4 + wall-clock ruling

- Deleted 66 tests, listed helpers, whole test modules in scene_dir.rs and tools/cursors.rs,
  `println!` lines in 13 kept tests. Shared pic helpers in 19 places.
- Strengthens (each mutated once, seen fail, restored, passes again):
  - plot variant test: asserts the variant SVG contains `VARIANT-VALUE` and the base does
    not (confirmed the SVG carries the text). Break cleared both variant fields in
    shell/plot.rs (`variant_names` and `variant` — read_params fills the singular one);
    test failed at the assert_ne. Restored.
  - select_connection expansion test: searches wires for one whose selection strictly
    grows on a second press, asserts superset-and-larger. Break: early return in
    tools/select.rs `select_connection`. Both select_connection tests failed. Restored.
  - select_connection pins test: after Delete, asserts the symbol owning the sub-selected
    pin still exists (replaces `selected.len() <= before`). Same break as above.
  - simulator plot test: deleted the `kelvin-plot-ac.png` temp-file debris write.
    Break: early return in `simulator_export_schematic` (simulator/export.rs); failed.
  - simulator user-signal test: dropped the syntax-help flag asserts and the
    SPICE_FUNCTIONS restate; renamed to `..._and_an_empty_text_takes_it_away`.
    Break: removed `editing_signal = Some(at)` (simulator/mod.rs); failed.
  - pad tool test: places via the tool's `primary` click instead of `engine_call(place_call)`.
    Break: Place arm → None in pad_tool.rs `primary`; failed.
  - grid test: dropped the `for style in [0,1,2]` is_some loop.
    Break: removed the flip in grid_view.rs `toggle`; failed.
  - zone-fill tests (2): fixed 20 s sleeps replaced by a poll on a counting waker
    (30 s cap loop, same idiom as the leak test in that file). Break: `drop(send)`
    instead of sending the fill result (zone_fill.rs); both failed at the final assert.
- Wall-clock ruling (decisions.md): elapsed-time asserts removed, behaviour asserts kept.
  - `tools/route/autoroute.rs` test module: the 16 ms frame assert and its `times`
    collection removed; test renamed `esc_stops_while_an_autoroute_routes_beside_them`.
    Break: removed `run.job.cancel()` in `stop()`; test failed at `job.cancelled()`.
    Hang-guard deadline asserts (60 s/120 s loop caps) kept: they bound waiting loops,
    they are not performance asserts.
  - `tools/route/worker_tests.rs`: four 5 ms asserts removed (three keep their
    `route_lent()` conjunct; the pure-time one goes, the following queue-length assert
    covers the behaviour). The 60 s deadline in `settled()` kept as a hang guard.
  - `zone_fill_tests.rs`: the 50 ms "key returns at once" assert removed.
  - `simulator_tests::the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces`
    (added by the orchestrator): it is in this package's file, but it holds no
    elapsed-time assert — a 10 ms sleep paces its poll loop and the asserts are
    behavioural (progressive trace growth). Nothing removed. It flaked once in the
    Papp-12 full run (stale 61-point traces, then reset) and passes isolated (14.5 s).
- Compiler follow-ons in owned files: dead fns `footprints`/`shown` in
  workspace/recheck_tests.rs; unused imports (sheet_toolbar_tests, sch_highlight_tests,
  tab_state_tests, view_action_tests, settings_events_tests, tools/grid.rs,
  track_via_tests); println-orphaned variables `_`-prefixed or removed
  (recheck_tests, visited_tests, select_actions_tests `started`, worker_tests `runs`).
  One prefix initially hit a used binding (recheck R1 `before`); compile error caught it
  and it was reverted.
- Verify (PC): list 1830 (1896 − 66); `cargo check --workspace --all-targets` exit 0;
  comments 0; action-audit 0 (664 / 230 / 14). Full `cargo test -p kelvin-app`:
  **all targets pass, 0 failed** (bin 1752 passed, 51 ignored). Individual reruns of all
  ten mutated tests pass after restore.
- New-vs-base warnings remaining: `place_board_block` (Papp-03's), the pcb.rs pairing
  artifact, and macro-generated `field_names` in shell/classified.rs (one generated impl
  orphaned by the deletions; the macro itself stays).

## Lane totals

- Tests: 2073 → 1830 listed (−243: 67 + 41 + 69 + 66).
- Commits: toolbar-gaps pre-commit, Papp-10, Papp-11, Papp-12, Papp-13 (see git log).
- Skipped strengthens: kiway pin_of (Papp-12, reason above). Simulator plot_fills
  wall-clock item: no time assert exists to remove (above).

## Review fixes (Sonnet review of Papp-11/12/13)

- Zone-fill polls: `s.waker` is reset to a no-op after `fill_all_zones()` in both tests
  (`send_away` itself calls the waker, engine_away.rs:353), and both assert the counter
  is above 0 after the loop. Mutation: dropped `self.away.is_some() ||` from
  `take_zone_fill` (zone_fill.rs); the away test failed. Restored, passes.
- Quit switch cover restored in `workspace/tests.rs` (second `ask_before_quit` with
  `image_converter = None`; asserts no quit and `active == 0`). Mutation: replaced
  `activate(s, index)` with `index == usize::MAX` (workspace/mod.rs); test failed.
  Restored, passes.
- Restored `manager_tests::the_tree_of_a_project_given_by_a_relative_path_lists_its_folder`
  (pin of f6038d871). Mutation: removed `std::path::absolute` (project_manager/files.rs:39);
  failed. Restored, passes.
- Restored `edit_key_tests::a_unit_change_places_the_fields_again_only_while_the_option_automatically_place_symbol_fields_is_on`
  (pin of e49acc1e6). Mutation: removed `"symbol.set_unit" |` from the arm at
  shell/mod.rs:1771; failed. Restored, passes.
- Restored `recheck_tests::recheck_i2_bom_of_two_projects_in_one_folder_placed_value`
  (BOM first-tab placed value). Mutation: `at("Value")` → `at("ValueX")` (workspace/bom.rs);
  failed. Restored, passes.
- Restored `checks/edit_tests::a_check_rebuilds_the_sheet_only_when_the_sheet_markers_change`
  with helper `probe_the_sheet_scene` (pin of 539538cd4). Mutation:
  `sheet_changed = sheets.markers != markers` → `true` (checks/edit.rs); failed.
  Restored, passes.
- Select-connection pins test: also asserts the wire is gone after Delete (Delete narrowed
  to the wire itself: with pin sub-items in the shown selection, `item.delete` refuses the
  whole batch, so no wire can go with the full selection). Mutation: `if false &&` on the
  Delete guard (shell/mod.rs); failed at "Delete removes the wire of the connection".
  Restored, passes.
- `docs/parity/04-actions-common.md` (toolbar rows, lines 203-204): evidence now points to
  `docs/parity/toolbar-gaps.md` and says the tests were removed on 2026-12-09.
- `route_autoroute_tests.rs`: the frame-work assert (`over.is_empty()`) and its
  `timed`/`held` collection removed; behaviour asserts kept (run starts, press touches no
  `edit:`, cancelled run ends, tracks kept). The two loop deadline asserts (120 s/600 s
  hang guards) remain, as in Papp-13. The renamed esc test
  (`esc_stops_while_an_autoroute_routes_beside_them`) holds no elapsed-time assert
  (both 60 s deadline asserts removed; only a 5 ms pacing sleep remains).
- Dead code left for Papp-03: `drawing_sheet_items` and `field_prims` (shell/pcb.rs:659),
  `place_board_block` (shell/tools/mod.rs), macro-generated `field_names`
  (shell/classified.rs).
- Verify (PC, disk checked ≥25 GB free before starting): list 1834 (1830 + 4 restored);
  check exit 0; comments 0; action-audit 0 (664 / 230 / 14). Full `cargo test -p kelvin-app`:
  1755 passed, 1 failed (bin), 51 ignored. The failure is
  `esc_stops_while_an_autoroute_routes_beside_them` ("the run started ... selected 0",
  the same load flake as the Papp-10 full run); it passes alone in 1.01 s.
