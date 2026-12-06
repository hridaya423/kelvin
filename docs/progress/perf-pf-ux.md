# Lane pf-ux: the frame never waits, nothing fails in silence, the keyboard never sticks, the look has a floor (campaign of 2026-12-06)

Scope: `crates/app/src/shell/saving.rs`, `autosave.rs`, `shell/history.rs`, `inspector.rs`, `find_bar.rs`, `workspace/tab_strip.rs`, `hud.rs`, `library_load.rs`, `keymap/`, `tools/zone_settings.rs`, `palette/`, `theme/`, `icons.rs`. Not mine: `shell/pcb*`, `stage.rs`, `open.rs`, `tools/board.rs`, `tools/route/`, `sheets.rs`, `crates/render`. Edits outside the list are named under "Edits outside the scope" below.

Machine: the PC (`pc-sh pf-ux`, build directory on drive D, loaded by about ten other cargo processes while this lane ran). Wall times are indicative; every claim that matters rests on a counter or on a test that reads a state. Times on the frame are the best of three or five where the action can be repeated.

Target since 2026-12-06 14:55: no action of the list holds the UI thread for more than 0.1 ms on jetson.

## Part 1: the frame thread

### How the class is kept out (tests that run in the suite)

| Guard | What it does | Where |
| --- | --- | --- |
| `frame_guard` (engine) | A thread-local switch. While a test watches the frame thread, every call that reaches a choke point records itself: `atomic_file` writes and copies, every `git` process, every read of a settings file (`load_from_file`), `Engine::query`, `Engine::apply_batch`, and a join on a thread that has not finished. | `crates/engine/src/frame_guard.rs`, calls in `atomic_file.rs`, `vcs/mod.rs`, `settings/json_settings.rs`, `core/mod.rs`, `saving.rs`, `autosave.rs` |
| `the_frame_touches_no_file_process_settings_file_or_whole_board_query_for_the_actions_of_this_lane` | Runs save, the frames that finish it, two autosave ticks, Find Next, library load and a history scrub on a board copy with the guard on, and fails on any touch. | `shell/frame_guard_tests.rs` |
| `places_that_read_or_write_a_file_start_a_process_wait_or_walk_the_design_only_go_down_in_each_file` | A per-file census of `std::fs::`, `File::open`, `Command::new`, `.join()`, `.recv()`, `.lock()`, settings loads, `engine_apply`, `.apply_batch(`, `.query(` in the app source (tests excluded). The count of a file and kind may only go down; a new place fails until the author puts it in `theme/frame_touch_budget.txt`, which a reviewer reads. | `theme/tests.rs` |
| `what_the_frame_thread_waits_for_on_the_jetson_board` (`--ignored`, by name) | Times each action on the jetson board against 0.1 ms. | `shell/frame_blocking_tests.rs` |

### Findings

