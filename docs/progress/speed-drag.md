# Progress: the drag of one footprint (stream `speed-drag`, item A11)

Branch `speed/drag`, worktree `t3-9c551615-a4e1edc0daa4600d`. Build directory `C:/kelvin-build/target-speed-ui`, scratch `C:/kelvin-build/tmp-speed-ui`. Profile `perf`.

## The loop

`C:/kelvin-build/tmp-speed-ui/tools/loop.py drag 40 <4070|UHD> <tag>` (the loop of `speed-ui-pass`): 40 pointer moves on a circle, one a frame, over a drag of U21 on a copy of `jetson-agx-thor-baseboard` (`--scene bench-drag`). The split comes from temporary timers (`C:/kelvin-build/tmp-speed-ui/drag-probes.patch`, never committed): each prints `kprobe <name> <ms>` to the log, and `tools/kprobe.py <log>` gives p50, p95 and max of each.

## The split before any change (`dev` `dffdc6cc1`, RTX 4070 Ti, 9 compiler processes of other agents)

Frame CPU of the 41 drag frames: p50 293 ms, p95 391 ms, max 470 ms (UHD 770: 312 / 480 / 734 ms).

| Part of a drag frame (p50, ms) | ms |
| --- | --- |
| move tool input handler (`edit::moved`) | 263 |
| of it: live courtyard check (`pcb.courtyard_conflicts`) | 157 |
| of that: clone of the board | 76 |
| of that: settings, net classes, expression board, component classes | 7 |
| of that: DRC rules engine | 6 |
| of that: the check itself (`interactive_courtyard_conflicts`), most of it the bounding box with text of all 1,500 footprints on each call | 41 |
| of it: snap (`grid::best_snap_on`), of which the engine query `board.snap` | 96 (94) |
| of that: the list of all view items and the uuid map, built on each call | 47 |
| of that: the bounding box of every item on the active layer, on each call | 44 |
| of it: the rest (`grid::selection_grid`: one `find_by_uuid` a frame; scene translate; ratsnest 0.7) | about 10 |
| view: snap guides and construction lines (`grid::guides`: `find_by_uuid` for each construction item) | 20 |

UI pass on the UHD 770 (`ui+composite` p50): drag 13.6 ms, click 9.5 ms.

## What changed

1. **The live courtyard check keeps its session over the moves** (`core/pcb_courtyard_conflicts.rs`). Built once per engine revision and rules file stamp, as KiCad's `Init` does at the start of a move: one clone of the board, the design and net settings, the expression board with its component classes (kept as `ExprState` between calls), the worst courtyard clearance of the rules engine (the only value of the rules engine that the check reads), and the bounding box of every footprint. Each call puts back the footprints of the previous call, moves the footprints of this call, rebuilds their courtyards, pad shapes and boxes (`ExprBoard::footprint_changed`), and runs the check. `pcb/drc/interactive_courtyard_clearance.rs` is split: `courtyard_conflicts_of` takes the worst clearance and the footprint boxes; `interactive_courtyard_conflicts` (DRC's move check in `core/checks.rs`) computes both and calls it, as before. No spatial index: the scan of 1,500 stored boxes costs far under 1 ms.
2. **`board.snap` keeps an index per engine revision** (`core/pcb_snap.rs`, `SnapIndex`): a compact key for each item in KiCad's order, the uuid map, the layer set and the bounding box of each item, and an R-tree of the boxes. One call reads only the items in the R-tree near the cursor (sorted back into item order, then tested with the same `intersects` as before) and the items without a box. The footprint editor's `snap_board` builds the index on each call.
3. **A uuid map of the board per engine revision** (`Engine::board_item`), used by the app instead of `find_by_uuid` (a walk over every item of the board) in `grid::selection_grid` (each move event) and `construction::draw` / `propose_clone` (each view build with snap guides). The footprint editor keeps `find_by_uuid`.
4. **Both are built at the start of a move** (`edit::begin`: `courtyard::init` and `Engine::prepare_board_lookups`), so the first drag frame does not pay for them.
5. `core/revision_cache.rs`: the cache of a value per engine revision that items 2 and 3 share.

## The split after the change (RTX 4070 Ti, 5 compiler processes)

Frame CPU of the 41 drag frames: p50 13.6 ms, p95 20.4 ms, max 22.2 ms (UHD 770, 10 compiler processes: 13.8 / 21.5 / 61.0 ms).

| Part of a drag frame (p50, ms) | before | after |
| --- | --- | --- |
| move tool input handler | 263 | 6.4 |
| live courtyard check | 157 | 0.9 |
| snap, of which `board.snap` | 96 (94) | 2.0 (0.8) |
| snap index build (once per revision, at the start of the move) | | 135 |
| snap guides and construction lines in the view | 20 | 0.007 |
| dynamic ratsnest | 0.7 | 0.7 |

UI pass on the UHD 770 (`ui+composite` p50): drag 13.6 to 7.7 ms, click 9.5 to 7.1 ms. Item 6 (a) of the brief, the format of the composed board texture, is already on `dev`: `render_layers` compares the target format and its linear flag since `b9cb30b0b` ("Reuse the composed board on a pan by whole pixels", merged after the run of `speed-ui-pass`). `crates/render` is not changed on this branch.

