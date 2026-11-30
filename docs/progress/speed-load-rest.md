# Speed item E4: the rest of the board load, small boards, render, DRC start burst, bench

Branch `speed/load-rest` from `dev` `b06e71f83` (2026-11-30). Build directory `D:/kelvin/build/target-speed-parse` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-parse/e4` (board copies with their project files were in `e4/boards`, removed at the end to keep the folder under 300 MB: copy them again from `C:/kelvin-build/bench/boards`; the 21 digest boards of `qa/data` and `demos` in `e4/tri`), run output `D:/kelvin/build/run-speed-parse/e4`. The binaries of the start commit are in `D:/kelvin/build/run-speed-parse/base`, the head's in `run-speed-parse/e4/xtask-final.exe` and `kelvin-final.exe`.

The machine was loaded during the whole item: 0 to 8 `rustc` and 0 to 5 `cargo` processes of other agents, and at times 100 % CPU from other programs (virtual machines, WSL). Each number below says what ran beside it. Single runs vary by 10 to 30 %, so every comparison is interleaved: before, after, before, after.

## Commits

1. `d8d808323` bench: a side whose warm-up times out has no timed runs and is marked as a timeout (item 5).
2. `3403b7b2f` connectivity keeps the built zone layers with the zone triangulation; the board load triangulates beside the project and settings load; earcut cells on rayon from 4,096 points (items 1 and 2).
3. `6cf686883` DRC: the sliver search unions at most 4 copper layers at one time (item 4).
4. `a4e163c0d` and its revert `562e8c16a`: connection width in groups of 6 copper layers (item 4), reverted for its wall time (see "Tried and reverted"). The code of the head equals `6cf686883`.

## Tools

- `e4/env.sh`: the environment of `.cargo/config.toml`, `comp` (counts `rustc` and `cargo`), `phases <xtask.exe> <board dir/name> <runs>` (the four timers of `bench-phases pcb`).
- `e4/dig.sh <xtask.exe> <tag>`: `connectivity-digest`, `triangulation-digest` and `triangulation-digest --unpartitioned` on 27 boards (the 6 bench boards, 21 of `qa/data` and `demos`).
- `e4/gates.sh <steps>`: `comments`, `zones-digest` (all threads and `RAYON_NUM_THREADS=1`), `pcb-roundtrip`, `drc-compare`, `render3d-compare`, with the head's `perf` xtask copied to `run-speed-parse/e4/xtask-new.exe`.
- `e4/bench.sh <round>` and `bench2.sh`: `bench` cuts (`phase` on pic_programmer and kit-dev, `pcb render` on kit-dev) with the start binaries (`run-speed-parse/basetarget/perf`) and the head (`newtarget/perf`), in both orders. Tables in `run-speed-parse/e4/bench/`.
- `e4/attrib.py <stderr file>`: puts each DRC provider's start and end beside the heap samples of `board_mem drc` and prints each provider's heap peak over its start and the providers that ran at the peak. The trace line and the sampler line it reads were temporary and are not committed.
- Stage timers: temporary `eprintln` lines behind an environment variable, removed before each commit. No sampling profiler runs in session 0 without a change of the system's configuration.

## Item 1: the first connectivity build of vme-wren

Profile (`board-load` of `bench-phases`, 2 rustc beside): read and parse 0.17 to 0.21 s; first connectivity build 0.56 to 0.74 s, of it the zone layers 0.51 to 0.65 s. The largest zone layer (167,587 points) takes 0.47 to 0.60 s: `fracture` 0.34 to 0.43 s, of which `simplify` (one Clipper union) 0.27 to 0.40 s and the hole bridges 0.03 s; `split_self_touching_outlines` 0.05 to 0.06 s; the partition 0.07 to 0.11 s (two halves on two threads, 400 cells); earcut 0.005 s. Four more zone layers of 123,474 points each take 0.30 to 0.33 s and run beside it.

So the bound is one Clipper sweep, not the partition or the earcut. A deeper partition split has nothing to gain (earcut 5 ms, the partition is two intersections that already run on two threads), and a Clipper sweep cannot split without a change of its output order (`docs/progress/speed-clipper.md`).

Changes:

- The board load (`DrcBoard::load` and `DrcBoard::new`) starts the zone triangulation (`cache_zone_triangulations`) on rayon beside the project file parse, the design and net settings, the visible layers and the footprint library table. The connectivity build then finds the triangulations in the cache.
- The triangulation cache keeps the built connectivity zone layers (the triangle R-tree of each outline) beside each triangulation, so a second connectivity build of the same fills (the `connectivity` phase, the DRC's `rebuild_connectivity`, the teardrop pass of the zone fill) reuses them. A zone layer is the same when the fill's outline points and the teardrop flag are the same.

vme-wren, interleaved, 1 to 5 rustc beside:

| Phase | Start binaries | Head | KiCad (scoreboard) |
| --- | --- | --- | --- |
| board-load | 0.83 to 1.38 s (11 runs) | 0.85 to 1.41 s (11 runs) | 15.40 s |
| connectivity | 0.14 to 0.24 s | 0.085 to 0.15 s | 0.63 s |

No measurable change of the vme-wren board load: the triangulation of the largest zone (0.5 s) is longer than everything that now runs beside it. The connectivity phase falls by about 40 %.

## Item 2: small boards

Profile of pic_programmer (`bench-phases`, 2 rustc beside):

- `connectivity` phase 6 ms: the zone layer R-trees 3 ms (rebuilt for a fill that did not change), the items 0.5 ms, net propagation 1 ms, ratsnest 1.9 ms.
- `board-load` 36 to 41 ms: read and parse 5 ms; first connectivity 23 to 27 ms, of it the triangulation of the 9,810-point fill 18 to 24 ms (fracture 8.5 ms of which `simplify` 7 ms, split 2.6 ms, partition 9.3 ms, earcut 3.7 ms on one thread, because the cells stayed serial under 20,000 points); project, settings and footprint library table about 6 ms.
- `zone-fill` (kit-dev, 3 to 4 rustc beside): teardrop pass 18 to 22 ms (its connectivity build 13 ms), rules 4 ms, first pass 300 to 350 ms bounded by the largest zone job (260 to 300 ms) and the triangulation of its result (34 to 56 ms on the same thread), connectivity refresh 13 ms, island map 12 ms, refill 40 ms, final stage 21 ms. Inside the largest job: spoke test areas 58 to 84 ms, final inflate 49 to 79 ms, clearances and spokes 36 to 57 ms, intersection and subtraction 31 to 40 ms, fracture and connect 19 to 24 ms, deflate 15 to 17 ms, final fracture 9 to 18 ms: all serial Clipper operations.

Changes: the zone layer cache of item 1 (the second connectivity build no longer rebuilds the R-trees, and the zone fill's teardrop pass reuses them); the triangulation beside the settings load of item 1; the earcut of the partition cells runs on rayon from 4,096 points (`PARALLEL_POINTS`, was 20,000 with one OS thread per core). The cells run in the same order, and a failed cell falls back to the serial loop as before.

Interleaved phase timers (`phases`, 5 rustc beside):

| Row | Start | Head |
| --- | --- | --- |
| pic_programmer connectivity | 5.7 to 6.2 ms | 2.5 to 2.8 ms |
| pic_programmer board-load | 35.3 to 36.9 ms | 30.9 to 33.3 ms |
| pic_programmer zone-fill | 143 to 151 ms | 125 to 126 ms |
| kit-dev connectivity | 15.3 to 17.2 ms | 10.1 to 11.2 ms |
| kit-dev board-load | 66.7 to 67.9 ms | 59.4 to 63.8 ms |
| kit-dev zone-fill | 339 to 349 ms | 305 to 331 ms |

## Item 3: `pcb render` on kit-dev

Not profiled again and not changed directly; the profile of `docs/progress/speed-small-rows.md` stands (trace about 295 ms on all cores, `init_settings` 114 ms, model and scene reload 156 ms, connectivity 56 ms of which the zone triangulation 43 ms). The bench cuts show a gain on the head, from the changes of items 1 and 2: the render's connectivity build and its many triangulations of 20,000 points or more no longer start one OS thread per core for each earcut. The picture is unchanged (`render3d-compare` 60 of 60).

## Bench cuts (items 2 and 3)

`bench --runs 3 --timeout 300`, three rounds, start binaries and head, in the order start, head (rounds 1 and 3) and head, start (round 2); 0 to 4 rustc beside. KiCad's times are the KiCad side of the same cut; on a loaded machine they are higher than on the quiet scoreboard (`docs/speed/scoreboard.md`, kit-dev zone fill 0.57 s there against 0.63 to 0.95 s in these cuts).

| Row | KiCad | Kelvin start | ratio start | Kelvin head | ratio head | Kelvin peak start → head | KiCad peak |
| --- | --- | --- | --- | --- | --- | --- | --- |
| phase connectivity, pic_programmer | 0.01 s | 0.01 s | 0.51 to 0.58 | 0.00 s | 0.20 to 0.24 | 52 to 53 → 51 to 52 MB | 182 MB |
| phase board-load, pic_programmer | 0.07 to 0.10 s | 0.05 s | 0.50 to 0.53 | 0.03 to 0.04 s | 0.41 to 0.49 | same process | 182 MB |
| phase zone-fill, pic_programmer | 0.29 to 0.38 s | 0.17 to 0.19 s | 0.44 to 0.50 | 0.12 to 0.16 s | 0.42 to 0.46 | same process | 182 MB |
| phase zone-fill, kit-dev | 0.63 to 0.95 s | 0.36 to 0.50 s | 0.52 to 0.57 | 0.38 to 0.41 s | 0.47 to 0.49 | 121 to 122 → 110 to 112 MB | 234 to 235 MB |
| phase board-load, kit-dev | 0.18 to 0.27 s | 0.07 to 0.10 s | 0.37 to 0.41 | 0.07 to 0.08 s | 0.30 to 0.33 | same process | 234 to 235 MB |
| phase connectivity, kit-dev | 0.05 to 0.08 s | 0.02 s | 0.29 to 0.32 | 0.01 s | 0.20 | same process | 234 to 235 MB |
| pcb render, kit-dev | 1.28 to 1.96 s | 0.96 to 1.07 s | 0.62 to 0.72 | 0.64 to 0.87 s | 0.44 to 0.52 | 274 to 291 → 220 MB | 416 to 433 MB |

## Item 4: the DRC start burst on vme-wren

Probe (`board_mem drc` with a temporary provider trace and heap sampler; the counting allocator serializes the threads, so the parallel overlap is smaller than in the real process):

- Providers one after another with all threads (the heap over the load at each provider's start → its peak): `connection_width` +290 MB (its shared copper R-trees, 148 MB that stay, and the polygon sets of the (net, layer) units that run at one time), the sliver search +341 MB (12 copper layers unioned at one time), `disallow` +37 MB, `silk_clearance` +35 MB, `solder_mask` +22 MB, `edge_clearance` +18 MB, every other provider under 10 MB.
- All providers at once: the peak (524 MB over the load) comes at 1.2 s, while `connection_width` builds its start data and the sliver search runs beside every provider (`rayon::join` in `run_tests`, vme-wren has `fromto` rules).

Change: `find_slivers` unions at most 4 copper layers at one time (`SLIVER_LAYERS_AT_ONCE`), in layer order, so its result is the same. A board with 4 copper layers or fewer is unchanged.

`kelvin pcb drc --format json --severity-all` on vme-wren, peak working set, interleaved, 0 to 2 rustc beside:

| | Start | Head | KiCad |
| --- | --- | --- | --- |
| peak, 6 runs each | 781 to 1,006 MB, median 969 | 739 to 782 MB, median 771 | 1,189 MB |
| wall, same runs | median 3.29 s | median 3.32 s (+1 %) | 71.39 s |
| `bench-phases` DRC timer, 4 pairs | 1.91 to 2.88 s, median 2.73 | 1.93 to 3.21 s, median 2.46 | |
| one thread | 30.6 s, 520 MB | 26.2 s, 513 MB | |

Other heads of the same code (`6cf686883`) in later sessions: median 776 MB (4 runs), 773 MB (4 runs), 782 MB (11 runs). jetson `pcb drc`: 624 to 657 MB and 1.96 to 2.40 s at the start, 632 to 698 MB and 2.09 to 2.21 s on the head (3 runs each; no change beyond the noise); the report is equal.

The target of 736 MB is not reached: the median is 771 to 782 MB. What is left is the start of `connection_width` (290 MB with all threads) beside the other providers; see "Tried and reverted".

## Item 5: bench harness

`xtask/src/bench.rs`: a process row whose warm-up times out records the timeout and skips its timed runs; a phase side (KiCad's Python or Kelvin's `bench-phases`) whose warm-up or any run times out runs no more. The README and the scoreboard header say so. Not run against a real timeout (no row times out on the cut boards); the change compiles and the cut runs above use it.

## Tried and reverted

1. The outlines of one fill partitioned and triangulated in parallel in `cache_triangulation`, joined in order with the same rule for empty polygons, and the hole bridges of each polygon of `fracture` in parallel. `triangulation-digest` timings, three interleaved rounds: kit-dev 0.078 to 0.123 s before, 0.103 to 0.113 s after; the other 8 boards within the noise. No gain.
2. The sliver search started at the end of `connection_width` in place of beside every provider: peak 921 to 965 MB against 900 to 969 MB. No gain.
3. `connection_width` units in groups of 6 copper layers (`a4e163c0d`): peak median 782 → 743 MB over 11 runs, but the provider trace showed `connection_width` at 1.87 s against 1.23 s (median of 3), longer than `copper_clearance` (1.60 s), so the DRC wall rises by more than 5 %. Reverted in `562e8c16a`.
4. `connection_width` units in chunks of N units: N = 16, 64, 256: peak 681 to 689 MB, wall +50 %; N = 1,000: +70 %; N = 2,000: peak 716 MB, wall +24 %; N = 4,000: peak 711 MB, wall +1 %, but a unit count is no bound that holds for another board. Not kept.

## Proof (code of `6cf686883`, equal to the head)

The `perf` xtask program run directly with the environment of `.cargo/config.toml` (`e4/dig.sh`, `e4/gates.sh`, logs in `D:/kelvin/build/run-speed-parse/e4`):

- `connectivity-digest`: 27 of 27 equal to `dev` (the start binaries), all threads and `RAYON_NUM_THREADS=1`; every per-board file equal.
- `triangulation-digest`: 27 of 27, partitioned and `--unpartitioned`, all threads and one thread; every per-board file equal.
- `zones-digest`: 26 of 26 equal to `C:/kelvin-build/tmp-speed-zones/runs/b2.txt` (digest and board name), all threads and one thread.
- `drc-compare`: equal 301, different 0, no oracle 6, errors 0.
- `pcb-roundtrip`: identical 602 (3 up to the order that KiCad takes from heap addresses), re-save only 47, rejected by both 3, different 0, error 0.
- `render3d-compare`: 60 of 60 within 2 % coverage, largest colour difference 3.0.
- `comments`: 0.
- `kelvin pcb drc` JSON reports on vme-wren (all threads and one thread) and jetson: equal to the start binaries without the date lines.
- Engine unit tests (`perf`, head `562e8c16a`): 2,810 passed, 0 failed, 16 ignored; with `RAYON_NUM_THREADS=1`, the 339 tests of `drc`, `sliver`, `connectivity`, `triangul` and `zone`: 339 passed, 0 failed.
- `cargo check --profile perf --workspace --all-targets` (head `562e8c16a`): exit 0, no error; the warnings are in files that this branch does not touch.

## Public types that changed

- `pcb::connectivity::items::CnItem::zone`: `Option<Box<ZoneLayer>>` → `Option<Arc<ZoneLayer>>`.
- `pcb::connectivity::items::CnList::add_zone_layer` takes `Arc<ZoneLayer>`.
- `pcb::connectivity::algo::ZoneTriangulations` keeps a third value per entry (its fields are private; the `Board` field `zone_triangulations` keeps its type).
- No model type changed.

## Rows still over 0.5, or near it

- **phase zone-fill, kit-dev** (0.47 to 0.49 in the cuts; KiCad's time in the cuts is 10 to 65 % above the quiet scoreboard, so the quiet ratio may be 0.5 or more): the largest zone job, 260 to 300 ms of serial Clipper operations (listed in item 2), and the triangulation of its result, 34 to 56 ms, on the same thread. A speculative fill with every spoke (`speed-small-rows`) and parallel outlines (tried and reverted 1) gave nothing.
- **pcb render, kit-dev** (0.44 to 0.52): the trace (about 295 ms with KiCad's 5-ray anti-aliasing on all cores), `init_settings` and the reload; not profiled again in this item.
- **phase board-load, pic_programmer** (0.41 to 0.49): the triangulation of the 9,810-point fill (`simplify` 7 ms, partition 9 ms) after a 5 ms parse.
- **vme-wren DRC peak**: median 771 to 782 MB against the target of 736 MB (KiCad 1,189 MB): the start of `connection_width` (+290 MB with all threads) beside the other providers.
- **vme-wren board-load** (ratio 0.06, not over the bar): bounded by one Clipper union of the largest zone (0.27 to 0.40 s).
