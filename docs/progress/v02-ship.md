# v0.2 lane `ship`

Scope: `docs/briefs/v02-lanes.md`, section "ship". Branch `lane/ship`.

## State

| Item | State |
| --- | --- |
| 1. 24 failing app tests | done: 0 failing |
| 2. Data safety | done |
| 3. macOS accessibility | done: no Kelvin fault; a probe proves the tree |
| 4. Porcelain surfaces and the dialog audit | done |
| 5. Update check | done |

## How to run

- Engine tests: `~/kelvin-build/lane-cargo ship test -p kelvin-engine`. `cargo` stops at the first test target that fails.
- App tests: `sh scripts/test-refs.sh` (needs `KELVIN_REF`), build with `lane-cargo ship test -p kelvin-app --bin kelvin-app --no-run`, then run the binary that cargo names in its `Executable` line from `crates/app`. Never pick the newest `deps/kelvin_app-*` file: the app program has the same name pattern and opens a window. That happened once on 2026-12-04 (a Kelvin window stood on the MacBook screen for about ten minutes) and `~/kelvin-build/tmp-ship/apptest.sh` now reads the name from the build log.

## 1. The 24 tests

Full run of 2026-12-04 02:07: 1662 passed, 0 failed, 18 ignored, 1073 s. Full run on `d1bafbd3b` (with the later tests): 1666 passed, 0 failed, 18 ignored, 1105 s. Two full runs on `2137c08bd` (merged with the fab lane), load average 43 to 50 from other lanes: first 1666 passed and 1 failed (`show_ratsnest_flips_...`: connectivity not built within the 60 s of its helper; it passes alone in 1 s, three times), second 1667 passed, 0 failed, 18 ignored, 1246 s.

| Tests | Cause | Fix |
| --- | --- | --- |
| 7 `language_tests` | the lane's KiCad install had no translations when the list was made | environment; no code change |
| 4 `sch_tools`, 1 `library_open` | the reference project layout (`D:/kelvin/...`) was missing | `scripts/test-refs.sh` (`20b5a15b2`) |
| 9 hotkey page, grid labels, 4 `keymap::editor`, 2 F5, router keys | Windows key events and key names on macOS | `20b5a15b2`, `cd08afa73` |
| 1 datasheet viewer | the test set the mode on a copy of the metadata | `20b5a15b2` |
| 1 simulator user signals | real fault: a workbook without an analysis tab lost its signals | `cd08afa73` |
| 1 save failure words | a Windows path in the test | `869eaf0cf` |

Real faults that the full runs found beside the 24: Backspace did not delete on a Mac (`cd08afa73`); six more tests assumed Windows or the dark board (`cd08afa73`, `25548aff3`).

Engine library tests (2026-12-04 02:10): 2809 passed, 4 failed. All four are the environment of the lane: the drawing sheet test needs the corpus under `crates/engine/D:` (passes with it), LTspice is installed on this Mac, `ngspice` is not, and `KELVIN_OFFLINE=1` forbids the `ssh` transport of the clone test. The integration targets of the lane pass: `kill_mid_save` (2), `undo_redo_save` (1).

## 2. Data safety

Reproduced before the fix:

- `kill -9` during `kicad pcb upgrade --force` on a copy of `jetson-agx-thor-baseboard`: an empty board in 4 of 8 trials.
- Cmd+Q and the close button dropped unsaved edits without a question (Mac mini, real window): exit 0, board unchanged, no history.
- `kill -9` after an auto-save with KiCad's default local history: the next open offered nothing; the edit was lost.

After:

