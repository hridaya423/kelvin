# g-app3 progress

Lane g-app3 (gardening executor). Base t3/g-app (Papp-01 + Papp-04). Packages: Papp-07, Papp-08, Papp-09.

- Setup done: branch t3/g-app3 created from t3/gardening-app-test-cleanup, merged t3/g-app (7e126f6ed), head d847e234b. Symlink ~/Honey/kelvin-wt/g-app3 -> worktree.
- PC via ~/kelvin-build/pc-sh g-app3. C free 42364 MB at start.

## Papp-07 (preferences tests, 45 deleted)
Status: deletions applied locally, PC verify pending. 7 files, 852 lines removed, 4 added (import edits).
Bug-pin audit: all 45 adding commits are feature commits (oldest -S commit + body scan); none names a fixed failure. Borderline considered: b5e3bbacc (test fixes, not product) for the_maintenance_page_has_four_buttons_with_a_label — deleted as C2.
Extra orphan removed beyond package list: `written` in dialogs_extra_tests.rs (only deleted tests called it) plus its imports; compiler-unused imports removed in eeschema/plugin/program/theme_file/toolbar tests.
Files: preferences/appearance.rs, dialogs_extra_tests.rs, eeschema_tests.rs, plugin_tests.rs, program_tests.rs, theme_file_tests.rs, toolbar_tests.rs.

## Papp-08 (outside shell/ and preferences/, part 1, 79 deleted)
Status: not started.

## Papp-09 (outside shell/ and preferences/, part 2, 32 deleted)
Status: not started. Plus plugin_watch.rs time-assert removal per wall-clock ruling.

## Skipped (bug pins)
None recorded yet.
