# Performance lane pf-route3: the field and the search (2026-12-08)

Branch `t3/pf-route3`, from `0cddfe834`. Owned: `core/pcb_route_field.rs` (and its folder), `core/pcb_route_connect.rs`, `router/router_tool/field.rs`. pf-router owns the rest of the autorouter. Invariant: every bench set routes byte-identical copper (`result_hash`), with the same counts and vias.

## Profile at the start (PC, perf, throwaway counters, not committed)

| board | search | of which tile rasters | repeated tiles | their time | stamping arcs | neck search (`widest`, with its tiles) |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| jetson, 8 nets | 219 s | 80 s | 233,476 of 276,774 | 68 s | 13.7 s | 20 s |
| ddr4 | 89 s | 55 s | 29,150 of 45,285 | 32 s | 14.4 s | 54 s |
| openair, 60 nets | 20 s | 4.9 s | 61,580 of 90,595 | 3.5 s | 0.3 s | 1.1 s |

jetson: 492 M entries popped (112 M stale), 489 M pushed, largest open list 2.7 M entries, 380 M cells expanded.

## Cuts (one commit each)

| commit | change | why the result cannot differ |
| --- | --- | --- |
| `3357e65fe` | bucket open list (`pcb_route_field/open.rs`) | property test: same pop order as one `BinaryHeap` |
| `4c514b47f` | dense tile grid, one cell array per tile, via test once per cell | layout only; world queries in the same order |
| `3f84287ba` | tiles kept across a connection's retries and re-lays (`store.rs`, 256 MB FIFO, in `FieldStats`, so no pf-router file changed) | only where every clearance rule condition reads item classes alone; key = kept board changes, net, partner, probe, tile |
| `d7b787396` | an arc stamped with one point test per cell, inside its ring | property test against the per-cell `collide_seg` on 3,000 arcs |
| `f1851fb20` | neck search sorts one level at a time (`levels.rs`); a via site tested once | property test against one heap |
| `fcae10fb6` | turn table, one distance per queued cell, one place for the layers under a via | same arithmetic |

## Not done, and why

- Stamping tiles ahead on other threads: the world query must stay on one thread in its present order (the clearance cache is a `RefCell` and depends on that order for position rules). What is left outside the query is the pure stamping, which reuse and the arc cut made small.
- Polygon scanline: segments already walk a row span. Polygons took 7.2 s of jetson's 219 s search before reuse; after reuse the part is about 1 s, so it was left.

## Gates

| gate | head | result |
| --- | --- | --- |
| `core::route`, `core::pcb_route`, `core::pcb_autoroute`, `core::pcb_unroute`, `router::` | `f1851fb20` | 257 passed, 0 failed, 2 ignored |
| field and `route_field_tests` unit tests | `fcae10fb6` | 6 passed, 1 ignored |
| `the_field_search` (ecc83, pic, multichannel, CM5, StickHub; Mac) | `fcae10fb6` | every field statistic, via, length and failure equal to the baseline; only the `collision_pairs` work counter is lower |
| `cargo xtask comments` | `fcae10fb6` | 0 forbidden |
| `route-bench` `result_hash` and times, PC perf | | running |

## Baseline (`0cddfe834`, PC perf, medians of 3, loaded machine)

jetson 382.89 s, ddr4 80.31 s, openair 80.91 s, pairs 50.81 s, CM5 4.99 s, pic 2.34 s, partial 1.25 s, multichannel 1.03 s, ecc83 0.49 s.
