# Speed item E1: rows over 0.5 against KiCad 10.0.8

Branch `speed/small-rows`, made from `dev` `fd637e36d`. Build directory `C:/kelvin-build/target-speed-zones`, profile `perf`. Scratch `C:/kelvin-build/tmp-speed-zones/e1`. The machine was loaded during all measurements (7 to 9 `rustc` and `cargo` processes of other agents), so single numbers vary by about 10 %.

## Commits

1. `ebb1bf96a` bench harness.
2. `60e7da156` disk cache of meshed 3D models; `pcb render` loads the models beside the board preparation; the scene drop leaves the critical path.
3. `be336b169` zone fill reuses the connectivity of the teardrop pass; partition halves on two threads; one zone layer job runs on the calling thread.
4. This file and the README of the bench.

## 1. Bench harness (`xtask/src/bench.rs`)

- Warm-up: each job and side runs once before the timed runs. The warm-up is not counted.
- KiCad's peak working set is measured too. The table has the columns KiCad peak memory and memory ratio (process rows only).
- A `derived` row whose KiCad difference is zero or less has no KiCad time: it prints n/a and the notes give the reason.
- Freshness: a binary is stale when it is older than the newest file of its sources (modification times of `crates/engine`, `crates/render`, `crates/api`, `crates/cli`, `vendor`, `Cargo.toml`, `Cargo.lock`, and for `xtask` also `xtask/src` and `xtask/Cargo.toml`). Before, the check used the last commit, so an uncommitted edit was not seen.
- `--quiet-check` refuses to start while another `rustc`, `cargo` (other than the bench's own) or `kelvin*.exe` process runs. The header counts `kelvin*.exe` too.

## 2. `pcb render`: 3D model cache and the render profile

### Split of kit-dev before the change (top view, 1600 x 900)

| Stage | Time |
| --- | ---: |
| whole process | 812 ms |
| 3D model load from STEP files (all cores) | 370 ms |
| trace (KiCad's 5-ray anti-aliasing, all cores) | 280 ms |
| `init_settings` (layer shapes) | 100 ms |
| `loaded_board` connectivity | 57 ms |
| `get_board` | 22 ms |
| PNG encode | 20 ms |
| scene and adapter drop | about 40 ms |

### Change

- `crates/engine/src/pcb/model3d/cache.rs`: a disk cache of meshed models, as KiCad's `S3D_CACHE` keeps one (`3d-viewer/3d_cache/3d_cache.cpp`). The key is KiCad's `getHash` (MurmurHash3, seed `0xA1B2C3D4`, 4096-byte blocks) of the model file. The entry also holds the full path and a hash of the engine source (`KELVIN_ENGINE_SOURCE_HASH`, written by `crates/engine/build.rs`), so an entry of another Kelvin build or of a changed loader is not used. Folder: `<cache base>/kelvin/10.0/3d` (the cache base is `KICAD_CACHE_HOME`, otherwise the user cache folder of `project::pcm::user_cache_base`); file name `<content hash>-<path hash>.3dc`. A new entry is written to `<name>.<pid>.part` and renamed. IDF and EMN models are not cached. A damaged or short entry is read as a miss and written again.
- `ModelCache::preload_footprints` loads every shown model of the board. `crates/cli/src/cli/pcb_render.rs` `prepared_with_models` runs it in a scoped thread while `prepare_adapter` builds the layer shapes.
- After the picture is written, the scene, the adapter and the model cache are dropped on a detached thread, so the process does not wait for the free of the scene.
- The format is Kelvin's own and lies in Kelvin's own folder; KiCad's `.3dc` files are not read or written. No output file differs: the cache holds the meshes that the loader makes.

### Numbers

kit-dev whole process: 812 ms before, 661 ms after (model load 370 ms to 160 ms on a warm cache, now beside `prepare_adapter`).

`bench --job "pcb render" --runs 3`, one run, 2026-11-30 02:42 (header in `C:/kelvin-build/tmp-speed-zones/scoreboard.md`):

| Board | KiCad | Kelvin | Ratio | KiCad peak | Kelvin peak | Memory ratio |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| kit-dev | 1.34 s | 0.75 s | 0.56 | 433 MB | 223 MB | 0.52 |
| video | 2.66 s | 1.13 s | 0.43 | 572 MB | 378 MB | 0.66 |
| pic_programmer | 1.03 s | 0.32 s | 0.32 | 330 MB | 96 MB | 0.29 |
| jetson | 12.39 s | 3.53 s | 0.28 | 1143 MB | 1287 MB | 1.13 |
| vme-wren | 37.85 s | 5.82 s | 0.15 | 1888 MB | 1655 MB | 0.88 |

What holds kit-dev over 0.4: the trace (about 280 ms) is a port of KiCad's ray tracer with 5 anti-aliasing rays and already uses all cores; `init_settings` about 100 ms; the board load and connectivity about 80 ms. A lower ratio needs a faster trace (a GPU path or fewer rays), which changes the picture, so it was not done.

## 3. Zone fill on the small boards

### Split before the change (`fill_all_zones`)

| Stage | pic_programmer | kit-dev |
| --- | ---: | ---: |
| teardrops (connectivity build inside) | 9 ms (6.5 ms) | 23 ms |
| connectivity build of the fill | 6 ms | 15 ms |
| first pass | 105 ms | 242 ms |
| of it, the largest zone job | 79 ms | 182 ms |
| of it, test areas of the thermal spokes | 22 ms | 57 ms |
| of it, the inflate of the fill | 18 ms | 44 ms |
| triangulation of the result | 19.5 ms | |
| refill | 11 ms | 35 ms |

### Change

- `pcb/teardrop/mod.rs`: `update_teardrops` returns its connectivity when it removed no zone and created none. `pcb/zone_fill/mod.rs` `fill_with_connectivity` then uses it instead of a second build. When teardrops change the board, the fill builds its own as before.
- `geom/shape_poly_set/triangulate.rs`: the two halves of a partition run on two threads from 4,096 points (`PARALLEL_PARTITION_POINTS`); the earcut threshold (`PARALLEL_POINTS`, 20,000) is unchanged.
- `pcb/connectivity/algo.rs` `largest_first`: a single zone layer job runs on the calling thread, without a pool round trip.

The connectivity reuse saves about 6 ms on pic_programmer and 15 ms on kit-dev. The fill jobs themselves are bound by the Clipper port (`speed/clipper` owns it); a speculative fill with every spoke kept (run beside the spoke test) was tried and reverted: the speculation missed on both boards and the first pass became slower (pic_programmer 105 to 130 ms, kit-dev 242 to 305 ms).

## 4. Connectivity and board load on the small boards

Board load of pic_programmer: 38 to 41 ms against KiCad's 0.07 s. Of it: triangulation of the 9,750-point fill 18 to 21 ms (fracture 6, split 2, partition 7.8, now on two threads, earcut 2), the R-trees of the zone layers 4 ms, `read_board` 6 ms (the parser is out of scope: `speed/memory` owns it).

Connectivity of pic_programmer: about 7 ms against KiCad's 15 ms. No change beyond the single job of point 3.

## 5. `pcb export dxf` on video

417 ms against KiCad's 1.11 s (about 0.38). Of it: connectivity 183 ms (fill triangulation: fracture 57 to 66 ms, split 26 ms, partition 39 ms, now on two threads); the top copper plot and the file write 122 ms. No separate change.

## Proof

- Digests (`e1/dig.sh`, FNV of the outputs), with all threads and with `RAYON_NUM_THREADS=1`: connectivity 27 of 27, triangulation partitioned 27 of 27 and unpartitioned 27 of 27, zones 26 of 26 equal to the digests of `dev`.
- Pictures: 19 boards (the 6 bench boards, 9 demos, 2 `qa/data` boards) in 3 views: 57 of 57 PNG files byte-identical between `dev`, the branch with an empty cache, and the branch with a warm cache (cache in `rt/cache-empty` through `KICAD_CACHE_HOME`: 148 entries, 8.2 MB).
- `pcb export step`: 19 of 19 files equal (the `FILE_NAME` line and comment lines excluded), exit codes equal.
- Model cache tests (`pcb::model3d::cache`): `a_cached_model_equals_the_loaded_model`, `a_changed_model_file_is_read_again`, `a_damaged_cache_entry_is_replaced`: 3 passed.
- Engine tests with the filters `model3d zone teardrop connectivity geom triangul pcm drc`: 679 passed, 0 failed.
- Render gates, equal to their records: `render3d-compare` 60 of 60, largest colour difference 3.0; `render3d-compare-presets` 18 of 18, 0.1; `render3d-compare-models` 66 of 66, 1.3; `render3d-compare-quality` 33 of 33, 2.2; `render3d-compare-step` 24 of 24, 1.3.
- The compile check `cargo check --profile perf --workspace --all-targets` did not run: drive C had 18 GB free, under the floor of 21 GB of this item. Every crate that the branch changes was built in the `perf` profile for the tests and the gates above.
- `comments` 0; `network-check` 0 attempts, guard active; `kicad-cli-check`: only the known `savecopy-oracle.cmd:31`.

## For the orchestrator

- The 3D model cache is a new file Kelvin writes outside the project. It is a cache in Kelvin's own folder and changes no output, so no entry in `docs/deviations.md` was written. If the orchestrator wants one, the reason class is none of the three: it is a speed cache, like KiCad's own `.3dc` files.

## Remaining

- The final whole `bench --runs 3` (see below).
