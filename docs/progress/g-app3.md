# g-app3 progress

Lane g-app3 (gardening executor). Base t3/g-app (Papp-01 + Papp-04). Packages: Papp-07, Papp-08, Papp-09.

- Setup done: branch t3/g-app3 created from t3/gardening-app-test-cleanup, merged t3/g-app (7e126f6ed), head d847e234b. Symlink ~/Honey/kelvin-wt/g-app3 -> worktree.
- PC via ~/kelvin-build/pc-sh g-app3. C free 42364 MB at start.

## Papp-07 (preferences tests, 45 deleted)
Status: DONE, committed 8a2f9ccd0. Verified on PC: check exit 0, no warnings in touched files (bin test 38 warnings after orphan fix); comments exit 0; count 2073 -> 2028 (-45 exact); full test 1947 passed, 3 failed under load (agentbar timeout, autoroute 16 ms frame, simulator plot sampling) — all 3 pass alone, reported not changed. plugin_watch target run alone: 5 passed.
Bug-pin audit: all 45 adding commits are feature commits (oldest -S commit + body scan); none names a fixed failure. Borderline considered: b5e3bbacc (test fixes, not product) for the_maintenance_page_has_four_buttons_with_a_label — deleted as C2.
Extra orphan removed beyond package list: `written` in dialogs_extra_tests.rs (only deleted tests called it) plus its imports; compiler-unused imports removed in eeschema/plugin/program/theme_file/toolbar tests.
Files: preferences/appearance.rs, dialogs_extra_tests.rs, eeschema_tests.rs, plugin_tests.rs, program_tests.rs, theme_file_tests.rs, toolbar_tests.rs.

## Papp-08 (outside shell/ and preferences/, part 1, 79 deleted)
Status: DONE. Verified on PC: check exit 0, bin-test warnings 39 (15 duplicates; unique 24 = Papp-07 baseline; set-diff vs Papp-07 check adds nothing new except the pre-existing navlib unsafe warning shifted by removed lines); comments exit 0; count 2028 -> 1949 (-79 exact); full test 1871 passed, 1 failed under load (engine_away move-drop, opened project in 19.7 s under load; passes alone in 0.94 s), 51 ignored.
Strengthens (printed once on PC, pinned, mutation-checked, mutations restored):
- electrical_spacing_iec60664: assert_eq CLEARANCE "0.15", CREEPAGE "0.56" (raw calc.spacing_iec60664 g() values printed identical). Mutation: CREEPAGE key creepage_mm -> clearance_mm in distances(); failed left "0.15" right "0.56".
- resistor_calculator: assert_eq SOLUTIONS[0] "220R + 3K3" / "+0.57" for required 3.5 (E6 default). Mutation: two_resistors -> three_resistors in calculate(); failed left "100R + 100R + 3K3".
- gerbview export test: assert drawings on F_Cu == 2 and tracks on F_Cu == 1 (printed counts drawings=2 tracks=1 zones=0, all on F_Cu). Mutation: engine export_copper_item layer +1 in export_to_pcbnew.rs:614; failed left 0 right 2 (file-text compare still passed, as expected).
Follow-ons beyond package file list: deleted orphan helper toolbar_actions in shell/kicad_source.rs (only the two deleted gerbview tool-strip tests called it; action_id/read still used elsewhere); compiler-unused imports removed in navlib/tests, job_settings/tests, control_tests, drawing_sheet_editor/tests, gerbview/tests, remote_panel/tests. Whole files deleted: check_job/tests.rs (4), generators_dialog/tests.rs (3) with their mod lines. Whole test modules deleted: calculator/help.rs, calculator/lists.rs, calculator/panels/eseries_display.rs, calculator/panels/mod.rs, fp_fields/pick.rs. navlib/tests pic_path replaced with shared helper (package line). Bug-pin audit: all 79 adding commits are feature commits; none skipped.

