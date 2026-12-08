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

| Action (jetson, 25,386 tracks, settled board) | Before | After | Note |
| --- | --- | --- | --- |
| Ctrl+S, the frame of the key | 9,268 ms first, 120 ms later | 0.12 ms best of three (3.0 ms the very first, cold) | PC under load: 0.17 to 0.47 ms |
| the frame that takes the finished write | 4 ms | 0.06 ms (0.35 to 1.6 ms the first time) | |
| autosave tick when it falls due | 0.8 ms (settings read, schematic text) | 0.03 ms | |
| history scrub of one entry | 1,560 to 2,466 ms | 0.05 to 0.10 ms | engine step runs in the engine job |
| history bar, first build | 0.8 to 0.95 ms | 0.65 ms | one pass over the undo stack, kept per state |
| Find Next, the key | 125 to 137 ms | 0.93 ms | the search runs on an `aside()` snapshot |
| Find Next, the frame that takes the result | 125 ms + 65 ms selection | 6.6 ms | selection path below |
| select one footprint (`set_selection`) | 65.9 ms | 7.0 ms | stand-in note off the frame (35 ms), symbol set (1.0 ms) |
| schematic pointer move over an item | 1.0 to 1.7 ms every move | 0.001 ms (first move after an edit 1.0 to 1.7 ms) | `Dangling` kept per sheet and revision |
| Fill all zones, the key `B` | 3,100 to 4,200 ms release (22 to 28 s debug) frozen window | 0.05 to 0.09 ms | job beside the frame, progress and cancel in the jobs list |
| Fill all zones, the frame that takes the fills | | 0.13 to 0.17 ms | |
| Fill all zones, frames while the engine merges | | 1.0 ms worst | merge itself 8.9 s debug, engine away as for any command |
| Fill all zones, the frame that applies the merge | | 9.4 ms | zone refresh of the diff, not mine |

Mac debug build, best of runs; the harness (`--ignored`, by name) fails on every row over 0.1 ms, so it still fails: selection 7.0 ms, focus 0.58 ms, find result frames 6.6 to 7.2 ms, the first Ctrl+S 3.0 ms (cold), history bar 0.65 ms, zone merge frames. 
PC, perf profile (`--profile perf`), head `c2c85cddb`, 2026-12-07 17:12 to 17:48, machine loaded by other lanes. Best of five where the action repeats. These replace the Mac debug column for comparison with other lanes.

| Action (jetson) | PC perf | Under 0.1 ms |
| --- | --- | --- |
| select one footprint | 1.319 ms | no |
| focus on it | 0.074 ms | yes |
| Find: open the bar | 0.021 ms | yes |
| first Find Next (the search starts) | 1.759 ms (one sample) | no |
| the frame that takes the result | 1.437 ms (one sample) | no |
| Find Next again / Find Previous | 0.877 / 1.436 ms | no |
| Ctrl+S after one move, the first | 1.357 ms (one sample) | no |
| Ctrl+S | 0.049 ms | yes |
| the frame that takes the finished write | 0.035 ms (first 0.398) | yes |
| autosave: first frame after an edit / when due | 0.020 / 0.052 ms | yes |
| schematic hover: first move after an edit / later | 0.186 / 0.000 ms | first no |
| Fill all zones: the key | 0.103 ms (one sample) | no, by 0.003 ms |
| the frame that takes the fills (fill 6.9 s) | 0.174 ms | no |
| frames while the engine merges (merge 2.6 s), worst | 3.182 ms | no |
| the frame that applies the merge | 2.284 ms | no |
| history bar, first build / scrub one entry | 0.391 / 0.072 ms | bar no |
| start loading the footprint libraries | 0.004 ms | yes |

### What sets the floor, and what is not mine

- The selection of one item (every click, every Find Next result) now costs 7.0 ms on jetson (was 65.9 ms). Timers found: `stand_in_note` built a `ModelCache` per selection (installed-library directories and the stock manifest read from disk, 35 ms cold, 6.7 ms warm): now a thread, patched into the inspector when it answers. The 25 ms of `picked` was the fallback `props::board_items` that runs while `pcb` is stale after an edit (`indexes_board` false); on a settled board `painted_board_items` takes 1.5 ms. What is left on the frame: `emphasize` 3.0 to 3.5 ms (`Sheets::emphasize` 1.9 ms touching 227 items even in the board view, `select_footprints` 0.5 ms, `pcb.emphasize` 1.0 ms: scene updates that must run on the frame thread), `props::groups` 0.7 to 1.0 ms (the property rows), `Surroundings::of_board` 0.46 ms (clones the net list). To go under 0.1 ms the scene update has to become a patch built beside the frame, and the property rows have to be built beside the frame; that is the floor of this lane.
- Hit lists on jetson take 65 ms in the engine (`board.find` over every footprint field and text). It runs in a thread now; making it incremental is an engine task.
- `LaterWrites::write_noting` serialises and writes the board in the save job. The save job waits for the previous history job (a `git commit` that takes seconds on jetson) before it starts the save journal: a second Ctrl+S 5 s after the first does not reach the disk until the first commit ends (the key itself no longer waits for it, see F2 below). This order is older than the lane (the journal needs the history lock); a journal that does not need the lock would remove the wait.

