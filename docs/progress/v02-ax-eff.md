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

## Plan

1. Accept what agents write (find forms, find result as an array, id lookup, drc rules, query aliases, open a folder, `id`/`ids`).
2. Cheat sheet in the instructions; exact-name search gives signature and example.
3. Layer picture export (`kelvin.export.layers`, `kelvin pcb render --layers`).
4. Write replies name file and revision; stitching reports what it did.
5. Task 6: cheaper trials (layer pictures, path command, lengths in replies), no 30 s time-limit traps.

## State

Analysis done. Implementing.
