# Progress: drag frames, scene update after an edit (stream `speed-render-edit`, item A14)

Branch `speed/render-edit` (from `dev` `d84a3e2ea`), worktree `t3-73a526c8-f2a0d35b4c687cf0`. Build directory `C:/kelvin-build/target-speed-gpu` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-gpu`. Scope: `crates/render`, and the calls of the move tool and the canvas host into it.

## Tools

- `C:/kelvin-build/tmp-speed-gpu/bin-start/`: `pcb_bench`, `pcb_snap` and `kelvin-app` of the start commit `d84a3e2ea` (the "before" programs). `bin-new/kelvin-app.exe`: the app of the branch head `972d35068`.
- `C:/kelvin-build/tmp-speed-gpu/mv.sh [A=RTX|UHD] [BIN=...] <pcb_bench options>`: `pcb_bench` on jetson, 40 frames.
- `C:/kelvin-build/tmp-speed-gpu/px.sh UHD|RTX <name>` with `E=` (branch options) and `D=` (start options, drawn with `--last`): 5 views, counts different pixels.
- `tools/loop.py drag 120 <4070|UHD> <tag>` (copy of `speed-ui`'s): app drag of U21, frame CPU. With temporary timers (never committed) the log has `kprobe` lines; `tools/kp2.py <log>` prints p50/p95/max of the translate, `Renderer::sync`, `render_layers` and the scene GPU readings of the drag frames.
- `tools/edit_loop.py`: app, jetson, two drags and drops of U21; prints the drop frames (the frame that holds the commit and the scene build).
- `tools/snaps.py` (copy of `speed-ui`'s, output in `tmp-speed-gpu/snaps`); `tools/snaps_rest.py` (the three still cases with one pointer move at 2 s, so the picture is finished); `tools/snaps_drag.py` (the drag case only).

## 1. Drag frames (done, `cb01823dd`)

Measured first (app, jetson, U21 = 11,960 handles, timers): `Scene::translate` of the handles 2.00 ms p50, `Renderer::sync` 0.63 ms, `render_layers` 1.00 ms: 3.6 ms of render CPU in each drag frame.

What changed: `Scene::translate_all(handles, by)` keeps the moved set and one offset. The moved handles carry a bit (`0x80`) in their emphasis byte; the coverage shader adds the offset (a 16-byte uniform, binding 4 of the shared group) to their points in the vertex and cull stages (`placed`, `placed_tri`). A drag frame writes the 16 bytes and one damage box per layer of the set (the union of the old and new boxes, the region that the old per-shape damage merged to), and nothing else. Hit tests, queries and bounds of the moved handles use the offset, with the same cell rule as the hit index (`HitIndex::admits`); the hit index is not touched during a drag. The geometry is written once (`Scene::settle`) when another edit needs it (`translate`, `replace`, `remove`, a new moving set). A set with an image or a repeated handle uses the old per-handle path. `Renderer::sync` skips layers with nothing dirty.

Numbers (app, `loop.py drag 120`, back to back, 2 to 8 `cargo`/`rustc` of other agents on the machine):

| Drag frame, p50 / p95 ms | RTX before | RTX after | UHD 770 before | UHD 770 after |
| --- | --- | --- | --- | --- |
| translate | 2.00 / 2.14 | 0.01 / 0.01 | 2.12 / 9.05 | 0.01 / 0.02 |
| `Renderer::sync` | 0.63 / 0.77 | 0.15 / 0.20 | 0.65 / 1.56 | 0.18 / 0.28 |
| `render_layers` | 1.00 / 1.14 | 0.59 / 0.78 | 1.05 / 4.75 | 0.66 / 1.46 |
| frame CPU (whole app frame) | 11.64 / 18.03 | 10.25 / 17.37 | 13.45 / 49.79 | 12.09 / 19.63 |

`pcb_bench --move 62,86,71.5,92` (5,732 shapes): CPU of edit, sync and encode 0.27 to 0.45 ms p50 after; GPU UHD 770 5.2 to 6.7 ms before, 5.1 to 5.7 ms after (RTX GPU readings vary from 0.6 to 6 ms between runs of the same program on this machine: clock states, not the change).

Proof: new test `a_drag_drawn_with_the_moving_offset_equals_the_shapes_moved_one_by_one_in_picture_hits_and_queries` (plain and mirrored, a set of more and of fewer than 32 shapes: pixels in place against the shapes moved one by one, then 1,200 hit tests, 3 queries and the bounds, before and after `settle`); it fails when the shader does not move the triangles (checked).

## 2. RTX drag: draw in place only when a whole draw is over the budget (not built: a whole draw costs more)

Experiment: a temporary switch (`KELVIN_WHOLE_EDIT`, never committed) made every drag frame a whole draw. `loop.py drag 120`, back to back, 4 `cargo`/`rustc` of other agents on the machine:

| Drag frame, p50 | in place: frame CPU / scene GPU | whole draw: frame CPU / scene GPU |
| --- | --- | --- |
| RTX, run 1 | 12.09 / 0.49 ms | 11.69 / 8.33 ms |
| RTX, run 2 | 11.41 / 3.17 ms | 12.93 / 12.62 ms |
| UHD 770, run 1 | 12.91 / 2.80 ms | 11.37 / 5.29 ms |
| UHD 770, run 2 | 11.61 / 2.72 ms | 11.91 / 4.58 ms |

A whole draw of the jetson board costs 3 to 25 times the GPU time of the in-place draw on the RTX card, and the frame CPU does not change beyond the noise. The whole draw never costs less here, so the rule stays: an edit is drawn in place.

## 3. Scene update after an edit of items (done, `e90714e43`, `cfa586f8d`)

`BoardScene::rebuild(old, board, inputs, view, zoom, changed_uuids)` (`crates/render/src/pcb/rebuild.rs`) returns the scene that `BoardScene::build` would return, and builds it from the old scene: the shapes of each unchanged item are copied from the old scene's pools (layer key, level of detail, tint, image, encoded primitives and triangles), only the changed items are painted, and then the same `commit_all` and `restyle` as a whole build run. So the slot order, the pools, the layers and the digest are those of a whole build by construction, also when an edit changes the number of shapes of an item. The old scene is dropped on a thread of its own.

Which items are painted again:

- each changed uuid: a track, drawing, zone or point; or a footprint, or any pad, drawing, zone or point of a footprint (then the footprint and all its children);
- the board outline (it depends on every Edge.Cuts shape);
- every item that was painted again after the build (`update_item`, `repaint_where`: connectivity, selection, net colours);
- when the zoom differs from the build's, every item with a shape whose level-of-detail threshold lies between the two view scales (the only place where the paint depends on the zoom).

It falls back to a whole build when the inputs are not the plain ones, when a painting field of the view differs (display, visibility, active layer, high contrast, flip, net colours, selected footprints, forced transparency; colours and opacities are applied by `restyle` and do not count), when the top-level uuid list or the item list differs (a structural change), or when a uuid is unknown.

App: `Pcb::carry` (already used for `BoardChange::Items`) also takes the old builder and the canvas scene; `Pcb::rebuilt` calls `BoardScene::rebuild` with them. Every other path is the whole build.

Numbers:

- `pcb_bench --rebuild U21,1.27,-0.635` (jetson, 6 `cargo`/`rustc` beside it): digest equal to a whole build; whole build 527 to 743 ms, rebuild 289 to 410 ms.
- App, `edit_loop.py`, two drags and drops of U21, the rebuild against the whole build by a temporary switch (`KELVIN_WHOLE_REBUILD`, never committed), back to back, 3 `cargo`/`rustc` beside it. The second drop repaints 5,825 of 376,598 items.

| Drop | RTX whole → rebuild | UHD 770 whole → rebuild |
| --- | --- | --- |
| first drop, frame | 1,669 → 1,230 ms | 1,881 → 1,401 ms |
| second drop, frame | 1,819 → 1,248 ms | 2,055 → 1,539 ms |
| `Pcb::rebuilt` (first / second) | 993 / 1,163 → 600 / 632 ms | 1,139 / 1,340 → 681 / 871 ms |

Proof: unit test `a_scene_rebuilt_from_the_old_one_after_an_edit_of_items_equals_a_whole_build` (the preview board, plain and flipped: a moved footprint and a moved track, named by uuid and by pad uuid; rebuilt at 5 other zooms from 1/1000 to 200 times; built with other colours and opacities; a selection painted after the build; an unknown uuid; a change left out of the list must differ). The snapshot cases `dropped` and `edit-click` (a drop, then six clicks) give 0 different pixels against the start program on both adapters (below).

## 4. A resize that grows the textures (measured, not changed)

`pcb_bench --resize` only shrank the window. New option `--grow` (with `--resize N`): the window grows by 6 × 4 px each frame from `--size`. `mv.sh --size 1440x900 --resize 20 --grow --split --trace`, jetson, 6 `cargo`/`rustc` beside it, two runs per adapter:

- UHD 770: the growth frames are previews (GPU 0.44 to 0.59 ms). At the rest, the exact draw is split over 4 frames: 12.46, 10.96, 10.11, 15.01 ms (sum 48.5 ms). Every frame is under 16.7 ms. The 32 ms of the brief did not appear in `pcb_bench`; the app has no scripted resize event, so the app case was not measured.
- RTX 4070 Ti: every growth frame is an exact draw of the whole picture: 8.5 to 13.4 ms GPU, over the 8.33 ms budget. The split rule sees parts = 1 (the measured whole draw fits the budget), so it does not defer to a preview. A shrinking resize gives the same frames in the start program and in the branch, alternated: start 9.4 and 9.8 ms p50 (max 11.3, 12.1), branch 7.5 and 8.2 ms p50 (max 10.9, 10.4); in some runs the frames drop to 2 to 3 ms inside the same gesture. The same whole draw costs 2.3 ms at other times (item 5). So the cause on the RTX card is the GPU clock state during a resize: each resize frame is a whole draw, and its cost changes four times with the clock. Not changed in this slice: a preview for every resize frame on a discrete card changes the split rule, and the pixel proof of that change did not fit in the time left.

## 5. First picture on the RTX card (done, `9ae6c6ede`)

The estimate of a first whole draw (`full_ms` before any frame was timed) is chosen by adapter: `wgpu::DeviceType::DiscreteGpu` uses 4.2e-7 ms per unit (measured on the RTX 4070 Ti); the other adapters keep the old estimate. `pcb_bench --pan 0 --split --trace`, jetson, RTX: before, the first picture took two frames (`1.15p 1.49`: a part, then the rest); after, one whole frame (`2.33 0.42`), under the 8.33 ms budget. In the app snapshots on the RTX card, the first frame of the start program shows an empty canvas (the first part), and the first frame of the branch shows the finished board, equal to the start program's picture at rest (0 different pixels in `board`, `selection` and `menu`).

## 6. Test gap: the lane clear of a newly given highlight slot (done, `6170c99a7`, `972d35068`)

Why no test failed: the tests that compare an in-place draw with a whole draw (`edited_against_whole`) drew at level of detail 1. The damage margin is `4 + CROSS_ARM × point_px + 1.5` px. At that level `point_px` is 25.7, so the margin is 130 px, capped at the picture size, and every in-place region was the whole 120 × 80 picture. The region pass clears the lanes of each changed lit layer inside its region, so it cleared the whole stale lane, and the separate lane clear never mattered. In the app the level of detail follows the zoom and the regions are small.

Fix: `edited_against_whole` draws at level of detail 40 (margin about 9 px), so its regions are local in all three tests that use it. With the `clear_lanes` call removed, `a_layer_that_gains_or_loses_its_highlight_is_drawn_in_place_equal_to_a_whole_draw` now fails with 34 different pixels (checked). With the call, the 15 headless tests pass.

## Proof (branch head `972d35068` against the start commit `d84a3e2ea`)

- `pcb_bench --digest` (`--builds 2`) of the start and the branch program on the six bench boards (`pic_programmer`, `complex_hierarchy`, `video`, `kit-dev-coldfire-xilinx_5213`, `jetson-agx-thor-baseboard`, `vme-wren`), with `WGPU_ADAPTER_NAME=UHD` and `RTX`: 12 of 12 equal (`tmp-speed-gpu/proof/`).
- `px.sh`, the 5 views of A3e (jetson whole board, one footprint, one pad, the mirrored board, `pic_programmer`), 1440 × 900, branch against the start program, on both adapters: 0 different pixels in each of 60 pictures. Cases: plain; `--select fp --move 0.1,0.05` (the drag in progress); `--select fp --dim`; first selection in parts at rest; deselection in parts at rest; first picture in parts at rest.
- `snaps.py` (app, jetson), start app against the branch app:
  - RTX 4070 Ti: `drag`, `dropped`, `edit-click`, `click-menu` and `click-end` give 0 different pixels. `board`, `selection` and `menu` differ by 426,400, 817,946 and 293,168 pixels: the start program's first frame is the empty first part of a split draw, and the branch draws the first picture whole (item 5). With one pointer move at 2 s (`snaps_rest.py`), all three give 0 different pixels, and the branch's first frame equals the start program's picture at rest (0 pixels in all three).
  - UHD 770: `board`, `selection`, `menu`, `dropped`, `edit-click`, `click-menu` and `click-end` give 0 different pixels. `drag` gives 4,076. The UHD drag snapshot is not repeatable: two runs of the same program also differ (start against start: 137, 3,985, 4,122; branch against branch: 1,650, 1,781, 4,080). The frame that the snapshot catches during a slow UHD drag depends on timing: the pad labels of the moved footprint are drawn in some runs and not in others. The drag in progress is proved by `px.sh --move` above and by the unit test of item 1.
- `cargo test --profile perf -p kelvin-render`: 77 passed, 0 failed.
- `cargo check --profile perf --workspace --all-targets`: passes (exit 0); no warning in a file of this branch.

## Before → after

| Item | RTX 4070 Ti before → after | UHD 770 before → after |
| --- | --- | --- |
| 1. drag frame, render CPU (translate + sync + `render_layers`, p50) | 3.63 → 0.75 ms | 3.82 → 0.85 ms |
| 1. drag frame, whole app frame CPU (p50) | 11.64 → 10.25 ms | 13.45 → 12.09 ms |
| 2. whole draw for a drag | not built: 8.3 to 12.6 ms GPU whole against 0.5 to 3.2 ms in place | not built: 4.6 to 5.3 ms whole against 2.7 to 2.8 ms in place |
| 3. drop of U21, frame (first / second drop) | 1,669 / 1,819 → 1,230 / 1,248 ms | 1,881 / 2,055 → 1,401 / 1,539 ms |
| 3. scene build of the drop (`Pcb::rebuilt`) | 993 / 1,163 → 600 / 632 ms | 1,139 / 1,340 → 681 / 871 ms |
| 4. resize that grows the textures (`pcb_bench --grow`, GPU per frame) | 8.5 to 13.4 ms, not changed | growth frames 0.44 to 0.59 ms, rest split 10.1 to 15.0 ms, not changed |
| 5. first picture | 2 frames (1.15 + 1.49 ms) → 1 frame (2.33 ms) | not changed (the integrated card keeps the split estimate) |
| 6. lane clear test | no test failed without it → 1 test fails (34 pixels) | same |

## Still over the bar

- **Drag frame.** RTX: 10.25 ms p50 against 8.33 ms. UHD 770: 12.09 ms p50 is under 16.7 ms, but p95 is 19.6 ms. The render part is 0.75 to 0.85 ms. The rest, about 9.5 ms, is the move tool (snap, courtyard, ratsnest), the view commit and the paint (`speed-drag.md`), outside `crates/render`.
- **The drop** (1.2 to 1.5 s). The scene build is 600 to 870 ms of it: `commit_all` about 200 ms (the inserts into the pools, the items map), the hit index about 126 ms, `restyle` about 45 ms, the copy runs 80 to 96 ms (timers of `pcb_bench --rebuild`, 6 `cargo`/`rustc` beside it). The rest of the drop frame is the engine commit and the zone refill (A13's scope).
- **A resize on the RTX card** (item 4): each resize frame, growing or shrinking, is an exact whole draw. It costs 7.5 to 13.4 ms GPU when the card's clock is low, and 2 to 3 ms when it is high. The split rule defers to a preview only when its estimate is over the budget. On the UHD 770 the growth is under the bar in `pcb_bench`; the brief's 32 ms in the app was not reproduced.

## Decisions

- The moving bit lives in the emphasis byte (codes 0 to 4 use the low bits), so the shader needs no new per-shape buffer.
- Item 2 not built (numbers above).
- The rebuild compares only the fields of the view that the paint reads. Colours and opacities are applied by `restyle` after the copy, so a colour change since the build does not force a whole build.
- 2026-11-30 03:05: one `cargo test` started with 20.4 GB free on drive C (floor 21 GB): my check printed the number but did not stop the command. Every later build is gated by the check.
