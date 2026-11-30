# Speed item E6: the ray trace and the Clipper offset of the zone fill

Branch `speed/trace-offset` from `dev` `954e5c88a` (2026-11-30 12:29). Build directory `D:/kelvin/build/target-speed-fill` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-fill`, run output `D:/kelvin/build/run-speed-fill/e6`. Binaries of the start commit: `run-speed-fill/e6start`.

The machine was loaded during the item: two QEMU VMs of another program and 0 to 6 `cargo`/`rustc` processes of other agents. Each number says how many compiler processes ran beside it.

## Tools (not committed)

- A counter module (`raytracing/prof.rs`, thread-local counters and `rdtsc`, flushed per block) and a repeat loop in `pcb_render.rs` (`KELVIN_TRACE_PROF=N` prints the counters and traces the same scene N more times, printing each trace time). The A/B script `run-speed-fill/e6/ab.sh` runs two binaries in alternation and prints the fastest repeat of each run; `png.sh` renders top, bottom and front at 800 × 600 with two binaries and compares the files byte for byte; `stage_clean.py` stages a file without the counter lines.

## Item 1: the ray trace

### Profile before (start code with counters, kit-dev 1600 × 900, 4 compilers beside)

21,364 blocks of 8 × 8. 2.51 M full traversals (of them 0.67 M refraction rays through the solder mask), 0.70 M anti-aliasing traversals from a node, 259 M node visits (about 80 a ray), 13.5 M layer item tests, 1.0 M triangle tests. Cycles: all blocks 31.6 G; primary traversals 15.8 G; shading 12.0 G, of which the refraction traversals 13.9 G over all levels (a refraction ray costs about 2 primary rays); layer item tests 4.7 G (348 cycles each); the light loop 1.2 G. So about 90 % of the trace is BVH traversal, at about 100 cycles a node visit.

BVH of kit-dev: 341,845 nodes (48 bytes each before), 170,923 leaves, 225,471 objects of 208 bytes.

### Changes (each one A/B in 4 alternating pairs, trace repeated 4 times per run, fastest repeat)

| Commit | Change | Before → after (kit-dev trace, ms) | Compilers beside |
| --- | --- | --- | --- |
| `c35e2c433` | The ray stores the sign class of its direction (27 classes); the slope test of `BoundingBox3d::intersect` is one const-generic form per class (same comparisons, same order, same early exits). Before, every box test classified the three direction signs again. | 351–396 → 210–239 | 1 |
| `200da2c40` | BVH node 32 bytes, aligned (`u32` offset, axis or leaf size in one `u32`), primitive list `u32`. | 185–228 → 189–199 (noise; node memory 16 → 11 MB) | 0 |
| `72247c936` | The traversal (`intersect`, `intersect_from_node`, `intersect_p`) matches the sign class once per ray and runs a monomorphized loop. | 192–205 → 169–187 | 2 |
| `d38877dbd` | `Shape3d::LayerItem` inline, not boxed. | 160–164 → 155–171 (noise) | 2 |

Profile after (kit-dev, counters on): all blocks 16.4 G cycles (31.6 G before); traversal about 40 cycles a node visit; layer item tests 3.8 G (280 cycles each, 23 %); light loop 1.2 G (7 %).

Picture check after each change: `png.sh` on kit-dev and video, top, bottom and front: 6 of 6 byte-identical with the start code.

### Tried and reverted

- A branch-free slope test (all comparisons combined with `|`, one branch at the end): the trace took 385–427 ms against 187–207 ms. The early exits skip most of the work.
- Branch-free only for the three "origin outside" checks, after the dispatch hoist: 164–185 against 168–184 ms, no gain.
- Not tried: objects stored in leaf order (it moves 47 MB at each reload, about 5 to 10 ms on one thread, for an estimated 10 ms of trace).

## Item 2: the Clipper offset of the zone fill

(in progress)
