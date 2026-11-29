# Ranked speed items

The orchestrator of the speed phase keeps this list. Source of each number: `docs/speed/scoreboard-app.md` (app) and `docs/speed/scoreboard.md` (batch jobs against KiCad). Board `jetson-agx-thor-baseboard` unless the row names another. An item merges when the scoreboard shows its gain and the gate of the touched code gives identical results.

## Round 1, app side (2026-11-29)

| Rank | Item | Measured now | Target | Branch | State |
| --- | --- | --- | --- | --- | --- |
| A1 | Click freezes the app at button release: 5 of 15 single clicks | 2.8 to 24.5 s, both adapters | every click frame under 8.33 ms; work that is longer runs off the frame with feedback | `speed/click`, then `speed/click-2` | first cure merged 2026-11-29 (`78692626c`): click frame max 22,937 ms to 781 ms (RTX), 24,511 to 862 ms (UHD 770), the agent's numbers on a loaded machine. Still over the bar: 0.1 to 0.8 s on a dense spot. A1b merged 2026-11-29 (`846ebadec`): max 781 to 46.6 ms (RTX), 862 to 38.6 ms (UHD 770), the agent's numbers on a loaded machine; memory at rest rose from 1,173 to 1,661 MB. A1c in work (`speed/click-3`): the whole pick off the frame, the memory back, the cache kept across edits |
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
| B1 | Zone fill (one thread in Kelvin) | jetson 16.22 s; vme-wren 89.76 s; video 1.77 s | 50.41 s; 127.73 s; 6.42 s | faster than KiCad on every board, 2 times on jetson; identical fills | `speed/zone-fill` | in work |
| B2 | Connectivity build; engine open in the app (A4, A5) | vme-wren 0.63 s; jetson 0.50 s; video 0.11 s | 4.50 s; 1.03 s; 0.39 s | faster than KiCad; under 0.3 s on vme-wren | `speed/connectivity` | merged 2026-11-29 (`0de3170dd`). Orchestrator's run on a loaded machine (`xtask connectivity-digest`, second build, the build that the bench row times): vme-wren 0.405 s, jetson 0.174 s, video 0.069 s. The first build still triangulates each zone fill: vme-wren 4.88 s, jetson 1.14 s; engine open 4,301 ms and 2,283 ms: no gain yet. Gates: `connectivity-compare` 301 equal, `ipc356-compare` 304 equal (agent). Open: B2b, the first triangulation of a large fill (Clipper2 union, waist search), after B1 because of the same files; the small boards against 0.5 on a quiet machine |
| B3 | 3D render (`pcb render`) | jetson 11.41 s; vme-wren 27.24 s; kit-dev 1.53 s | 26.47 s (peak memory 14,476 MB); 39.48 s (8,068 MB); 4.63 s | faster than KiCad; memory under 2 GB | `speed/render3d` | merged 2026-11-29 (`eb796b43d`), the agent's numbers on a loaded machine: jetson 26.47 to 7.46 s, peak memory 14,476 to 1,278 MB; vme-wren 39.48 to 26.49 s, 8,068 to 1,634 MB; kit-dev 4.63 to 1.83 s; video 5.73 to 2.91 s; pic_programmer 1.34 to 0.71 s. 57 PNG files byte-identical; the five render gates equal their records. Against 0.5 on a quiet machine: open. Rest: the triangulation of the 167,342-point fill (7.1 s; item B2b, `speed/triangulation`, in work); the 3D model cache (`.3dc` files of KiCad) is not ported |
| B4 | DRC (one thread in Kelvin) | vme-wren 54.28 s; jetson 32.99 s | 65.89 s; 28.78 s | 4 times faster than KiCad on both | `speed/drc` | in work |
| B5 | `sch export svg` on jetson and vme-wren | 2.77 s; 4.68 s | 3.82 s; 5.16 s | faster than KiCad | | not started |
| B6 | `sch export netlist` on vme-wren | 2.97 s | 3.30 s | faster than KiCad | | not started |

Rows without a ratio: `pcb export ipc2581` on jetson (KiCad did not finish in 600 s, two times; Kelvin takes 7 to 9 s). `pcb export step` on video: KiCad exits 2 for a 3D model that the partial KiCad install lacks, Kelvin exits 0: a parity question, not a speed item. `cargo xtask kicad-cli-check` fails on `dev` for `xtask/fixtures/savecopy/savecopy-oracle.cmd:31` (older than the speed phase). The machine was not quiet during the run: ratios within 20 % of 1.0 on the slow rows are noise.

Found by A2, not ranked yet: the headless first frame waits for the connectivity thread (`take_connected`), so open is now bound by engine open plus connectivity (A4, A5); a triangulation cache for zone repaints at a layer toggle (200 to 370 ms on jetson); an allocator for the app (the Windows heap slows repeated builds).

## The bar since 2026-11-29 19:10 (the user: "much faster than kicad in everything")

Every row of `docs/speed/scoreboard.md` at a ratio of 0.5 or lower, on a quiet machine (`docs/briefs/speed.md`, "The bar against KiCad"). 25 rows are over 1.0 and 28 rows are between 0.5 and 1.0 in the run of 2026-11-29. B1 to B4 cover zone fill, connectivity, the 3D render and DRC. The other rows over 0.5:

| Rank | Item | Rows over 0.5 (ratio) | Branch | State |
| --- | --- | --- | --- | --- |
| B5 | Schematic jobs: load, `sch export svg`, `pdf`, `netlist`, `bom` | svg jetson 1.38, vme-wren 1.10, video 0.74, kit-dev 0.58; netlist vme-wren 1.11, jetson 0.93; bom vme-wren 0.76, jetson 0.70; pdf vme-wren 0.68, jetson 0.61; sch-load vme-wren 0.64 | `speed/sch-jobs` | in work |
| B7 | Board jobs: load, plots, `upgrade`, STEP | board-load pic_programmer 0.81, video 0.75, kit-dev 0.74; `pcb export pdf` video 0.73, kit-dev 0.54; dxf video 0.73, kit-dev 0.59; svg video 0.67; gerbers video 0.55; `pcb upgrade --force` video 0.68; `pcb export step` pic_programmer 0.77 | `speed/board-jobs` | in work |