| # | Lead | Verdict | Before (jetson) | After (jetson) | Commit |
| --- | --- | --- | --- | --- | --- |
| 1 | `save`: file writes and a process on the frame | confirmed: `start_save_journal` (git process and fsync), the prl write with fsync, the `.kicad_pro` write with fsync on the first save after a settings change, the first-save backup when it was not started | Ctrl+S 9,268 ms (backup not started in the harness) then 120 ms (project and local settings written on the frame) | Ctrl+S best of three: see the table below | see git log |
| 2 | `autosave.rs`: `interval_seconds()` reads the settings from disk on every tick | confirmed | one settings read per tick | 0 reads on the frame; refresh in a thread every 30 s; test `the_frame_reads_no_settings_file_and_the_refresh_runs_beside_it` | |
| 3 | `autosave_tick`: the schematic text rendered on the frame | confirmed | `design.render` of each screen on the frame | rendered in the autosave job | |
| 4 | `check_autosave` runs git processes on the frame at open | confirmed | several git processes | one thread; the newest request wins; test `the_search_for_a_crash_runs_beside_the_frame_and_the_newest_request_wins` | |
| 5 | `history.rs` is synchronous | confirmed in two places: the history bar queried `history` as JSON and the scrub undid and rebuilt on the frame | scrub of one entry 1,560 to 2,466 ms; bar 0.8 to 0.95 ms | scrub 0.106 to 0.136 ms (the engine step runs in the engine job, the refresh is deferred); bar 0.32 to 0.63 ms (one pass over the undo stack, no JSON) | |
| 6 | Find Next scans the board every time | confirmed | `board.find` on the frame, 125 to 137 ms on every press | hit list kept for (text, options, revision, board); the first search runs on an `aside()` snapshot in a thread, an outdated result is dropped (test `a_search_runs_beside_the_frame_and_an_outdated_result_is_dropped`); the search starts in 2.8 ms (taking the snapshot) | |
| 7 | `library_load.rs` thread start without fallback | confirmed | panic if a thread cannot start | `run_on_thread_or_here`; 0.003 ms | |
| 8 | Hidden: `workspace::shared::written` and `holds_back_save` call `canonicalize` on the frame | confirmed by reading; not seen by the guard | one file system call per file at each save | none with one tab | |
| 9 | Hidden: thread creation (about 0.1 ms on Windows) in each save and each autosave | confirmed by measurement | | long-lived workers (`threads::Worker`, `Job`) for the save and the history chain | |

Measured on jetson (25,386 tracks), after the changes of this lane, best of the runs of the harness:

HARNESS_TABLE

### What sets the floor, and what is not mine

- The selection of one item, which every Find Next ends with, holds the frame 41 to 55 ms on jetson: `set_selection` in `shell/stage.rs` runs `emphasize` (3 to 4.4 ms, a scene update) and `describe_selection` (23 to 49 ms: `props::painted_board_items` and the set of every symbol id of the design are built for each selection, a walk of the whole board). That path serves every click and is not in my files. Moving `describe_selection` to a job beside the frame and making `painted_board_items` look the ids up in the index that `pcb` already holds (`pcb.indexes_board`) is the work; it belongs to the lane that owns `stage.rs` and `pcb`. Until it lands, Find Next on jetson cannot go under 41 ms, and no test in this lane can say otherwise.
- Hit lists on jetson take 65 ms in the engine (`board.find` over every footprint field and text). It runs in a thread now; making it incremental is an engine task.
- `LaterWrites::write_noting` serialises and writes the board in the save job. The save job waits for the previous history job (a `git commit` that takes seconds on jetson) before it starts the save journal: a second Ctrl+S 5 s after the first does not reach the disk until the first commit ends. This order is older than the lane (the journal needs the history lock); a journal that does not need the lock would remove the wait.

## Part 2: nothing fails in silence, nothing surprises

| # | Lead | Verdict | What was done | Test |
| --- | --- | --- | --- | --- |
| 10 | A save that fails part of the way names no written file | confirmed | The save job reports the files it wrote; the message names the file that failed and the files saved before it; only the documents that were not written stay unsaved; `save_all` reports the libraries it wrote. Autosave forgets the autosave files of the files that were saved and keeps the others (before: it deleted the autosave copy of every document, including the one that the save did not reach, until the rewrite of the background job). | `the_message_of_a_failed_save_names_the_file_that_failed_and_the_files_before_it`, `a_save_that_fails_on_the_second_sheet_keeps_only_that_sheet_unsaved`, `a_crash_between_the_writes_of_a_save_keeps_what_was_written_and_offers_the_rest` |
| 11 | Footprint edits missing from the unsaved-changes check | confirmed | `library_unsaved` and the status word count library footprints | `a_footprint_edited_in_the_library_counts_as_unsaved_work` |
| 12 | An autosave failure shows nothing | confirmed | One toast per run of failures | `an_autosave_that_fails_says_so_once_until_one_succeeds` |
| 13 | Opening a project creates `.history` at once | refuted as a Kelvin fault: KiCad 10.0.8 does the same (`common/eda_base_frame.cpp:986`, `Kiway().LocalHistory().Init( Prj().GetProjectPath() )` when the frame is made and on each settings change) | none | |
| 14 | "Save As" answers "Saved a copy" | refuted: in a project KiCad's own code makes Save As a copy (`eeschema/files-io.cpp:1166`, `saveCopy = aSaveAs && !Kiface().IsSingle()`); the toast names the file | none | |
| 15 | `undo_changes` applies a hotkey twice | reproduces, but is KiCad's: `widget_hotkey_list.cpp:408-409` calls `changeHotkey( ..., GetHotKey(), false )` and `changeHotkey( ..., GetHotKey(), true )`; a fix changes the hotkey file that Kelvin writes | none; proposal below | |
| 16 | The zone tool opens the modal properties at the first corner | reproduces, KiCad's: `pcbnew/tools/zone_create_helper.cpp:127-139` (`createNewZone` shows the dialog and a cancel ends the zone) | none; proposal below | |
| 17 | Nets are not listed in the palette from the schematic before the board is drawn; a net forces the board view | confirmed | Nets list when the document has them; in the schematic a net is highlighted on the sheet and the view stays | `the_palette_lists_the_nets_from_the_schematic_before_the_board_is_drawn_and_a_net_stays_on_its_sheet` |