### Findings of the audit `perf/neon2/ux.md` (read in the code, then built in its order)

| # | Audit item | Verdict | What was done |
| --- | --- | --- | --- |
| 10 | B1 selection 41 to 55 ms | changed | The O(board) walk exists, but only while `pcb` is stale after an edit. The frame cost on a settled board came from `stand_in_note` (disk reads of the 3D model resolution, 35 ms) and the symbol-id set; both removed, 65.9 -> 7.0 ms. `tools::description` is not O(board) (0.04 ms). |
| 11 | B2 autostart hover recomputes `Dangling` on every move | confirmed | 1.0 to 1.7 ms -> 0.001 ms with my `Sheets::dangling`. `v02` 4ea9b7352 built the same cache as `Sheets::dangling_at`, keyed (revision, sheet); the merge keeps that one and the harness times it, so the PC numbers above are of my version. Its `Mutex` is locked only from the frame and has budget line `shell/sheets.rs wait 1`. Test `the_dangling_ends_of_a_sheet_are_computed_once_per_revision_and_sheet`. |
| 12 | B5 Fill all zones freezes 3.1 to 4.2 s | confirmed | Job beside the frame (`shell/zone_fill.rs`, `Engine::zone_fill_input`), progress and cancel in the jobs list, equal to the blocking fill zone for zone (test), stale result dropped with a toast. Key 0.05 to 0.09 ms. |
| 13 | B3 autoroute loop on the frame | confirmed by reading `tools/route/autoroute.rs:38-68` (`engine.query` and `engine_apply_with` per anchor) | Not built: file of the route lane. See "For pf-route". |
| 14 | B4 sync exports on the frame, T1 export handle dropped with the form | confirmed by reading `palette/form_export.rs:279-349` (`Runner::Now`, `std::fs::write`; the receiver lives in `form.export.running`, closing the form drops it, so the result toast is lost) | Not built: file of pf-exports. See "For pf-exports". |
| 15 | B6 `on_key` joins | changed | `key_beside_rebuild` already lets undo, layer and contrast keys through; every other key still joins the rebuild (`finish_board_rebuild` blocks on `done.recv()`). Not changed: the join is what keeps a mutating key from acting on a stale hit index. |
| 16 | B7 BOM refresh reads part files on the frame | confirmed by reading `workspace/bom.rs:78-100, 135-141` | Not built (workspace lane). |
| 17 | B8 circuit paste, B9 wired preview, B10 route commit | not verified | Numbers are other lanes' measurements; I did not read or time these paths. |
| 18 | B11 `update_notice::poll` writes a file, jobset load and save | confirmed by reading (`update_notice.rs:93` `remember`; `project_manager/jobset.rs:93, 628, 661`) | Not built. |
| 19 | T2 quit with a dialog open only rings the bell | confirmed | Toast "Kelvin is still open: Close the open dialog first, then quit". Test `quitting_with_a_dialog_open_says_why_the_window_stays`. |
| 20 | T3 `F8`, T4 `Alt+3`, T5 `N` collisions | confirmed as collisions, changed as a defect: the rows are KiCad's own hotkey table (`common.Checker.nextMarker` and `updatePcbFromSchematic` both on F8; `SelectNode` and `show3DViewer` both on Alt+3) and the porting rule forbids inventing behaviour | Not changed. For the owner: a Kelvin preset with different keys. |
| 21 | T6 modeless dialogs behind a scrim | not verified | |
| 22 | T7 hide buttons without names | confirmed and done earlier (finding 18 to 22 of Part 3) | |
| 23 | Steps overhaul (25 jobs), long-action matrix, first minute | not built | Items 4 and 5 of the order need the orchestrator's review and the owner. The zone-fill part of job 20 (the 4 s wait) is gone with finding 12; the draw-first zone (no modal at the first corner) is not built. |

Added by this lane: `BackgroundJob::set_cancel` and a Cancel button in the jobs list (`background_jobs.rs`), `ProgressReporter::mirrored_to`, the action `CancelCheck` now also cancels a zone fill, the merge of filled zones of a DRC refill goes to the engine job.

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

## Review round of critic `c-ux` (2026-12-07)

Report `~/kelvin-build/critic/pf-ux.md`. Each fix has a test that failed before it and passes after it (Mac debug).

