# Speed item E5: zone fill and ray trace on the small boards

Branch `speed/fill-trace` from `dev` `2dbd96c2f` (2026-11-30). Build directory `D:/kelvin/build/target-speed-fill` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-fill`, run output `D:/kelvin/build/run-speed-fill`. Binaries of the start commit: `run-speed-fill/start`; binaries of the head: `run-speed-fill/final` (commit `4066a67c0`).

The machine was loaded during the whole item: 0 to 7 `rustc` and `cargo` processes of other agents, and a QEMU VM of another program that used about 6 of the 32 cores in the later runs. Each number says how many compiler processes ran beside it.

## Commits

1. `0c5d345c0` zone fill: the spoke test rejects an outline by its cached bounding box before the point-in-polygon test.
2. `19d1c660a` ray trace reload: model paths resolve once on rayon, triangles per footprint on rayon, BVH flattened into a sized array; plated F.Cu and B.Cu subtractions beside each other.
3. `a48c1c88b` 3D layers: the zone triangles run beside the tech layers and the plated copper; the tech layers build on rayon.
4. `4066a67c0` 3D layers: the plated F.Cu and B.Cu track polygons build beside the per-layer hole loop.

## Result

KiCad's times come from `xtask bench` cuts in the same hour as the head; the cuts ran with 2 to 5 compiler processes beside them, so KiCad's numbers vary by up to 60 % between cuts. "Start" and "head" are interleaved runs of the two binaries in one window (4 or 5 pairs).

| Row | KiCad | Kelvin start | Kelvin head | Ratio start | Ratio head |
| --- | ---: | ---: | ---: | ---: | ---: |
| phase zone-fill, kit-dev | 0.53 s and 0.84 s (two cuts) | 261 to 281 ms | 260 to 268 ms; cuts 0.27 s and 0.41 s | 0.49 to 0.51 | 0.48 to 0.51 |
| phase zone-fill, pic_programmer | 0.30 s | 109 to 123 ms | 106 to 121 ms; cut 0.15 s | 0.50 | 0.50 |
| phase zone-fill, video | 2.90 s | not measured | cut 0.93 s | | 0.32 |
| pcb render, kit-dev | 1.33 s | wall 867 to 944 ms (median 874) | wall 810 to 870 ms (median 858); cut 0.63 s | 0.49 (estimated from the head's cut and the start/head wall ratio) | 0.48 |
| pcb render, video | 2.23 s | wall 1,137 to 1,167 ms (median 1,160) | wall 1,013 to 1,039 ms (median 1,022); cut 0.90 s | 0.46 (estimated the same way) | 0.40 |
| phase board-load, pic_programmer (not changed) | 0.08 s | | cut 0.03 s | | 0.41 |

The wall times of the interleaved runs include the shell pipeline, so they are longer than the bench's times. Peak memory in the cuts: kit-dev render 214 MB (KiCad 433 MB), video render 346 MB (KiCad 583 MB), kit-dev phases 111 to 112 MB (KiCad 234 to 235 MB); no item raised memory.

## Item 1: zone fill on kit-dev

### Profile (start binary plus temporary timers, kit-dev, 0 to 4 compilers beside)

Phase `zone-fill` 305 to 325 ms: teardrop pass 15 ms; first pass 235 to 280 ms (three zone jobs run beside each other: 190, 195 and 210 to 237 ms); connectivity refresh 8 to 11 ms; island map 8 to 11 ms; refill 28 to 32 ms (one wave: the refill of zone 0 13 to 14 ms, its triangulation a cache hit; then the island step of the refill 14 to 15 ms); islands outside the board 7 ms; publish and flashing 7 ms.

Largest job (zone 0 on In1.Cu, 28,954 points in the result, 188 thermal spokes, 142 kept), in ms:

| Step | Before | Head |
| --- | ---: | ---: |
| thermal relief knockouts | 0.7 | same |
| clearance holes and their union, beside the spokes | 17 to 21 | same |
| spoke test: test area subtract | 4.8 to 5.5 | same |
| spoke test: deflate | 7.6 to 10.5 | same |
| spoke test: chamfer inflate | 29 to 35 | same |
| spoke test: point loop | 8.5 to 8.9 | 2.5 to 3.0 |
| subtract the holes | 4 to 5 | same |
| deflate | 8 to 11 | same |
| fracture and connect | 15 to 19 | same |
| round inflate | 38 to 49 | same |
| thermal rings and hole knockouts | 6 to 8 | same |
| intersection with the extents | 5 to 9 | same |
| subtract the holes | 13 to 15 | same |
| iterative caches | 2 to 3 | same |
| final fracture | 10 to 12 | same |
| triangulation of the result (fracture 8 to 11, split 3.5 to 4, partition 8 to 13, cells 1) | 26 to 30 | same |

Each step other than the point loop is one Clipper call, and each takes the output of the step before it.

### Change

`fill_copper_zone` tested each spoke's end point against every outline of the test area (`ShapePolySet::contains` with index -1 runs `point_inside` on each outline without a box). The loop now skips an outline whose cached bounding box (`build_bbox_caches` ran just before) does not contain the point. This is exact: for a point outside the closed box, the crossing count of `point_inside` (accuracy 1, no edge test) is even, so the answer is false. The step falls from 8.5 to 8.9 ms to 2.5 to 3.0 ms; the whole phase shows no change beyond the noise (table above).

### Routes measured and not taken

1. **The spoke test in strips** (the test area cut into vertical strips with a margin, each strip on its own thread). Not exact: a Clipper intersection point that rounds outside its scanbeam is clamped to the beam, and the beams come from the y values of every vertex of the input. A strip has other beams, so a point can move by 1 nm, and a later offset of a short edge can turn that into a larger change. Not built.
2. **A speculative main chain from a guess of the kept spokes** (the guess: the spoke end inside the test area after the subtraction, before the opening; the chain could start about 40 ms earlier when the guess equals the real set, else the fill runs as before). Built with a diagnostic only. Wrong guesses: kit-dev zone 0 23 of 188, pic_programmer zone 0 2 of 160, video zone 0 3 of 308 and zone 1 8 of 152; right only on the smaller jobs. Dropped.
3. **Hole knockouts and the same-net apron beside the main chain**: together 2 to 4 ms of the job (1 to 2 %). Not done.
4. **The triangulation of the result fractures the fractured fill again** (a Clipper union of a self-touching outline). Its output equals the fill's own fracture only if Clipper gives the same start point and order, which nothing proves. Not done.
5. **The partition of the triangulation into more than two parts**: each half is one Clipper intersection with a checkerboard; a finer split changes the input of each call. Not done.

## Item 2: `pcb render` on kit-dev and video

### Profile before (start binary plus temporary timers)

kit-dev, 0 to 4 compilers beside: process 680 to 830 ms wall. Board read 8 to 10 ms; `prepare_adapter` 144 to 151 ms (loaded board and connectivity 42 to 44 ms, `init_settings` 100 ms); reload 103 to 137 ms (board outline 11 to 14, layers 17 to 20, plated and mask 8 to 10, 3D models 40 to 45, BVH 24 to 28); trace 302 to 314 ms on 32 threads (KiCad's 5-ray anti-aliasing), gather 2 to 3 ms; PNG encode 23 to 30 ms.

Inside the reload, in a loaded run: the model step 72 to 76 ms (model path resolution and file stats in `preload` 14 to 17 ms and again in `get_model` 21 ms, the triangle loop about 38 ms); the BVH 31 to 36 ms (build 7 to 10 ms, flatten 13 to 14 ms, drop of the boxed build tree 11 to 12 ms).

Inside `create_layers` (kit-dev / video, 2 compilers beside): the zone triangles 26 to 40 / 149 to 150 ms (one unpartitioned triangulation of each fill; its outlines already run on rayon, so the largest outline bounds it); plated copper 28 / 64 to 67 ms; the per-layer hole loop 15 to 17 / 29 to 40 ms; tech layers 11 to 13 / 23 to 26 ms; hole simplifications 2 to 5 ms.

### Changes

- `ModelCache::preload_resolved`: the requests resolve and stat on rayon, the cache loads the stale models as before, and the call returns the resolved paths with their modification times. `load_3d_models` uses them (`resolved_model`), so each model resolves once, not twice. The serial pass keeps the old order of loads and of the material map; then each footprint builds its triangles on rayon (`loaded_model`), and the scene adds them in footprint order after one `reserve`. Object indices, the BVH and the picture are unchanged.
- `BvhPbrt::new`: each build node counts the nodes of its subtree; the flatten writes into an array of that size (rayon above 8,192 nodes) with the same preorder layout, and the build tree drops on a side thread.
- `create_layers`: the zone triangles run on one side of a `rayon::join`; the other side runs the hole simplifications, the tech layers (on rayon; their status lines and inserts stay in layer order, and an error stops at the same layer) and, without OpenGL copper thickness, the plated copper. The off-board silk pads (their closure is not `Sync`) follow the join. With OpenGL copper thickness the plated copper runs after the zone polygons are appended, as before.
- `create_layers`: the plated F.Cu and B.Cu track polygons build beside the per-layer hole loop; they are the first appends to those sets, so the content order is unchanged. The F.Cu and B.Cu subtractions of the plated copper run beside each other.

### After (head)

Reload: model step 28 ms (resolve 5, triangles 10, add 13), BVH 11 to 12 ms (build 6 to 8, flatten 4). kit-dev reload 82 to 96 ms against 112 to 128 ms of the start binary in the same windows; video 148 to 168 ms against 174 to 232 ms. kit-dev tracks-and-vias region 24 to 33 ms (40 to 43 ms before); zones, tech layers and plated copper together about 45 ms. The trace is not changed (295 to 324 ms in the same windows).

### Routes not taken

- The trace itself (the largest part, about 300 ms): no sampling profiler runs in session 0, and a change of the traversal or of the node layout needs a measured gain; with 5-minute builds on drive D there was no room to try one before the proof.
- The PNG encode (23 to 30 ms): a parallel deflate gives other bytes.
- A memo of model paths across `preload_footprints` and the reload: it skips KiCad's per-load modification check, a deviation; the parallel resolution gives most of the gain without it.

## Proof (head `4066a67c0`; xtask and kelvin of `run-speed-fill/final`, environment of `.cargo/config.toml` set by hand)

- `connectivity-digest`, `triangulation-digest` and `triangulation-digest --unpartitioned` on the 27 boards of `boards27.txt` (the 6 bench boards and 21 of `qa/data` and `demos`): 27 of 27 equal to the start binary, every per-board file equal, all threads and `RAYON_NUM_THREADS=1`.
- `zones-digest`: 26 of 26 equal to `C:/kelvin-build/tmp-speed-zones/runs/b2.txt` (digest and board name), all threads (35 s) and one thread (80 s).
- `zones-compare demos`: boards 17 equal, 0 different, 0 without oracle; zones 773 equal, 0 different, 0 open.
- `drc-compare`: equal 301, different 0, no oracle 6, errors 0.
- `render3d-compare` 60 of 60 within 2 % coverage, largest colour difference 3.0; `-presets` 18 of 18, 0.1; `-models` 66 of 66, 1.3; `-quality` 33 of 33, 2.2; `-step` 24 of 24, 1.3 (the records of E1).
- Pictures: 19 boards (18 demos and `qa/data/pcbnew/stonehenge`) × 3 views (top, bottom, front), 800 × 600: 57 of 57 PNG files byte-identical between the start binary and the head, exit codes equal; kit-dev and video at 1600 × 900 equal too.
- Engine unit tests (`perf`): 2,810 passed, 0 failed, 16 ignored; with `RAYON_NUM_THREADS=1`, the 483 tests of `zone`, `model3d`, `triangul`, `connectivity`, `geom`: all passed. Render crate, ray tracing tests: 38 passed.
- `comments`: 0. `cargo check --profile perf --workspace --all-targets`: exit 0; no warning in a changed file.

## Incident: files in the reference corpus

The first picture check ran `kelvin pcb render` on the boards inside `D:/kelvin/ref`. `kelvin pcb render` writes `<board>.kicad_prl` next to a board that has none, so the run created 19 such files (creation times 11:15:44 to 11:17:08, all git-ignored in the KiCad checkout). The engine test `core::sch_save_as::tests::a_schematic_copy_holds_every_sheet_and_a_project_that_names_itself` then failed (4 files written, 3 expected). I deleted exactly those 19 files (selected by creation time); the test passes and the corpus has no `.kicad_prl` file again. The digests and gates of the final head ran while the files existed; their results equal the records. The behaviour itself (Kelvin writes a `.kicad_prl` during a render) is worth a look by the orchestrator: whether KiCad's `kicad-cli pcb render` writes one too decides if it is a port of KiCad's behaviour or a fault.

## Item 3: DRC peak on vme-wren

Not started: the time went to items 1 and 2 and the proof.

## Rows still over 0.40, with their measured cause

- **phase zone-fill, kit-dev** (0.48 to 0.51) and **pic_programmer** (0.50): the largest zone job is a chain of about 14 Clipper calls, each on the output of the one before (table of item 1), then the triangulation of its result on the same thread. The two other jobs of kit-dev take 190 to 195 ms, so a gain only on the largest job is capped near 20 ms. An exact gain needs a faster Clipper sweep (the inflates are 29 to 49 ms each) or a proof that the triangulation can reuse the fill's own fracture.
- **pcb render, kit-dev** (0.48): the trace (about 300 ms of 0.63 s) and `init_settings` with the loaded board (about 120 ms).
- **phase board-load, pic_programmer** (0.41): not changed in this item; the triangulation of the 9,810-point fill (E4).
- **pcb render, video** is at 0.40.
