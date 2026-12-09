# Performance and experience lanes (campaign of 2026-12-06)

The user's order: "improve ALL performance, memory etc. memory cant be this shit. Make memory AS EFFICIENT as possible", "speed up everything ... even the auto router. i want that to feel 10x faster and 10x better", then "try to improve EVERYTHING ... performance (speed and memory efficiency), UX, UI, AX, DX, token efficiency". Kelvin must be better than KiCad at everything; a target is never relaxed to "match KiCad".

Read `docs/briefs/v02.md` and `docs/briefs/v02-fix-lanes.md` first (machines, builds through `~/kelvin-build/pc-sh <lane> '...'`, no window, no comments in Rust, commits as `Hridya Agrawal <66767013+hridaya423@users.noreply.github.com>`, no push, no merge into `v02`, ask the user nothing, start no subagents). This file wins where they differ.

## Baseline and targets

Baseline numbers are indicative (one run each on a loaded PC, i9-13900K, RTX 4070 Ti and UHD 770; MacBook M4 Pro). Board: jetson-agx-thor-baseboard (25,386 tracks, 1,125 footprints, 125 zones) unless named.

| Measure | KiCad 10.0.8 | Kelvin today | Target |
| --- | ---: | ---: | ---: |
| App at rest, board open (Mac footprint) | 1,638 MB with its board window (`~/kelvin-build/tmp-mem/kicad-gui-1.fp`), 539 MB with no view | 2,411 MB (1,031 MB graphics) | under 600 MB |
| App at rest, board open (PC working set) | 595 MB with no view | 1,857 MB | under 600 MB |
| Zone fill phase | 15.68 s | 3.1 to 4.2 s | under 0.4 s whole; under 50 ms after one edit |
| DRC phase | 41.46 s | 0.9 to 1.2 s | under 120 ms |
| Region DRC after one edit (`ax::Scene`) | none | about 209 ms (CM5 96 ms, video 41 ms) | under 16 ms on every board |
| Board load phase (CLI) | 7.14 s | 0.29 to 0.38 s | under 0.1 s |
| App: open board to first frame | not measured | 7.9 s (vme-wren 25.9 s) | under 0.8 s |
| Interactive frame, edit command and its frame | not measured | not measured per frame | under 8.3 ms CPU per frame; under 16 ms per edit |
| Router: route start, routing step | n/a | not measured | under 16 ms, under 8.3 ms |
| Autorouter | KiCad has none | no benchmark exists | 10 times faster and measurably better on a named benchmark |
| Agent benchmark (12 tasks) | 1.00 (cost-weighted tokens), 95 calls | 1.09 to 1.53, about 230 calls, 12 of 12 pass | under 0.5, under half the calls, 12 of 12 |

A target you cannot reach is not a reason to stop early or to propose less: reach what the structure allows, then give the measured floor and what sets it.

## Targets since 2026-12-06 14:55: a thousand times

The user's order: "set delusional targets 1000x better so atleast you can reach even 50x or 100x better." The table above is the old bar; it is now the least that counts as progress. The new targets are a thousand times the start of the campaign. A lane that reached the old target has not finished. A lane that ends under fifty times its start gives the proof of the floor: the bound that sets it (bytes of information that must be touched, a hardware limit, an output that must stay byte-identical), measured, and the structure that would move it. The hard invariants below do not move.

