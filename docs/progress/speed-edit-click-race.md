# Progress: the edit-click race (stream `speed-edit-click-race`, item A33)

Branch `speed/edit-click-race` (from `dev` `e19ec16fc`). Start 2026-11-30 20:20, time limit 4 hours. Build directory `C:/kelvin-build/target-speed-drag`, profile `perf`. Scratch and tools: `C:/kelvin-build/tmp-speed-drag/a33`.

## State: the edit-click fault is not found; a related renderer fault is fixed

The UHD `edit-click` fault is **not removed**. With the fix below, 1 of 60 UHD runs of the end program was still wrong: run 24, 3,091 pixels in the box (423, 266)–(506, 515), the same box as A26's bad picture (pads of the footprint of click 1, and the GND disc of click 4). The picture is kept in `C:/kelvin-build/tmp-speed-drag/a33/ec/end-uhd/24.png`, its log next to it, the crop beside the reference in `endbad-cmp.png`.

While looking for it, I found and fixed a fault of the same class in the renderer: a stale highlight from a lane that changes layers. It is real and has a deterministic GPU test, but it does not explain this picture.

## The renderer fault that is fixed

The board renderer draws highlighted items into lanes of a separate texture (`Renderer.lit`, one lane per highlighted layer, `assign_lit_slots` in `crates/render/src/renderer/in_place.rs`). The composite reads the lane of a layer to brighten it. When a layer loses all its highlighted items, its lane is freed, and the lane keeps that layer's old coverage. When another layer becomes highlighted later, it gets the freed lane (`fresh`). Only the in-place path (`draw_in_place`) cleared a fresh lane. A frame that continued a split draw, or returned early, gave the lane to the new layer without a clear. The new layer then showed the old layer's highlight as its own, in its own colour, in every part of the picture that the composite drew again. A later in-place draw cleared and redrew the lane only inside its damage regions, so the stale highlight stayed outside them.

A split draw happens when the estimated cost of the damage does not fit the part budget; both numbers come from measured GPU and UI times, so on the UHD 770 a split is more likely than on the RTX card.

## The fix (`62717441b`)

