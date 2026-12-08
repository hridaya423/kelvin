# v0.2 lane `ax-eff`: fewer calls and tokens for agents

Branch `t3/ax-efficiency-agent-calls` (from `v02` at `99f1d0f4b`), worktree linked at `~/Honey/kelvin-wt/ax-eff`. Builds on the PC only: `~/kelvin-build/pc-sh ax-eff`, build dir `C:/kelvin-build/target-v02-ax-eff`, scratch `C:/kelvin-build/tmp-v02-ax-eff`.

Targets (against the KiCad arm): tool calls at or below KiCad's, cost-weighted tokens at most 0.8x on dev tasks 1 to 8 and on held-out 9 to 12, 36/36 passed. Held-out transcripts are not read until the measurement.

## Baseline (2026-12-08, `80eadc5d8`, 3 repeats, dev tasks only)

Mean cost-weighted tokens per task, from the transcripts of `v02-r1..r3`:

| Task | Kelvin | KiCad |
| --- | ---: | ---: |
| 1 | 41.7 k | 44.8 k |
| 2 | 62.9 k | 72.6 k |
| 3 | 33.7 k | 44.4 k |
| 4 | 132.6 k | ~121 k |
| 5 | 30.7 k | 24.5 k |
| 6 | 386 k | 300 k |
| 7 | 111.9 k | 133.6 k |
| 8 | 97.4 k | 82.7 k |

Per dev task the Kelvin arm splits into cache write x2 51.8 k, output x5 45.8 k, cache read x0.05 14.3 k. Task 6 is 43 % of the dev total.

Measured, not assumed: Claude Code 2.1.337 passes the whole 2,230-byte MCP instructions to the model (no 2 KB cut).

## Task 6 (USB pair): what was probed

- KiCad's diff pair placer cannot drop a via pair anywhere near U1's pins (64 positions tried from `U1:30` on B.Cu, all refused at the first leg). The designer's two vias there are staggered, which the pair router cannot make. The port is faithful (`v02-bench.md`), so "the pair router succeeds on this board" is not reachable without leaving KiCad's algorithm.
- `board.autoroute` without `pairs` routes 3 of 4 connections in 1 s; the fourth fails because each net's via takes the other's place. Order, `shove`, `via_cost` and rip-up do not change it. With `pairs: true` it runs 50 s and hits the 30 s script limit.

## Done

Targets raised on 2026-12-08 by the orchestrator: cost-weighted at most 0.5x KiCad on dev and held-out, 36/36. Task 6 routing and `place_footprint near:` belong to lane `ax-place`.

- Script shapes agents write: positional and aliased `find`, results that are arrays, hidden `id` and `ref` on rows, `kelvin.item`, `drc().rules`, query aliases, `id`/`ids`, a folder as `path`, `zonesAt` in mm, a note instead of a silent empty result, KiCad layer names.
- Call sheet in `kelvin_ax::do_tool::INSTRUCTIONS`. Claude Code 2.1.337 cuts server instructions at about 4,096 characters (probed with a stub server); the sheet is 3,979. File and fab commands are in the `do` description.
- `do` takes `path`. Replies name files and revision, `not_written_yet`, and the changed properties with counts.
- `kelvin.export.layers` (two `picture: true` calls give one stacked picture in the reply), `render` annotate `pads`.
- `board.stitch_vias`: `fill_gaps`, and `connected` / `isolated` in the output (multichannel: 77 vias, 77 reached on F.Cu and on B.Cu, no new violation, one call).
- Plugin scaffold returns the files' text and shows a field read and one edit; `test` passes on the plugin's own run. The scaffold keeps its `palette` and `panel` mounts: without them a plugin an agent writes would not show in the app.
- Lean skill; the bench's Kelvin arm installs it with Kelvin's installer (`docs/ax/scoreboard.md`, methodology change).

## Calibration passes (dev tasks, Kelvin arm, one repeat; task 6 left out)

| Pass | Passed | Tool calls | Cost-weighted | KiCad (3-repeat median, same tasks) |
| --- | --- | ---: | ---: | --- |
| baseline `80eadc5d8` (median) | 7/7 | 103 | 539.6 k | 50 calls, 529 k |
| `axeff1` (`0c56542ca`) | 7/7 | 52 | 412 k | |
| `axeff3` (`18eb0da90`, with `ax-place`) | 7/7 | 38 | 283 k | |

## Open

- Task 1: `near:` puts the VCC pad on the far side of the part from the anchor, so the agent moves it (4 extra calls). For `ax-place`.
- Task 6 is `ax-place`'s: `autoroute {pairs: true}` finishes within the 120 s wall (83 s) and routes 3 of 4; the neck is 83 um short for one via.
- Engine `ax::` tests: the first run hung at 0 % CPU after 33 CPU minutes and was stopped by PID.
- Full 12-task pass, then 3 repeats.

## Full pass axeff4-full (2026-12-08, binary ceaa10439, one repeat)

10/12 passed. Cost-weighted tokens against the KiCad 3-repeat medians: dev 1 to 8 606.6k vs 817k (0.74x), held-out 9 to 12 137.2k vs 225.7k (0.61x).

| Task | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Kelvin, k | 65.9 | 48.2 | 28.5 | 33.4 | 12.3 | 343.0 | 44.6 | 30.7 | 36.5 | 42.6 | 40.4 | 17.7 |
| Calls | 8 | 9 | 4 | 5 | 2 | 26 | 4 | 6 | 5 | 9 | 7 | 3 |
| Pass | yes | yes | yes | yes | yes | yes | no | yes | yes | yes | yes | no |

Task 7: the BOM command in the notes wrote reference ranges; fixed with `--ref-range-delimiter ''`. Task 12 (read by the orchestrator, not by this lane): `kelvin.export.render3d` draws no surface layers; the notes now send a plain 3D render to `kelvin pcb render`, and the studio picture itself has another owner. Held-out transcripts stay unread.

Also in this head: DRC violation items carry `at` and `box` (tracks `from`, `to`, `width`) in mm, from task 2 where 4 of 9 calls looked up positions (replay estimate 4 calls, about 15k); the notes advise `preview` over apply then undo (task 6: 4 undo calls).

Engine `ax::` at e68775f4f: 114 passed, 0 failed, 7 ignored; the two walk tests `a_track_angle_rule_walk_...` and `a_walk_with_a_firing_rule_for_every_restricted_provider_...` were still busy when a 900 s limit stopped the run.
