# Ranked speed items

The orchestrator of the speed phase keeps this list. Source of each number: `docs/speed/scoreboard-app.md` (app) and `docs/speed/scoreboard.md` (batch jobs against KiCad). Board `jetson-agx-thor-baseboard` unless the row names another. An item merges when the scoreboard shows its gain and the gate of the touched code gives identical results.

## Round 1, app side (2026-11-29)

| Rank | Item | Measured now | Target | Branch | State |
| --- | --- | --- | --- | --- | --- |
| A1 | Click freezes the app at button release: 5 of 15 single clicks | 2.8 to 24.5 s, both adapters | every click frame under 8.33 ms; work that is longer runs off the frame with feedback | `speed/click`, then `speed/click-2` | first cure merged 2026-11-29 (`78692626c`): click frame max 22,937 ms to 781 ms (RTX), 24,511 to 862 ms (UHD 770), the agent's numbers on a loaded machine. Still over the bar: 0.1 to 0.8 s on a dense spot. A1b merged 2026-11-29 (`846ebadec`): max 781 to 46.6 ms (RTX), 862 to 38.6 ms (UHD 770), the agent's numbers on a loaded machine; memory at rest rose from 1,173 to 1,661 MB. A1c merged 2026-11-29 (`1d25f55c2`): `guess` runs on a thread; worst click frame on the RTX card 46.6 to 29.2 ms, on the UHD 770 38.6 to 65.2 ms (a very loaded run: the untouched pan row reached 332 ms); memory at rest 1,661 to 1,564 MB (1,173 MB before the pick cache); DRC reports and plots of six boards byte-identical to the state before the text change. Open, item A1d, waits for A11 (the drag path must stop writing to the board before the board can be shared) and for a quiet machine: the release frame (`gather`, the warm-up check), the apply frame (properties panel text 18 ms), memory under +100 MB, the cache kept across edits (a rebuild costs about 6 s of CPU on jetson after each edit) |
| A2 | `BoardScene::build` and the CPU part of the first frame | 2,495 to 2,881 ms; vme-wren 5,470 ms; first frame CPU 732 ms | under 500 ms on jetson (all cores, same scene bytes) | `speed/scene-build` | merged 2026-11-29: build 2,646 to 490-684 ms (orchestrator's run), vme-wren 5,807 to 1,235 ms (agent); scene digests equal on 30 boards. Rest: one earcut of a 167,342-point polygon, 0.7 to 1.0 s |
| A3 | GPU time of a frame on the UHD 770 | scene pass 49 ms, UI and composite 23 to 28 ms: 13 frames a second | under 16.7 ms for the sum | `speed/uhd-gpu`, then `speed/uhd-gpu-2` | first cures merged 2026-11-29 (`8c4ddfd2d`), orchestrator's run with `pcb_bench`: moving frame 73.9 to 50.9 ms, zoom 8 62.9 to 26.2 ms, still frame 73.9 to 0.18 ms; RTX moving 3.0 to 2.3 ms; 0 different pixels in 8 snapshot pairs (agent). A3b merged 2026-11-29 (`aa18a55e3`), the agent's numbers: pan 52.0 to 6.2-9.0 ms on the UHD 770 (reuse of the composed board, strips only), full draw 52.0 to 47 ms (one triangle for each primitive); a zone-edge coverage fault of `dev` fixed (47 pixels changed on the whole board, judged by eye). Still over the bar: zoom step and resize (full draw 47 ms, 26 ms at zoom 8). A3c in work (`speed/uhd-gpu-3`): lean vertex outputs, level of detail, tile mask, scaled preview during a zoom, the 0.5 px pan rounding against the hit test, 3 different pixels after pans |
| A4 | Engine open of a board | 2,120 ms (the parse alone is 553 ms); vme-wren 4,773 ms | waits for the batch scoreboard (load against KiCad) | | not started |
| A5 | Connectivity build at open | 991 ms; vme-wren 4,204 ms | waits for the batch scoreboard | | not started |
| A6 | Pan and drag frame CPU on the RTX card; Rune's UI pass on the UHD 770 (item A10 of the agents) | pan p95 10.0 ms; drag p50 8.5 ms, p95 12.7 ms; UI pass 6.4 to 16.8 ms of GPU time on the UHD 770 | frame CPU p95 under 6 ms; whole frame under 16.7 ms on the UHD 770 | `speed/ui-pass`, then `speed/drag` | A10 merged 2026-11-29 (`dffdc6cc1`), the agent's numbers on a loaded machine, frame CPU p50 / p95 on the RTX card: pan 10.4 / 13.8 to 5.5 / 8.6 ms, zoom step 6.4 / 8.3 to 1.9 / 4.1 ms, click 7.9 / 14.6 to 2.2 / 9.0 ms, resize 7.0 / 8.5 to 4.9 / 7.6 ms. Cause: a Space mouse check forced two view builds in each frame; the crosshair ran a hit test that nobody used. Found: the scored drag was no drag (a locked footprint); a real drag costs 0.3 to 0.45 s for each frame. A11 in work (`speed/drag`): the live courtyard check, `board.snap`, the board cache key on the UHD 770, Rune `memo` |
| A7 | GPU upload on the UHD 770 | 568 ms (RTX 128 ms) | after A2 and A3 | | not started |
| A8 | App start to first frame, no board | 529 ms, of it GPU init 289 ms | under 300 ms | | not started |
| A9 | Memory at rest | 1,352 MB (RTX), 2,111 MB (UHD 770) | after A2 (scene data layout) | | not started |

## Round 1, batch side against KiCad 10.0.8 (2026-11-29, `docs/speed/scoreboard.md`)

Kelvin is faster than KiCad on 115 of the 140 rows (exports 2 to 20 times). The rows where Kelvin loses, or wins by too little where KiCad uses all cores:

| Rank | Item | KiCad | Kelvin | Target | Branch | State |
| --- | --- | --- | --- | --- | --- | --- |
| B1 | Zone fill (one thread in Kelvin) | jetson 16.22 s; vme-wren 89.76 s; video 1.77 s | 50.41 s; 127.73 s; 6.42 s | faster than KiCad on every board, 2 times on jetson; identical fills | `speed/zone-fill` | B1 ended 2026-11-29, head `f2b45f5bd`, NOT merged: it conflicts with `dev` in `geom/shape_poly_set/split.rs` (two different cures of the waist search). The agent's numbers under heavy load (KiCad of the same run in brackets): jetson 50.41 to 32.48 s (29.88 s), vme-wren 127.73 to 61.45 s (152.00 s), video 6.03 s (3.48 s), kit-dev 1.30 s (0.88 s), pic_programmer 0.46 s (0.43 s). Digests equal on 26 boards; `zones-compare` 159 boards and 6,769 zones equal. B1b in work on the same branch: the merge of `dev` first, then island removal, the inflates of video, the fixed cost on small boards, memory. Open item C1 after `speed/triangulation`: the Clipper port (about half the speed of the C++ library) for booleans and offsets |
| B2 | Connectivity build; engine open in the app (A4, A5) | vme-wren 0.63 s; jetson 0.50 s; video 0.11 s | 4.50 s; 1.03 s; 0.39 s | faster than KiCad; under 0.3 s on vme-wren | `speed/connectivity` | merged 2026-11-29 (`0de3170dd`). Orchestrator's run on a loaded machine (`xtask connectivity-digest`, second build, the build that the bench row times): vme-wren 0.405 s, jetson 0.174 s, video 0.069 s. The first build still triangulates each zone fill: vme-wren 4.88 s, jetson 1.14 s; engine open 4,301 ms and 2,283 ms: no gain yet. Gates: `connectivity-compare` 301 equal, `ipc356-compare` 304 equal (agent). Open: B2b, the first triangulation of a large fill (Clipper2 union, waist search), after B1 because of the same files; the small boards against 0.5 on a quiet machine |
| B3 | 3D render (`pcb render`) | jetson 11.41 s; vme-wren 27.24 s; kit-dev 1.53 s | 26.47 s (peak memory 14,476 MB); 39.48 s (8,068 MB); 4.63 s | faster than KiCad; memory under 2 GB | `speed/render3d` | merged 2026-11-29 (`eb796b43d`), the agent's numbers on a loaded machine: jetson 26.47 to 7.46 s, peak memory 14,476 to 1,278 MB; vme-wren 39.48 to 26.49 s, 8,068 to 1,634 MB; kit-dev 4.63 to 1.83 s; video 5.73 to 2.91 s; pic_programmer 1.34 to 0.71 s. 57 PNG files byte-identical; the five render gates equal their records. Against 0.5 on a quiet machine: open. Rest: the triangulation of the 167,342-point fill (7.1 s; item B2b, `speed/triangulation`, in work); the 3D model cache (`.3dc` files of KiCad) is not ported |
| B4 | DRC (one thread in Kelvin) | vme-wren 54.28 s; jetson 32.99 s | 65.89 s; 28.78 s | 4 times faster than KiCad on both | `speed/drc`, then `speed/drc-2` | B4 merged 2026-11-29 (`ed0a00874`), the agent's numbers under load, "phase drc": vme-wren 65.89 to 21.46 s (ratio 0.40), jetson 28.78 to 7.65 s (0.23), kit-dev 0.35 s (0.47), pic_programmer 0.21 s (0.40), video 1.58 s (1.20: a second connectivity build of 0.66 s inside the phase). Reports byte-identical on 50 and 45 boards; `drc-compare` 301 equal, 0 different. One flaky schematic symbol-editor test seen in the engine suite. B4b in work: video and the small boards, the slow single units of vme-wren, `solder_mask` and `silk_clearance`, peak memory |
| B5 | `sch export svg` on jetson and vme-wren | 2.77 s; 4.68 s | 3.82 s; 5.16 s | faster than KiCad | | not started |
| B6 | `sch export netlist` on vme-wren | 2.97 s | 3.30 s | faster than KiCad | | not started |

Rows without a ratio: `pcb export ipc2581` on jetson (KiCad did not finish in 600 s, two times; Kelvin takes 7 to 9 s). `pcb export step` on video: KiCad exits 2 for a 3D model that the partial KiCad install lacks, Kelvin exits 0: a parity question, not a speed item. `cargo xtask kicad-cli-check` fails on `dev` for `xtask/fixtures/savecopy/savecopy-oracle.cmd:31` (older than the speed phase). The machine was not quiet during the run: ratios within 20 % of 1.0 on the slow rows are noise.

Found by A2, not ranked yet: the headless first frame waits for the connectivity thread (`take_connected`), so open is now bound by engine open plus connectivity (A4, A5); a triangulation cache for zone repaints at a layer toggle (200 to 370 ms on jetson); an allocator for the app (the Windows heap slows repeated builds).

## The bar since 2026-11-29 19:10 (the user: "much faster than kicad in everything")

Every row of `docs/speed/scoreboard.md` at a ratio of 0.5 or lower, on a quiet machine (`docs/briefs/speed.md`, "The bar against KiCad"). 25 rows are over 1.0 and 28 rows are between 0.5 and 1.0 in the run of 2026-11-29. B1 to B4 cover zone fill, connectivity, the 3D render and DRC. The other rows over 0.5:

| Rank | Item | Rows over 0.5 (ratio) | Branch | State |
| --- | --- | --- | --- | --- |
| B5 | Schematic jobs: load, `sch export svg`, `pdf`, `netlist`, `bom` | svg jetson 1.38, vme-wren 1.10, video 0.74, kit-dev 0.58; netlist vme-wren 1.11, jetson 0.93; bom vme-wren 0.76, jetson 0.70; pdf vme-wren 0.68, jetson 0.61; sch-load vme-wren 0.64 | `speed/sch-jobs` | merged 2026-11-29 (`caad8cdba`). The agent's run under load, ratio in the same run: svg jetson 0.17, vme-wren 0.16, video 0.30, kit-dev 0.34; netlist 0.27 and 0.26; bom 0.29 and 0.23; pdf 0.29 and 0.33; sch-load vme-wren 0.14; erc 0.12 to 0.15; highest schematic row 0.39. Causes: each sheet parsed 2 or 3 times, a quadratic connection graph, serial SVG sheets. Output of 27 projects byte-identical; `plot-compare`, `netlist-compare`, `erc-compare`, `cli-jobs-compare` on the whole corpus equal their records. Quiet run: open |
| B7 | Board jobs: load, plots, `upgrade`, STEP | board-load pic_programmer 0.81, video 0.75, kit-dev 0.74; `pcb export pdf` video 0.73, kit-dev 0.54; dxf video 0.73, kit-dev 0.59; svg video 0.67; gerbers video 0.55; `pcb upgrade --force` video 0.68; `pcb export step` pic_programmer 0.77 | `speed/board-jobs` | B7 merged 2026-11-30 (`257ae541e`) after B7b resolved the conflicts in `triangulate.rs` and `model3d/cache.rs` (2,032 output files and 57 render PNG files identical, engine tests 2,802 passed). The agent's estimates (old and new binary in turn, loaded machine): gerbers video 0.55 to 0.33, pdf kit-dev 0.36, dxf kit-dev 0.44, svg video 0.48, step pic_programmer 0.46, board-load kit-dev 0.48; still over 0.5: board-load pic_programmer 0.58 and video 0.52, pdf video 0.51, dxf video 0.54, upgrade video 0.53: all wait on the first triangulation of the fills (B2b). 2,032 output files identical; `roundtrip` 768, `board-plot-compare` 4,210 equal |

## State at 2026-11-29 23:20

Merged since the tables above: B2b `speed/triangulation` (`03c6c4ad4`). The orchestrator's run on the merged `dev`, loaded machine: engine open vme-wren 4,301 to 1,419 ms, jetson 2,283 to 1,145 ms; first connectivity build vme-wren 4.88 to 0.98 s, jetson 1.14 to 0.36 s; second build 0.238 s and 0.113 s (KiCad 0.63 s and 0.50 s); triangle and connectivity digests of 27 boards equal the baselines. `tools/clipper-oracle` did not run on the changed Clipper port: it is the first step of C1.

| Rank | Item | Branch | State |
| --- | --- | --- | --- |
| C1 | The Clipper port at the speed of the C++ library or better (booleans and offsets; real inputs captured from zone fill and DRC) | `speed/clipper` | in work |
| A1d | Click: release frame, apply frame, memory, cache across edits | | waits for A11 and a quiet machine |
| A4 | Board parse, about 1.0 s on jetson and vme-wren: now the largest part of the engine open | | not started |
| D1 | DRC and the board scene reuse `Board::zone_triangulations` | | not started |
| D2 | KiCad's 3D model cache (`.3dc`) | | not decided |

A3c `speed/uhd-gpu-3` merged 2026-11-29 23:22 (`806cf59b9`), the agent's numbers on the UHD 770: zoom gesture frame 46.7 to 0.89 ms and resize gesture frame 44.3 to 0.38 ms (the kept board scaled in one quad), the exact frame 8 to 11 frames after the gesture rests; full draw 47.6 to 44.2 ms; 0 different pixels in every exact frame. The orchestrator looked at the preview pictures: zoom in is good; zoom out shows the old picture in a field of background colour, which is a visible flash. A3d in work (`speed/uhd-gpu-4`): an overview texture under the preview, selection, highlight and edit frames under 16.7 ms (44 ms now), the exact frame within 4 frames.

A11 `speed/drag` merged 2026-11-29 23:23 (`b2f7c4f31`), the agent's numbers: a real drag frame on jetson 320 / 457 / 630 ms (p50 / p95 / max, RTX) to 11.8 / 18.9 / 107.7 ms; UHD 770 358 to 13.8 ms p50; the courtyard check 157 to 0.9 ms, `board.snap` 96 to 2.0 ms; 192 drag frames give the same courtyard conflicts; 0 different pixels. Over the bar still (8.33 ms). The press that starts a move costs 0.25 s once per revision. A12 in work (`speed/interaction`): one shared board snapshot (memory), indexes that survive an edit, the press, the click frames (item A1d), the drag frames, Rune `memo`.

B4b `speed/drc-2` merged 2026-11-29 23:24 (`3356997d8`), the agent's numbers under load against KiCad's scoreboard times: `pcb drc` vme-wren 9.0 s (ratio 0.13), jetson 3.5 s (0.09), video 0.64 s (0.32), kit-dev 0.23 s (0.22), pic_programmer 0.15 s (0.21); "phase drc" 0.06 to 0.17. Reports of 50 and 45 boards equal; `drc-compare` 301 equal, 0 different. Peak memory 923 to 1,034 MB on jetson and vme-wren, over the 789 and 736 MB before the parallel DRC (the R-trees of the silk check; the node layout of `geom/rtree.rs`): open as item D3. `solder_mask` still on one thread (0.26 to 0.83 s).

B1 and B1b `speed/zone-fill` merged 2026-11-30 00:18 (`5589361c6`). The agent's bench on a quiet machine, KiCad timed in the same run: "phase zone-fill" jetson 11.52 s against 16.51 s (0.70), video 1.80 against 2.09 s (0.86), kit-dev 0.61 against 0.85 s (0.73), pic_programmer 0.24 against 0.36 s (0.66), vme-wren 25.9 s in the digest run (0.29 against KiCad's scoreboard time); `pcb drc --refill-zones` jetson 15.59 against 76.76 s (0.20). The orchestrator's run on the merged `dev`: `zones-digest` 26 of 26 equal to the base with all threads and with one thread; fill and save: jetson 15.8 s, vme-wren 25.6 s, video 2.8 s. `zones-compare` (agent): 159 boards and 6,769 zones equal. Every zone-fill row beats KiCad, none reaches 0.5: what holds them is single Clipper calls (jetson: one union of 251,032 vertices 3.2 s, inflates of 1.3 to 1.5 s), item C1. Peak memory of the fill on jetson rose from 880 to 1,065 MB, cause not found: open, item D4.

