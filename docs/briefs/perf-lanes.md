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

## Hard invariants

- Kelvin is an exact port of KiCad 10.0.8. Every file Kelvin writes and every number and order in an output stays byte-identical. A faster algorithm is welcome only when its result is the same, including rounding, tie order and iteration order. The gates: `cargo xtask roundtrip`, `cargo xtask oracle <kind>`, `cargo xtask drc-compare`, the fill equality tests, the fab comparisons. Run the gate that covers what you touched before your first edit (record its numbers) and after every step.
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
- Disk is the limit on how many lanes can run. An engine lane builds only the engine and `xtask`: `cargo test -p kelvin-engine --lib -- <filter>`, `cargo build --profile perf -p xtask`, never the app and never `--workspace` (the orchestrator's merge check builds the rest). An app lane builds the app only when it must. Delete what you no longer need under `$CARGO_TARGET_DIR` and `$TMP`.
- Timing: the debug profile is for tests; measure speed with `--profile perf`. Prebuilt perf programs of `v02` before your changes are at `C:/kelvin-build/perf-bin` (`READY.txt` lists them, the environment and the boards under `C:/kelvin-build/perf-boards`): that is your "before". Ten or more agents load the PC: take the best of five for a time, and prefer counts.
- The KiCad side of any comparison: `C:/kelvin-build/kcli` only, on a copy, with a timeout.

## Report

End your turn only when every confirmed finding is done or written down with its reason. Last message: commits (first..last), the table of findings with before and after numbers, the gates with real counts, what remains and what sets the floor, "For another lane", and what a reviewer should attack first.
