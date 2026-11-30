# Speed item E7: the kernels of the zone fill and the small board load

Branch `speed/kernels` from `dev` `2ca3da894` (2026-11-30, about 13:50). Build directory `D:/kelvin/build/target-speed-fill` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-fill`, run output `D:/kelvin/build/run-speed-fill/e7`. Binaries of the start commit: `run-speed-fill/e7/start`.

## State

Done. Head `18e7a8de7` (plus this file). Four commits:

1. `b5a3b9baf`: `DrcBoard::load` reads the project and builds the board settings beside the zone triangulation job (`rayon::join`), so the load triangulates each fill once and the settings no longer wait for it; a zone layer indexes its triangles in a packed, sorted tree (`TriangleIndex`, 16 boxes a node) instead of the KiCad R-tree; the R-tree split keeps its branch buffer in a fixed array.
2. `6ced97f1b`: the pinch test of `split_self_touching_outlines` finds the vertices inside each segment's box through two sorted vertex lists, and scans the narrower axis.
3. `11d84d202`: the waist test of `split_collinear_outlines` finds the overlapping segment boxes through a uniform grid.
4. `18e7a8de7`: the zone-item link rejects a track whose box overlaps no top box of the zone layer's triangle index before it builds the track's shape and tests its anchors.

Each one keeps the results: the R-tree and the packed index answer only "is there a hit" (`contains_point`, `collide`), so the order of the hits does not matter; the pinch and waist searches find the same pairs and test them in the same order; a track's box holds its anchors and its copper shape.

### The two rows (`xtask bench --job phase --runs 5`, start and head binaries in alternation)

| row | cut | KiCad ms | Kelvin ms | ratio | peak | compilers beside |
| --- | --- | --- | --- | --- | --- | --- |
| board-load pic_programmer | start 1 | 71.9 | 30.9 | 0.430 | 51 MB | 1 |
| | head 1 | 71.9 | 25.9 | **0.360** | 51 MB | 1 |
| | start 2 | 76.6 | 33.5 | 0.438 | 51 MB | 1 |
| | head 2 | 75.9 | 26.1 | **0.344** | 50 MB | 1 |
| zone-fill kit-dev | start 1 | 718.2 | 325.8 | 0.454 | 112 MB | 1 |
| | head 1 | 722.3 | 344.2 | 0.477 | 107 MB | 1 |
| | start 2 | 708.6 | 331.9 | 0.468 | 111 MB | 1 to 3 |
| | head 2 | 652.9 | 363.0 | 0.556 | 107 MB | 3 |
| | start 3 | 704.5 | 337.5 | 0.479 | 112 MB | 3 to 4 |
| | head 3 | 678.3 | 330.1 | 0.487 | 107 MB | 4 |

Head binaries: `e7/h4` (the code of `18e7a8de7`). KiCad's kit-dev time was 619 ms at the start of the item (0 compilers) and 650 to 720 ms in these cuts: other processes loaded the machine. Fastest runs of kit-dev: start 296.8, 313.1, 303.1 ms; head 301.4, 297.8, 294.0 ms. Earlier cuts of the same rows (h3 against start, 4 to 9 compilers): start 0.49 to 0.52, head 0.44 to 0.49.

- **pic_programmer board-load: 0.41 to 0.44 → 0.34 to 0.38.** Under the target of 0.40. Peak memory equal (50 to 51 MB).
- **kit-dev zone-fill: 0.45 to 0.52 → 0.44 to 0.56.** Over 0.40; no gain beyond the noise of these cuts. Peak memory 111 to 112 → 107 MB. The cause is in "Rows still over 0.40".

Rows at the start (`xtask bench --job phase --runs 5`, 0 compilers beside, 15:05): pic_programmer board-load KiCad 70 ms, Kelvin 29.6 to 31.3 ms (ratio 0.41); kit-dev zone-fill KiCad 619 ms, Kelvin 299 ms (ratio 0.48).

## Tools (in `run-speed-fill/e7`, not committed)

- `env.sh`: the environment of `.cargo/config.toml` and `comp` (counts `cargo` and `rustc`).
- `cut.sh <xtask.exe> <board> <tag> [runs]`: one `bench --job phase` cut; `sb.py` prints the board-load and zone-fill rows with ms precision from the cut's JSON.
- `clip/shim`, `clip/oracle`: the Clipper oracle built against this worktree (`CARGO_TARGET_DIR=D:/kelvin/build/target-speed-fill/clipper-oracle-e7`, 7 s a build). `abclip.sh <dir> <pairs> <runs>` runs E6's start oracle (`clipper-oracle-base`) and this one in alternation on a folder of captured calls (E6's `e6/cap/kit`, `e6/cap/pic`).
- `geomshim`: a crate that holds only `crates/engine/src/geom` of this worktree (7 s a build). `tribench <board> [runs]` reads the largest fill of a board file, times `cache_triangulation(true, false)` and the zone-layer R-tree build of `ZoneLayer::new`, and prints a digest of the triangles and one of the R-tree (item order and 2,000 searches).
- `edit_*.py`: the temporary edits (stage timers, attempts) as scripts. `edit_linkprof.py` times each zone-item link with `rdtsc` in a serial pass before the real one.
- `ab.sh <headdir> <board> <tag> <pairs> [runs]`: bench cuts of `startbench` and a head folder in alternation. `digests.sh` and `gates.sh <gate>...`: the proof runs (E6's scripts, pointed at this worktree and `e7/start`, `e7/final`).
- `comp` in `env.sh` exits with code 1 when no compiler runs (`grep -c`), so `comp && cargo ...` builds nothing at that moment. Use `;` after it.

## Profiles

### pic_programmer board load (temporary timers, 3 compilers beside, 4 runs)

`DrcBoard::load` 29.6 to 31.3 ms: file read 0.4 to 0.5, parse 5.3 to 5.9; the join of the project parse (0.2) and the zone triangulation job 19.0 to 21.0 (triangulation of the 9,750-point outline 14.8 to 16.4: self-intersection test 0.3 to 0.4, `fracture(true)` 5.6 to 6.6, `split_self_touching_outlines` 1.7 to 1.9, partition 5.5 to 6.7, earcut of the cells 0.6 to 1.4; then the zone-layer R-tree 2.8 to 3.5); `DrcBoard::new` 3.9 to 4.4 (settings and footprint library table 1.0 to 1.4, connectivity 2.7 to 3.1).

### The Clipper sweep (largest kit-dev offset, `off-53188-50`, `rdtsc`, 4 compilers beside)

Sweep 81 to 100 M cycles: adjust walk 35 to 43 M (3.25 M edge visits, 98 active edges on average over 33,175 scanbeams, about 11 cycles a visit), the rest of the intersections 14 to 17 M, local-minimum insertion 15 to 18 M, top of scanbeam 9 to 12 M, scanline queue 5 M, horizontals 3 M; output build 2 to 3 M.

Over the 71 captured kit-dev calls: 8.3 % of the scanbeams have a crossing (14 % of the edge visits); 32 % have an adjacent pair closer than 0.5 nm at the top of the beam (edges that end at the same vertex).

### Kernels, before → after

- **Triangulation of the largest fill** (`geomshim tribench`, fastest of 10; compilers beside not logged per run, 2 to 5 in that hour). Pinch search (`6ced97f1b`): pic_programmer 15.7 → 14.8 ms, kit-dev 27.2 → 24.4 ms, video 124.7 → 110 ms. Waist grid (`11d84d202`): pic_programmer 15.5 → 14.4 ms, kit-dev 24.7 → 22.5 ms, video 105.7 → 99.6 ms, vme-wren 399 → 368 ms. Triangle digest and R-tree digest equal to the start on all five boards of `C:/kelvin-build/bench/boards`.
- **Zone-layer index**: the refresh of the zone items in kit-dev's fill 9 to 10 ms → 3.6 ms (2 compilers); in pic_programmer's load the KiCad R-tree took 2.8 to 3.5 ms of the triangulation job.
- **Zone-item link** of one island-map search in kit-dev (401 dirty zone items, 524,672 to 591,027 candidate pairs, 454,370 zone-item pairs, 305 links; serial `rdtsc` around each link): 93 to 134 M cycles (4 compilers) → 54 to 71 M cycles (1 compiler). The wall time of the search was 8.4 to 9.7 ms twice in the fill before the cut.
- **pic_programmer load stages** before: in "Profiles" below. After `b5a3b9baf` the settings (1.0 to 1.4 ms) run beside the triangulation job, and the load no longer waits for them.
- **Clipper sweep**: unchanged (see "Tried and reverted").

### The kit-dev fill by stage (h2, temporary timers, 2 compilers beside)

Total 245 to 256 ms: teardrops 11 to 13 (connectivity build 9.0 to 9.2), rule parts 1.5 to 2.8, first pass 180 to 187 (the largest job: fill 155 to 161, triangulation 22 to 23), refresh 3.6, island map 8.5 to 9.4, refill 23 to 25 (wave 12.5 to 13.3, refresh 2, islands 8), islands outside the board 6.3 to 7.2, publish and flashing 5.2 to 5.7.

## Proof (head `18e7a8de7`; `e7/final/{kelvin,xtask}.exe` built from the clean head, environment of `.cargo/config.toml` set by hand; logs in `e7/gates` and `e7/dig`)

- `clipper-oracle --dump` (built against this worktree; the Clipper source equals the start commit's): **109,560 cases, 0 mismatches** (318 s, 4 compilers). Captured calls (`--bench`): kit-dev 71 of 71 equal to C++ word for word, pic_programmer 20 of 20.
- `connectivity-digest`, `triangulation-digest` and `triangulation-digest --unpartitioned` on the 27 boards of `boards27.txt`: 27 of 27 digests equal to the start binary (`e7/start`) and every per-board file equal, all threads and `RAYON_NUM_THREADS=1` (4 to 6 compilers).
- `zones-digest`: 26 of 26 equal to `C:/kelvin-build/tmp-speed-zones/runs/b2.txt` (digest and board name), all threads (47 s, 7 compilers) and `RAYON_NUM_THREADS=1` (106 s, 6 compilers).
- `zones-compare demos`: boards 17 equal, 0 different, 0 without oracle; zones 773 equal, 0 different, 0 open (39 s, 4 compilers).
- `drc-compare`: equal 301, different 0, no oracle 6, errors 0 (212 s, 4 compilers).
- `pcb-roundtrip`: different 0, error 0, rejected by both 3. First run: identical 601, identical to the kicad-cli re-save only 48. `qa/data/pcbnew/issue25580.kicad_pcb` moved from "identical up to the heap-address order" to "re-save only". Two more runs of head and start in alternation: head 602 + 47 twice; start 602 + 47 twice, and in one start run `issue25580` was in neither list. The class of that board changes from run to run with both binaries, so the cause is KiCad's heap-address order, not this change.
- `render3d-compare`: 60 of 60 within 2 % coverage, largest colour difference 3.0 (17 s, 3 compilers).
- Engine unit tests (`cargo test --profile perf -p kelvin-engine`): library 2,811 passed, 0 failed, 16 ignored; the integration test files 100 more passed, 0 failed (234 s, 16 compilers). The first build of the test binary passed 600 s under load and was stopped; the second took 451 s.
- `comments`: 0 forbidden. `cargo check --profile perf --workspace --all-targets`: exit 0 (220 s, 11 to 13 compilers); no warning in a changed file.

## Rows still over 0.40, with their measured cause

- **phase zone-fill, kit-dev** (0.44 to 0.56 in the final cuts): the first pass is about 180 of 250 ms, and its length is the largest job: about 14 Clipper calls in a chain, each on the output of the one before (155 to 161 ms), then its partitioned triangulation (22 to 23 ms). The union sweeps are 85 to 90 % of each offset (E6), and in the sweep the walk over the active edges is the largest part (35 to 43 of 81 to 100 M cycles). Four exact changes to that walk gave no gain (below). The serial steps after the first pass are now about 60 ms; the largest are the refill wave (12.5 to 16 ms, Clipper again), the two island searches (about 8 ms each before `18e7a8de7`, with 454,370 zone-item pairs each, because a zone item's box is its zone's box, as in KiCad), and the board-outline test (6 to 7 ms, one Clipper intersection for each island).

## Tried and reverted

1. **Lazy `curr_x` with a check of adjacent pairs** (`e7/kinetic-attempt.patch`): each adjacent pair gets the first y at which it can cross (with a margin of 1 nm against rounding), kept in a heap; a scanbeam without a flagged pair that crosses skips the walk, and its ending edges come from the scanline queue in active-list order. Output equal on the 91 captured calls, but 46 % slower (kit-dev calls: 425 ms → 620 ms Rust, start 0.70 → 1.04 of the C++ time; 0 compilers beside): per scanbeam it made 10 pair computations and 6 heap pushes and pops in a heap of about 2,000 entries (stale pairs), more than the walk of about 55 to 100 edges that it saves.
2. **Reuse of the last scanbeam's sorted array when the active list did not change** (a flag set by every insert, delete and swap outside the crossing step): the array order equalled the list at every scanbeam of the whole oracle (109,560 cases, 0 mismatches, with a check at every scanbeam), but only 35 to 43 % of the walks were clean; 0.69 → 0.66 of the C++ time, within the noise of 2 to 4 compilers.
3. **A walk guided by the last array** (each step follows the array and checks the link; the list where they differ): 0.69 → 0.72 to 0.74 (4 to 5 compilers beside). No gain: the walk is bound by the load chain, and the check adds work.
4. **The adjust loop with local vectors and a slice of the edges** (no aliasing through `self`): no change beyond the noise.
5. **The guided walk again, with `black_box` against the compiler's reordering** (0 compilers beside): 0.70 → 0.76 of the C++ time. Slower.
6. **The waist search over a sorted copy of the boxes** (sequential memory in place of index lookups): no change beyond the noise; the uniform grid of `11d84d202` replaced it.
7. **A precheck for pads and vias** in the zone-item link: not made. A pad's anchor can lie outside its shapes' box (custom pads), and a via's shape depends on its drill and flashing, so the box test is not proven exact for them. kit-dev has no vias.
