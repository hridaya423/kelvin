# Progress: scene build speed (stream `speed-scene`, item A2)

Branch `speed/scene-build`, worktree `t3-9c551615-a4e1edc0daa4600d`. Build directory `C:/kelvin-build/target-speed-scene`, scratch `C:/kelvin-build/tmp-speed-scene`. Profile `perf` only.

## The proof tools

- `pcb_bench <board> --digest <out.txt> [--builds N]`: builds the scene N times (at least 2), writes one 64-bit hash for each scene layer (style, palette, every GPU primitive and triangle buffer in order, pool counters, images, knockout), one for the scene (slots, emphasis, level-of-detail and tint buffers, layer order) and one for the board scene (layer map, item handles, owners, bounds), and skips the GPU.
- `C:/kelvin-build/tmp-speed-scene/digest.sh <tag> [boards]` runs it on six boards on drive C: `pic_programmer`, `complex_hierarchy`, `video`, `kit-dev-coldfire-xilinx_5213`, `jetson-agx-thor-baseboard`, `vme-wren`. The baseline digests are in `C:/kelvin-build/tmp-speed-scene/digest/base`. Two baseline runs gave equal digests.

## The split before the change (2026-11-29, `perf`, `dev` at `0fd68a764`, 32 logical cores)

Timers inside `BoardScene::build` (temporary, not committed). `paint` runs on all cores already (`parallel::map`, blocks of 32 items); `commit` runs on one thread.

| Board | build | paint (parallel) | commit (one thread) | other |
| --- | --- | --- | --- | --- |
| jetson-agx-thor-baseboard | 2,633 to 3,197 ms | 1,914 to 1,976 ms | 1,142 to 1,248 ms | under 6 ms |
| vme-wren | 5,398 to 5,684 ms | 4,644 to 5,581 ms | 569 to 690 ms | under 3 ms |

Paint time per item kind, summed on one thread (jetson): one zone on 4 layers 1,313 to 1,896 ms; fields of footprints 597 to 671 ms (11,258 items); footprint drawings 489 to 617 ms (333,501 items); single-layer zones 362 to 382 ms (96 items); tracks 165 to 235 ms; drawings 135 to 154 ms; pads 137 to 155 ms. vme-wren: one zone on 4 layers 2,475 to 3,247 ms; single-layer zones 1,855 to 2,330 ms (116 items); tracks 199 to 301 ms; pads 98 to 137 ms.

So the parallel paint is bound by one item: the 4-layer zone. A block of 32 items runs on one thread, and one zone item is one task. Its time is in `encode::polygon` of the zone fill polygons:

| Board | polygon points | simplify | edge set | earcut | triangles |
| --- | --- | --- | --- | --- | --- |
| jetson | 82,334 (77,389 after simplify) | 30 to 50 ms | 26 to 37 ms | 223 to 364 ms | 6 to 15 ms |
| jetson | 65,845 | 6 to 14 ms | 17 to 28 ms | 145 to 185 ms | 5 to 11 ms |
| vme-wren | 167,342 (159,766) | 96 to 143 ms | 22 to 41 ms | 677 to 913 ms | 20 to 26 ms |
| vme-wren | 146,202 | 75 to 110 ms | 25 to 33 ms | 537 to 690 ms | 15 to 25 ms |
| vme-wren | 123,330 | 79 to 83 ms | 30 to 32 ms | 527 to 631 ms | 11 to 19 ms |

The jetson zone has 6 fill polygons of 38,876 to 82,334 points (two layers have the same 82,215-point fill); one item runs them one after the other.

Why vme-wren takes twice as long as jetson: its fill polygons have twice as many points (up to 167,342), and earcut grows faster than linearly on these fractured polygons. vme-wren has fewer footprint items, so its commit is shorter (569 to 690 ms against 1,142 to 1,248 ms).

`simplify` removes collinear points with `Vec::remove`, which is quadratic: 96 to 143 ms on the largest polygon.

`commit` adds each primitive one at a time: a hash lookup for its layer, five pool allocations, a dirty range for each of the level-of-detail, tint and emphasis writes (about two dirty ranges per shape, which `Renderer::sync` then sorts at upload), and the drop of every painted shape.

## Plan, in the order of gain