| # | Finding | Verdict | Fix | Commit |
| --- | --- | --- | --- | --- |
| F1 | A running zone fill lands on the board of the next project opened (every engine starts at revision 0) | confirmed | `Engine::stamp()` is (this opened engine, revision). Zone fill, DRC refill, find hits, stand-in note and history list take a result only when the stamp matches; `hand_over_filled_board` takes the stamp. `install` and leaving a project cancel the running fill (with a toast), DRC or ERC, autoplace and the pending find. | `db054b4ba` |
| F2 | A second Ctrl+S during a save holds the frame behind the history commit | confirmed (1.600 s behind a 1.5 s job) | the key sets "save again", says so and returns | `63cf8088f` |
| F3 | The save that ends removes the autosave of edits made after Ctrl+S | confirmed | when an autosave tick ran since the key, the copies of documents that are modified now stay | `82a377ffb` |
| F4 | A failed rules write drops the queued `.kicad_prl` text | confirmed | the error arm marks the queued texts unsaved again | `91ce4b377` |
| F8 | history key by engine address | confirmed (workspace tabs swap `State`, so the address is the same for every tab) | stamp | `db054b4ba` |
| F8 | a fill result is consumed while the engine is away | confirmed | it waits for the engine | `db054b4ba` |
| F8 | find hits stay when a DRC changes markers and not their count | refuted: board markers change only through commits, so the stamp changes (test `every_change_of_the_board_markers_gives_a_new_stamp_also_when_their_count_stays`) | none | |
| run 2 | background fill differs in bytes from `zone.fill` on 7 of 50 cases | not a fault of the background path: two blocking runs differ on the same boards (random ids of new items, and the write order that follows the ids). With uuid lines dropped and lines sorted, 12 blocking and 12 background runs of ZoneFill-4.0.7 and teardrop_spike (`keep_nets` both ways) give the same content; issue23535_minimal and issue25670 are equal with uuids masked. The app never sets `keep_nets`. | none | |
| F9 | the merge of a background fill marks its zones stale, and with automatic refill on it fills twice | confirmed (8 zones stale after the merge) | `zone.merge_filled` is a fill command in the engine and in the app's filter; a fill that changes nothing says so, as `zone.fill` does | `f586b02f1` |
| M1 | a queued second save is dropped while an edit holds the engine | confirmed | it waits for the engine. Kept: it writes the board as it is when the first save ends, not as it was at the second key press | `53b17a3d0` |
| M2 | with the history off the kept autosave is older than the saved file, so recovery ignores it | confirmed | the copy is written again after the save | `ce064b0e4` |
| P1 | (older than the lane) after a reload, the edit that reaches the revision of the last autosave is not autosaved | confirmed | `Autosave::opened` forgets it | `ce064b0e4` |
| M3 | a fill that ends during a drag is thrown away | confirmed | it waits for the drag to end; the same for a refilling DRC | `df341d4cd` |
| M4, M5 | two classifiers of a remote address disagree; `contains("https://")` | confirmed | one, by the prefix of the trimmed address; `git+https://` and `file://` pass unchanged | `9387a7649` |
| M6 | one thread per footprint selection for the stand-in note; a panic on a fill, find or stand-in thread wakes no frame | accepted, not changed: each thread ends after its one answer and only the newest answer is kept; after a panic the screen updates at the next input | none | |
| tests | the attacks on save and fill | the app attacks ran on this head; the ones the lane lacked are in `shell/save_beside_tests.rs`. Two of them as written saved in the blocking mode (no first frame) and could not show what they describe; here they set it. | | `63ba0a3d4` |
| clone | a local folder ending in `.git` is cloned over ssh | Kelvin's fault, not KiCad's: KiCad clones the typed address unchanged (`kicad/tools/kicad_manager_control.cpp:414`, `common/git/libgit_backend.cpp:184`), and its dialog marks an address as SSH only for `ssh://`, `git@` or a colon before the first slash (`common/dialogs/git/dialog_git_repository.cpp:245-301`). The `.git` suffix rule of `KIGIT_COMMON::GetConnType` is not the dialog's. | `vcs::address_conn_type` ports `updateURLData` for the engine default and both app dialogs. Visible change: a Windows drive path now shows "SSH" in the dialog, as KiCad's does; the address is passed on unchanged. | `ac2bd3a6c` |

Known limits kept: a killed test process leaves its scratch folders; `Loaded::read()` in `as_opened` runs on the thread that opens, which is the frame when a project is opened without a waker.

Judged pictures of this round (the candidate, Mac, `--snap`, 1440x900 at scale 2), in `~/kelvin-build/tmp-pf-ux/judge/candidate/`:

| File | Verdict |
| --- | --- |
| `zone-fill-jobs-light.png`, `zone-fill-jobs-dark.png` | The jobs list shows the name, Cancel at the right, the phase and the progress bar; the status bar mirrors the phase. Legible in both looks, nothing added to the always-visible chrome while no job runs. Accepted. |
| `pf-ux-notices-light.png`, `pf-ux-notices-dark.png` | The quit, "fill was stopped" and "saves again" notices stack at the lower right and wrap cleanly. The "board changed" notice is the same component. Accepted. |

