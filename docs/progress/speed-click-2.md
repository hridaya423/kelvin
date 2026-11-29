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

## The cure

1. **Fill after each board load** (`PickGeometry::fill`, `shell::pcb::spawn_pick_fill`). `Pcb::new` keeps a copy of the board (`Arc<Board>`, the snapshot) and starts a thread that fills, on half the cores, the hull of every footprint, the hit box of every text, the rendered and simplified shape of every text (inside and outside error), the outline of every text at margin 0 (the cover of another candidate), and the coverage area of every zone. The text caches are keyed by `ItemId`, not by address, so a copy of the board fills them. A click before the fill ends computes what it needs, as before. The fill stops when its `Pcb` is dropped.
2. **The margin-free part of a text polygon is cached.** `text_to_poly_set` is split into `simplified_rendered_text` (render and simplify) and `rendered_text_to_poly_set` (knockout hull or inflate); the composition is the old function. The own cover of a footprint (pads, then its texts inflated by the text margin) takes the cached shapes and inflates its texts in parallel, appended in the old order. The text area of a text candidate takes the cached inside shape.
3. **Ratios only where they decide.** In the app's `guess`, the coverage ratio decides only whether a footprint that the area rule rejected comes back (ratio over 0.70). `coverage` now returns the distance and the area; `coverage_ratios` measures only the rejected footprints, on all cores, results in candidate order. The engine query `board.select_point` keeps its ratio of every footprint, because there an unported footprint (a text box) changes the result to the untested list. The hull of another candidate is borrowed, not cloned.
4. **The pick waits off the frame** (`tools::select::pick`, `take_pick`, `board::warm_later`, `PickGeometry::cold` and `warm`). At the release, the select tool lists what the pick can touch: the footprints whose box with texts contains the point, their visible fields and texts, the texts whose hit box contains the point, and the zones and board texts under the cursor. If any value of them is not cached at the text margin of this zoom, a thread computes them from the board snapshot (all cores), and the click is pending; the frame returns at once. When the thread ends, the same pick runs on the frame with every value cached, so the selection is the one of the synchronous pick. A newer press or Escape (`Select::cancel`) drops a pending pick. After 100 ms the canvas shows the new `Cursor::Progress` (vendored rune: winit `Progress`, Wayland `Progress`). In headless runs the pick waits for the thread 0.5 s (simulated) after the release, as the checks do (`HEADLESS_WAIT`), so a script stays deterministic; in a window it never blocks. Tests (`cfg!(test)`) pick synchronously, as before.
5. **`single_footprint_of`** (the footprint that owns the selection) scanned every part of every footprint twice per click when something was selected: 14 to 22 ms. It now reads a map built once per `Pcb` with the same first-match rule. The distance pass of `guess` runs on all cores.

Item 5 of the brief (keep the cache across board edits): not done. The change notice (`Diff`: document, item uuid, kind) names the changed items, but `State::refresh(board_changed: bool)` drops it and `rebuild_board` builds `Pcb` again from the whole board. A cache that outlives `Pcb` must also see changes that name no item and still change a hull or a text shape: text variables of the title block and the project, `max_error` and the other design settings, layer setup. The board scene is rebuilt in full on each change too. With the fill after each rebuild and the warm-up path, an edit costs the cache time off the frame, not frame time. The right place is the incremental board rebuild, when one exists.

## The small cut during the work (RTX card, jetson, frames of the click windows)

Other agents' builds ran during every run: the `cargo`/`rustc` process count at the start is given. Compare the max column and the slow clicks; p50 and p95 follow the load.

| Run | Code | Compilers | p50 | p95 | max | Frames over 100 ms after the load |
| --- | --- | --- | --- | --- | --- | --- |
| b1 | `dev` (timers only) | 0 | 7.47 ms | 11.21 ms | 707 ms | 480, 226, 122, 132, 355, 140, 707 |
| c1 | fill, cached text shapes, lazy ratios | 2 | 7.35 ms | 10.38 ms | 538 ms | 307, 117, 112, 538 |
| d1 | plus the warm-up off the frame | 15 | 8.08 ms | 12.01 ms | 247 ms | 247 (headless wait, first click, fill still running) |
| d2 | d1 with timers | 7 | 6.98 ms | 10.91 ms | 120 ms | 120 (the same) |
| e1 | plus the owner map, parallel distances | 8 | 9.53 ms | 17.52 ms | 265 ms | 265, 167, 142 (headless waits) |

