# g-app gardening progress

Lane g-app, branch t3/g-app, base b83877a0d (v02). Packages Papp-01 then Papp-04, one commit each.

## Done

- Setup: branch t3/g-app, symlink ~/Honey/kelvin-wt/g-app -> worktree.
- Read AGENTS.md, gardening-executor brief, gardening-scout Hard limits, decisions.md, app.md Summary/Standard verify/Order/Papp-01/Papp-04.

## Remaining

- None in this lane. Wall-clock test asserts are another package (decisions.md).

## Evidence

- Baseline (PC, base b83877a0d): test count 2109. an_edited_plugin_reaches_the_open_panel FAILED left (2, "R1") right (3, "R1"). a_preview_of_older_parameters_or_an_older_design_is_dropped FAILED index out of bounds len 1 index 1 at preview_tests.rs:95. a_move_drop_carried_on_the_command_thread_draws_what_a_carry_on_the_frame_draws ok.
- Root cause for first two: f587d9c66 changed the plugin scaffold manifest/entry (removed grid_mm param, refs default *), after both tests were written (41641c76d). Production adopt/preview code is correct; fixtures stale.
- Papp-01 fixes: expectation 3 -> 2 in plugins/tests.rs; previewing() in preview_tests.rs appends the old grid_mm length_mm param (default 1.27) so fields[1] and SAYS work again. Engine-away test passes unchanged, kept as is.
- Papp-01 targeted verify (PC): cargo check --workspace --all-targets ok, kelvin-app warnings unchanged (bin 86, test 37); count 2109 unchanged; cargo xtask comments 0; edited + engine-away exact tests ok; all 6 preview tests ok.
- Mutations (PC, each seen FAILED then restored): params.rs:91 `field.text = TextEdit::new(kept.text.text.clone())` -> String::new() made edited-plugin test fail left (2, ""). preview.rs take_preview guard `!=` -> `==` at line 165 made preview-stale test fail left None right Some("110130000 2.5").
- Full kelvin-app suite for Papp-01 (PC): ok. lib 21 passed, bin 2031 passed / 51 ignored, first_picture 1, plugin_watch 5, doc-tests 0; 0 failed. Count 2109 before and after.
- Papp-01 committed next (see git log).
- Papp-01 commit: 9285f14db (43 files with this progress file; code 73 insertions, 171 deletions).
- Papp-04: SCENES (mod.rs lines 3704-6002, 2299 lines) moved unchanged to shell/scene_table.rs headed `use super::*;` (byte-identical block verified against HEAD); `mod scene_table;` + `pub use scene_table::SCENES;` in mod.rs. 14 test files deleted (36 tests) with their mod lines (autoplace had a double #[cfg(test)], removed both). Frame-touch budget: shell/mod.rs file 6->4, whole design 4->3, wait 5 unchanged; shell/scene_table.rs file 2, whole design 1 added; sums per kind unchanged. Grid budget unchanged (the 1 off-grid spacing is outside SCENES).
- Papp-04 targeted verify (PC): cargo check --workspace --all-targets ok; count 2073 (= 2109 - 36); cargo xtask comments 0; cargo xtask action-audit exit 0; theme::tests 18 passed (both censuses).
- Papp-04 full suite (PC): bin 1993 passed, 2 failed, 51 ignored in 430.71 s; lib 21 passed. The 2 failures are wall-clock flakes under PC load (pic_programmer open took 843-1012 ms in that run vs ~104 ms at baseline): frames_run_under_16_ms... (two frames 17.8/18.4 ms over a 16 ms assert at autoroute.rs:303) and a_click_while_routing... (worker_tests.rs:151). Both pass isolated on rerun (2 passed in 0.99 s), and both passed in the Papp-01 full suite. The scene move is byte-identical, so it cannot affect them; removing wall-clock asserts is a separate package per decisions.md. Not re-run in full.
- Warnings in Papp-04 test build: bin 73 (was 86; the deleted unconditional test modules took their dead-code warnings with them), test 37 (unchanged); no warning names scene_table.rs.