## Part 4: the look

Status after the orchestrator's ruling of 2026-12-07: none of the token changes below is on the candidate line. The revert is `7e48761c3` on the candidate. They are one commit on the branch `t3/pf-ux-contrast` (5ca37c0ac) with the tests that depend on them (`text_and_icons_that_the_shell_draws_meet_the_contrast_floor_in_both_themes` and `the_cold_theme_tells_a_pressed_control_from_an_active_one`, both `#[ignore]`d on the candidate with the token named). The candidate keeps the luminance-test fix (a test bug), the spacing tokens and ratchet, the names and the Tab walk. The pictures under "Judged pictures" show the contrast branch; the owner chooses below.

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

For the orchestrator (the approved light look changed in two places, your decision): `kit.c.text_faint` of porcelain from `#959490` (2.91:1) to `ink_muted` `#6b6964` (5.28:1), and the layer count text from `ink_muted` at alpha 0.7 (`#a8a7a4`, 2.31:1) to full `ink_muted` (5.28:1). The other rows are the cold (dark) look and the plot colours.

Other Part 4 leads:

- `active` equals `pressed` in cold: fixed on the contrast branch only.
- Icon strokes 1.25 and 1.5: the Kelvin icon set draws at 1.25 throughout, with two intended exceptions (`MARK` ring 1.5, bus 2.5 for weight); the kit glyphs draw at their own 1 and 1.5. No change; a test for a mix inside one set was not written because the set has none.
- Reduced motion: Rune applies it in the runtime (`cx.is_reduced_motion`, `system_reduced_motion`); the app has two consumers of its own (`intro.rs`, `canvas/compositor.rs`) and tests for each. No gap found in the files of this lane.
- Spacing: `theme::step` (2, 4, 6, 8, 10, 12, 14, 16, 20, 24), a per-file ratchet (`theme/grid_budget.txt`, test `spacing_literals_off_the_four_pixel_grid_only_go_down_in_each_file`) and the 87 literals of my own files converted to tokens (same values, no layout change).

### Judged pictures

Pairs: before (`set-baseline`, the exe of 2026-12-06 13:28 before the first edit of this lane) and after (`set-after`), 33 scenes in both looks, 1440x900 at scale 2, on the PC under `D:/kelvin/build/tmp-v02-pf-ux/` and copied to `~/kelvin-build/tmp-pf-ux/judge/before` and `.../after`; side-by-side crops `~/kelvin-build/tmp-pf-ux/judge/pair-*.png`. Judged against `docs/design-bar.md` (quiet, light first, nothing added to the always-visible chrome). Differing pixels of a frame: 477 (default light) to 50,309 (selection dark) of 5,184,000; the board and sheet canvases in the middle of 31 of 33 dark frames are identical (0 pixels); `workspace-split-dark` differs in its sheet half (17,320 px: muted text of the sheet chrome).

| File | Verdict |
| --- | --- |
| `pair-default-light-layer-count.png` (`default-light.png`, same in 20 light scenes) | The layer counts ("13", "8", "0") darken from `#a8a7a4` to `#6b6964`; still quieter than the row names, now legible. Accepted; light-look decision listed above. |
| `pair-control-states-dark.png` (`control-states-dark.png`) | Rest, hover, pressed, focus of all five control kinds: pressed is now one step lighter than active; no layout move; focus rings unchanged. Accepted. |
| `pair-control-states-light.png` (`control-states-light.png`) | The switch and radio labels darken (`text_faint`); only the label row differs (547..1922 x 1034..1050). Accepted. |
| `nets-light.png`, `search-pane-light.png`, `chooser-header-light.png`, `palette-commands-light.png`, `hierarchy-collapsed-light.png`, `workspace-split-light.png`, `schematic-tools-flyout-light.png` | Only small text boxes differ (muted counts and the sheet page number, 11x17 to 110x18 px). Accepted. |
| `net-inspector-light.png`, `nets-filtered-light.png` | Identical to before. |
| every `*-dark.png` (31 files) | The muted text of the panels (keycaps, tab close icon, menu hover icon) is one step lighter; canvases identical. Accepted. |
| `schematic-light.png`, `schematic-dark.png` | The scene did not render (exit 2) in both runs, before and after; not judged. |
| `zone-fill-jobs-*.png`, `pf-ux-notices-*.png` | see "Review round" above. |


## Edits outside the scope

