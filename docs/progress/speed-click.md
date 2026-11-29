# Progress: the click freeze on jetson (stream `speed-click`, item A1)

Branch `speed/click`, worktree `orch-work`. Build directory `C:/kelvin-build/target-bench-app` (profile `perf`), scratch `C:/kelvin-build/tmp-bench-app`.

## The small cut

`C:/kelvin-build/tmp-bench-app/click/run.sh <4070|UHD> <tag>` runs the `perf` app on the jetson copy of `cargo xtask bench-app` with the click script of `bench-app` (`click--selection-.json`: 15 clicks 0.7 s apart, 120 frames a second, 1440x900). It prints the frames over 100 ms and p50, p95 and max of the frames in the click windows (from 50 ms before a click to 600 ms after it). The windows are wider than those of `bench-app`, so the p95 of the cut is not the p95 of the scoreboard.

## The cause (measured with timers, before any change)

Timers on the release path of the select tool (`tools::select::primary`, `Phase::Up`), run of 2026-11-29 on the RTX card:

| Step | Time on the slow clicks |
| --- | --- |
| `editor.point` (the pick: `tools::board::point`) | 2.3 s to 31.1 s |
| `set_selection` (emphasis, `describe_selection` for the properties panel, net navigator) | under 25 ms (emphasis 0.1 to 4.6 ms, panel text 18 ms) |
| `select_footprints` with `build_hit_index` | under 0.5 ms |

The selection, the panel and the scene are not the cause. The pick is. Inside the pick (first slow click):

| Part of `tools::board::point` | Time |
| --- | --- |
| scene hit test (`Scene::hit_test`) | 0.8 ms |
| loop over the 540 handles under the cursor | 17.4 s: `hit_test_accurate` ran 497 times |
| `text_hits` (all texts of the board) | 12 to 44 ms on every click |
| footprint boxes loop | 5 to 108 ms |
| `guess` (`GuessSelectionCandidates`) | 2.3 s to 6.1 s |

1. `hit_test_accurate` builds the footprint's convex hull (`footprint_hull::bounding_hull`: every pad, hole, drawing and text to polygons, then the hull) on each call. The loop calls it once per handle of a footprint child under the cursor: 497 times on one click, about 35 ms each for the 699-pad module connector. KiCad caches the hull per footprint (`FOOTPRINT::GetBoundingHull`, `m_geometry_cache`, valid while the board's timestamp is unchanged).
2. `guess` calls `core::coverage` twice. Each call builds, for every candidate, the distance, the coverage area and the coverage ratio. The ratio of each footprint builds the hull of itself and of every other footprint in the collector, and the polygons of every text in the collector: 250 to 550 ms per footprint, 12 footprints. The area of a filled zone is a boolean union of its fills: 0.37 to 0.69 s. The first call needs only the distances.
3. `text_hits` lays out every text of the board (its box) on every click.

The slow frame is the frame of the release, because the select tool picks at `Phase::Up`. A click 0.7 s after a click on the same spot hits the same footprints; the freezes come from clicks that land on the module connector or on dense parts with many candidates.

## The cure

- `core::PickGeometry` (`crates/engine/src/core/pcb_select_point.rs`): per board, filled on first use: the hull of each footprint, the coverage area of each zone, the hit box of each text, and, per text margin (it follows the zoom), the coverage area of each text, the pads and own texts of each footprint, and the outline of each text. The app's `Pcb` owns one; it lives as long as `Pcb`, which the app builds again on every board change (`State::rebuild_board`), the same life as `footprint_boxes` and `picks`. The engine's own `board.select_point` query builds one per query.
- `tools::board::point`: the hull test runs once per footprint per pick; `text_hits` reads the cached hit boxes.
- `core::coverage` takes `with_area`: the first call of `guess` measures distances only. The second call measures each candidate on its own thread (`std::thread::scope`, all cores), results in the order of the candidates.

No result changes: every cached value is the value that the uncached code computed, for the same board.

## The small cut during the work (RTX card, jetson, frames of the click windows)

Other agents' builds and a `pcb_bench` ran during these runs (the CPU was at 100 % for t5 and t6): only the max column compares well.

| Run | Code | p50 | p95 | max | Slowest clicks |
| --- | --- | --- | --- | --- | --- |
| t2 | before (timers only) | 7.3 ms | 10.4 ms | 30,321 ms | 23.9 s, 30.3 s, 7.0 s, 5.9 s, 4.3 s |
| t4 | hull cache | 7.3 ms | 10.8 ms | 1,380 ms | 1.2 s, 1.0 s, 1.4 s |
| t6 | hull, zone, text caches, distance-only first pass, parallel coverage; 8 compiler processes | 8.0 ms | 11.4 ms | 789 ms | 0.54 s, 0.79 s, 0.31 s |

Split of the slowest pick in t6 (519 ms): the hull test loop 162 ms (the first hull of the 699-pad connector and of its neighbours), `text_hits` 33 ms (the first call builds the text boxes; later calls 3 to 14 ms), `guess` 299 ms (coverage of 29 candidates on 29 threads: the coverage ratios of 8 footprints, each a boolean intersection of new polygons).

## Proof of identical results

- Snapshots: `C:/kelvin-build/tmp-bench-app/click/snap.sh <tag>` runs the `perf` app on jetson with (a) one click on the module connector, which opens the disambiguation menu (J1, C404), and (b) the 15 clicks of the bench, which end with a selected segment and its properties panel. The baseline came from the unchanged code (the change stashed, a `perf` build of `0fd68a764`); `menu-before.png` and `menu-after.png` are byte-identical, `end-before.png` and `end-after.png` are byte-identical. Judged by eye: the menu shows "Footprint J1", "Footprint C404"; the end state shows "/Recovery USB/USBC2_ID Segment" on In7.Cu with its fields.
