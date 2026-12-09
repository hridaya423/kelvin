# g-app2 gardening progress

Lane g-app2, branch t3/gardening-g-app2-papp-02-05-06, base t3/g-app merged (aca6ef2c9; carries Papp-01 9285f14db and Papp-04 7e126f6ed). Packages Papp-02, Papp-05, Papp-06, one commit each.

## Done

- Setup: symlink ~/Honey/kelvin-wt/g-app2 -> worktree; merged t3/g-app into the lane branch.
- Read AGENTS.md (loaded), docs/briefs/gardening-executor.md, gardening-scout Hard limits, decisions.md, app.md Summary/Standard verify/Order and Papp-02/Papp-05/Papp-06 in full.
- Baseline (PC): cargo check --workspace --all-targets exit 0 (kelvin-app bin 73 warnings, test 37, all pre-existing); test count 2073.

## Remaining

- Papp-06.

## Evidence

- Papp-02 sites re-found by name. None was already fixed by lane userdata: every site in the package table still dropped its error (userdata fixed backups, settings loads, the symbol editor Saved toast and the Preferences reset, which are not Papp-02 sites). Decisions: titles/messages where the package names none follow neighbouring toasts. restore_user_theme_in returns the first save error (board, then schematic, then gerbview, short-circuiting); its None branch returns a removal error other than NotFound. store_override_item_colors propagates to toggle_override_item_colors, which toasts the error instead of the On/Off toast. The windows test in shell/library_open.rs that calls start_editor also gained .unwrap() (the package lists library_open.rs:114 as a caller; in the current file that line is the test).
- Papp-02 verify (PC): cargo check --workspace --all-targets exit 0, kelvin-app warnings unchanged (bin 73, test 37; sorted warning lines identical to baseline). Count 2073 -> 2045 (-28: adapter 1, common_tests 13, sch_display_flag 2, schematic_color_tests 8, template_list_tests 4). Full kelvin-app suite: lib 21 passed; bin 1965 passed, 2 failed, 51 ignored in 637 s. The 2 failures are load flakes, both pass alone (--test-threads=1): the autoroute 16 ms frame assert (frames 17.5-22.2 ms) and the simulator partial-plot timing assert. Neither changed (another lane owns the wall-clock asserts). cargo xtask comments exit 0. The theme file census test passed inside the suite.
- Papp-02 also deleted the common_tests `text` helper, which only deleted tests used (compiler-clean, no new warning).
- Papp-02 throwaway probes (run on PC, then deleted; session_only guards make both toasts unreachable in cfg(test) builds, so the simulator probe temporarily dropped the path_file guard): save_adapter returned Err for a folder under a regular file (ok); simulator_use_path showed the "Could not save the ngspice path" toast when the write failed (ok).
- Orchestrator ruling for Papp-06 (from the Papp-04 review): keep f3_on_a_board_… (Papp-04 deleted its repeat common_interactive_findnext_…); it is the only test of board Find Next/Previous stepping by key. It did not reach the wrap cases at shell/find_bar.rs:290 (forward wrap) or :293 (backward wrap), so a forward-wrap assert is added to it. The kept the_board_find_bar_walks_… test already reaches :293 and the wrap=false End at :290; the wrap=true forward case at :290 was untested.

- Papp-05: inline test modules extracted unchanged (verified byte-identical after dedent, modulo the named changes) from autosave.rs (723 lines left), shell/palette/menu/sch_tools.rs (902), shell/tools/point_edit.rs (665) and shell/tools/select.rs (845) into autosave/tests.rs, shell/palette/menu/sch_tools/tests.rs, shell/tools/point_edit/tests.rs and shell/tools/select/tests.rs, each leaving `#[cfg(test)] mod tests;`. Local pic_path copies in autosave, point_edit and select replaced by crate::test_ref::pic_project as pic_path. One test deleted (select: the_selection_tool_replaces_a_drawing_tool_…).
- Papp-05 verify (PC): cargo check --workspace --all-targets ok (kelvin-app bin 73, test 37 warnings, unchanged); count 2045 -> 2044 (-1); full suite lib 21 passed, bin 1964 passed, 2 failed, 51 ignored in 560 s; both failures are the 16 ms wall-clock asserts and pass alone (--test-threads=1, 2.72 s and 1.37 s). cargo xtask comments exit 0.