- `crates/engine`: `frame_guard.rs` (new), a `touch` call in `atomic_file.rs`, `vcs/mod.rs`, `settings/json_settings.rs`, `core/mod.rs` (`query`, `apply_batch`); `threads.rs` (`Worker`, `Job`); `core/save.rs` and `core/board_project.rs` (the project file and the local settings join the later writes of a save; `TextKind`, `mark_text_unsaved`); `core/mod.rs` (`history_entries`). One test each.
- `shell/stage.rs`, `shell/sheets.rs`, `shell/tools/autostart.rs`, `shell/tools/edit_keys.rs`, `shell/checks/run.rs`, `shell/palette/enable.rs`, `shell/background_jobs.rs`, `shell/leaving.rs`, `viewer3d/stand_ins.rs`, new `shell/zone_fill.rs` (items 1 to 3 of the audit). Engine: `core/zone_fill_job.rs`, `pcb/zone_fill/mod.rs` (a progress variant), `background_jobs.rs`, `progress_reporter.rs`.
- `shell/engine_away.rs`: a `Scrubbed` variant of `Returned` (4 lines).
- `shell/mod.rs`: `collapsed` pills get a label; `find_bar::poll` in the frame hook.
- `shell/workspace/shared.rs`: no file call without a second tab.
- `simulator/plot.rs`, `view.rs`, `image.rs`: `shown_color` for the trace colour on screen and in the exported picture (not in the saved workbook).
- `shell/hierarchy.rs`, `shell/layers_panel.rs` (one colour each).

## Later pass (orchestrator, 2026-12-07)

Both done on `t3/pf-ux-round3`: while the jobs card is open the status item keeps its place and is invisible, so the fill text and bar show once; the quit notice is titled "Close the open dialog first, then quit". Judged light and dark: `~/kelvin-build/tmp-pf-ux/judge/notices/{jobs,toasts}.png`.

## Second round (2026-12-07)

Jetson, PC perf profile, `what_the_frame_thread_waits_for_on_the_jetson_board`; before at 41ed01c13, after with both fixes. Loaded machine.

| Action | Before | After | What |
| --- | --- | --- | --- |
| click one footprint, best of five | 0.855 ms | 0.564 ms | the hidden sheet is highlighted when it is shown (a8aa1c278) |
| Find Next again, best of five | 0.989 ms | 0.562 ms | same |
| the input of a check or its report, best of five | 0.371 ms (1.5 cold) | 0.065 ms | the input shares the board, the check thread copies it (47dd2fbf4) |
| Run DRC, the frame of the key | 0.421 ms | 0.117 ms | same |
| select every footprint (1,125), best of three | 436.8 ms | 171.2 ms | fb13fef2a, below |
| clear every footprint, one sample | 246.1 ms | 171.9 ms | same |
| the frame that takes a DRC result | 25.9 ms | 31.4 ms | one sample; not touched |
| frames while the engine merges fills / the frame that applies them | 16.0 / 13.1 ms | 19.0 / 14.5 ms | one sample; not touched |

Select every footprint, split in the perf profile before the fix (1,125 footprints = 350,752 painted items, 1,364,144 scene handles): writing the highlight 220 ms (clear 200), collecting the items for the property panel about 200 (`Surroundings::of_board` copied the net list and the legacy settings and walked every pad, once for each selected item), the highlight list 45 to 56, the property rows 23 to 32. Now the surroundings are built once (`of_whole_board`, `for_item`), a change of 4,096 items or more is written into the scene in one pass (`Scene::set_emphasis_of_many`, equal to one write at a time by test; it asks for a full redraw, which the redraw list did anyway past 65,536 boxes), and the second item set is skipped when nothing was lit. The debug sample showed the tree inserts and missed the property half; only the perf split showed it.

Later (split on 2026-12-08, see "Select all and clear on v02" below): 171 ms remain, over the 100 ms line. What is left visits 1.36 million handles and 350,000 items one at a time. Under 16 ms needs the scene to hold "this whole footprint is lit" instead of a flag per handle, a change of the renderer's data and shaders.

The last PC run after the fix was slow everywhere (the harness took 209 s against 87 s); in it one click read 0.861 ms against 0.564 before the fix. A rerun on the merged head is to confirm.

Edits outside the lane in this round: `render/src/scene.rs`, `render/src/pcb/mod.rs`, `engine/src/properties/single.rs`, `engine/src/core/checks.rs`.