## Papp-09 (outside shell/ and preferences/, part 2, 32 deleted)
Status: DONE. Verified on PC: check exit 0, bin-test warnings 43 (19 duplicates; unique 24 = baseline); comments exit 0; count 1949 -> 1917 (-32 exact); full test ALL PASS: main 1840 passed 0 failed 51 ignored, lib 20 passed, plugin_watch 5 passed, 1 passed (first_picture), doc 0. plugin_watch target also run alone: 5 passed.
plugin_watch.rs (task ruling over package): removed every elapsed-time assert (50 ms hot, 600 ms idle-edit, 50 ms after wake, 250 ms drop-guard converted to a 250-iteration bounded wait ending in strong_count == 1, scans-per-second rate assert reduced to scans >= 1 liveness) and every println; behaviour asserts in read_after kept verbatim; read_after returns (); three test names dropped their time claims (an_ordinary_edit_reaches_a_hot_watcher, the_first_edit_to_an_idle_watcher_is_read, an_idle_watcher_scans). No test asserted only time, so none deleted (count delta stays 32).
Strengthens (printed once on PC where values were needed, pinned, mutation-checked, mutations restored):
- export_symbol_as_svg: path count == 40 and contains "M1.5593 2.4892" (first pin segment of Device:R; printed len=3643 path=40). Mutation: engine sym_export export_unit loop `[true, false]` -> `[false; 0]`; failed left 0 right 40.
- a_new_symbol_library_asks_for_the_table: both branches fixed. Without user table (protected test settings): no question, library created in project table at once. With user table: temp config (10.0/sym-lib-table) via KICAD_CONFIG_HOME in a CHILD process (self-spawn with KELVIN_NEW_SYMBOL_LIBRARY_WITH_TABLE), question opens, nothing created. Mutation: `if global` -> `if !global` in library_file_chosen; failed "without a user table no question opens". (First version set env in-process: it broke parallel symbol_editor tests whose opens fell in the env window — 5 failures in full run, module run reproduced mass failures. Child-process version: module run 49 passed 0 failed.)
- import_symbol_lists: assert_eq len == before + 1 (436 -> 437) and symbol TLINE present (Transmission_Line.kicad_sym holds exactly one top-level symbol). Mutation: names -> Vec::new() at the conflict-free import call; failed left 436 right 437.
- viewer3d board test: model_vertices == 172 with the TO-92 model, 0 with models cleared, with > without, body vertices equal (4098 both; printed). Mutation: scene.models = BTreeMap::new() instead of load_3d_models; failed left 0 right 172.
Also: expand_all eprintln + its timer removed; rule_editor/tests pic_path replaced with shared helper (package line); compiler-unused imports removed in remote_symbols/tests and render_job/tests. Bug-pin audit: all 32 adding commits are feature commits; none skipped.

## Review fixes (one commit on top of ca157b4ef)
Requested by Sonnet review of Papp-08/Papp-09. All items done:
1. Jobset broken-file half restored as kicad_control_openjobset_with_a_broken_file_opens_no_editor_and_reports_why (control_tests.rs). Mutation: load() Err arm opens an empty editor; test failed (editor.is_none assert).
2. a_login_that_cannot_open_the_browser_answers_with_the_error restored verbatim (remote_panel/tests.rs, open_provider import back). Mutation: LOGIN_FAILED -> LOGIN_BROKEN in remote_panel/mod.rs; test failed.
3. the_embedded_files_page_stages... restored verbatim (setup/tests.rs). Mutation: setup_embedded_add stages nothing; test failed.
4. plugin_watch wake test rewritten: scans delta >= 8 one second after wake() (hot 25 ms vs idle 500 ms), interrupt read kept. Mutation: wake() empty body; isolated run failed at plugin_watch.rs:56. (In the batch run it was masked by the IDLE_EVERY mutation applied at the same time; isolated re-run caught it, so the test stays.)
5. plugin_watch idle test: restored scans <= 3*elapsed_seconds + old name. Mutation: IDLE_EVERY 500 -> 2 ms; test failed at plugin_watch.rs:85.
6. BOM continue test restored verbatim (continue_after_the_question...; mutation bom_dialog_run(true)->(false), failed). Python status test restored verbatim (the_status_line_checks_the_interpreter...; mutation take_python_check discards result, failed).
7. New-library child test: .output() + stdout must contain "1 passed". Mutation re-verified (global invert fails parent branch).
8. shell/kicad_source.rs trailing blank line trimmed.
Verify: check exit 0, bin-test warnings 41 (17 dup, unique 24 = baseline); comments exit 0; count 1917 -> 1922 (+5 restored). Full test clean rerun (started at 29.7 GB free): TEST_EXIT=0, main 1845 passed 0 failed 51 ignored, lib 20 passed, plugin_watch 5 passed, 1 passed. (An earlier launch at 19 GB free was terminated and its orphaned PC run also completed all-pass with identical numbers; the reported run is the clean rerun.)

## Skipped (bug pins)
None recorded yet.
