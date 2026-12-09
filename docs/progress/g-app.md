# g-app gardening progress

Lane g-app, branch t3/g-app, base b83877a0d (v02). Packages Papp-01 then Papp-04, one commit each.

## Done

- Setup: branch t3/g-app, symlink ~/Honey/kelvin-wt/g-app -> worktree.
- Read AGENTS.md, gardening-executor brief, gardening-scout Hard limits, decisions.md, app.md Summary/Standard verify/Order/Papp-01/Papp-04.

## Remaining

- Papp-01 shared test helpers + 3 failing tests diagnosis.
- Papp-04 scene table move + dead test files.
- Verify each on PC via pc-sh g-app.

## Evidence

- Baseline (PC, base b83877a0d): test count 2109. an_edited_plugin_reaches_the_open_panel FAILED left (2, "R1") right (3, "R1"). a_preview_of_older_parameters_or_an_older_design_is_dropped FAILED index out of bounds len 1 index 1 at preview_tests.rs:95. a_move_drop_carried_on_the_command_thread_draws_what_a_carry_on_the_frame_draws ok.
- Root cause for first two: f587d9c66 changed the plugin scaffold manifest/entry (removed grid_mm param, refs default *), after both tests were written (41641c76d). Production adopt/preview code is correct; fixtures stale.
- Papp-01 fixes: expectation 3 -> 2 in plugins/tests.rs; previewing() in preview_tests.rs appends the old grid_mm length_mm param (default 1.27) so fields[1] and SAYS work again. Engine-away test passes unchanged, kept as is.
- Papp-01 targeted verify (PC): cargo check --workspace --all-targets ok, kelvin-app warnings unchanged (bin 86, test 37); count 2109 unchanged; cargo xtask comments 0; edited + engine-away exact tests ok; all 6 preview tests ok.
- Mutations (PC, each seen FAILED then restored): params.rs:91 `field.text = TextEdit::new(kept.text.text.clone())` -> String::new() made edited-plugin test fail left (2, ""). preview.rs take_preview guard `!=` -> `==` at line 165 made preview-stale test fail left None right Some("110130000 2.5").
- Full kelvin-app suite for Papp-01 (PC): ok. lib 21 passed, bin 2031 passed / 51 ignored, first_picture 1, plugin_watch 5, doc-tests 0; 0 failed. Count 2109 before and after.
- Papp-01 committed next (see git log).