- The same upgrade, killed while the temporary file exists, 8 of 8: the board keeps its old bytes (84,806,775). A temporary file `*.kicad-save-<pid>-<n>` stays beside it, as KiCad's does.
- `tests/kill_mid_save.rs` kills a writing process 24 times: no truncated or mixed file.
- Quit, window close, project switch and import into another project ask "Save changes to ...?". Mac mini, real window: Cancel returns; Discard leaves the files unchanged; Save writes the edit.
- After a kill, "Recover Unsaved Changes" offers Restore and Discard (KiCad's `kicad_manager_frame.cpp`); Restore brought the edit back on disk.
- First save of an existing project backs it up: see "Critic fixes", item 4.
- `tests/undo_redo_save.rs`, `pic_programmer`: 116 edits, 46 undos, 9 redos, 69 saves; the disk equals the editor after each save, every eighth save reopens equal, undo all and save gives the opened files back.

Found by the lane's own second reading and fixed, each with a test that failed first:

- A dangling link in a project folder made every command-line save fail (`c7402126d`).
- An edit made while a save was still writing could lie below the "last save" tag and not be offered (`8b36f4a1d`).
- Quit did not ask about unsaved symbol library edits (`f93a2b311`).
- A `kelvin.json` that is not an object stopped the start (`f38bc09a8`).

Limits:

- The two limits that stood here (an offer of an untagged v0.1 history, and a same-second auto-save) are gone: see "Critic fixes".
- A logoff or a kill cannot save symbol library edits; KiCad has no auto-save for them either.

## 3. macOS accessibility

The empty tree comes from the automation driver on the Mac mini: `health_report` fails `tcc_accessibility` for `~/.cua/host/bin/cua-spacesd`, and TextEdit also reads as 0 elements. From inside the process (`scripts/mac-ax-probe.sh`), Kelvin's content view answers a placeholder on the first query and the whole tree on the next (28 elements on the setup wizard; 114 and 126 on a project window). No change in `vendor/rune` for this item. To drive Kelvin by element from the mini, a person must grant Accessibility to that executable.

`vendor/rune` did change for item 2: `App::guard_close`, so that an app can hold a quit or a window close and ask first.

## 4. Porcelain

- Tool strips: Annotate, ERC and Assign Footprints looked switched on; they now use the plain ink (`6732462ef`).
- Search pane: columns that are empty in every row are hidden; library names truncate in the middle with the whole name on hover.
- Collapsed layers pill keeps its own width. 3D gizmo axis colours come from the theme.
- Sheets panel, symbol editor inspector, footprint list: judged in snapshots of both themes; no change needed.

Dialog audit (2026-12-04): all 1073 scenes rendered at 1440x900 without a failure or a panic; the 551 dialog scenes stood in 46 contact sheets, all judged by eye (light). The 20 dialogs of the white-text fix were judged again in light and dark.

| Finding | Where | State |
| --- | --- | --- |
| Typed text in form dialogs was white, so invisible on porcelain (Rune's default text colour) | every command form, clone, layer presets, size and pair cards, inspector chooser, gerber draw parameters | fixed; `theme/ink_tests.rs` fails on a `text_input` without `.color` |
| A long path ran out of the right edge of a message dialog | `import-symbols` | fixed (`wrap_anywhere`) |
| Selected choices drawn as black primary buttons, which competed with OK | Simulation Model Editor, netlist exporters | fixed: the shared choice chip |
| Windows path as the ngspice example on a Mac; "KiCad" named as the program that checks for updates | simulator, setup wizard | fixed |
| Four preference scenes opened another page than their name says (indices moved) | `preferences-packages`, `-maintenance*`, `-pcb-colors`, `-symbol-colors` | fixed, pinned by a test |

Left as they are, on purpose: strings that KiCad's translation catalogues key on and that name KiCad (for example "Choose which one should be imported to KiCad.", the rescue text of Remap Symbols): a changed word loses the translation. `produce-pcb` shows `%s` placeholders: it is a scene of KiCad's unused base class and no menu opens it.

## 5. Update check

`engine/src/update_check.rs`, `app/src/update_notice.rs`: one request a day on a background thread to the latest release of `hridaya423/kelvin`; a chip "Kelvin x is available" in the status bar opens the release page; no request before the network question of the first run is answered with yes, none in scenes or under `KELVIN_OFFLINE=1`. Snapshot scene `update-notice`. No real request was made: no network in tests.

## Critic fixes

Findings of `~/kelvin-build/critic/ship.md`.

| Item | Outcome | Tests |
| --- | --- | --- |
| 1. Recovery over newer files | fixed | `autosave::tests`: the v0.1 history, an unmarked newer history, upgrade then kill, a file changed outside, a superseded auto-save, a kill in the second of the save |
| 2. Request before the network question | fixed | `update_notice::tests`, `start_wizard::tests`, `preferences::program_tests` |
| 3. Command line replaced read-only files | fixed in the shared writer | `atomic_file::tests`, `jobs::upgrade::tests` |
| 4. First save froze the window | fixed | `project::first_save::tests`, `shell::saving::tests` |
| 5. Two atomic writers; `pcb stitch` without backup | fixed; `pcb stackup` uses the same save | `stitch::tests` |
| 6. Dark snapshots, import error text, silent skips, quit with a dialog, key order, large files | fixed | below |
| 7. File parity drifts | moved to lane/parity | |

### Recovery

The local history is offered only if all of these hold: a commit below HEAD carries a `Last_Save_*` tag; HEAD holds a change since that mark that the disk does not have; and at least one such file on disk is not newer than the auto-save. Before the first auto-save of a session Kelvin commits the files as it found them and marks them saved, so the work of that session is offered after a kill, also over a history that version 0.1 left. If a restore would replace a file that changed outside Kelvin after the auto-save, the dialog names the auto-save time and the files with their times, and Keep Current Files is the default. Otherwise it names the auto-save time and the last save, and Restore is the default, as in KiCad. Times are local time.

### First-save backup

It starts on a background thread when a project opens. A save, a quit or a project switch that comes first is held until it ends, the window stays live and a notice says so. It follows the backup setting of KiCad: with the incremental format (the default) it is a commit in the local history tagged `Save_before-kelvin_1`, with the zip format a `<name>-before-kelvin-<time>.zip` in KiCad's backup folder (project or user folder, as the setting says). A project with a linked project file is zipped in both formats, because the history would hold only the link. The command line takes the same backup before its first save.

Measured on `jetson-agx-thor-baseboard` (97 MB folder) with the `perf` build of `kelvin mcp` on the MacBook at load average 23 to 28, two runs for each format. First save, which takes the backup in the same call: 5.59 and 4.64 s with zip (19.0 MB file), 6.39 and 6.97 s with the local history (22.6 MB). Later saves: 1.03 to 1.91 s. So the backup costs about 4 to 6 s once for each project; in the window it runs beside the work, and a save in those seconds waits for the rest of it. Opening the project took 0.6 to 1.2 s.

### The rest of item 6

- `--theme dark` now turns the dark theme on in a scene or snapshot.
- The import dialog says "Cannot read symbol library '...'." with the reason in words. The `import-symbols` scene reads from `KELVIN_REF`.
- A test of `kelvin-app` that cannot run prints `skipped: <test> did not run ...` on the real stderr, which the test harness does not capture (1060 places in 165 files). Run from a folder without the reference layout, `autosave::` and `shell::saving` printed 14 such lines.
- A quit or a window close while a dialog is open is refused with the system bell, as `EDA_BASE_FRAME::windowClosing` does for a quasi-modal dialog. The simulator, the viewers, the footprint assignment and the image converter are windows of their own in KiCad and do not hold the quit. Different from KiCad: a second quit while "Save changes" is open also rings.
- Delete now takes the place of its name among the global actions of one key (`ACTION_MANAGER::m_actionNameIndex` is a `std::map`), on the board and on a schematic. Falling through to the next action when Delete is disabled was already so.
- Limit: for the other keys that two global actions share, Kelvin keeps the action of the editor first. Applying the name order to all of them would change 16 more keys, where KiCad's result depends on whether the frame has a handler for the common action, which Kelvin does not model.
- Changed test expectations of the first pass come from two earlier commits: `635837692` hid the status chip that `find_things_tests` read (the keymap name shows only when it is not the default), and `11304b426` (Porcelain) darkens light net colours, which `net_color_tests` now expects (`theme/pcb.rs`).

### Accessibility of a packaged app (item 8)

`cargo build --profile perf -p kelvin-app -p kelvin-cli -p xtask` at `a9e7adecc` (one commit before the last: the quit that waits for the backup), `xtask package` with the stock folders and without 3D models, ad hoc signature. Probed on the Mac mini (macOS 27.0.1) with `scripts/mac-ax-probe.sh Kelvin.app`: `Contents/MacOS/kelvin-app`, 112,113,424 bytes, sha256 `5889f3a43699024bcfb994b72897c0a087210f45e4bc576f5218e86a4ffeb587`. Setup wizard: 28 elements, radio buttons and Cancel and Next named. Project window of `pic_programmer`: 114 elements (view tabs, layer rows and their eye buttons, tool strip, status bar). The first query of a window answers 2 elements, the second the tree. On a first start the intro film stands in front (8 elements, "Skip the intro film"); for the two counts it was switched off with `KELVIN_INTRO_FILM` naming no file, and the project run had a private `KICAD_CONFIG_HOME` with settings and empty library tables. The package and its copy on the mini were deleted after.

### Evidence

- Full `kelvin-app` run after items 1 to 6: 1672 passed, 6 failed, 18 ignored, 1143 s. The six were faults of the new tests (the key helper had no Enter; two tests expected KiCad's switch to be absent from `kicad.json`). After the fix, and after the last change: `autosave::`, `shell::saving`, `shell::leaving`, `shell::keymap`, `update_notice::`, `start_wizard::`, `preferences::`, `symbol_editor::`, `project_manager::`: 223 passed, 0 failed. The full run was not repeated.
- In that full run 37 tests printed `skipped:` (ngspice and plugin programs that this Mac does not have, bench boards).
- With the fixes taken out again, 8 new app tests, 2 engine tests and the stitch test failed.
- Engine library tests filtered to `symbol_edit first_save atomic_file jobs::upgrade project:: vcs:: fab::`: 260 passed, 1 failed (`the_clone_command_...`: `KELVIN_OFFLINE=1` forbids the `ssh` transport). `kelvin-cli`: 23 passed, 1 failed (`the_ray_tracer_draws_a_demo_board_...` reads `D:/kelvin/ref` below `crates/cli`, which this Mac does not have; the file is not changed by this lane).
- `xtask comments`: 0 forbidden in 0 files. `cargo check --workspace --all-targets` passes.
- Snapshots judged (`~/kelvin-build/tmp-ship/snaps`, from the `perf` build), dark: `recover-unsaved`, `recover-unsaved-newer-files` (also light), `start-wizard-privacy`, `preferences-packages`, `confirm-unsaved`, `update-notice`, `import-symbols`, `search-pane`, `annotate-messages`, `symbol-editor-colors`. One fault found and fixed: the list of changed files broke inside the time. The white canvas of `symbol-editor-colors` is KiCad's colour theme that the scene picks.

## Merge of `v02` after craft, studio3d and export3d

- Six conflicts, both sides kept: `kelvin.json` is read as an object only and `read` is visible to the preference modules; the rows `KelvinUpdates` and `MoveKeepsWires`; the poll keeps `poll_backup`, the update notice and the studio capture; the tests of `tools/edit.rs` and `tools/route.rs` stay in the files that craft moved them to, with the skip reports added (28 places in the merged files).
- The three new writers of `kelvin.json` (`preferences/wires.rs`, `viewer3d/studio.rs`, `viewer3d/parts.rs`) go through the atomic writer.
- `a_move_that_ends_over_a_sheet_drops_the_items_into_it_...` failed: since craft `4e564eb4a` Move on a schematic keeps wires attached by default, and such a move has no sheet drop. The test now selects KiCad's plain move. For the orchestrator: with the default, Move over a sheet no longer drops the items into it.
- After the merge: `cargo check --workspace --all-targets` passes; `xtask comments` 0 forbidden; app tests of recovery, backup, quit, keymap, update check, wizard, preferences, edit, route and craft's routing card and guides, 3D settings and the symbol editor by name: 250 passed, 0 failed, none skipped; engine `first_save atomic_file vcs:: jobs::upgrade start_wizard fab:: symbol_edit`: 182 passed, 1 failed (the `ssh` clone test, offline); `stitch` and `stackup` of the command line: 2 passed. The full app run was not repeated.

A second merge followed, because `ax` landed in `v02` during the first. Conflicts in `engine/src/core/mod.rs` (the fields `first_save` and `ax_cache`, both kept) and `engine/src/lib.rs`. `cli/src/ax/install.rs` wrote the client's `mcp.json` and the skill with its own temporary file and rename; it goes through the atomic writer now, which keeps a symbolic link and refuses a read-only file.

`cli/tests/mcp.rs` failed after it: since `ax` the command `kelvin mcp` serves the ten tools unless `--full-tools` is given, and a reply carries its JSON as text, without `structuredContent`. The test asks for the full list and reads the text. After the second merge: `cargo check --workspace --all-targets` passes; `xtask comments` 0 forbidden; app tests of the modules above with `shell::attach` and the drawing sheet editor: 261 passed, 0 failed, none skipped; engine `ax::` with the engine filters above: 198 passed, 1 failed (the `ssh` clone test); command line: 33 passed in the library, 1 in the binary, `tests/mcp.rs` 1. The ray tracer test of the library fails without the reference layout below `crates/cli` and passes with it.

A third merge followed for `plugins` and `v02tests`. Four conflicts: the saving functions that `plugins` guards while a plugin run drafts (`save_footprint`, `save_library`, `save_project`, the board and schematic save, and the marking of `mark_unsaved`) carry that guard in `core/save.rs`; `json_settings::atomic_write` stays removed and the plugin trust list is written by the atomic writer; two test files keep the skip report. After it: `cargo check --workspace --all-targets` passes; `xtask comments` 0 forbidden; app tests of the modules above with the find and select tests and `shell::plugins`: 302 passed, 0 failed, none skipped; engine filters above with `draft`, `save_board_later`, `json_settings` and `trust`: 203 passed, 1 failed (the `ssh` clone test), 2 ignored; `kelvin-plugins` 29 passed; command line as after the second merge. The full app run was not repeated.

## Decisions

- Deviations are in `docs/deviations.md`, section "Lane ship (v0.2)".
- Kelvin refuses a read-only file on the command line, although `kicad-cli` 10.0.8 replaces it (measured). The task asked for the refusal.

## For the orchestrator

- `~/kelvin-build/pc-sh ship '...'` on 2026-12-04, about 06:55 PC time: `sh /c/kelvin-build/user-files-check` printed `USER KICAD SETTINGS FILES CHANGED: now 2026-11-20 01:23:13 2026-11-24 22:24:35 , baseline 2026-11-20 01:23:13 2026-11-21 14:45:02` (exit 1). The new write time is 2026-11-24 22:24:35, ten days before this lane's call, and both calls of this lane went through the wrapper. The exact commands of the lane, in the directory `/d/kelvin/build/tmp-v02-ship/ro`: `timeout 120 /c/kelvin-build/kcli pcb upgrade --force <dir>/b.kicad_pcb` and `timeout 120 /c/kelvin-build/kcli sch upgrade --force <dir>/s.kicad_sch`. Nothing was repaired.