The layer section rows ship option D (the owner's pick, relayed by the orchestrator): count in its own column, full muted colour, its right edge on the right edge of the opacity column and the chevron under the eyes. The row is shared with the net list, the 3D and the Gerber panels, which get the same. In the checks panel, which pads the row itself, the chevron sits 6 pt further in. Judged pictures of option D, in `~/kelvin-build/tmp-pf-ux/judge/d/`: `default-light.png`, `default-dark.png`, `nets-light.png`, `nets-dark.png`, `layer-presets-light.png`, `layer-presets-dark.png`, `multi-light.png`, `multi-dark.png`, `overview.png`, `crops.png`, `crops2.png`, `cross-section.png`. The Gerber, 3D and checks panels were not pictured.

## Third round (branch `t3/pf-ux-round3` from the candidate 754aa9ec8, 2026-12-08)

| Item | Before | After | Commit |
| --- | --- | --- | --- |
| the frame that takes a DRC result (jetson, 610 markers) | 32.9 ms (of it 28.3 building the schematic scene again, 3.9 board markers, 0.6 the list) | 4.8 ms | 539538cd4: the sheet is built again only when the sheet markers differ |
| the fill text and bar while the jobs card is open | shown twice | once | 6f61a9be8 |
| the notice of a quit with a dialog open | "Kelvin is still open" | titled "Close the open dialog first, then quit" | 6f61a9be8 |

One click on one footprint, measured again: 0.538 ms best of five, 0.541 best of forty (0.855 before the click fix); the footprint has 569 painted items, under the 4,096 of the bulk path. The 0.86 and 0.97 ms readings were load.

PC perf at 539538cd4: every row of the harness is under 16 ms except select and clear of every footprint (117 and 147 ms). The fill rows also read lower than in the round before (merge frames 19.0 to 0.8 ms, applying 14.5 to 2.1); I did not trace why, and this round did not touch them.

The substrate of the layer list's cross-section is a strip of 8 pt under the copper bars, the user's pick of "thin strip", relayed by the orchestrator. Judged on 2 and 4 copper layers, with copper shown and hidden, light and dark: `~/kelvin-build/tmp-pf-ux/judge/strip/strip.png`.

The merge with pf-edit's scene (`t3/pf-ux-candidate-v02` e476d15ff): `Scene::set_emphasis_of_many` calls `note_lit` for each word that it lights, or `clear_emphasis` leaves it lit.

`pc-sh <lane>` always snapshots `~/Honey/kelvin-wt/<lane>`, whatever directory it is called from.

## Select all and clear on v02 with pf-edit's joined slots (2026-12-08), and the renderer design

PC perf, jetson (1,125 footprints, 350,752 painted items), tree 34ba1f6aa (v02 a9afdd215 + t3/pf-ux-round3 at 56681c82e), temporary timers, five rounds, other lanes building on the PC. The items now take 390,514 scene handles (1,364,144 before the joined slots).

| step | select all (ms) | clear (ms) |
| --- | --- | --- |
| `select_footprints` (field repaint; on clear it first writes the old highlight again) | 1.4 to 1.7 | 26.5 to 28.1 |
| build the item list | 30.6 to 35.2 | 22.7 to 26.1 |
| write the highlight into the scene | 42.5 to 46.6 | 35.8 to 41.0 |
| describe the selection (property panel) | 26.1 to 27.5 | under 0.1 |
| total | 106.8 to 110.1 | 85.3 to 94.6 |

Select all is 7 to 10 ms over the 100 ms line. Clear is under it.

### Design: a lit footprint is one bit (Later; decided by the orchestrator, 2026-12-08)

- A footprint selection lights every item of the footprint (`shell/pcb/tables.rs` `picks` gives it every `footprint_items` entry), so one bit per footprint draws the same set.
- Shader (`coverage.wgsl`): the high 16 bits of `look_of[shape]` hold a group number (0 = none); the five reads of `look_of` mask them off. `emphasis_of` returns Highlight when the shape's own code is Normal and its group's bit is set; Dim, Keep, Hidden, FORCE_VISIBLE and MOVING of the shape keep their meaning.
- The bits go in a uniform (`array<vec4<u32>, 512>`, 8 KB, 65,536 footprints), binding 6 of group 0. Not a storage buffer: the cull stage already binds 8, which is wgpu's default limit (`headless.rs` asks for the default limits).
- `scene.rs`, `scene/query.rs`, `renderer/`: `Scene::set_group_lit`; each group keeps its slots per layer, which `highlighted_ranges` (the lit pass) and the damage list read.
- `pcb/mod.rs`: every insert path (`commit_all`, `commit`) tags the slot with its footprint's group, so a repainted field keeps it. The group number is allocated per footprint and is not the board index: indices move on delete and undo.
- `shell/pcb.rs`: `emphasize` keeps lit footprints as groups and everything else (nets, tracks, single pads) as items, as now.
- Expected, from the split (not measured): select all about 30 to 35 ms (the property panel remains), clear under 10 ms.
- Risk to settled pixels: a repaint path that forgets the tag leaves part of a footprint unlit; a stale group after a delete lights another footprint (the same class as the pick-cache failure that pf-edit has now); the lit pass's merged ranges must come out equal; the `look_of` packing needs fewer than 65,536 distinct looks, with a check. Proof before merge: byte-equal PNGs of the old and new path for select all, one footprint, a footprint with hidden items, net highlight over a selection, delete then undo, a drag, high contrast.
- Not measured: the cost of the lit pass per redraw with everything selected (`highlighted_ranges` walks every lit slot).

Decision (orchestrator, 2026-12-08): the whole-footprint emphasis goes to Later; select all 107 to 110 ms, clear 85 to 95 ms. The command is rare, it is 7 to 10 ms over the line, and the change touches the shader and the settled frame of every board. A smaller step for clear only, no renderer change: do not write the old highlight again in `with` when the closure repainted nothing (about 26 ms of 85); clear is under the line already, so not done.

## Review of critic `c-ux` on c76038495 (2026-12-08): merge after fixes

Report `~/kelvin-build/critic/pf-ux.md`; its tests are in the tree (`kux_`), two of them ignored for their length (the sheet highlight fuzz, over a minute in a debug build; the differential against `git`, about a thousand starts). All of them passed on the Mac before the two were ignored.

| Item | Fix | Seen failing first |
| --- | --- | --- |
| B1 a waiting sheet proposal repainted on every poll | `catch_up_sheet_emphasis` does nothing while the sheet ghost is shown | 20 of 20 polls |
| I1 a check that ended under a sheet tool preview wrote the live sheet's highlight into it | `show_markers` builds the sheet again when the canvas is not the sheet's own | 6,021 lit handles, then 0 |
| the same with a sheet drag, which draws into the sheet's own scene (not in the report) | also while a tool runs, as v02 did | `a_board_check_that_ends_under_a_sheet_drag_leaves_the_drag_or_the_sheet` |
| M1 a bulk highlight that changes nothing dropped the damage list | the list is dropped only when a word changes | by the critic's test |
| M2 the sheet kept the old highlight until the next poll after the split toggle or a full-width change | both handlers catch up | by the critic's fuzz (prints only) |
| M3 the dialog column of `docs/deviations.md`, and no test of `d:trailing.` | column says SSH; row added | read |
| M4 the text said A ships; option D pictures not listed | corrected above | read |
| M5 "only the app's save thread reaches the queue" leaves one way out | a KiCad API client can run `common.Control.save` (`RunAction`), which is the app's Save and writes through the queue, only for the open project, as KiCad's RunAction does. No Effect is missing. The message of c76038495 stays as it is | the critic's test |
| M6 `render/src/scene.rs` is over 1,000 lines | not done: it was over before the lane (1,015 on v02), and moving the emphasis code to its own file is not a line or two while other lanes edit the file | |

### Settled frames against v02, and the gates of the closing head (2026-12-08)

Two builds of `kelvin-app` on the Mac, v02 6b93e7a06 and the same tree with the lane merged (33657eb33), both with the same three temporary scenes (`pfux-select-all`, `pfux-select-clear`, `pfux-sheet-catch-up`; not committed). 25 scene pairs on pic_programmer and video, light and dark, 2880 x 1800: `default`, `checks`, `checks-drc`, `checks-sheet`, `sheet-markers`, `sheet-exclusions`, `sheet-net-highlight`, `sheet-group-selected`, `sheet-pin-selected`, `sheet-tool-wire-start`, `sheet-tool-symbol`, `find-schematic`, `agent-ghost-dark`, `plugin-proposal-dark`, `highlight-two-nets`, `net-colors-highlight` and the three temporary ones. All 25 are identical outside these, which differ by intent or by run:

- the layer panel: the 8 pt strip behind the copper swatches and the section rows of option D;
- the chevron of the Options row in the checks panel, 6 pt further in (option D, above);
- the "Completed in ... s." line of the checks panel (a time);
- in `video net-colors-highlight`, the notice "Checking the board against the schematic..." is there or not from run to run, on v02 too (2 of 3 runs on each build had it); compared on a pair that both have it.

Judged: `~/kelvin-build/tmp-pf-ux/judge/final/` (`contact.png`, `crops-panels.png`, `crops-chevron.png`, `crops-netcolors.png`, `crop-c1.png`; the pairs in `v02/` and `cand/`).

v02 moved the check input code (pf-drc's phases in `DrcInput::scoped`): `t3/pf-ux-final-v02` holds the resolution, which keeps the phases and the copy on the check thread.

Gates: at 19669a80b, `-p kelvin-app` 22 + 1,935 + 5 passed, 0 failed, 36 ignored; render lib 148 passed, 5 ignored; engine `vcs checks effects:: properties` 204 passed, 3 ignored (the differential against `git` ran and passed there before it was ignored). At 33657eb33, engine `checks drc:: effects:: threads::` 273 passed; app tests of the touched areas 78 passed, 2 ignored; comments 0 forbidden. No whole-corpus gate: the lane writes no file format code in this round.

The lane closes with this head.

## For the owner

First minute with a project (audit item, nothing built): the audit measured 34 to 52 s of steps against 5 to 8 s that the machine needs. Proposal: open on the board with the checks collapsed, no dialog before the first view, and the one next step (for example "Update board from schematic") named where the work is, not in a menu. This is a product call; it adds or moves always-visible surface.

Contrast: the table of Part 4 is on `t3/pf-ux-contrast`, not on the candidate. The two light-look changes are listed there for a choice.


The section rows at the foot of the layers panel, four looks in both themes: `~/kelvin-build/tmp-pf-ux/judge/owner/layer-sections-options.png` (variant code was throwaway, not committed). The owner picked D, which ships.

| Option | What changes | What the lane sees |
| --- | --- | --- |
| A | nothing | the count is hard to read in light (2.31:1) |
| B | count at full muted colour (5.28:1, part of `t3/pf-ux-contrast`) | readable; name and count become one level |
| C | name in ink, count muted | two clear levels; the section names then compete with the layer names above |
| D | count in its own column before the chevron, full muted colour | one quiet level, counts line up; the lane's choice |

Three collisions inside KiCad's own hotkey table (`shell/keymap.rs`). The port keeps them; a Kelvin preset could move one side.

| Keys | First row | Second row | What the user meets |
| --- | --- | --- | --- |
| `F8` | `common.Checker.nextMarker` (line 734, everywhere) | `common.Control.updatePcbFromSchematic` (lines 1001 and 1029, board and sheet) | on the board and the sheet `F8` opens Update PCB from Schematic; the next marker is reached only from the checks panel |
| `Alt+3` | `eeschema.InteractiveSelection.SelectNode` (line 1033, schematic) | `common.Control.show3DViewer` (line 1198, everywhere) | in the schematic `Alt+3` selects a node and does not open the 3D viewer |
| `N` | `common.Control.gridNext` (line 834, everywhere) | neighbour of `M` (Move) | a slipped finger changes the grid; no collision, only a trap |

## For pf-sch: two blocking saves of one state differ in the board file

On `complex_hierarchy` two blocking saves of the SAME engine state, in two directories, write `.kicad_pcb` files that differ: line 22296 is `(net "Net-(Q201-E)")` in one and `(net "Net-(Q204-E)")` in the other (unordered iteration in net naming). It is not caused by the save path of this lane (both files come from `Engine::save`). The test, as it ran (add it to `crates/engine/src/core/save_board_later_tests.rs`, which has the `hierarchy` helper that opens the project and moves one symbol on each of two sheets and one footprint):

```rust
#[test]
fn two_blocking_saves_agree() {
    let (mut a, a_dir) = hierarchy("det-a");
    let (mut b, b_dir) = hierarchy("det-b");
    a.save().unwrap();
    b.save().unwrap();
    let (x, y) = (files(&a_dir), files(&b_dir));
    let differing: Vec<&str> = x.iter().zip(&y).filter(|(p, q)| p.1 != q.1).map(|(p, _)| p.0.as_str()).collect();
    assert!(differing.is_empty(), "differ {differing:?}");
}
```

Run: `~/kelvin-build/lane-cargo pf-ux test -p kelvin-engine --lib -- two_blocking_saves_agree`. Result here: `differ ["complex_hierarchy.kicad_pcb"]`; the schematics, the project file and the local settings agree.

## For another lane

- For pf-route: `tools/route/autoroute.rs` `autoroute_continue` runs `engine.query("board.route_selected_anchors")` and `engine_apply_with` per anchor on the frame (1.1 s per connection). Same shape as `zone_fill.rs`: snapshot job, `ProgressReporter::mirrored_to(job)`, revision check on hand-over.
- For pf-exports: `palette/form_export.rs`: `Runner::Now` and `spec.job == None` run on the frame; the `Running { done }` receiver dies with the form, so a closed dialog loses the success or failure toast. Keep the receiver on the palette state and register the export in `background_jobs` with `set_cancel`.
- For the engine lane: `zone.merge_filled` takes 8.9 s in a debug build on jetson (comparison of every zone and the commit); the engine is away for that time.

- Selection path (`shell/stage.rs` `set_selection`: `describe_selection` 23 to 49 ms and `emphasize` 3 to 4.4 ms on jetson): see "What sets the floor". Proof of the split: the jetson harness rows "selection: select one footprint".
- The panel hide buttons listed under Part 3.

## What a reviewer should attack first

- `LaterWrites::texts` (`core/save.rs`): the project file and the local settings are written by the save job after the documents, as they were by `save_project` and `save_board_project`; a failed write sets the flag again through `mark_text_unsaved`. Check the order against `save_modified` and the case of a board that is saved without a project.
- `autosave_saved`: the removal of autosave files and the history commit run on the history worker, in the order of the old thread; the removal is now limited to the files that were saved.
- `find_bar::poll`: the result of a search is dropped when the text, the options or the board changed since it started.
- The census budget: it records today's counts; a review should read the lines of the files that run on the frame.
