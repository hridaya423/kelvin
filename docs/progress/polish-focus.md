# Polish wave 1: input goes where the user means it (agent PA)

Branch `polish/focus`, from `dev` at `4ccbf04fc`. Build directory `C:/kelvin-build/target-speed-open`, profile `perf`. Scratch `C:/kelvin-build/tmp-polish-focus`.

## The user's task

A board or schematic designer works for hours with one hand on the keyboard. They press a key and expect it to reach the thing they look at: the canvas, or the field that just opened. Every key that goes somewhere else costs a correction or damages the design (F1: "R15" typed into a find bar that did not have the focus ran Rotate). The shortest path is: the surface that opens takes the keys at once; Escape always leads back to the canvas; Tab walks the chrome in reading order for the user who prefers the keyboard.

## Items

| Item | State | Cause found | Change | Test |
| --- | --- | --- | --- | --- |
| 1. Find bar focus (F1) | done | Rune's `El::autofocus` acted only inside a modal; the find bar and the other non-modal surfaces with an `autofocus` field never took the focus | Rune: an `autofocus` element that appears (its key not shown in the commit before) takes the focus, or the first control inside it (`runtime/input/focus.rs`, `sync_requested_focus`). Ctrl+F on an open bar focuses its field again (`find_bar::open`) | `focus_tests::ctrl_f_puts_the_focus_in_the_find_field_and_typed_letters_never_reach_the_canvas`, `ctrl_f_on_an_open_find_bar_puts_the_focus_back_in_its_field` |
| 2. Focus on open (F3) | done | Rune's modal opened on its `autofocus` element only when that element itself took focus; Kelvin puts `autofocus` on the wrapper of a `TextInput`, so the modal fell back to its first Tab stop: "Delete Assignment" (the first enabled toolbar button while the list loads) | Rune `modal_initial_focus`: the `autofocus` element or the first control inside it, else the first text field, else the default button, else the modal itself; never the first button | `focus_tests::the_footprint_assignment_tool_opens_with_the_focus_in_its_search_field_and_never_on_delete` |
| 3. Tab reach and ring (F11, F69) | done | The shell view did not set `Cx::web_focus`, so no `on_press` control was a Tab stop; text fields drew no ring | Shell view sets `web_focus` and one ring (`cx.focus_ring(2, 1, accent)`: 2 px, 1 px outside the box, so it never crosses a label). Text fields keep their own focus look (kit fields: an outline; boxed fields: `focus_within_ring`); the start screen's field box (`project_manager::new::well`) had none and now has the shared `focus_within_ring(1, -1, accent)`. Regions ranked by `tab_index` on their container (Rune: a positive rank on a container ranks the controls inside): views 1, tool strip and find bar 2, search 3, left panel 4, canvas 5, right column 6, history 7, status bar 8. The canvas is a focus stop whose keys go to the app's key handler first. A click on the tool strip, view tabs, search, layer lists, history or status bar keeps the focus where it was (Rune: `preserve_focus_on_press` now holds for `focusable` controls too). Escape from a control outside the canvas puts the focus on the canvas | `focus_tests::tab_reaches_the_board_chrome_in_reading_order_with_the_canvas_as_one_stop`, `a_start_screen_field_that_tab_reaches_draws_a_ring_around_its_box`, `a_click_on_the_tool_strip_keeps_the_focus_on_the_canvas_and_escape_brings_it_back_from_a_control` |
| 4. Enter, Escape, arrows | done for dialogs; lists already worked | A sweep of every dialog scene (`DIALOG_SCENES`) found engine forms opened from a menu or key that left the palette list open after Escape, and forms and dialogs whose focus rested on the modal itself so Enter did nothing | Forms remember whether they came from the palette list (`Session.form_from_list`); Escape from a form opened elsewhere closes the palette. The primary button of a palette form, `dialog-apply`, and the main buttons of setup, simulator, rule editor, preferences, library tables, paths, advanced config, embedded files and BOM are `default_button`s. Lists: Rune's list and tree groups already give Up, Down, Home, End and Enter | `focus_tests::every_dialog_opens_on_a_field_or_its_main_action_and_escape_closes_it` |
| 5. Silent single keys (pain 7) | done | Grid, layer, line mode, snap scope and inactive-layer display changed with no mark, or with a toast far from the pointer | One way for all: the status bar field that shows the setting is marked (accent wash) for 1.2 s and fades out; line mode, snap scope and inactive-layer display show a short status note in the same style. It compares the shown values before and after each action (`State::run`), so every path that changes them marks them. The three old feedback toasts (schematic grid list, Object Snapping, Inactive Layer Display) are gone. KiCad's setting "hotkey feedback" still turns the mark off | `focus_tests::a_key_that_changes_the_grid_or_the_layer_marks_its_status_field_at_once_and_the_mark_fades`; updated `board_display_tests::the_hotkey_feedback_setting_decides_...`, `select_actions_tests::the_snap_actions_...` |
| 6. Tooltips (F15) | done | A press before the tooltip's first frame left Rune's tooltip machine idle, so the tooltip opened 0.2 s later over what the click opened; a press that rebuilt the element under the pointer let the new element start a new wait | Rune `dismiss_help`: a press, scroll or key hides the tooltip of the element under the pointer even before its wait began, and no tooltip opens inside that element's box until the pointer leaves it | `focus_tests::a_tooltip_never_opens_over_what_its_button_opened_and_a_key_hides_it` |

## Decisions

- The three KiCad hotkey-feedback toasts are replaced by the status mark; `input_hotkey_feedback` still turns it off.
- Plain Tab stays KiCad's tool key (Skip, next net item) only while a tool, switcher or net navigator uses it; otherwise Tab walks the chrome. Shift+Tab opens the viewport switcher from the canvas only when saved viewports exist.
- Rune: no focus fallback at the root, so a surface that closes leaves the focus on nothing (the canvas takes keys), not on a random neighbour.
- The start screen's Project name field had `.autofocus()` that Rune ignored outside modals; it now takes the focus as its code asks.
- Enter is not the default in the plugin manager ("Apply" installs packages), the fields table (Enter edits cells), the rule editor (Save disabled until a change) and the image converter (no single main action).

## Findings (not fixed)

- `confirm-override-lock` ignores Escape: KiCad's behaviour, encoded by an existing test; a deviation needs the orchestrator.
- The `rescue-symbols` and `footprint-properties` scenes open no dialog in a headless runtime.
- The simulator model editor's focused field takes Enter for its own submit.
- 35 files build raw `text_input` fields; most show focus by an accent border or their own ring, but they were not each checked.

## Remaining

- 2026-12-01 07:50 to 08:03 (and on): drive C under 21 GB free (20, then 17 GB, other streams' builds); no cargo started, as the brief orders. The F69 test's fail-before run, the full suite, the final binary, `cargo check` and the comments check wait for it. The before pictures and the before speed snaps (both adapters) are done; they need no cargo.

- Pictures, speed snaps, frame times, full suite, `cargo check`, comments check.
