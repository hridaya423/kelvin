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
