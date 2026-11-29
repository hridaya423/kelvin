# Progress: the rest of the click freeze on jetson (stream `speed-click-2`, item A1b)

Branch `speed/click-2` (from `dev` `4ea084135`), worktree `orch-work`. Build directory `C:/kelvin-build/target-bench-app` (profile `perf`), scratch `C:/kelvin-build/tmp-bench-app`. The small cut is `C:/kelvin-build/tmp-bench-app/click/run.sh` (see `docs/progress/speed-click.md`).

`cargo check --workspace --all-targets` passed on `dev` `4ea084135` (the two merges `speed/scene-build` and `speed/click` together) before any edit: no repair was needed.

## The split of the slow click frames, before any change

Run `b1`: `dev` `4ea084135` with timers in `tools::board::point`, `guess` and `core::coverage`, `perf` app, RTX card, jetson, the 15 clicks of the bench, no other `cargo` or `rustc` process. Frames of the click windows: p50 7.47 ms, p95 11.21 ms, max 707 ms. Frames over 100 ms after the load: 480, 226, 122, 132, 355, 140, 707 ms.

| Pick (ms) | total | candidate loop (of it: first hulls) | `text_hits` | footprint boxes | `guess` (distances / coverage) | candidates in coverage |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 468 | 136 (158) | 30 | 12 | 290 (5 / 281) | 29 |
| 2 | 216 | 64 (62) | 3 | 0.4 | 148 (4 / 144) | 27 |
| 3 | 113 | 38 (37) | 3 | 0.4 | 72 (4 / 67) | 11 |
| 4 | 120 | 31 (44) | 11 | 9 | 70 (5 / 64) | 7 |
| 6 | 336 | 182 (178) | 3 | 23 | 128 (5 / 121) | 26 |
| 7 | 126 | 23 (36) | 9 | 28 | 66 (4 / 62) | 7 |
| 8 | 695 | 65 (104) | 18 | 52 | 560 (4 / 555) | 17 |

(The hull time is summed over the calls and includes calls of the later loops, so it can exceed the loop column.)

Inside the coverage ratio of one footprint (`PICKR` lines): the hull (cached) and the boolean intersection (1 to 3 ms) are cheap. The cost is the footprint's own cover: its pads and its texts inflated by the text margin, 22 to 97 ms for a small part, 273 ms for J1, 548 ms for J12. The covers of the other candidates (text outlines at margin 0) take 0 to 54 ms on their first use.

A probe over the whole board (`perf`, one thread, 1,125 footprints, 5,659 footprint texts, no outline font, margin 0.25 mm):

| Work | CPU time |
| --- | --- |
| all footprint hulls | 6,251 ms |
| all pads to polygons | 33 ms |
| all footprint texts: render and simplify (the margin-free part) | 6,776 ms |
| all footprint texts with the margin (render, simplify, inflate) | 15,914 ms |
| all text outlines at margin 0 (the cover of another candidate) | 6,938 ms |

So a text costs about 1.2 ms to render and simplify and about 1.6 ms to inflate. The inflate depends on the text margin, which follows the zoom (5 screen pixels); the rest does not.
