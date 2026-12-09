# g-app2 gardening progress

Lane g-app2, branch t3/gardening-g-app2-papp-02-05-06, base t3/g-app merged (aca6ef2c9; carries Papp-01 9285f14db and Papp-04 7e126f6ed). Packages Papp-02, Papp-05, Papp-06, one commit each.

## Done

- Setup: symlink ~/Honey/kelvin-wt/g-app2 -> worktree; merged t3/g-app into the lane branch.
- Read AGENTS.md (loaded), docs/briefs/gardening-executor.md, gardening-scout Hard limits, decisions.md, app.md Summary/Standard verify/Order and Papp-02/Papp-05/Papp-06 in full.
- Baseline (PC): cargo check --workspace --all-targets exit 0 (kelvin-app bin 73 warnings, test 37, all pre-existing); test count 2073.

## Remaining

- Papp-05, Papp-06.

## Evidence

- Papp-02 sites re-found by name. None was already fixed by lane userdata: every site in the package table still dropped its error (userdata fixed backups, settings loads, the symbol editor Saved toast and the Preferences reset, which are not Papp-02 sites). Decisions: titles/messages where the package names none follow neighbouring toasts. restore_user_theme_in returns the first save error (board, then schematic, then gerbview, short-circuiting); its None branch returns a removal error other than NotFound. store_override_item_colors propagates to toggle_override_item_colors, which toasts the error instead of the On/Off toast. The windows test in shell/library_open.rs that calls start_editor also gained .unwrap() (the package lists library_open.rs:114 as a caller; in the current file that line is the test).
- Papp-02 verify (PC): cargo check --workspace --all-targets exit 0, kelvin-app warnings unchanged (bin 73, test 37; sorted warning lines identical to baseline). Count 2073 -> 2045 (-28: adapter 1, common_tests 13, sch_display_flag 2, schematic_color_tests 8, template_list_tests 4). Full kelvin-app suite: lib 21 passed; bin 1965 passed, 2 failed, 51 ignored in 637 s. The 2 failures are load flakes, both pass alone (--test-threads=1): the autoroute 16 ms frame assert (frames 17.5-22.2 ms) and the simulator partial-plot timing assert. Neither changed (another lane owns the wall-clock asserts). cargo xtask comments exit 0. The theme file census test passed inside the suite.
- Papp-02 also deleted the common_tests `text` helper, which only deleted tests used (compiler-clean, no new warning).