`crates/render/src/renderer/frame.rs`, `render_layers`: right after the lit target is made or kept, the fresh lanes are cleared (`clear_lanes` with masked clear pipelines), on every path of the frame. `crates/render/src/renderer/in_place.rs`: `draw_in_place` loses its `fresh` parameter and its own clear of the fresh lanes. 9 lines in, 6 out. No app code changes. It does not touch `crates/app/src/shell/pcb.rs` (A31's file) or the render crate's rebuild and in-place update of the scene (`scene.rs`, `pcb/rebuild.rs`).

The clear is one full-target pass per slice with a fresh lane, only in a frame where a layer becomes highlighted. Before the fix the same pass ran in the in-place path; now it runs before the path decision.

## The test

`headless::tests::a_highlight_lane_taken_by_another_layer_during_a_split_draw_keeps_no_old_highlight` (`crates/render/src/headless.rs`, GPU). Frame 0: a square on layer 1 is highlighted. Frame 1: it is not (the lane is freed, in place). Frame 2: a wide move forces a split draw (full-draw time pinned at 40 ms). Frame 3, while the split draw continues: a circle on layer 2 is highlighted, and layer 2 takes the freed lane. The test rests and compares with a whole draw of the final scene. Before the fix: 2,115 of 9,600 pixels differ (layer 2's square is lit at the old place of layer 1's square, judged by eye: `C:/kelvin-build/tmp-speed-drag/a33/unit/cmp.png`). After the fix: 0, mirror on and off.

First version of the test passed before the fix: the scene had the default `lod_scale`, which makes the damage margin the whole picture, so the frame after the split started a second split, and its whole lit draw hid the fault. With `lod_scale = 40` (as the other tests) the last frame draws in place and the fault shows.

## Methods tried (reproduction in the app)

| Method | Runs | Wrong pictures |
| --- | ---: | ---: |
| Start program (`dev` `e19ec16fc`), UHD, `edit-click` | 20 | 0 |
| Start plus A24's drop deferral again (revert of `6e5494bd1`, not committed), UHD | 15 | 0 |
| No fix, full-draw time pinned at 400 ms (every edit split), UHD / RTX | 4 / 3 | 0 / 0 (whole lit draws at each split start clear all lanes) |
| No fix, pinned at 20, 45, 60, 80, 120, 160, 250 ms, UHD, one run each | 7 | 0 |
| No fix, pinned at 30 ms, UHD | 4 | 1 (817 pixels, box (423, 266)–(506, 444): the same footprint as A26's picture) |
| No fix, pinned at 26, 28, 33, 36, 40 ms, UHD | 5 | 0 |
| No fix, pinned at 30 ms, part budget pinned at 12 ms, frame trace, UHD | 11 | 0; the trace shows click 1 freeing two lanes, and no later lane reuse in these runs |

The pinned time came from a temporary hook (`KPROBE_FULL_MS`, `KPROBE_BUDGET_MS`, `KTRACE`; patches `probe-nofix.diff`, `probe-trace-nofix.diff` in the scratch folder), never committed. The app-level fault depends on which layers each click lights at which frame, and that order is not fixed (see the cause). The GPU test above makes the order fixed and fails every time without the fix.

## End proof (end `62717441b` against start `e19ec16fc`)

| Check | Result |
| --- | --- |
| `cargo check --profile perf --workspace --all-targets` | passes |
| `cargo test --profile perf -p kelvin-render` | 83 passed, 0 failed (82 before, plus the new test) |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,527 passed, 26 ignored, 2 failed: the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, and my uncommitted forced-order test (see "Other hand-over points"). Without that test the suite is as at the start. |
| `xtask comments` (`perf` binary) | 0 forbidden in 0 files |
| UHD `edit-click` loop, end program | **1 of 60 wrong** (run 24, 3,091 pixels, the known box). Goal not met. |
| RTX `edit-click` loop, end program | 0 of 30 wrong |
| UHD `edit-click` loop, start program | 0 of 20 wrong |
| `snaps.py`, RTX, start against end | 8 of 8 pictures with 0 different pixels |
| `snaps.py`, UHD, start against end | 7 of 8 with 0; `drag` 52 pixels. Noise of the mid-drag frame: two runs of the same program differ by 84 (start) and 75 (end) pixels in `drag`; a second start/end pair differs by 43. |
| Action script end picture (`actions.py`, both adapters) | 0 different pixels on both |
| `px.sh` (5 pictures of `pcb_snap`, both adapters) | 10 of 10 with 0 different pixels, maximum channel delta 0 |
| Action frame times | **not measured validly**: 12 compiler processes of other agents ran; the same action of the same program varied 2 to 10 times between runs. By construction the fix adds no work on a frame that the start program did not do: the clear pass ran before in the in-place path, and now runs in the frame that gives a lane to a new layer, which is rare (a layer becomes highlighted). |
| Files that Kelvin writes | not touched by the change (render crate only, drawing of highlighted lanes) |

## Other hand-over points (item 5)

- A pick decided on an older board: `board::finish_later` refuses a decision whose geometry is not the shown `Pcb`'s (`holds(geometry)`), and the pick runs again. Safe by design; no new test.
- The pick geometry carried over while the first fill still runs: `PickGeometry::carried` takes a copy (`copy()`) when the old `Arc` is shared, so the old fill thread fills only the old copy. Safe; no new test.
- A second edit while a rebuild runs: `prepare_board_rebuild_beside` joins the running rebuild first (`finish_board_rebuild`), so the order is fixed. Covered by the existing `a_board_rebuilt_on_a_thread_after_an_edit_draws_the_scene_of_a_rebuild_on_the_frame` and A24's test of fast repeated input.
- **A selection and a net highlight made while the rebuild runs (open lead).** A forced-order test (`select-during-rebuild-test.patch` in the scratch folder, not committed) applies `item.move` to the largest footprint of pic_programmer in a state with a waker (thread rebuild) and in one without (rebuild on the frame), then, while the thread result waits, selects another footprint and highlights one of its nets in both, settles both and compares `Scene::digest_drawn`. It fails: of 47 digest entries only entry 39 differs (one scene layer's primitives, free lists or style). The emphasis entry is equal. Not yet known: which layer 39 is (a ratsnest or coloured ratsnest layer is the first guess: `install_board` draws the ratsnest again for the lit net, while the frame rebuild draws it once after `take_connected`), and whether the difference is visible or only allocation history. Next step: print the layer's style and `slot_contents` for both states; if only the free lists differ, compare visible slot contents instead of the digest; if contents differ, it is a candidate for the UHD picture.

## What remains

1. The UHD `edit-click` fault (1 of 60 with the fix). The lead above first. The bad picture and its log are kept (`ec/end-uhd/24.*`). Reproduction rate is about 1 in 20 to 60 runs on a loaded machine; the forced-split probe (`KPROBE_FULL_MS=30`) gave 1 of 4 once and 0 of 15 later.
2. A valid measurement of action frames on a quiet machine (start and end programs are kept in `bin-start/` and `bin-end/` of the scratch folder).

## Tools (`C:/kelvin-build/tmp-speed-drag/a33`)

`b.sh`, `blong.sh` (cargo guards), `ec.py <adapter> <app> <n> <tag> [ref]` (the `edit-click` loop; keeps only wrong pictures), `snaps.py`, `actions.py`, `px.sh`, the probe patches, the programs in `bin-*`.