1. Paint with `rayon` (already linked through the engine's `truck-meshalgo`, so no new crate): zone items first, and the polygons of one item encoded in parallel, so that the largest polygon is the critical path and not the item.
2. `simplify` in linear time, same output.
3. Commit in bulk: one serial pass that assigns slots and pool ranges in today's order, then parallel copies per layer.

## What changed (branch `speed/scene-build`)

- `rayon` replaces `crates/render/src/parallel.rs` (deleted). Decision: `rayon` 1.12 was already compiled into `kelvin-render` through the engine, so the dependency line adds no crate. Its work stealing lets idle threads take the polygons of one large zone; the fixed blocks of 32 items of `parallel.rs` kept one item on one thread.
- `BoardScene::build` paints runs of up to 256 consecutive items into shared buffers (`paint_runs`, `paint_into`). Each zone is a run of its own, and the zone runs start first (`rayon::join`). The runs keep only the image shapes; every other shape is dropped in the worker after it is encoded. Before, about 1.5 million small blocks were freed on one thread at the end.
- `Encoded::extend` encodes the shapes of one item in parallel when they hold 20,000 points or more.
- `Scene::insert_all` fills a new scene in bulk: one serial pass assigns each slot and the pool range of each layer in the order of today, then each layer copies its primitives in parallel, and the slot boxes are computed in parallel. The dirty ranges are one range for each pool (what the upload sent before after its merge).
- `encode::simplify` removes collinear points in one pass. Removing such a point does not change whether another point is removable, so the result equals the old repeated passes with `Vec::remove`.
- `encode::polygon` finds slit edges with a sorted list of directed edges, not a hash set.
- `HitIndex::build` (called by `Pcb::new`) computes the chunk boxes in parallel without a `Vec` for each slot and fills the cells in 64 bands of rows in parallel; each cell gets its entries in the same order as before. A temporary check compared the old and new index on 4 boards: equal cells and equal big-item list.
- `pcb_bench`: `--digest <file>` and `--builds N`; the timed builds no longer include the drop of the previous scene (the app has no such drop at open).

Tried and dropped, with numbers: dropping the painted data on a background thread (the next work got slower: heap and address-space contention, jetson paint 500 to 826 ms); largest polygon first inside an item (jetson 1,512 to 1,691 ms against 511 to 718 ms); item entries built in parallel (no gain above the noise).

## Proof

- Scene digest (layers, every primitive and triangle buffer, pool counters, merged upload ranges, slots, level-of-detail and tint buffers, layer map, item handles, owners, bounds): equal to the baseline on the six bench boards after each step, with all threads and with `RAYON_NUM_THREADS=1`.
- The same digest with a `pcb_bench` built from the original scene code (`69b9d0f5b`) and from the final code, on every board of `cargo xtask pcb-scene-compare` (all 18 demo boards and its 12 QA boards, 30 boards): 30 equal. The scene gate itself was not run: it took 1,850 to 6,792 s in earlier runs and needs a debug `pcb_snap` build; a byte-equal scene cannot change its result.
- `pcb_snap` of jetson at 1600x1000, old and new code: the two PNG files are byte-identical (2,285,319 bytes). Judged by eye: zones, pads, tracks, text and silkscreen are drawn.
- `cargo check --workspace --all-targets`: exit 0, no warning in `kelvin-render`. `cargo xtask comments`: 0 forbidden. `cargo test -p kelvin-render --lib`: 67 passed. `cargo test -p kelvin-app`: 1,524 passed, 24 ignored, 0 failed (the single-item paths `update_item` and `repaint_where` changed too).

## Before and after

`pcb_bench --builds 2`, the first timed build after one warm-up build, 5 runs, the old binary (`69b9d0f5b`) and the new one run alternately on 2026-11-29 17:40; 3 `cargo`/`rustc` processes of other agents ran.

| Board | before, 5 runs | before p50 | after, 5 runs | after p50 | target |
| --- | --- | --- | --- | --- | --- |
| jetson-agx-thor-baseboard | 3,253 2,776 2,901 2,979 2,511 | 2,901 ms | 681 510 575 600 534 | 575 ms | 500 ms |
| vme-wren | 5,714 5,986 5,449 5,967 5,807 | 5,807 ms | 1,198 1,209 1,262 1,309 1,235 | 1,235 ms | 1,000 ms |

The first build in a fresh process (`pcb_snap` of jetson): 1,759 ms before, 494 ms after. The hit index that `Pcb::new` builds after the scene: jetson 491 ms before, 106 to 150 ms after; vme-wren 352 ms before, 69 to 85 ms after.

`cargo xtask bench-app`, whole run on 2026-11-29 (about 20 minutes), 3 `cargo`/`rustc` processes at the start; the output is kept in `C:/kelvin-build/tmp-speed-scene/scoreboard-app.md` and not committed (the other two agents of the round write the same file). p50 against the scoreboard of `e91b4687f`:

| Row | Board | Adapter | before | after |
| --- | --- | --- | --- | --- |
| scene build (BoardScene::build), `pcb_bench` | jetson | CPU | 2,801 | 697 |
| scene build (BoardScene::build), `pcb_bench` | vme-wren | CPU | 4,948 | 1,205 |
| scene build (BoardScene::build), `pcb_bench` | pic_programmer | CPU | 13 | 10 |
| open: board scene build (Pcb::new) | jetson | RTX 4070 Ti | 2,495 | 984 |
| open: board scene build (Pcb::new) | jetson | UHD 770 | 2,812 | 791 |
| open: board scene build (Pcb::new) | vme-wren | RTX 4070 Ti | 5,470 | 1,387 |
| open: board scene build (Pcb::new) | vme-wren | UHD 770 | 5,720 | 1,364 |
| open: GPU upload | jetson | RTX 4070 Ti | 127.9 | 116.3 |
| open board to first frame | jetson | RTX 4070 Ti | 6,073 | 4,961 |
| open board to first frame | jetson | UHD 770 | 7,665 | 6,186 |
| open board to first frame | vme-wren | RTX 4070 Ti | 11,901 | 9,777 |
| open board to first frame | vme-wren | UHD 770 | 13,705 | 11,669 |
| open: first frame CPU | jetson | RTX 4070 Ti | 732 | 891 |
| open: first frame CPU | vme-wren | RTX 4070 Ti | 976 | 2,223 |

In the "before" column, the `pcb_bench` rows also contain the drop of the previous scene: the example timed it until `69b9d0f5b`. `Pcb::new` runs beside the connectivity thread, so it is slower than `pcb_bench`.

## The first frame CPU

It rose, and the cause is not in the scene code. In headless mode `State::take_connected` (`crates/app/src/shell/mod.rs`) waits for the connectivity thread with a blocking `recv()`. Before, the scene build (5,470 ms on vme-wren) ended after connectivity (4,204 ms), so the wait was zero. Now the scene is ready about 3 s before connectivity on vme-wren, and the first frame contains that wait. `Pcb::connect` itself repaints only the stripped vias and pads and draws the ratsnest. Open to first frame is now bound by engine open plus connectivity (items A4 and A5). The upload part is in the frame too: one dirty range for each pool now, so `take_dirty` no longer sorts about 4.6 million ranges.

## What remains, and why

- vme-wren stays over its target: its largest fill polygon (zone 115, 167,342 points) takes 677 to 990 ms in `earcut` on one thread. The triangles must stay byte-identical, so the polygon cannot be split, and `earcut` 0.4.12 is already tuned (z-order walk, convex fast path). The jetson floor is its 82,334-point fill: 200 to 370 ms in `earcut`.
- The rest of a jetson build: the serial part of the bulk commit (about 20 ms of layer lookups, 25 ms of slot planning, 40 ms of item entries) and the parallel copies (about 25 ms). Cutting it more needs a parallel prefix over the layers; the gain is under the noise of the machine now (other agents compile; the same binary varied from 597 to 1,699 ms between two rounds).
- Builds in one process get slower one after the other (jetson paint 315 ms in the first build, up to 488 ms in the sixth): the Windows process heap fragments, and frees from many threads contend. A faster global allocator for the app binary (for example `mimalloc`) would help the whole app; it is a new dependency of the app and outside this item.
- A zone has the dependencies visibility and active layer, so a layer visibility change or an active-layer change in high contrast repaints every zone and runs `earcut` again (jetson: 200 to 370 ms on the critical path). A triangulation cache keyed by the polygon would make these interactions fast. Not done: it is not on the open path that this item measures.