Split of the frame of the pick when it runs again after the warm-up (d2): total 15 to 48 ms; candidate loop 1 to 3 ms, `text_hits` 2.5 to 4.5 ms, footprint boxes 0.3 to 22 ms (`single_footprint_of`, cured in e1), `guess` 11 to 20 ms (distances 2 to 5 ms, areas 3 to 15 ms, ratios 3 to 8 ms). The first click, made while the fill still ran: 105 ms (ratios 74 ms).

The frames over 100 ms in d1, d2 and e1 are headless waits: the warm-up thread had not finished 0.5 s after the release because the fill and up to 15 compiler processes shared the cores. In a window the frame does not wait.

## Results: the whole `cargo xtask bench-app` (2026-11-29 20:00 to 20:18, `speed/click-2` `804f61011`, 15 `cargo`/`rustc` processes of other agents at the start)

Before: the run of `docs/progress/speed-click.md` (A1 alone, 1 process at the start).

| Row (jetson) | Adapter | Before p50 / p95 / max | After p50 / p95 / max |
| --- | --- | --- | --- |
| click (selection) frame CPU | RTX 4070 Ti | 7.9 / 14.6 / 780.9 ms | 8.9 / 18.5 / 46.6 ms |
| click (selection) frame CPU | UHD 770 | 11.2 / 18.3 / 862.0 ms | 12.4 / 22.5 / 38.6 ms |
| pan frame CPU (load reference, untouched) | RTX 4070 Ti | 10.4 / 13.8 / 25.5 ms | 10.9 / 14.3 / 22.6 ms |
| pan frame CPU (load reference, untouched) | UHD 770 | 11.7 / 14.5 / 23.9 ms | 14.0 / 19.2 / 46.5 ms |
| memory at rest (working set) | RTX 4070 Ti | 1,173 MB | 1,661 MB |
| memory at rest (working set) | UHD 770 | 2,114 MB | 2,492 MB |

The max of a click frame fell by a factor of 17 (RTX) and 22 (UHD 770). The p50 and p95 rose with the load, as the pan row did. Memory at rest on jetson rose by 380 to 490 MB: the board snapshot that the fill and the warm-up threads read, and the filled caches (5,659 text shapes in two error modes, 5,659 text outlines, 1,125 hulls). If that cost is too high, the snapshot can go once the engine keeps its board behind an `Arc`, and the inside-error text shapes can go (they serve only the area of a text candidate).

## Proof of identical results

- The recorded replay `clicks_on_fixed_points_choose_the_recorded_candidates_in_the_recorded_order` (`crates/app/src/shell/tools/board_pick_tests.rs`, list `board_pick_record.txt`, recorded with the code of `dev` `4ea084135` before any change): 106 clicks on `pic_programmer` at two zooms; per click the app's kept and more candidates in order, the engine query's ids, and for every footprint and visible field under the point the distance, the area bits and the ratio bits. Equal after the change.
- Snapshots of `C:/kelvin-build/tmp-bench-app/click/snap.sh e1`: `menu-e1.png` equals `menu-before.png` byte for byte, `end-e1.png` equals `end-before.png` byte for byte. Judged by eye: the menu offers Footprint J1 and Footprint C404; the end state shows the segment /Recovery USB/USBC2_ID on In7.Cu with its properties.
- Tests: `cargo test -p kelvin-app --bin kelvin-app -- tools::board tools::select board_pick click autostart select_actions` 126 passed, 2 ignored; `cargo te -- pcb_select_point knockout text_polygons footprint_hull` 9 passed; `cargo te -- text plot drc` 392 passed (the `text_to_poly_set` split reaches plotting and DRC). `cargo check --workspace --all-targets` passes. `cargo xtask comments`: 0 forbidden.
- Not run: the oracle gates on the whole corpus. The split of `text_to_poly_set` keeps the same operations in the same order; the pick code writes no file.

## What is still over the bar, and why

- The frame that runs the pick again after the warm-up costs 15 to 48 ms on a loaded machine (`guess` 11 to 20 ms: the distance, area and ratio passes with cached geometry, each starting its threads; `text_hits` 2.5 to 4.5 ms). Under 8.33 ms needs the pick itself off the frame. The pick reads `State` (scene, layers, selection, filter), so that needs a snapshot of those inputs, or results of `coverage` and `coverage_ratios` memoized by their exact inputs and computed with the warm-up (the area and ratio passes need only the board; the distance pass needs the connectivity for flashed layers).
- In headless runs a frame waits when the warm-up has not ended 0.5 s after the release (seen with the fill still running and 15 compiler processes). In a window no frame waits.
- Item 5 (keep the cache across edits): see "The cure".
