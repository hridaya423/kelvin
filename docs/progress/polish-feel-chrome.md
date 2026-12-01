# Polish wave 6: feel of the chrome (agent PH)

Branch `polish/feel-chrome`, from `dev` at `13a380db9` (the start commit). Build directory `C:/kelvin-build/target-speed-undo`, profile `perf`, scratch `C:/kelvin-build/tmp-polish-feel`.

Pictures: `D:/kelvin/polish/feel-chrome/` (`before/`, `after/`, `compare/`). Start binary: `D:/kelvin/polish/feel-chrome/bin-start/kelvin-app.exe`. Tools: `C:/kelvin-build/tmp-polish-feel/tools` (`feel.py` runs the app headless with `--strip` and writes a labelled sheet of every frame, `jobs.py` holds the interactions, `compare.py` stacks before and after, `idle.sh` counts frames at rest).

## What the user does here

A designer works for hours with the pointer on the canvas and the other hand on the keyboard. The chrome (toolbars, panels, inspector, checks, dialogs) is used in short visits: press a button, pick a row, type a number, read the answer. Each visit must feel certain: the control answers in the same frame, the state of every control is readable, and nothing moves that the user did not cause. Motion explains rare changes only. A key never animates.

## Items

| # | Item | State |
| --- | --- | --- |
| 1 | States | code written, not built (disk floor) |
| 2 | Motion that exists | listed; token test written, not run |
| 3 | Small places where motion explains | code written, not built |
| 4 | Details of touch | code written, not built |

## Blocker log

The build needs 21 GB free on drive C. Drive C held 19.3 GB at the last check (the user's other project fills it); drive D held 22.3 GB, under its 25 GB floor. No cargo command has run since the baseline build. All edits below are uncompiled until the floor is met.

## State table (what the code now does)

Columns: rest, hover, pressed, focused, selected, disabled, busy, error. `ok` = exists and differs from its neighbours; `fixed` = this branch changed it; `n/a` = the state does not exist for the control. Kit controls are shown by the scene `control-states` (forced states). App-built controls are captured as frame strips.

| Control | Rest | Hover | Pressed | Focused | Selected | Disabled | Busy | Error |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Primary, secondary, quiet, danger button (kit) | ok | ok | fixed (token `kit.c.pressed`, 15% ink) | ok | n/a | ok (tooltip kept) | ok (Loading) | n/a |
| Icon button (kit) | ok | ok | fixed | ok | n/a | ok | n/a | n/a |
| Toolbar tool button, tab, view switch (app) | ok | ok | fixed (`.press(c.pressed)` added) | ok | ok | ok | n/a | n/a |
| Layer row, eye, tree row, list row (app) | ok | ok | fixed (had no press) | ok | ok | n/a | n/a | n/a |
| Checkbox, switch, radio (kit) | ok | ok | ok | ok | ok | ok | n/a | n/a |
| Text field, number field (kit) | ok | ok | n/a | ok | n/a | ok | n/a | ok |
| Segment (kit) | ok | ok | ok | ok | ok | ok | n/a | n/a |
| Progress (kit) | ok | n/a | n/a | n/a | n/a | n/a | fixed (shows after 100 ms) | n/a |
| Run check button | ok | ok | fixed | ok | n/a | fixed (tooltip names the reason) | ok | n/a |
| Chooser OK, Design Blocks Place | ok | ok | ok | ok | n/a | fixed (tooltip names the reason) | n/a | n/a |
| Opacity and blend sliders | ok | ok | ok | ok | n/a | n/a | n/a | n/a (cursor now a grab hand: fixed) |
| Toast | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |

Rule enforced by test: every `.hover(..)` in app code comes with a `.press(..)` in the same chain (`every_hover_overlay_comes_with_a_press_overlay`). 152 sites were fixed in 75 files.

## Motion list

Rules: none on a key or a frequent action; rare motion under 200 ms, ease-out, from the trigger, interruptible, never from scale 0. One set of tokens in `theme/motion.rs`.

| Motion | Trigger | Frequency | Duration and curve | Verdict |
| --- | --- | --- | --- | --- |
| Zoom fit, zoom objects, zoom selection, zoom in/out | key | frequent | was spring 0.16 s | removed for keys (`by_key`: jump); kept for pointer and menu |
| Go to violation (Checks click) | pointer | frequent | spring `SLOW` | changed: `SLOW` is now 0.18 s, no bounce |
| Go to violation (Checks arrow keys) | key | frequent | spring `SLOW` | open: no key flag in that path (see findings) |
| Toast arrive | pointer-caused | rare | rise 8 px, `MODERATE` | kept |
| Toast arrive from a key | key | rare | none | kept instant |
| Toast leave on timer | timer | rare | none (popped out) | added: leave fade via `tx.animated()` in `poll` |
| Toast restack | toast leaves | rare | none | added: `.motion(MODERATE)` on the surface |
| Checks progress block | run starts | rare | none, overlapped text | changed: appears after 100 ms (`BUSY_AFTER`), fade in only (`enter_only`), note and results use `at_once` |
| Menu, palette, view switch, tooltip | pointer | frequent | none or 0.08 s | kept instant |
| Panel collapse, expand | pointer | rare | `MODERATE` fade of keyed faces | kept; key path instant |
| Disclosure rows | pointer | rare | `MODERATE` / `MODERATE_EXIT` | kept |
| Dialogs (Rune default) | pointer | rare | 0.2 s in, 0.15 s out | kept (see findings) |
| Idle | none | none | none | verified zero presented frames over 5 s on the baseline |

Token test: `every_motion_token_settles_inside_200_ms_without_overshoot` and `motion_durations_and_curves_come_from_the_theme` in `theme/tests.rs`.

## Touch details

| Detail | Result |
| --- | --- |
| Tooltip delay and position | checked on the baseline: 0.2 s, below the control; first opens after delay, the next at once. No change. |
| Press-drag-release menus | not available: context menus open on release. Recorded. |
| Submenus on diagonal moves | submenus open on click and stay open. Hover-open is not built. Recorded. |
| Scroll position and selected row on list update | not verified by strip. Recorded. |
| Number fields | arrows step (0.1 mm, 0.01 in, 1 mil, 1 otherwise), Shift steps ten times, expressions are left alone. Inspector field and palette number fields. Wheel: Rune scrolls the page; no field reads the wheel. |
| Splitter double-click | n/a: the app has no splitter. |
| Label click focuses field | fixed in palette forms and dialog rows. |
| Tabular figures | already in use for changing numbers (`ty::FIGURE`). |
| Cursor | opacity and blend sliders use the grab hand. |

## Remaining work

1. Free 21 GB on drive C, then build, run the theme and number_step tests, fix compile errors, commit.
2. Capture the after strips and the `control-states` sheet; judge them; copy to `D:/kelvin/polish/feel-chrome/after/`.
3. Idle frame count, pan and drag frames (ABBA, both adapters), `snaps.py` on both adapters.
4. `cargo check --profile perf --workspace --all-targets`, the whole kelvin-app suite, comments check.
