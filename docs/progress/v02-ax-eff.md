# v0.2 lane `ax-eff`: fewer calls and tokens for agents

Branch `t3/ax-efficiency-agent-calls` (from `v02` at `99f1d0f4b`), worktree linked at `~/Honey/kelvin-wt/ax-eff`. Builds on the PC only: `~/kelvin-build/pc-sh ax-eff`, build dir `C:/kelvin-build/target-v02-ax-eff`, scratch `C:/kelvin-build/tmp-v02-ax-eff`.

Targets (against the KiCad arm): tool calls at or below KiCad's, cost-weighted tokens at most 0.5x on dev tasks 1 to 8 and on held-out 9 to 12 (0.8x until the orchestrator raised it), 36/36 passed. Held-out transcripts are not read until the measurement.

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

## Check pass axeff5-check (2026-12-08, binary from b62bcfa56)

Tasks 2, 7, 9 to 12: 6/6 passed. Tables per task are in `docs/ax/scoreboard.md`. Tasks 2, 9 and 11 were each first in their batch and read nothing from the cache on the first turn (write 12.6 k tokens instead of 3.5 k), about 17 k cost-weighted each.

## Where it stands (2026-12-08; the wrap-up order was withdrawn, work goes on; the three repeats have not run)

Target: 0.5x KiCad, that is 411.7 k dev and 112.9 k held out, 36/36. Latest: dev 0.74x to 0.75x, held out 0.61x to 0.76x (one repeat, cache state decides). Tool calls are at or below KiCad's in total, not on tasks 1, 2, 6 or held out.

What remains, with the evidence:

1. **Task 6, the dev gap.** 343 k of 618 k; the other seven dev tasks together are 275 k (0.52x), so task 6 must fall to about 136 k. About half its cost is output (34.8 k tokens, 174 k weighted): the agent types track and via coordinates and retypes them on each retry (20 `do` calls, 4 undos). Needs `ax-place`'s pair mode of `board.autoroute` and length tuning. Seen on the way: `board.add_via` with `net` on a point with no copper refuses ("takes the net \"\""), and "Via location violates DRC." names no obstacle. Measure task 6 again when the pair mode is in `v02`.
2. **Task 1.** `place_footprint near:` puts the VCC pad on the far side from the anchor, so the agent deletes and replaces the part (`ax-place`).
3. **Task 7.** The agent still runs `--help` for the export commands (8 KB) and reads the written CSVs back (10.6 KB); one turn writes 12 k tokens. Either the export replies carry row counts and the first rows, or the fab files come from one `kelvin.*` call.
4. **Task 2.** 7 calls: footprint field positions come back relative to the footprint in nm while `item.set` takes absolute ones, and the agent converts by query.
5. **Fixed overhead.** MCP tools and notes add 3.7 k tokens of context per turn, the skill and `Skill` tool 0.9 k (probed: 7,712 tokens without, 12,329 with). Trimming wording would gain about 2 %; not worth it.
6. **Held out.** No transcript was read. By numbers only, tasks 9 and 10 are at or above KiCad's cost and task 10 uses 8 calls against 3.
7. **Reply budget.** The last commit raises the result budget from 3 KB to 6 KB and shows the start of a result that cannot be cut, instead of nothing (dev transcripts of the `axeff` passes: 22 cut results, 10 of them under 6 KB, 5 refused outright). It is tested and **not measured**: neither binary above has it. ERC violations also carry `at` (mm) since this commit: the call sheet had promised positions for ERC, and only DRC had them.
8. Then the three repeats for the final table.

Also open: the agent in the Kelvin arm lists Claude Code's own `design`, `doctor` and `plugin-authoring` skills beside `kelvin`; `CLAUDE_CODE_DISABLE_BUNDLED_SKILLS=1` does not remove them.

Engine `ax::`: the 19 `narrow` walk tests pass alone (1,155 s, 4 threads), including the two that outlasted the 900 s limit.

## Warm pass axeff6-warm (13a3b7a45)

11/11 passed (task 6 not run). Dev without 6: 249.6 k, 0.47x. Held out: 124.1 k, 0.55x (target 112.9 k). Table in `docs/ax/scoreboard.md`. Task 4 took 11 calls: the agent tried the netclass via (0.6/0.3), `board.stitch_vias` placed none and said only `removed_by_drc: 84`; it now returns `removed_for` (rule and count).

