# test-cut tc-app1 (crate kelvin-app)

Base: v02 merge commit 10e46f52c, branch t3/tc-app1.
Tests before: 1574 (`cargo test -p kelvin-app -- --list` on PC). After: 1243. Fall 331 = 287 nuked + 44 merge members folded (63 members into 19 table tests). 1 rescue, 1 merge member kept apart (below). 22 slow-tier tests gained `release: ` ignore reasons.

## Rescued (kept despite NUKE verdict)

- `crates/app/src/remote_panel/tests.rs::the_panel_opens_without_a_web_view_and_sends_nothing_before_the_user_asks` — safety rule: the request closure panics on any request before the user asks (test-cut rescue clause: a closure that panics on any request).

## Merge member kept apart

- `crates/app/src/canvas/wheel.rs::a_precise_scroll_pans_and_command_scroll_zooms_on_macos_while_a_notched_wheel_keeps_the_scroll_settings` — `#[cfg(target_os = "macos")]` member: a table case cannot hold the platform gate. The other two wheel-gestures members merged into `wheel_gestures_cases`.

## Merge groups (19)

autosave-outside-change (3), guides-snap (9), canvas-coast (3), wheel-gestures (2 of 3), gerbview-prefix (4), rules-completion (7), auto-repeat (3), group-selection (3), find-next-marker (3), autoplace-gated-replace (2), edit-queue-equivalence (3), away-queue-equivalence (3), export-dir-priority (2), fp-fields-validation (2), group-promote (2), color-picker-channels (2), inspector-value (6), table-cell-select (2), right-column-no-cut (2).

Each merged test is `<group>_cases` with a `cases` table of `(old_test_name, fn())` closures holding the original bodies verbatim; a panic is re-raised as `"{label}: {message}"`.

## xtask check lists (own files only)

- test-bar: 13 stale entries removed, 2 entries added for the merged tests that carry the fault (`autosave_outside_change_cases` sleeps, `export_dir_priority_cases` drive-letter literal).
- file-size: chooser.rs, dialog_tests.rs, keymap.rs lowered to present lengths.
- swallow: stale `net_navigator_tests.rs::silencer` entry removed.

Unused imports and test-only helpers orphaned by the deletions were removed (compiler warnings on PC).
