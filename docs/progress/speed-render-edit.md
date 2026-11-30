# Progress: drag frames, scene update after an edit (stream `speed-render-edit`, item A14)

Branch `speed/render-edit` (from `dev` `d84a3e2ea`), worktree `t3-73a526c8-f2a0d35b4c687cf0`. Build directory `C:/kelvin-build/target-speed-gpu` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-gpu`. Scope: `crates/render`, and the calls of the move tool and the canvas host into it.

## Tools

- `C:/kelvin-build/tmp-speed-gpu/bin-start/`: `pcb_bench`, `pcb_snap` and `kelvin-app` of the start commit `d84a3e2ea` (the "before" programs).
- `C:/kelvin-build/tmp-speed-gpu/mv.sh [A=RTX|UHD] [BIN=...] <pcb_bench options>`: `pcb_bench` on jetson, 40 frames.
- `C:/kelvin-build/tmp-speed-gpu/px.sh UHD|RTX <name>` with `E=` (branch options) and `D=` (start options, drawn with `--last`): 5 views, counts different pixels.
- `C:/kelvin-build/tmp-speed-gpu/tools/loop.py drag 120 <4070|UHD> <tag>` (copy of `speed-ui`'s): app drag of U21, frame CPU. With the timers of `tools/probes2.patch` (never committed) the log has `kprobe` lines; `tools/kp2.py <log>` prints p50/p95/max of the translate, `Renderer::sync`, `render_layers` and the scene GPU readings of the drag frames.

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

Proof: new test `a_drag_drawn_with_the_moving_offset_equals_the_shapes_moved_one_by_one_in_picture_hits_and_queries` (plain and mirrored, a set of more and of fewer than 32 shapes: pixels in place against the shapes moved one by one, then 1,200 hit tests, 3 queries and the bounds, before and after `settle`); it fails when the shader does not move the triangles (checked). `px.sh` with `--select 62,86,71.5,92 --move 0.1,0.05`: 0 different pixels in 5 views on both adapters against the start program's per-handle move.

Left in a drag frame: the rest of the frame CPU (about 9.5 ms on the RTX card) is the move tool (snap, courtyard, ratsnest), the view commit and the paint (`speed-drag.md`), outside `crates/render`.

## 3. Scene update after an edit of items (written, not yet measured)

`BoardScene::rebuild(old, board, inputs, view, zoom, changed_uuids)` (`crates/render/src/pcb/rebuild.rs`) returns the scene that `BoardScene::build` would return, and builds it from the old scene: the shapes of each unchanged item are copied from the old scene's pools (layer key, level of detail, tint, image, encoded primitives and triangles), only the changed items are painted, and then the same `commit_all` and `restyle` as a whole build run. So the slot order, the pools, the layers and the digest are those of a whole build by construction, also when an edit changes the number of shapes of an item.

Which items are painted again: each changed uuid (a track, drawing, zone, point, or a footprint, or any pad, drawing, zone or point of a footprint: then the footprint and all its children), the board outline (it depends on every Edge.Cuts shape), and every item that was painted again after the build (`update_item`, `repaint_where`: connectivity, selection, net colours). It falls back to a whole build when the inputs are not the plain ones, when the view or the zoom differs from the build's, when the top-level uuid list or the item list differs (a structural change), or when a uuid is unknown.

App: `Pcb::carry` (already used for `BoardChange::Items`) also takes the old builder and the canvas scene; `Pcb::rebuilt` calls `BoardScene::rebuild` with them. Every other path is the whole build.

Proof (to run): unit test `a_scene_rebuilt_from_the_old_one_after_an_edit_of_items_equals_a_whole_build` (the preview board, plain and flipped: a moved footprint and a moved track by uuid and by pad uuid, a selection painted after the build, an unknown uuid, and a change left out of the list); `pcb_bench --rebuild REF,dx,dy` compares the digests on jetson and times both.

## Decisions

- The moving bit lives in the emphasis byte (codes 0 to 4 use the low bits), so the shader needs no new per-shape buffer.
- 2026-11-30 03:05: one `cargo test` started with 20.4 GB free on drive C (floor 21 GB): my check printed the number but did not stop the command. Every later build is gated by the check.
