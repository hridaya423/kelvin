# Performance lane pf-exports2

Order: an export must not freeze the window (the jetson VRML export held it for 30 to 44 s). Branch `t3/pf-exports2`, worktree link `~/Honey/kelvin-wt/pf-exports2`, PC build directory `C:/kelvin-build/target-v02-pf-exports2`, debug profile. Base: v02 `12c7e27c9`. No exporter got faster or slower on purpose.

## How an export runs now

- The form (`shell/palette/form_export.rs`) takes a snapshot on the frame, then a `kelvin-output` thread writes. `Engine::board_aside()` is the board alone; `Engine::aside()` adds the schematic. The result arrives in `form_export::poll` as the same toast or log as before. A status bar item shows the running export.
- Exports that are not forms use `form_export::off_the_frame`.
- A thread starts when the window has a waker and is not headless. `find_bar::beside_the_frame` also asks for an open project, which GerbView, the archive and the 3D image can lack.
- A second export that would write a file that is being written is refused with "<title> is still writing <file>". Files are compared, not folders.
- Closing the project leaves the export running. Quit waits for it (toast "Kelvin quits when the export is done"), then quits. A close that does not ask waits in `form_export::finish`.
- VRML, IDF, HyperLynx, DSN, footprint report, board BOM, studio GLB and PCB3D, GerbView export, 3D image and the fields table write through a temporary file and a rename. The engine job writers (schematic plot and print, CMP, netlist, STEP) write as before; quit waits for them.
- `Engine::aside()` and `board_aside()` no longer build a throwaway `Engine::empty()`. That constructor looks up KiCad's stock folder on disk: up to 2.2 s measured on the loaded PC, on the frame.
- The toast of the query exports and of the job exports has one form: "Wrote <file>.", "Wrote <file> and <other>.", "Wrote <n files> into <folder>."

## Inventory

Moved off the frame:

| export | entry | module |
| --- | --- | --- |
| VRML, IDF, HyperLynx, Specctra DSN | `Action::ExportVrml`, `ExportIdf`, `ExportHyperlynx`, `ExportSpecctraDsn` | `shell/export.rs`, `palette/form_export.rs` |
| STEP, GLB, STL and the other OCCT formats | `Action::ExportStep` | `shell/export_3d.rs` (the whole job ran in `prepare`, on the frame) |
| studio GLB, PCB3D | `Action::ExportStep` | `shell/export_studio.rs` (board copy and project open were on the frame) |
| footprint report, CMP, board BOM | `Action::GenerateReport`, `ExportCmp`, `GeneratePcbBom` | `shell/board_outputs.rs` |
| schematic plot, print, BOM | `Action::Plot`, `Print`, `GenerateBom` | `shell/plot.rs`, `print_sch.rs`, `bom.rs` |
| netlist through a generator | `Action::ExportNetlist` | `shell/netlist.rs` |
| legacy BOM (query and user script) | `Action::GenerateBomLegacy` | `bom_dialog/mod.rs` |
| Symbol Fields Table > Export | `State::fields_table_export` | `fields_table/export.rs` |
| Archive Project | `project_manager::archive` | `project_manager/mod.rs` |
| GerbView > Export to PCB Editor | `State::run_export` | `gerbview/export.rs` |
| 3D viewer > Export Image (encode and write) | `State::save_3d_image` | `viewer3d/export.rs` |

Off the frame before this lane: board plot, print and Gerbers, drill, position, IPC-2581, ODB++, D356, GenCAD, netlist without a generator, DRC and ERC report, jobset runs.

Still on the frame, left alone (one small object each): symbol SVG, footprint `.kicad_mod` export, footprint and symbol view PNG, simulator PNG and CSV, board statistics report, pin table CSV, hotkey export, embedded file extract, drawing sheet save-as, image converter, PCM export, 3D copy to clipboard. Imports are not exports and are not changed.

## Times on jetson, debug build, Windows PC

"Before" is v02 `12c7e27c9`: how long the press held the frame thread. "After" is the head of the branch: CPU time of the frame thread for the press, and the worst frame while the export ran. 4 rustc processes at the start of the run, so wall time has outliers that CPU time does not.