## What is left of a drag frame (Rune's profiler build, RTX 4070 Ti, 41 frames)

Frame CPU p50 13.2 ms: update 10.8 ms (move tool 6.4 ms, the commit of the view 2.4 ms with the view build 1.5 ms, the rest of the poll about 2 ms), encode and submit of the board 3.3 ms (the moving footprint changes the scene on each frame), paint 1.1 ms, apply 0.4 ms. In the move tool: `Scene::translate` of the handles of U21 2.2 ms (p95 4.3 ms), snap 1.9 ms (the scene query of `board_anchors` 0.4 ms, p95 4.0 ms; `board.snap` 0.7 ms), courtyard check 0.9 ms, dynamic ratsnest 0.9 ms.

The p95 spikes of the scene query and of the translate: `Scene::translate` adds the new boxes of each handle to the hit index (`crates/render/src/hit.rs`, `HitIndex::add`) and never removes the old ones; after `max(built, 1024)` additions the index is dropped and the next query rebuilds it for the whole scene.

## `cargo xtask bench-app` (2026-11-29 22:47, branch head without the timers, 6 compiler processes at the start)

Table: `C:/kelvin-build/tmp-speed-ui/scoreboard-app-drag.md` (`docs/speed/scoreboard-app.md` is not changed on this branch). Load reference, a row that this branch does not change: pan on jetson, frame CPU p50 / p95 7.1 / 9.8 ms on the RTX card (the run of `speed-ui-pass`: 5.5 / 8.6 ms; the committed scoreboard: 10.9 / 14.3 ms).

| Drag of one footprint, jetson, frame CPU p50 / p95 / max ms | before (run of `speed-ui-pass`, U21) | after |
| --- | --- | --- |
| RTX 4070 Ti | 320.4 / 457.3 / 630.2 | 11.8 / 18.9 / 107.7 |
| UHD 770 | 358.1 / 587.5 / 957.0 | 13.8 / 22.4 / 130.1 |

UI pass on the UHD 770 (`ui+composite` p50 over the whole run): click 8.7 ms (13.35 in the run of `speed-ui-pass`), drag 7.5 ms (15.9).

## Proof of identical results

- `core::pcb_courtyard_conflicts_tests::a_drag_of_three_footprints_gives_the_conflicts_and_snaps_of_a_fresh_board_on_each_frame`: on jetson and on `openair-max`, the three footprints with the most pads each move over 32 offsets (a spiral out to 12.4 mm). For each offset, the conflicts of the cached query (with and without `highlight_moved`) equal those of the old path (a test copy of the old query: a moved board clone, fresh settings, a DRC rules engine, `interactive_courtyard_conflicts`), in order and with the outlines; and `board.snap` through the cached index equals `snap_board` with an index built for that call (grid on and off, pads and tracks magnetic). 192 frames; some of them have conflicts. Passes.
- The tests of the touched code, `perf` profile: engine (filters courtyard, snap, move, construction, grid, crosshair, pick) 228 passed; app 203 passed, 1 ignored (bin) and 2 passed (lib).
- `tools/snaps.py`: jetson at 1440x900 on the RTX card with the program before (`dev` with only the timers) and after: the board open, a selection, a menu, and a drag in progress (30 pointer moves, U21 with its conflict shade). 0 different pixels in each of the 4 pairs. Files: `C:/kelvin-build/tmp-speed-ui/snaps/drag-before/*.png`, `.../drag-after/*.png`.

## Still over the bar, and why

- **Drag frame CPU 11.8 ms (RTX) and 13.8 ms (UHD 770) at p50**, bar 8.33 ms on the RTX card. What is left is spread: `Scene::translate` with the hit index (2.2 ms, and the rebuilds of the index in the p95), the encode of the changed board scene (3.3 ms, `crates/render`), the view commit and paint (3.5 ms; Rune's `memo` for the static panels, item 6 (b), was not started), snap, courtyard check and ratsnest (3.7 ms together).
- **The start of a move** builds the courtyard session, the snap index and the uuid map once per engine revision (from the timers: the board clone 76 ms, the snap index 135 ms in its first form, the footprint boxes about 40 ms). It is one frame at the press, not a drag frame; it was the cost of every drag frame before.
- **The max of the drag run** (108 ms RTX, 130 ms UHD 770) is not explained; the drag runs of the loop had a max of 22 ms (RTX) and 61 ms (UHD 770).
- The canvas GPU time of the drag on the UHD 770 (scene p50 36.7 ms) is the board re-render of the moving footprint: `crates/render`, item of `speed/uhd-gpu-3`.
- **Memory:** the courtyard session keeps one clone of the board from the first move until the next move after an edit (before, each call made and dropped one). Not measured; the memory-at-rest rows of `bench-app` do not move a footprint.
- Not started: Rune's `memo` for the static panels (item 6 (b)); the hit index of `Scene::translate` (`crates/render/src/scene.rs`, `hit.rs`).
