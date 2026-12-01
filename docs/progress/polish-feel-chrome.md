# Polish wave 6: feel of the chrome (agent PH)

Branch `polish/feel-chrome`, from `dev` at `13a380db9` (the start commit). Build directory `C:/kelvin-build/target-speed-undo`, profile `perf`, scratch `C:/kelvin-build/tmp-polish-feel`.

Pictures: `D:/kelvin/polish/feel-chrome/` (`before/`, `after/`, `compare/`). Start binary: `D:/kelvin/polish/feel-chrome/bin-start/kelvin-app.exe`. Tools: `C:/kelvin-build/tmp-polish-feel/tools` (`feel.py` runs the app headless with `--strip` and writes a labelled sheet of every frame, `jobs.py` holds the interactions, `compare.py` stacks before and after, `idle.sh` counts frames at rest).

## What the user does here

A designer works for hours with the pointer on the canvas and the other hand on the keyboard. The chrome (toolbars, panels, inspector, checks, dialogs) is used in short visits: press a button, pick a row, type a number, read the answer. Each visit must feel certain: the control answers in the same frame, the state of every control is readable, and nothing moves that the user did not cause. Motion explains rare changes only. A key never animates.

## Items

| # | Item | State |
| --- | --- | --- |
| 1 | States | done; gallery scene `control-states`; list rows, buttons, schematic step icons fixed |
| 2 | Motion that exists | done; tokens settle inside 200 ms, test added |
| 3 | Small places where motion explains | done: toast leave and restack, busy after 100 ms; panel collapse already existed |
| 4 | Details of touch | done except the items recorded below |
| 5 | Audit-2 items G16, G22/F21, F42 | done |

Commits on `polish/feel-chrome`: `58526e7bb`, `1076a4210`, and the ellipsis commit after it. Builds ran on `D:/kelvin/build/target-polish-b` and then `C:/kelvin-build/target-ph` (orchestrator orders).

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

## Audit-2 items

- G16: `chrome::button`, `button_if`, `button_caps` and about 55 literal button labels use the single ellipsis character. Test `button_labels_use_the_single_ellipsis_character`. Menu labels stay as they were (converted at display time).
- G22, F21: Annotate, ERC and Assign Footprints in the schematic strip use `chrome::step_button` (accent wash and accent icon). Picture `compare/sheet-strip.png`. No text label: the strip has no room; the tooltip names each.
- F42: neutral buttons carry a one-pixel ring (`kit.elevation.button_neutral` in `theme/mod.rs`, ink at 13%). Pictures `compare/lib-buttons.png`, `after/footprint-assignment.png`.

## Evidence

Pictures: `D:/kelvin/polish/feel-chrome/` with `before/`, `after/` (strips of every frame, 60 fps), `compare/` (before above after, contact sheets). Strips: tool-press, layer-row-press, tab-press, checks-run-press, check-option-press, search-press, eye-press, tooltip, menu-open, palette-open, view-switch, panel-collapse, panel-expand, disclosure, checks-busy, toast-arrive, toast-leave, toast-stack. Gallery: `after/control-states.png`.

- Layer row press: before the pixel under the row never changed from hover (34,38,44) on press; after it goes (34,38,44) to (54,57,64) in six frames.
- Idle, 900 frames at 60 fps, jetson board, both adapters (4070 and UHD): start 60 animating and 839 at rest; after the same, 60 and 839.
- Pan (12 drags) and drag (240 moves), ABBA, ui+composite GPU mean in ms. 4070 pan: start 0.206 and 0.235, after 0.164 and 0.263. 4070 drag: start 0.279 and 0.272, after 0.190 and 0.162. UHD pan: start 2.11 and 2.29, after 1.96 and 2.08. UHD drag: start 2.08 and 1.69, after 1.94 and 1.79. No slower frame outside the noise of the order. Log: `C:/kelvin-build/tmp-polish-feel/logs/abba.log`.
- `snaps.py` on both adapters against the start binary (8 cases; the `click-end` script of the old tool was gone, so it is eight clicks on the `selection` scene). Different pixels: board, menu and click-menu 281; selection, dropped, edit-click, click-end 1191; drag 1191 (4070) and 1245 (UHD). Every difference lies in the Checks panel (`Run ERC` ring, box 1346,95 to 1421,122) and the inspector button `Footprint properties…` (ring and label, box 1139,615 to 1421,726). Nothing changed on the canvas. The UHD `drag` case differs between runs as before.
- `cargo check --profile perf --workspace --all-targets`: pass.
- `cargo test --profile perf -p kelvin-app --bin kelvin-app`: 1589 passed, 1 failed (`a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, known), 28 ignored. `the_plot_fills_while_the_run_goes_...` passed in the last run and failed once under load.
- xtask comments: 0 forbidden.

## Not built, recorded

- Press answers over 80 ms, not in the first frame: Rune eases the overlay with the element's `motion(FAST)`. A hard first-frame press needs a Rune change (`El::press` without motion).
- Toast restack: the leaving toast and the one below overlap for about 0.1 s.
- Key-started `go_to` in Checks (arrow keys) still glides; the path has no key flag (`checks/run.rs` 667 and 670, `attach.rs:234`, `rule_editor/mod.rs:318`).
- Dialogs use Rune's default 0.2 s in and 0.15 s out fade, not the tokens.
- No splitter in the app, so no double-click reset. Context menus open on release, so no press-drag-release. Submenus open on click and stay open.
- Scroll position and selected row on list update: not checked by strip.
- Assign Footprints dialog: the search field at the right end of the top row is cut off by the dialog edge (`after/footprint-assignment.png`).