| export | before: press held | after: press | after: worst frame while running (CPU) | export done after |
| --- | --- | --- | --- | --- |
| VRML | 39 to 44 s | 1.6 ms | 12.4 ms | 54 to 69 s |
| IDF | 159 ms | 2.1 ms | 11.8 ms | 0.2 s |
| HyperLynx | 2.4 s | 1.4 ms | 9.8 ms | 4.6 s |
| Specctra DSN | 4.3 s | 2.2 ms | 12.7 ms | 7.0 s |
| footprint report | 125 ms | 0.3 ms | 12.2 ms | 0.2 s |
| CMP, board BOM | 6, 7 ms | 0.3 ms | 13.4 ms | 0.03 s |
| STEP, GLB, STL | 2.2, 2.1, 2.4 s | 1.9 ms | 15.2 ms | 3.4 to 4.4 s |
| studio GLB, PCB3D (1) | 10.5, 43 s | 1.0 ms | 14.1 ms | 19, 65 s |
| schematic PDF, SVG, DXF, PS, print | 2.8 to 5.3 s | 0.4 ms | 9.9 ms | 3.5 to 6.1 s |
| schematic BOM | 1.0 s | 0.3 ms | 9.2 ms | 1.1 s |
| netlist with a generator, netlist (1) | 1.2, 1.4 s | 1.8 ms | 8.9 ms | 1.3 to 1.5 s |
| Symbol Fields Table | not timed | 2.6 ms | not measured | 1.1 s |

(1) In the old test build the studio exports and the netlist without a generator ran inline; the shipped app already ran their writing on a thread, so the "before" figure is not what a user saw. STEP, GLB and STL did hold the window.

Snapshot cost on the frame: 1.2 ms for the board, 1.2 ms for the whole design.

## Proof and gates

- `frames_keep_arriving_while_the_jetson_board_is_exported_as_vrml` (ignored, run by name): press 1.15 ms, 4203 frames while it ran, none over 16 ms of CPU (worst 8.8 ms), 3 over 16 ms of wall time (worst 46 ms). With `threaded()` forced to false it fails: press 49,780 ms, 0 frames. The test also fails if one frame takes 250 ms of wall time, so a thread that waits is caught. CPU time is read with `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` and `QueryThreadCycleTime`.
- `what_the_frame_waits_for_during_each_export_on_the_jetson_board` (ignored): passes for all 20 forms and the fields table.
- Bytes: 50 files of the 20 form exports on pic_programmer (saved and with an unsaved edit) and the VRML of video and jetson, against v02: 20 identical, 30 identical once dates and per-run temporary names (`unsaved-export-<hash>`, `kelvin-pcb3d-<pid>-<time>`) are masked, 0 different. VRML sizes: jetson 80,900,234, video 41,684,620, pic_programmer 9,993,705. Run on `c5f0c480e`; not rerun, because the later commits cannot change these bytes (the snapshot change drops a value that was discarded; the fields table is not a form).
- Bytes of the outputs that are not forms: each has a test that compares the file of the threaded export with the result of the same command run in place (fields table, legacy BOM netlist, archive, GerbView board, 3D image).
- `cargo xtask comments`: 0. `cargo check --workspace --all-targets`: passes (Mac).
- App suite on `c5f0c480e`: 1965 passed, 1 failed (the frame-touch census, below).
- After the later commits, the app tests of the touched modules (filters: export, fields_table, bom_dialog, gerbview, viewer3d, leaving, plot, print, netlist, board_outputs, project_manager, attach, find, preview, save_beside, zone_fill, palette, tab_state, theme): 525 passed, 3 failed, 12 ignored. The census (below); the 3D image test (a fault of the test, fixed in `9bef7d7fd`, rerun passes); `a_pinned_footprint_library_...`, which failed once in its setup (`fs::copy` of the shared reference folder of pic_programmer found a file gone) and passes in the full suite and on rerun.
- Engine tests (`cargo te -- inspect vrml idf hyperlynx specctra gerber`): 44 passed.

## Frame-touch census: needs the orchestrator's word

`theme::tests::places_that_read_or_write_a_file...` fails until these lines of `theme/frame_touch_budget.txt` change. The lane lowered one line (`shell/export_3d.rs whole design` 2 to 1) and raised none.

- `shell/board_outputs.rs file`: 2 to 3. The new place is `atomic_file::write` in `write_file`, which runs on the export thread.
- `shell/palette/form_export.rs wait`: new line, 1. It is `finish`, which waits for running exports when the window closes without asking. This one does run on the frame thread, on purpose.
- `shell/pcb/tables.rs wait`: 5 found, 4 allowed. This lane did not touch the file; the fault is on v02 `12c7e27c9`.

## Left

- The one frame that shows the STEP, GLB or STL log costs 84 to 116 ms of CPU (v02: 87 ms in the same place).
- The preview of the Export tab of the Symbol Fields Table costs 1.0 s on the frame. It is the dialog's preview, not the export.
- The engine job writers (schematic plot and print, CMP, netlist, STEP) do not write through a temporary file. Quit and close wait for them; a killed process can leave a partial file, as before.

## Worth a hostile read

- `leaving.rs`: quit during an export now waits and then quits without a second question.
- `form_export::claimed`: for folder jobs it trusts the job's preview names.
- `Engine::board_aside` shares the library manager's loaded libraries; `aside` is unchanged apart from not building `Engine::empty()`.