A3d `speed/uhd-gpu-4` merged 2026-11-30 00:46 (`f285e0d5e`). The agent's numbers on the UHD 770: a selection without a new lit layer 44 to 2 ms, a one-pad edit 2 ms, a one-footprint move 4 ms (drawn in place), the exact frame 4 frames after a gesture rests (10 before), the zoom-out preview fills the canvas from an overview (plain background 812,550 pixels to 8); 0 different pixels in every exact frame. The orchestrator judged `C:/kelvin-build/tmp-speed-gpu/look4/out2-pair.png` (the preview is soft outside the kept picture, lined up: accepted) and measured the merged `dev` with `pcb_bench` on a loaded machine: UHD 770 pan 6.26 ms, still 0.38 ms, first frame 44 ms; RTX pan 0.84 ms, still 0.01 ms, first frame 2.5 ms. A3e in work (`speed/uhd-gpu-5`): the first selection and deselection, a selection that lights a new layer, the frames after open, the split budget with the UI pass, the RTX drag path, the split of `renderer.rs` (1,830 lines).

C1 `speed/clipper` merged 2026-11-30 01:04 (`7f3d52021`). The agent's numbers: the 20 slowest real Clipper calls (video, jetson, vme-wren) from 1.47 times the C++ time to 0.50 times; `tools/clipper-oracle` 109,560 cases, 0 mismatches before and after; `zones-compare` 159 boards and 6,769 zones equal. The orchestrator's run on the merged `dev`: `zones-digest` 26 of 26 equal with all threads and with one thread; fill and save of jetson 4.79 s (15.84 s before this merge; KiCad's fill 16.22 s), vme-wren 16.23 s (25.60 s; KiCad 89.76 s), video 1.48 s (2.79 s; KiCad 1.77 s), kit-dev 0.48 s (KiCad 0.54 s), pic_programmer 0.20 s (KiCad 0.26 s). A whole `bench --runs 1` on the merged `dev` runs since 01:04 (log `C:/kelvin-build/tmp-dev/bench-run2.log`), with two app agents at work beside it.

## Round 2 (2026-11-30, after the scoreboard run of 01:36 on `dev` `7f3d52021`)

The run: one run for each row, two app agents at work beside it, no compiler. 135 of 139 rows with a ratio are at 0.5 or lower (at the start of the phase: 87 of 140). Faults of the run: the first KiCad process was cold (`start (version)` 1.88 s against 0.14 s), and the derived rows subtract it, so the five small "phase sch-load" rows have no ratio and the derived KiCad times are too low; the quiet run uses 3 runs.

| Rank | Item | Now | Branch | State |
| --- | --- | --- | --- | --- |
| E1 | Rows over 0.5: `pcb render` kit-dev 0.81 (1.04 s against 1.29 s; the STEP models are parsed and meshed on every run, KiCad reads its 3D cache); zone fill kit-dev 0.61; connectivity pic_programmer 0.68 (10 ms); board-load pic_programmer 0.54. Rows at 0.44 to 0.50: dxf video, zone fill video and pic_programmer, render video, board-load kit-dev. The harness: a warm-up run of each side, KiCad's peak memory beside Kelvin's | see left | `speed/small-rows` | in work |
| E2 | Memory and the board parse: `pcb export ipc2581` jetson 2,001 MB; the load of vme-wren 1,279 MB; `pcb drc` vme-wren 1,062 MB and jetson 985 MB (before the parallel DRC: 736 and 789 MB); zone fill jetson 959 MB (880 before); the parse takes about 1.0 s on jetson and vme-wren and bounds the engine open | see left | `speed/memory` | in work |

## State 2026-11-30 01:43

A12 is merged (`1bc7ce55a`). Open app items after it:

| Item | Measured | Bar | Owner |
| --- | --- | --- | --- |
| Autosave on the frame | 2.7–3.6 s, 5 s after an edit | no blocked frame | A13 |
| Drop of a moved footprint | 1.5–2.0 s on one frame | 8.33 ms | A13 (app, engine); the scene update in `crates/render` after A3e |
| First press after board open | 0.4 s | 8.33 ms | A13 |
| Drag frames, p50 | 10.8 ms RTX, 12.4 ms UHD 770 | 8.33 / 16.7 ms | after A3e (`Scene::translate`, `HitIndex`, `Renderer::sync`) |
| Memory at rest, jetson | 1,525 MB | 1,273 MB | E2 (board model), then a new item |

## State 2026-11-30 15:10 (round 3)

Batch scoreboard on `dev` `2ca3da894`: 136 of 138 rows at 0.5 or lower; peak memory below KiCad's on every row.

| Item | Measured | Bar | Owner |
| --- | --- | --- | --- |
| `phase board-load`, pic_programmer | 0.59 | 0.5 | E7 (triangulation kernel, fixed costs) |
| `phase zone-fill`, kit-dev | 0.55 | 0.5 | E7 (Clipper sweep, triangulation kernel) |
| Action frame of an edit, jetson | 43–140 ms | 8.33 / 16.7 ms | A24 (commands on a worker thread) |
| Swap frame after a delete, UHD 770 | 35–52 ms (regression) | 16.7 ms | A24 |
| Drag frame, RTX | 10.0 ms p50 | 8.33 ms | A24 |
| App memory at rest, jetson | 1,300 MB RTX, 1,907 MB UHD 770 | 700 / 1,000 MB (orchestrator's target) | A23 |
| App start | 529 ms | 250 ms (orchestrator's target) | A23 |
