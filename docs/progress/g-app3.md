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
Status: not started. Plus plugin_watch.rs time-assert removal per wall-clock ruling.

## Skipped (bug pins)
None recorded yet.