Proposals that need the orchestrator:

- `undo_changes` (15): KiCad sets the alternate key to the primary key. If Kelvin should keep the alternate binding it is a deviation of `docs/deviations.md` (the hotkey file differs from KiCad's in that one case).
- Zone properties (16): draw the outline first and open the properties at the closing corner, or edit them in the inspector. KiCad asks first; the design bar says inline before modal. A product call.

## Part 3: the keyboard never gets stuck

| # | Lead | Verdict | What was done | Test |
| --- | --- | --- | --- | --- |
| 18 | Tab cycles inside the inspector | confirmed | `travel` returns false at the first and last row and the key goes on; a row that is being edited is no focus stop of its own | `tab_leaves_the_inspector_at_its_last_row_and_shift_tab_at_its_first` |
| 19 | Controls without a name | confirmed: eight panel hide buttons and the collapsed panel pills (`collapsed`) | `.label` | `every_control_that_takes_focus_on_the_board_and_the_schematic_has_a_name` |
| 20 | `hud.rs` split button | confirmed: `.focus_selected(on)` where `.checked(on)` belongs | fixed | surface tests |
| 21 | `tab_strip.rs` close button and overflow button | confirmed: the close button had a label and no tooltip; the overflow tooltip named the first hidden tab twice | `.help`, one name per tab | surface tests |
| 22 | Tab and Shift+Tab through every always-visible surface of the board and the schematic | the walk found a duplicated stop (Shift+Tab stopped twice on the first inspector row) and the inspector rows that could not be reached by name | fixed | `tab_and_shift_tab_cycle_through_every_surface_of_the_board_and_the_schematic` (board, board with a part selected, schematic) |

Not changed, for another lane: panel hide buttons of `gerbview/panel.rs`, `gerbview/inspect.rs`, `drawing_sheet_editor/{tree,panel}.rs`, `vcs/panel.rs`, `viewer3d/appearance.rs` have no label.

## Part 4: the look

The luminance test of `theme/tests.rs` decoded gamma twice; it is fixed and the new test `text_and_icons_that_the_shell_draws_meet_the_contrast_floor_in_both_themes` (`shell/contrast_tests.rs`) walks 22 scenes in both appearances, composites every fill over its ancestors and fails on any text under 4.5:1 or icon under 3:1. The Disabled column of the control matrix (exempt by WCAG 1.4.3) and the Pressed column (transient; the Danger button's pressed label is 3.83:1, a colour of the kit) are skipped and named in the test.

| Pair | Old | New | Change |
| --- | --- | --- | --- |
| Cold `ink_muted` on the keycaps of a selected palette row (`#404347`) | #9ea3ac, 3.94:1 | #aab0b9, 4.57:1 | `oklch(0.715, 0.014, 258)` to `oklch(0.756, 0.014, 258)`; the sheet canvas keeps the old value (pinned in `theme/schematic.rs`) so that settled canvas frames stay pixel-identical |
| Cold `ink_muted` icon on the active fill (tab close, `#535558`) | 2.96:1 | 3.44:1 | same |
| Cold `ink_muted` icon on the menu hover (`#55575b`) | 2.87:1 | 3.33:1 | same |
| Cold `pressed` = `active` | identical (0.10) | pressed 0.115 | `ink.alpha(0.115)`; test `the_cold_theme_tells_a_pressed_control_from_an_active_one` |
| Porcelain switch and radio label (kit `text_faint`) | #959490, 2.91:1 | #6b6964, 5.28:1 | `kit.c.text_faint = ink_muted` in porcelain |
| Porcelain layer count (`ink_muted` at 0.7) | #a8a7a4, 2.31:1 | 5.28:1 | full `ink_muted` |
| Cold current sheet page number on the accent wash | 3.03:1 | 6.34:1 | `ink` on the current row |
| Simulator traces on a light plot (no dark well) | 1.95 to 2.17:1 | 3.43 to 4.03:1 | `theme::plot::trace_on_light_ground`, lightness 0.76 to 0.60; the saved workbook colour stays the dark one |

Other Part 4 leads:

- `active` equals `pressed` in cold: fixed (above).
- Icon strokes 1.25 and 1.5: the Kelvin icon set draws at 1.25 throughout, with two intended exceptions (`MARK` ring 1.5, bus 2.5 for weight); the kit glyphs draw at their own 1 and 1.5. No change; a test for a mix inside one set was not written because the set has none.
- Reduced motion: Rune applies it in the runtime (`cx.is_reduced_motion`, `system_reduced_motion`); the app has two consumers of its own (`intro.rs`, `canvas/compositor.rs`) and tests for each. No gap found in the files of this lane.
- Spacing: `theme::step` (2, 4, 6, 8, 10, 12, 14, 16, 20, 24), a per-file ratchet (`theme/grid_budget.txt`, test `spacing_literals_off_the_four_pixel_grid_only_go_down_in_each_file`) and the 87 literals of my own files converted to tokens (same values, no layout change).

### Judged pictures

JUDGED

## Edits outside the scope

- `crates/engine`: `frame_guard.rs` (new), a `touch` call in `atomic_file.rs`, `vcs/mod.rs`, `settings/json_settings.rs`, `core/mod.rs` (`query`, `apply_batch`); `threads.rs` (`Worker`, `Job`); `core/save.rs` and `core/board_project.rs` (the project file and the local settings join the later writes of a save; `TextKind`, `mark_text_unsaved`); `core/mod.rs` (`history_entries`). One test each.
- `shell/engine_away.rs`: a `Scrubbed` variant of `Returned` (4 lines).
- `shell/mod.rs`: `collapsed` pills get a label; `find_bar::poll` in the frame hook.
- `shell/workspace/shared.rs`: no file call without a second tab.
- `simulator/plot.rs`, `view.rs`, `image.rs`: `shown_color` for the trace colour on screen and in the exported picture (not in the saved workbook).
- `shell/hierarchy.rs`, `shell/layers_panel.rs` (one colour each).

## For another lane

- Selection path (`shell/stage.rs` `set_selection`: `describe_selection` 23 to 49 ms and `emphasize` 3 to 4.4 ms on jetson): see "What sets the floor". Proof of the split: the jetson harness rows "selection: select one footprint".
- The panel hide buttons listed under Part 3.

## What a reviewer should attack first

- `LaterWrites::texts` (`core/save.rs`): the project file and the local settings are written by the save job after the documents, as they were by `save_project` and `save_board_project`; a failed write sets the flag again through `mark_text_unsaved`. Check the order against `save_modified` and the case of a board that is saved without a project.
- `autosave_saved`: the removal of autosave files and the history commit run on the history worker, in the order of the old thread; the removal is now limited to the files that were saved.
- `find_bar::poll`: the result of a search is dropped when the text, the options or the board changed since it started.
- The census budget: it records today's counts; a review should read the lines of the files that run on the frame.
