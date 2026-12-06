# Performance lane `pf-edit`: the edit path and the frames

Lane `pf-edit` of the performance campaign of 2026-12-06 (`docs/briefs/perf-lanes.md`). Worktree `/Users/hridyaagrawal/Honey/kelvin-wt/pf-edit`, build directory `C:/kelvin-build/target-v02-pf-edit` on the PC, scratch `D:/kelvin/build/tmp-v02-pf-edit`, profile `perf`. Board: jetson-agx-thor-baseboard unless named.

Target: an edit command and the frame that shows it under 16 ms; every interactive frame (pan, zoom, hover, select, drag, net highlight, layer toggle) under 8.3 ms of CPU; a cost that follows what changed and what is visible, not the size of the board.

## Tools

- `crates/app/src/shell/edit_counts_tests.rs`: the ignored test `what_an_edit_and_a_frame_copy_on_jetson`. It carries a counting global allocator (test builds only) and prints one `kcount` line per edit phase and per frame kind: wall time, allocations and bytes of the UI thread, of every other thread, and each allocation of 128 KiB or more (`u` for the UI thread, `t` for another thread), which is where a duplicated vector shows. Run: `~/kelvin-build/pc-sh pf-edit 'cargo test --profile perf -p kelvin-app --bin kelvin-app -- --ignored --exact shell::edit_counts_tests::what_an_edit_and_a_frame_copy_on_jetson --nocapture'`.
- `D:/kelvin/build/tmp-v02-pf-edit/snaps.sh <exe> <outdir>`: 13 board scenes on jetson, video and pic_programmer (light theme), PNG per scene. Baseline: `D:/kelvin/build/tmp-v02-pf-edit/base-png` from `C:/kelvin-build/perf-bin/kelvin-app.exe` (v02 at `5f4439333`, before this lane).

## Profile

Counts from `what_an_edit_and_a_frame_copy_on_jetson` on the PC (perf profile, jetson board, the machine runs ten lanes, so times are indicative and counts are exact). Run of 2026-12-06 at v02 `e68d4ba1d` plus this lane's counting test only (before any change).

| What | Wall (ms) | Copies and allocations |
| --- | --- | --- |
| edit command and its carry on the frame (move track, small footprint, big footprint, delete, net change) | 10 to 90 | UI thread 8k to 88k allocations, 1 to 25 MB; engine thread and rayon 20 to 100 MB, 17 to 43 allocations of 128 KiB or more |
| background rebuild of the scene after each edit (`Pcb::rebuilt`) | 150 to 310; 930 to 1480 for the big footprint | 1.1 GB per edit, 380 to 640 MB of it in allocations of 128 KiB or more (500 to 580 big allocations); 8.3 to 9.5 GB for the big footprint |
| install on the frame (`install_board`) | 0.5 to 4 | 3.1k allocations, 0.45 MB |
| full `ConnectivityData::build` per edit, started again by `spawn_rebuild` | 80 to 130, 890 under contention | all cores, the engine already holds the live data |
| hover (`first_hit`) | 0.04 | 10 allocations |
| hit test (`hit_test`) | 1.0 | 6k allocations on rayon workers |
| select a footprint | 26 | 6.4k UI allocations, 522k on other threads, 106 MB |
| deselect | 0.7 | |
| highlight a net | 2.3 median, 43 first | 2.9k UI allocations, 30 MB on other threads |
| layer toggle (`show_layers`) | 495 | 10.7M allocations, 2.8 GB, 1,786 big |
| drag a big footprint (`translate_all`) | 0.03 | |
| zoom (`set_zoom`) | 0.00 | |

Phases inside the background rebuild (`kprobe`, ms): `patch.plan` 7 to 19, `patch.items` 28 to 40, `patch.order` 6 to 15, `patch.paint` 3 to 45, `patch.rewrite` 0.4 to 45, `patch.bounds` 2.5, `rebuild.connect` 16 to 24, `connectivity.build` 80 to 130.

Reading: no frame kind except the select and the layer toggle is near the 8.3 ms budget on its own. The layer toggle repaints every item that reads visibility (nearly all) and tessellates each again. The select spends its time in `select_footprints` and the hit index, which a clone of the scene dropped before this lane. Every edit pays for a scene that is rebuilt in the background even when the carry already drew the edit in place, and for a connectivity build that the engine already has.

## Findings

| Lead | Verdict | Gain | Commit |
| --- | --- | --- | --- |

## For another lane

## What remains

## What a reviewer should attack first
