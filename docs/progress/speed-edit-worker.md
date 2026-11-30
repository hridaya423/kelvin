# Progress: the edit worker (stream `speed-edit-worker`, item A26)

Branch `speed/edit-worker` (from `dev` `60555b3d1`), worktree `t3-a91374c1-97a15af470b14c02`. Start 2026-11-30 about 17:30, time limit 5 hours. Board: jetson-agx-thor-baseboard from `C:/kelvin-build/bench/boards`, a fresh copy for each run.

Build directory `C:/kelvin-build/target-speed-worker`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-worker` (`c.sh <cargo args>`: the cargo guard, 21 GB floor, 590 s limit). Run output and the programs: `D:/kelvin/build/run-speed-worker`.

## Result in one paragraph

The worker is not built. The goal is not met: every action frame on jetson is still 27 to 105 ms (median) on both adapters, against 8.33 ms (RTX) and 16.7 ms (UHD). Two smaller changes landed: the repaint of the shown board runs on a thread beside the document rebuild (frame B), and `Design::find` scans in parallel (frame A). In one program with a switch, the first change cuts the refresh of frame B by the time of the document rebuild (undo of a delete: 93–142 ms serial, 42–67 ms parallel). End to end, the worst frame moves inside the run-to-run spread, except undo and delete on the RTX card. One UHD snapshot (`edit-click`) differed in 1 of 21 runs of the end program and in 0 of 13 runs of the start program; see "Open finding".

## Changes

1. `39f462304`. `State::refresh_parts` (`crates/app/src/shell/mod.rs`): when the board rebuilds in the background, the carry or hand-over of the shown scene (`carry_over`, formerly inline in `prepare_board_rebuild`) runs on a scoped thread. The UI thread rebuilds the document (`refresh_documents`, the former middle part of `refresh_parts`) at the same time. The thread owns the moved-out `Pcb` and scene and a clone of the board `Arc`; the document part reads only the engine, the sheets and the old document. The thread joins before the selection, the panels and the start of the rebuild job, so their order is unchanged. The synchronous path (no waker, the `--scene` runs and most tests) is unchanged.
2. `22880cea8`. `Design::find` (`crates/engine/src/core/design.rs`) scans each list of a document with `rayon` and collects in slot order, document by document. The found slots and their order are the same as the serial scan (`uuids`). Other document kinds keep the serial scan.
3. `637834fe2`, `92ad776fa`. A24's test of fast repeated input (`edit_tail_tests.rs`) also compares the net and layer panels, and after each undo the component and net panels. It now ends with a select and a delete: before that, the steps ended with the footprint restored, so a stale panel still compared equal. Break check: with the document rebuild dropped from the threaded path, the old test passed and the new test fails (component list). With the code restored, it passes.

## Decision: no worker in this slice

A worker that owns the engine needs a read copy of the engine for the UI thread. The reasons, from the code:

- `view(&State)` and the element handlers read `s.engine` directly (A24 counted 864 sites). Rune has no hook before an element handler (`AppSpec` has `poll`, `on_key`, `on_focus` and others, but no general one), so the UI thread cannot hold off a toolbar click or a hover that reads the engine while a worker has it. Moving the engine to the worker without a copy shows an empty project in those frames and loses that input.
- A cheap read copy needs `Engine: Clone` with copy-on-write parts. Not `Clone` today: `Project` (`project/open.rs`), `LibraryManager` (its caches), `ConnectivityData` and `LiveConnectivity` (a `OnceLock` and the join handle of the ratsnest thread; a snapshot must join that thread first), the route session, and the undo entries (`Entry` with `Picker`s). `Schematic` is `Clone` but deep. Only the board is shared (`Arc<Board>`, `Shared` lists).
- Connectivity changes on every board edit. Behind an `Arc`, each command on the worker deep-clones it while the UI holds the copy. Its clone cost on jetson is not measured.
- The app mutates the engine directly at about 70 sites outside tests (`engine.as_mut()` in dialogs, tools, the symbol editor, plugins). Each one must wait for the worker or go through it.

That is an engine refactor of several days, with a 9-minute engine rebuild in `perf`. I took the largest safe step inside one frame instead.

## Where the time of an edit goes (temporary timers, RTX, not committed)

Engine command (frame A), ms, one run with 1 `rustc` beside:

| Action | commands | net propagation | whole engine call |
| --- | ---: | ---: | ---: |
| drop (move) | 3.8 | 4.7 | 12–14 |
| rotate | 12.1 | 9.6 | 20–21 |
| flip | 9.9 | 19.2 | 20–22 |
| undo / redo | – | 15.4 / 10.9 | 12–18 |
| lock / unlock | 13.2 / 14.8 | 15.9 / 11.0 | 22–33 |
| delete U21 | 12.3 | 51.2 | 20–21 |
| undo of the delete | – | 38.3 | 56–68 |
| track delete | 27.0 | 30.7 | 39 |

- In the commands, `Design::find` took 1.4 to 5 ms a call (it scans every schematic screen and every board item), 3 to 10 calls between two commands (change 2).
- `Commit::watch_board` (teardrop anchors and track links) took 0.2 ms on jetson: its pads have no teardrops. Not changed.
- A track delete changes `board.tracks` (one `Shared<Vec>`), and the UI holds board snapshots, so the command deep-clones every track. Not changed (engine model, outside this slice).

Refresh (frame B), one binary (`bin-probe`) with `KPROBE_SERIAL` on and off, 9 `rustc` beside, ms of the carry and document block, two runs each:

| Action | parallel | serial |
| --- | --- | --- |
| drop | 8.7 / 12.9 | 17.1 / 17.5 |
| rotate | 9.6 / 23.3 | 22.1 / 13.9 |
| flip | 30.8 / 25.9 | 23.9 / 25.5 |
| undo | 16.1 / 16.8 | 26.9 / 15.8 |
| redo | 18.2 / 18.1 | 17.7 / 14.3 |
| lock | 19.8 / 23.1 | 26.3 / 20.6 |
| unlock | 18.0 / 23.1 | 21.0 / 25.2 |
| delete | 11.5 / 16.4 | 21.4 / 46.3 |
| undo of the delete | 41.8 / 67.0 | 141.7 / 93.0 |
| track delete | 16.1 / 15.5 | 24.7 / 24.3 |

The document rebuild alone is 1.3 to 9.5 ms (20 to 41 ms in the undo of a delete). The carry is the larger part (8 to 113 ms); in the undo of a delete it is `hand_over` → `show_items` in the render crate.

## Action frames, start against end

`actions.py` (A24's script), worst frame within 300 ms of the action, headless waits removed. Four alternating pairs per adapter (`m2`–`m5`), median and range in ms. RTX: 0 `rustc` beside at the start of the pairs, 3 at the end; UHD: 2 at the start, 1 at the end.

| Action | RTX start | RTX end | UHD start | UHD end |
| --- | --- | --- | --- | --- |
| drop | 40.0 (37.2–43.5) | 42.4 (33.3–43.5) | 56.5 (49.9–59.8) | 47.1 (41.9–74.2) |
| rotate | 33.9 (30.5–42.2) | 35.0 (31.4–41.6) | 32.9 (30.4–41.7) | 29.2 (25.8–44.7) |
| flip | 58.9 (50.3–63.7) | 56.9 (56.2–59.8) | 60.9 (52.9–62.0) | 57.6 (50.5–65.7) |
| undo | 52.3 (36.3–55.1) | 43.6 (41.9–46.1) | 50.3 (49.2–57.2) | 56.3 (48.3–69.5) |
| redo (palette) | 60.0 (58.8–70.1) | 62.7 (60.9–87.0) | 68.0 (62.3–72.1) | 71.8 (54.0–77.0) |
| lock | 69.2 (52.6–91.9) | 72.9 (52.6–79.7) | 54.7 (50.7–59.7) | 73.1 (51.0–95.4) |
| unlock | 52.6 (38.8–64.4) | 48.9 (39.7–62.5) | 41.9 (38.8–43.7) | 39.7 (38.8–58.3) |
| delete U21 | 48.0 (45.2–62.1) | 35.0 (27.8–37.3) | 41.5 (36.3–43.2) | 35.0 (34.1–36.6) |
| undo of the delete | 104.0 (85.9–117.6) | 95.6 (91.4–102.7) | 94.6 (80.9–114.7) | 104.6 (62.7–137.5) |
| track delete | 62.4 (52.5–69.6) | 58.2 (56.4–84.0) | 36.6 (25.0–49.8) | 39.4 (21.2–42.7) |

The worst frame is frame A (engine) or frame B (refresh), whichever is larger, so a cut in one of them often does not move it. Clear gains: delete on both adapters, undo on RTX. The UHD lock and undo medians rose, but their ranges hold the start medians. No row reaches the bar.

## Proof (end `92ad776fa` against start `60555b3d1`)

| Check | Result |
| --- | --- |
| `snaps.py`, RTX | 9 of 9 pictures, 0 different pixels |
| `snaps.py`, UHD | 8 of 9 with 0; `edit-click` 3,397 pixels in the first run (see "Open finding") |
| UHD `edit-click`, repeated | end: 1 of 21 runs differ (3,397 pixels), start: 0 of 13, change 1 alone (`bin-p1`): 0 of 6 |
| Action script end picture (`--snap` at 16 s) | 0 different pixels on both adapters; judged by eye (track deleted, ratsnest, saved toast) |
| Saved files after Ctrl+S | 24 project files per adapter; equal except `power.kicad_sch` line 11,329 (the known random uuid). `.history` not compared. |
| Test of fast repeated input | passes; break check above |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,527 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 24 ignored (end state, twice) |
| Engine `core::` tests | 804 passed, 0 failed, 2 ignored |
| `cargo test --profile perf -p kelvin-render` | 81 passed, 0 failed |
| `cargo check --profile perf --workspace --all-targets` | passes; warning counts as at the start (engine lib 14) |
| `xtask comments` (built in `perf`) | 0 forbidden in 0 files |
| px (60 pictures), digests | not run: they use `pcb_snap` and `pcb_bench` of the render crate, which this branch does not change |
| Memory at rest | not measured. The changes add a scoped thread per refresh and `rayon` tasks per find; they keep no new state. |

## Open finding: the UHD `edit-click` picture

The odd picture is A24's: 3,397 pixels at two of the six click points (480,300 and 480,500); the items clicked there stay bright, as if an older selection emphasis survives. A24 saw it at 10 to 40 % with the deferred drop and did not find the cause. Here it came once in 21 runs of the end program (the first run of a `snaps.py` sequence, while other agents compiled) and never in 13 runs of the start program or 6 runs of change 1 alone. The counts do not tell whether change 2, change 1 or neither causes it. The emphasis that the rebuild thread applies is captured when the job starts (`Rebuild.emphasis`), and `install_board` emphasizes again from the current state; a race between the thread result and the clicks is the likely place. The orchestrator decides whether this blocks the merge; change 2 can merge alone.

## What remains, largest first

1. The worker (the brief's steps 1 to 4). Prerequisites: `Engine: Clone` with shared parts for the project, the library manager, connectivity (join the ratsnest thread first), the route session and the undo entries; then the UI holds the snapshot and every `engine.as_mut()` site outside the command path waits for the worker or goes through it.
2. Frame A without the worker: net propagation (5 to 51 ms, `pcb/connectivity`), the track list deep clone on a track delete (`Board.tracks` is one `Shared<Vec>`), the other linear scans (`locate`, `owner`).
3. Frame B: the carry (`update_items` placement, `show_items` in the undo of a delete) is render-crate work (A28's area).
4. The open finding above.

## Tools (`D:/kelvin/build/run-speed-worker/tools`, also in my scratch folder)

- `actions.py`, `table.py`: A24's scripts with my work folder. `med.py <adapter> <tag prefixes>`: median and range over runs. `probes.py`: the `kprobe` lines of `bin-probe`.
- `snaps.py` (A24's cases), `one.py <ref tag> <tags> <case>`: one case against a reference.
- `probe.patch`: the temporary timers of `bin-probe` (`KPROBE_SERIAL=1` joins the carry before the document rebuild).
- Programs in `D:/kelvin/build/run-speed-worker/bin/`: `bin-start` (`60555b3d1`), `bin-end` (`22880cea8`, the code of the end state), `bin-p1` (change 1 only), `bin-probe`.
