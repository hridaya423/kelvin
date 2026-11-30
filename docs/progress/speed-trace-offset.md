# Speed item E6: the ray trace and the Clipper offset of the zone fill

Branch `speed/trace-offset` from `dev` `954e5c88a` (2026-11-30 12:29). Build directory `D:/kelvin/build/target-speed-fill` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-fill`, run output `D:/kelvin/build/run-speed-fill/e6`. Binaries of the start commit: `run-speed-fill/e6start`; binaries of the head (`d963897d5`, code; this file follows): `run-speed-fill/e6/final`.

The machine was loaded during the whole item: two QEMU VMs of another program and 0 to 7 `cargo`/`rustc` processes of other agents. Each number says how many compiler processes ran beside it.

## Result

| Row | KiCad | Kelvin start | Kelvin head | Ratio start | Ratio head |
| --- | ---: | ---: | ---: | ---: | ---: |
| pcb render, kit-dev | 1.44 to 1.54 s | 0.66 to 0.67 s | 0.51 to 0.53 s | 0.46 | 0.34 to 0.37 |
| pcb render, video | 2.24 to 2.53 s | 0.90 s | 0.78 to 0.86 s | 0.37 to 0.39 | 0.31 to 0.38 |
| phase zone-fill, kit-dev | 0.73 s | engine not changed | 0.36 s | | 0.49 |
| phase zone-fill, pic_programmer | 0.33 s | engine not changed | 0.14 s | | 0.43 |

The render rows come from `xtask bench --job "pcb render" --runs 3`, start and head in alternation (two rounds, 2 to 4 compilers beside; the start side ran from a copy of the start binaries in `e6/startbench/perf`, touched so that the freshness check accepts them), plus one head cut each (4 compilers beside). The phase rows are one head cut each (4 compilers beside). Peak memory of the render: kit-dev 211 → 199 to 202 MB (KiCad 433 MB), video 339 to 340 → 324 to 325 MB (KiCad 578 to 590 MB): the BVH nodes are smaller.

## Tools (not committed; `e6/instrumentation.patch` holds them)

- A counter module for the trace (thread-local counters and `rdtsc`, flushed per block) and a repeat loop in `pcb_render.rs` (`KELVIN_TRACE_PROF=N` prints the counters and traces the same scene N more times, printing each time). `e6/ab.sh` runs two binaries in alternation and prints the fastest repeat of each run; `e6/png.sh` renders top, bottom and front at 800 × 600 with two binaries and compares the files byte for byte; `e6/wall.sh` times whole CLI runs; `e6/stage_clean.py` stages a file without the counter lines.
- The Clipper oracle of `speed-clipper.md`, rebuilt against this worktree (`e6/clip/shim`, `e6/clip/oracle`, release, `CARGO_TARGET_DIR=D:/kelvin/build/target-speed-fill/clipper-oracle`, 5 to 15 s a build), and a second copy against the start commit's Clipper (`e6/clip/base_tree`, `oracle_base`). `e6/abclip.sh` runs the two in alternation on a folder of captured calls. The capture patch of C1 (`C:/kelvin-build/tmp-bench/clip/dump.patch`) captured 71 calls of 3 ms or more in kit-dev's `bench-phases` and 20 in pic_programmer's (`e6/cap/kit`, `e6/cap/pic`).

## Item 1: the ray trace

### Profile before (start code with counters, kit-dev 1600 × 900, 4 compilers beside)

21,364 blocks of 8 × 8. 2.51 M full traversals (of them 0.67 M refraction rays through the solder mask), 0.70 M anti-aliasing traversals from a node, 259 M node visits (about 80 a ray), 13.5 M layer item tests, 1.0 M triangle tests. Cycles: all blocks 31.6 G; primary traversals 15.8 G; shading 12.0 G, of which the refraction traversals 13.9 G over all levels (a refraction ray costs about 2 primary rays); layer item tests 4.7 G (348 cycles each); the light loop 1.2 G. So about 90 % of the trace was BVH traversal, at about 100 cycles a node visit.

BVH of kit-dev: 341,845 nodes (48 bytes each before), 170,923 leaves, 225,471 objects of 208 bytes. Video: 533,535 nodes, 300,292 objects.

### Changes (each one A/B in 4 alternating pairs, trace repeated 4 times per run, fastest repeat)

| Commit | Change | Before → after (kit-dev trace, ms) | Compilers beside |
| --- | --- | --- | --- |
| `c35e2c433` | The ray stores the sign class of its direction (27 classes); the slope test of `BoundingBox3d::intersect` is one const-generic form per class (same comparisons, same order, same early exits). Before, every box test classified the three direction signs again. | 351–396 → 210–239 | 1 |
| `200da2c40` | BVH node 32 bytes, aligned (`u32` offset, axis or leaf size in one `u32`), primitive list `u32`. | 185–228 → 189–199 (noise; node memory 16 → 11 MB on kit-dev) | 0 |
| `72247c936` | The traversal (`intersect`, `intersect_from_node`, `intersect_p`) matches the sign class once per ray and runs a monomorphized loop (`by_sign_class!`). | 192–205 → 169–187 | 2 |
| `d38877dbd` | `Shape3d::LayerItem` inline, not boxed. | 160–164 → 155–171 (noise) | 2 |
| `d963897d5` | The rays, hits and colours of a block are stack arrays (`std::array::from_fn` in the old loop order, so the random numbers come in the same order). Before, a block made about 12 heap allocations (about 256,000 for kit-dev); now a block makes none without post-processing. | 165–174 → 166–172 (noise) | 3 to 5 |

### Profile after

Counters on, kit-dev: all blocks 16.4 G cycles (31.6 G before); 259 M node visits as before (the tree, the visit order and the hits are the same), about 40 cycles a visit; layer item tests 3.8 G (280 cycles each, 23 %); the light loop 1.2 G (7 %); refraction traversals 6.2 G (38 %).

Whole CLI runs, `e6/wall.sh`, 4 alternating pairs, 5 to 6 compilers beside (reload and trace as the CLI reports them):

| Board | Reload start | Reload head | Trace start | Trace head |
| --- | ---: | ---: | ---: | ---: |
| kit-dev | 0.099 to 0.135 s | 0.099 to 0.206 s | 0.346 to 0.361 s | 0.167 to 0.175 s (one run 0.297) |
| video | 0.167 to 0.235 s | 0.163 to 0.174 s | 0.216 to 0.249 s | 0.114 to 0.120 s |

The trace is at half its time or less on both boards. The rest of the kit-dev render (board read, `prepare_adapter` with `init_settings`, the PNG encode) is now the larger part; it is not in this item.

### Tried and reverted

- A branch-free slope test (all comparisons combined with `|`, one branch at the end): 385–427 ms against 187–207 ms. The early exits skip most of the work.
- Branch-free only for the three "origin outside" checks, after the dispatch hoist: 164–185 against 168–184 ms, no gain.
- Not tried: objects stored in leaf order. It moves 47 MB at each reload (about 5 to 10 ms on one thread) for an estimated 10 ms of trace, and the row is under 0.40 without it.

## Item 2: the Clipper offset and the triangulation of the zone fill

No change is committed: every measured route either gave no gain or would change a result.

### Profile (engine unchanged, start code with temporary timers)

- The captured offsets (`clipper-oracle --bench`, 3 runs): kit-dev's 13 offsets of 3 ms or more and pic_programmer's 4 run at 0.62 to 0.82 of the C++ time already (C1's work). The three largest (kit-dev 75,460 and 78,288 input words, pic_programmer 36,561): offset path and joins 1.4 to 3.0 ms, `add_subject` 0.6 to 1.9 ms, the union sweep 13 to 39 ms, the output build 0.4 to 2.7 ms. The joins are 4 to 7 % of an offset; the sweep 85 to 90 %.
- Inside the sweep (`rdtsc` per stage, kit-dev's largest offset, 61,008 scanbeams, 5.87 M active-edge visits, 89,618 crossings): intersections 61 to 79 M cycles of about 100 M (of it the adjust walk and merge sort about 70 M), local-minimum insertion 15 to 16 M, top of scanbeam 7 to 11 M, the scanline queue 4 to 5 M. pic_programmer's largest: 17,082 scanbeams, 1.10 M visits, intersections 27 of about 38 M cycles.
- The triangulation at the end of each fill job (`cache_triangulation` with partition, one large outline dominates): kit-dev's three jobs 29 to 43 ms each (outlines of 14,948, 16,772 and 17,768 points: fracture and split 18 to 22 ms, partition 16 to 19 ms, cells 1 to 3 ms); pic_programmer 24 ms (9,750 points: 11.8, 8.6 and 2.1 ms). 6 compilers beside.
- The phase on kit-dev (6 compilers beside, two runs): teardrops 14 ms, rule parts 2, first pass 235 (the three jobs), connectivity refresh 9 to 10, island map 11, refill 30 to 32, islands outside the board 7 to 8, publish and flashing 7 to 8; total 322 ms. pic_programmer: teardrops 4.5, rule parts 2, first pass 102, refresh 4, island map 1 to 2, refill 8, outside 4, publish 3; total 130 ms.

### Tried and reverted

- **A dense array of the active edge list beside the linked list** (`ael_order` with lazy positions; insertion walk and the adjust walk on the array; `e6/ael-mirror-attempt.patch`). Equal output on all 92 captured calls, also with a check of the array against the list at each scanbeam. The adjust stage fell by about 30 %, the insertion rose by about 25 % (the array insert and remove); in alternation against the start oracle the Rust/C++ ratio went from 0.67–0.70 to 0.69–0.71 on all 92 calls and from 0.71–0.74 to 0.74–0.77 on the 17 offsets (1 to 4 compilers beside). The cost of the walk is the work for each edge, not the pointer chase. Reverted.
- **Offset joins**: the only waste found is the copy of each output path (`path_out.clone()`), about 0.3 ms of a 40 ms offset. Not changed.
- **`is_self_intersecting` beside a speculative fracture** in the triangulation: the test stops at the first crossing; at most about 2 ms. Not built.
- **Hole subtraction and deflate beside the spoke test**: not exact. The kept spokes are added to the fill before the subtraction, so the subtraction takes the spoke test's result.
- The routes of E5 (strips, speculative main chain, finer partition, reuse of the fill's own fracture) stay closed for the reasons in `speed-fill-trace.md`.

## Proof (head `d963897d5`; xtask and kelvin of `e6/final`, environment of `.cargo/config.toml` set by hand; logs in `e6/gates` and `e6/dig`)

- `render3d-compare` 60 of 60 within 2 % coverage, largest colour difference 3.0; `-presets` 18 of 18, 0.1; `-models` 66 of 66, 1.3; `-quality` 33 of 33, 2.2; `-step` 24 of 24, 1.3 (4 to 6 compilers beside).
- Pictures: the 19 boards of E5's list (18 demos and `qa/data/pcbnew/stonehenge`), copied twice to `e6/pics/a` and `e6/pics/b`, × 3 views (top, bottom, front), 800 × 600: 57 of 57 PNG files byte-identical between the start binary and the head, exit codes equal (89 s, 1 compiler beside). Judged by eye: kit-dev top is a full board render.
- `zones-digest`: 26 of 26 equal to `C:/kelvin-build/tmp-speed-zones/runs/b2.txt` (digest and board name), all threads (36 s) and `RAYON_NUM_THREADS=1` (95 s).
- `connectivity-digest`, `triangulation-digest` and `triangulation-digest --unpartitioned` on the 27 boards of `C:/kelvin-build/tmp-speed-fill/boards27.txt`: 27 of 27 equal to the start binary and every per-board file equal, all threads and one thread.
- `zones-compare demos`: boards 17 equal, 0 different, 0 without oracle; zones 773 equal, 0 different, 0 open.
- `drc-compare`: equal 301, different 0, no oracle 6, errors 0.
- Engine unit tests (`perf`): 2,811 passed, 0 failed, 16 ignored. Render crate, ray-trace tests: 38 passed.
- `comments`: 0 forbidden. `cargo check --profile perf --workspace --all-targets`: exit 0 (155 s, 7 compilers beside); no warning in a changed file.

The engine source is the start commit's; the zone, DRC and digest gates ran because the brief asks for them.

## Rows still over 0.40, with their measured cause

- **phase zone-fill, kit-dev** (0.49 in the head cut; KiCad's time varies from 0.53 to 0.84 s between cuts on this machine): the first pass is 235 of 322 ms. It ends with the largest job, a chain of about 14 Clipper calls, each on the output of the one before, then its partitioned triangulation (29 to 43 ms, itself three Clipper calls in a chain). The union sweeps are 85 to 90 % of each offset, and in the sweeps the per-scanbeam walk over about 100 active edges is the largest part. The serial steps after the first pass take 87 ms (refill 30, island map 11, refresh 10, teardrops 14 before it). An exact gain needs a faster sweep (a lazy `curr_x` with a check of adjacent pairs; it touches 33 places that read or write `curr_x`, among them the horizontal and crossing code) or a faster refill.
- **phase zone-fill, pic_programmer** (0.43): one zone, so the first pass (102 of 130 ms) is one chain on one thread with the same Clipper sweeps; its triangulation is 24 ms of it.