| Measure (jetson unless named) | Start | Target |
| --- | ---: | ---: |
| Check after one edit (`ax::Scene`) | 209 ms | 0.2 ms |
| Full DRC phase | 1.0 s | 1 ms |
| Zone fill, whole | 3.5 s | 3.5 ms |
| Zone fill after one edit | 3.5 s (a whole refill) | 1 ms |
| App: open to first frame, a board opened before | 1.0 s | 1 ms to a picture, 10 ms to the full first frame |
| App: open to first frame, a new board | 1.0 s | 100 ms |
| CLI board load | 0.29 s | 0.3 ms |
| Edit command and its frame: CPU | 150 to 310 ms of rebuild | 0.3 ms |
| Edit command and its frame: bytes allocated | 1.1 GB | 1 MB |
| Layer toggle | 495 ms, 2.8 GB allocated | 0.5 ms, no allocation that grows with the board |
| Interactive frame (pan, zoom, hover, select, drag): CPU | not measured, budget 8.3 ms | 0.1 ms |
| Router: cold start | 568 ms, 300 MB allocated | 0.5 ms, 0.3 MB |
| Autorouter: time per connection | 1,129 ms | 1 ms |
| Autorouter: quality on `route-bench` | no number | every connection of the set routed, fewer vias and less length than the designer's routing, 0 DRC violations |
| Memory at rest, board open | 1,864 MB | 100 MB (a thousandth is less than the design's own data: state the bytes the design needs, and get to a small multiple of that) |
| Open: peak memory | 2,040 MB | 150 MB |
| Each export and each schematic row of the scoreboard | ODB++ 11.6 s, IPC-2581 10.1 s, sheet PDF 2.5 s, ERC 2.2 s | a thousandth of its start; under a hundredth is not done |
| Agent benchmark: calls for 12 tasks | 240 | 24 |
| Agent benchmark: tokens of requests and replies | 93,528 | 5,000 |
| Engine edit to a focused test result | 283 to 461 s | 0.5 s |
| Cold check of the workspace | 1,639 CPU s | 16 CPU s |
| UI thread: longest block by any action | not measured | 0.1 ms |

How to think about a target like this: tuning does not reach it. Ask what the least work is that the result needs (which bytes change, which items can be affected), keep state between runs so that work is paid once, make the cost follow the change and never the board, share one structure in place of copies, move work to where it is free (the GPU, another thread, the time before the user asks), and delete a stage whose output nobody reads. Where an output must equal KiCad's, find the proof that a cheaper computation gives the same bytes, and write the property test that would catch it if the proof is wrong.

## Wind-down (the user's word of 2026-12-08 09:20)

"realistically lets just accept it yeah? like i think stop speed stuff ... its 0.1s ... we're already xxx faster than kicad. if its like a notable stupid regression then fine. v0.2 is a early beta. we dont need to hyperperfect on speed this much. so like after the main speed ones are finished with their current task order them to finish up. the main thing we should have running then is just the autorouter being made properly"; and: "correctness is crucial. make sure correctness is there and speed work merges and stops eventually". Each speed lane finishes the task it has now, sends it as a candidate, and closes; no new speed item starts. A slowdown is accepted unless it is notable: over what a person notices (100 ms on an open or a command, 16 ms on an interaction) and plainly a mistake. Correctness work goes on to the end: exact KiCad output, the user's files, review blockers, test faults. The autorouter (pf-router, plan steps 2 to 11) is the main work.

## When to stop (the user's word of 2026-12-07 22:40)

The thousand-times targets were a stretch, not a finish line: "1000x was just for fun, obv its not all reachable ... if they are like really really fast, and the only difference they can make is like by doing a HUGE change and that saves maybe like 5% more perhaps that can be put for later since like yk we want to focus on getting it out." A measure is done when the next gain needs a large structural change (a rewrite of a shared structure, a crate split, a change in many other lanes' files) for a small user-visible gain (about 5 % of what the user feels, or a time already under what a person can notice: under 16 ms for an interaction, under 100 ms for an open or a command). Write it under "Later" in your progress file with the measured gain and the size of the change, and move to the next item that a user feels. Correctness work (exact KiCad output, a review blocker) is never "Later".

## Hard invariants

- Kelvin is an exact port of KiCad 10.0.8. Every file Kelvin writes and every number and order in an output stays byte-identical. A faster algorithm is welcome only when its result is the same, including rounding, tie order and iteration order. The gates: `cargo xtask roundtrip`, `cargo xtask oracle <kind>`, `cargo xtask drc-compare`, the fill equality tests, the fab comparisons. Run the gate that covers what you touched before your first edit (record its numbers) and after every step.
- Gate tiers since 2026-12-08 07:40 (the user: "what if the subagents dont excessively test, and do like 3-10 and then stop and say it should be fine, u review and merge, and at the end all the testing can be done on warm builds w/o the waiting?"). A lane's candidate needs: the focused tests of what it touched; its gate on a sample of 3 to 10 corpus files that the change reaches (jetson among them where the work runs on it), all identical or equal; `cargo xtask comments`; and the before and after numbers. Then the lane sends it and goes on with the next item; it does not run a gate on the whole corpus unless the orchestrator asks. The orchestrator merges on that plus a critic where the change keeps state between calls or changes what a file writer reads. The whole-corpus gates (byte comparison, `drc-compare`, the fill comparisons, `roundtrip`, the plot and fab comparisons) run in batches on `v02` from the orchestrator's warm build directory after a run of merges; a failure goes back as the first task of the lane whose merge it bisects to.
- Rerun after a small fix (the user, 2026-12-08: no waiting on gates that cannot change): rerun only the tests of the code the fix touched and the one proof the fix is about. A gate that passed before is rerun only when the fix can change its result; say why in the report. Wait on a running gate only when no other work of the lane can go on; otherwise keep working beside it.
- Settled frames stay pixel-identical (baseline PNGs before the first edit).
- The interactive router (`crates/engine/src/router`, KiCad's PNS) keeps KiCad's results. The autorouter is Kelvin's own layer: its results may change, upward, never with a DRC violation, and the same input gives the same output on every run and thread count.
- The security gate of plans 001 and 010 is not loosened. Every new `CommandDef` and `QueryDef` sets `effects` (and a query its `scope`).
- No new dependency unless nothing present can do the job (say why in the report); GPL-3-compatible only. No `unsafe` without a stated proof obligation in the progress file and a test that would catch its failure.
- Never open a project inside `D:/kelvin/ref` in place. Never start a file under a `deps` folder by hand.

## How a lane works

1. Your leads are in `~/kelvin-build/perf/harvest/<area>.leads.txt`: raw notes of an investigator (Gemini 4 Neon) that was cut off after nine minutes of reading. They are unverified. Some will be wrong, some small, some large. Your task file under `~/kelvin-build/perf/tasks/<area>.md` says what the area is and which directions deserve depth. Earlier work is in `docs/speed/ranked.md` and `docs/progress/speed-*.md`: read what touches your area so that you do not redo it.
2. Measure before you change anything. Build a profile of your area on the named boards with numbers that do not depend on machine load: counts (calls, items visited, pairs tested, allocations, bytes copied, clones of the board, rebuilds of an index), CPU time of one run, peak bytes. Add counters or timers where none exist (test-only or behind an existing trace switch; no comments). Write the profile in your progress file. This turns each lead into confirmed, refuted or too small, and it finds what the investigator did not reach. You are an investigator too: the leads are a start, not the scope.
3. Rank by measured gain. Do the structural changes first: work that need not happen, incremental in place of whole, an index in place of a scan, sharing in place of copying, one pass in place of three, a compact layout in place of boxed items, threads where the order of results is kept. Then the long tail.
4. One finding, one commit: the change, a test that pins the behaviour it must not change (or names the gate that does), and the before and after numbers in the commit message and in the progress file. A change that does not move a number you can show is reverted.
5. Keep going. A lane that reached twice the speed has not finished a ten times target: change the structure again or prove the floor. Do not stop at the first working subset and do not end your turn to ask whether to continue.
6. Stay inside the files your task names as yours. Other lanes run beside you in the files listed under "Others" in your task: do not edit those; if a finding needs one, write it under "For another lane" in your progress file with the place and the measured gain.
7. Keep `docs/progress/perf-<lane>.md` current after every commit: the profile, a table of findings (lead, verdict, gain, commit), the gates with real numbers, what remains with the reason, "For another lane", and what a reviewer should attack first.

## Builds and measurements

- `~/kelvin-build/pc-sh <lane> 'cargo ...'` only; one cargo command at a time; exit 75 is the disk floor (do not build; go on with work that needs none; say so), exit 3221226505 is out of memory (wait two minutes, retry once). The script copies its commands to the PC as a file; never pipe text into `ssh win-pc`.
- One `pc-sh` call per lane at a time (since 2026-12-07): each call replaces the lane's checkout on the PC, so a call while another runs would swap the tree under a build. The script holds a lock per lane on the PC and exits 76 in that case: wait for the first call. For a read-only command beside a running build (a log tail, `ls`, `df`) use `~/kelvin-build/pc-sh <lane> --peek '<cmd>'`: it runs in the present checkout without sync, lock or prune. On the Mac every cargo call goes through `~/kelvin-build/lane-cargo <lane> <cargo args>`, never `cargo` directly.
- Disk is the limit on how many lanes can run. An engine lane builds only the engine and `xtask`: `cargo test -p kelvin-engine --lib -- <filter>`, `cargo build --profile perf -p xtask`, never the app and never `--workspace` (the orchestrator's merge check builds the rest). An app lane builds the app only when it must. Delete what you no longer need under `$CARGO_TARGET_DIR` and `$TMP`.
- Timing: the debug profile is for tests; measure speed with `--profile perf`. Prebuilt perf programs of `v02` before your changes are at `C:/kelvin-build/perf-bin` (`READY.txt` lists them, the environment and the boards under `C:/kelvin-build/perf-boards`): that is your "before". Ten or more agents load the PC: take the best of five for a time, and prefer counts.
- The KiCad side of any comparison: `C:/kelvin-build/kcli` only, on a copy, with a timeout.
- Two build pools on the PC since 2026-12-08 05:47: lanes that build on drive C take one of 2 slots of their own pool (C:/kelvin-build/pc-sh-run/cpool), lanes on drive D one of 2 slots of the D pool, so a queue of D builds no longer holds C builds back (before: 3 shared slots, all 3 held by D builds while C sat 98 % idle; four from 2026-12-08 02:04 to 2026-12-08 02:25 saturated drive D at 0 % idle; three from 2026-12-07 21:35, two from 08:50; four from 07:00 to 08:50), taken in order of arrival: a waiting call prints its place in the queue and who holds the slots, and prints again when its place changes. History of the limit: every lane builds on the hard disk while drive C is under its floor. At 06:55 the PC ran 18 cargo and 38 rustc processes at once and one lane waited two hours on cargo's package-cache lock; at 08:43 the disk was 0 % idle with a queue of 14 and rustc processes got 3 CPU-seconds in 19 minutes. Inside `pc-sh` the name `cargo` is a wrapper (`C:/kelvin-build/pc-sh-run/bin/cargo`, source `~/kelvin-build/pc-cargo-wrapper.sh`). `build`, `check`, `clippy`, `rustc` hold a slot for the whole call. `test`, `te`, `ti`, `to`, `bench`, `run` and `xtask` hold a slot only while they compile (the wrapper builds first with `--no-run` or `build`, frees the slot, then runs your command), so a long test or gate run blocks nobody. A call without a free slot waits and prints who holds them; the wait counts against your timeout, so give build calls 3 hours. Build less: one cargo call for the builds of a step, a single test binary instead of a suite, no perf-profile build unless the step measures. A critic reads and runs single tests; it starts no cold build on the PC without the orchestrator's word. Do not call `cargo.exe` by its path to go around the queue.
- The reference corpus is read-only for Kelvin's own programs too (since 2026-12-07): `kelvin` writes a `.kicad_prl` next to each project that it opens, as `kicad-cli` does, and a script that ran `kelvin sch erc` on `~/kelvin-ref` in place left 193 of them there. Copy the projects to the lane's scratch folder and run on the copy; a timing run that must read a reference path in place sets nothing and writes its output elsewhere. On the Mac the folders `demos` and `qa/data` of `~/kelvin-ref/kicad` have no write permission, so such a write fails. On the PC nothing stops it: after a script that names `D:/kelvin/ref`, run `git -C D:/kelvin/ref/kicad status --short demos qa/data` and remove what the script left.

- Two items in flight (Move 2, the user's word of 2026-12-07: "yeah do move 2"). A lane never sits idle behind the PC queue. While a `pc-sh` call waits or runs (start it in the background and keep its log), the lane works on its next item on the Mac: read and write code, profile, and run `~/kelvin-build/lane-cargo <lane> check -p <crate>` or one focused test (`test -p <crate> --lib -- <filter>`), never the workspace and never the app unless the item is app work. `lane-cargo` holds the Mac's 12 GB floor and exits when it is reached: then do work that needs no build. Keep the two items on separate commits; one in the PC queue, one on the Mac. When the PC result comes back, record it and queue the next PC item at once.
- Since 2026-12-08 08:35: when drive C is under its floor, `pc-sh` first removes the `perf/incremental` folder of every lane on drive C that holds no `pc-sh` lock and whose folder has not changed for 60 minutes (4 to 8 GB each), then reads the disk again; only if C is still under the floor does it refuse. Such a lane's next perf build is a full one.
- A gate script stops when its build fails (`set -e`, or test the build's exit code before the next step). On 2026-12-08 a build refused at the disk floor let a script go on with the previous build's `xtask.exe`; its numbers belonged to the old code (pf-fill caught it).
- No lane runs `cargo check --workspace --all-targets`, in a gate batch or alone: the orchestrator's merge check runs it once on each merge for every lane. A lane builds the packages its change touches.

- Frame-touch census (since 2026-12-07, merge of pf-ux): app-side code that reads or writes a file, takes a lock, waits, starts a process or walks the whole design on the frame path fails `cargo xtask theme-check` (`theme/frame_touch_budget.txt`). Move such work off the frame; a budget line needs the orchestrator's word.

## Report

End your turn only when every confirmed finding is done or written down with its reason. Last message: commits (first..last), the table of findings with before and after numbers, the gates with real counts, what remains and what sets the floor, "For another lane", and what a reviewer should attack first.
