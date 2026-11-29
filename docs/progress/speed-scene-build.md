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
