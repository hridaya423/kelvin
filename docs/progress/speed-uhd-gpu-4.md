# Progress: scene changes, zoom previews and the time to the exact frame on the UHD 770 (stream `speed-uhd-gpu-4`, item A3d)

Branch `speed/uhd-gpu-4` (from `dev` `5ffe86ec1`), worktree `t3-66d193fe-eb99b7364280890a`. Build directory `C:/kelvin-build/target-speed-gpu` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-gpu`. Work in `crates/render` (`renderer.rs`, `scene.rs`, `headless.rs`, `shaders/board.wgsl`, the examples `pcb_bench` and `pcb_snap`). Nothing in `crates/app/src/canvas` changed: the compositor already passes the measured GPU time and asks for frames while `Renderer::pending` is true.

## The loop

```
cargo build --profile perf -p kelvin-render --example pcb_bench --example pcb_snap
sh C:/kelvin-build/tmp-speed-gpu/bs.sh [A=RTX] [BIN=bin-a3c] <pcb_bench options>
```

`bs.sh` runs `pcb_bench` on jetson at 1440x900. `bin-a3c` holds the `dev` binaries of `pcb_bench` and `pcb_snap` (the 2D render code of `dev` equals the A3c head). New `pcb_bench` options:

- `--select x0,y0,x1,y1` (mm): the shapes whose bounds lie inside the box are highlighted and normal on alternate frames, with the camera still.
- `--move x0,y0,x1,y1` (mm): the same shapes move by 0.1 mm and back on alternate frames.
- `--keep x0,y0,x1,y1` (mm): the shapes in that box stay highlighted from the start (an item selected before).
- `--dim`: dim the normal shapes from the start (the state while anything is selected).
- Every run prints the GPU time of the first frame (the frame after a board opens).

New `pcb_snap` options: `--select`, `--keep`, `--dim` (the same meaning; the highlight comes on the second frame), `--move dx,dy` (mm; the selected shapes move on the second frame). With `--last`, the edit is made before one fresh frame: the baseline.

Boxes used: one pad `64.8,88.2,66.4,89.2` (30 shapes), one footprint `62,86,71.5,92` (5,732 shapes: pads, silk, fab, courtyard, net names), another area `100,100,120,120`.

## What changed

1. **Damage of a scene change** (`scene.rs`). The scene records the layer and the bounds of every shape whose geometry, emphasis or tint changes (`insert`, `replace`, `remove`, `translate`, `set_emphasis`, `set_tint`; old and new bounds). `insert_all`, a palette change, and more than 65,536 records mean "the whole scene". `Renderer::sync` takes the records; an image or palette change also means the whole scene.
2. **Kept coverage slices and a redraw in place** (`renderer.rs`). The coverage slices are kept as they were: the renderer now knows the key (view, tones, background, mirror, size, hidden layers) of the frame whose full coverage they hold (`slices_key`): set by a whole draw and by the end of a split draw, cleared by a pan strip and at the start of a split. A frame whose scene changed, while the key, the board camera and the size are the same as for the kept slices, is drawn in place:
   - The damaged bounds are mapped to pixels of the kept view, padded by 4 px plus the cross arm of the level of detail, clipped, and merged into at most 4 rectangles (overlapping ones always merge).
   - For each rectangle: a cull pass of the changed layers with the rectangle as `clip`, then for each slice that holds a changed layer, a scissored clear of only the channels of the changed layers (a clear pipeline with that write mask, made on first use) and a draw of only the changed layers; the paint slices are drawn again in the rectangle when a changed layer is painted.
   - The composite runs only in the rectangles (mirrored for the bottom view), into the kept board.
   - The same view, the same arithmetic and the same blending as a whole draw: 0 different pixels (below).
   - A change of the key falls back to a whole draw, as before: the first selection and the last deselection (both change `dim_normal`), a layer that gains its first highlighted shape or loses its last one (its channel pair moves the channels of the layers after it), a layer shown or hidden, a colour.
3. **An overview under the zoom preview.** The renderer keeps a copy of the composed board of the widest exact view that it drew (the open view at zoom to fit, normally), with the key parts that set its colours (tones, background, mirror, `dim_normal`, faint alpha, line width). A copy costs one texture copy, 9.2 MB at 1440x900 capacity. When a scene change is drawn at a narrower view, the overview is patched by resampling the new exact board into the overview over the area that the view covers (`keep_overview`). When the colours change (for example `dim_normal` at the first selection), the overview is dropped until the next exact frame that is at least as wide.
   - `board.wgsl` draws a preview frame in one quad from two textures: the kept board where it covers the pixel (nearest texel at the same scale, bilinear otherwise), and the overview, bilinear, everywhere else; background only where neither covers the pixel.
4. **Parts of about 12 ms** (point 3). `PART_BUDGET_MS` is 12 (was 6); the number of parts is the estimate divided by 12, rounded (not rounded up). Each part takes the remaining work divided by the remaining parts and may run over by half an item, so the work is spread evenly and the last part takes the rest. Before, the greedy packing of uneven slices left parts of 5 to 8 ms and 1 to 3 extra frames.

The first frame after a board opens is still one whole draw in that frame (no estimate exists yet), so the board shows at once and that frame is exact; the app's second frame composes the kept board and makes the overview.

## Numbers (pcb_bench, jetson, 1440x900, GPU ms)

UHD 770. Before: `dev` binaries (`bin-a3c`). After: branch head `dd35625a6` and later. Measured 2026-11-29 to 30 with about 10 `cargo`/`rustc` processes of other agents on the machine.

| Frame | Before | After |
| --- | --- | --- |
| selection change, a layer set that stays lit (`--select pad --keep footprint --dim`) | 44 (whole draw) | 1.87 to 2.10 p50, 2.15 max |
| selection change that lights a new layer, or the first selection (`dim_normal` changes) | 44 | 47 to 49 (whole draw; unchanged path, see below) |
| one-item edit, a pad moves (`--move pad`) | 44 (whole draw) | 1.81 to 2.36 p50, 2.53 max |
| one-item edit, a footprint of 5,732 shapes moves (`--move footprint`) | 44 | 3.90 to 4.31 p50, 4.89 max |
| the same at zoom 8 | 26 | 0.73 p50, 0.77 max |
| zoom gesture frame (16 steps) | 0.78 p50, 0.84 max | 0.69 p50, 0.78 max (now with the overview under it) |
| frames until the exact picture after a zoom gesture, whole board | 10 frames, each at most 5.5, sum 47.5 | 4 frames, each at most 13.7, sum 45.6 |
| the same at zoom 8 | 8 frames (A3c note) | 3 frames, each at most 15.1, sum 30.4 |
| frames until the exact picture after a resize | 10 frames, each at most 6.5, sum 46.4 | 4 frames, each at most 12.6, sum 44.7 |
| first frame after open | 43.8 (whole draw) | 43.7 (whole draw) |
| whole draw (`--pan 3000`) | 43.8 | 44.2 |

RTX 4070 Ti:

| Frame | Before | After |
| --- | --- | --- |
| selection change, lit set stays | about 2 (whole draw) | 0.22 p50, 0.25 max |
| selection change, whole draw | about 2 | 2.22 p50, 2.83 max |
| one-item edit, pad / footprint | about 2 | 0.23 / 0.60 p50 |
| zoom gesture frame | 2.15 p50, 2.63 max | 2.15 p50, 2.96 max (still an exact whole draw on every frame: the split never starts) |
| frames until the exact picture | 1 | 1 |
| first frame after open | about 2.3 | 2.31 |
| whole draw | 1.91 | 1.93 |

GPU memory kept: before, 26 coverage slices of 1792x1280 `Rgba8Unorm` (238.6 MB), the board and its spare (2 x 9.2 MB), the paint slices. After: the same, plus the overview (9.2 MB) on both adapters. Keeping the slices between frames costs no memory: they existed before and were overwritten by each draw.

## Pixels

`pixdiff.py`, 1440x900, views: jetson whole board, one footprint (`--view 62,86,71.5,92`), one pad (`--view 64.8,88.2,66.4,89.2`), the mirrored board (`--flip`), `pic_programmer`. Folders in `C:/kelvin-build/tmp-speed-gpu`.

| Pair | UHD 770 | RTX 4070 Ti |
| --- | --- | --- |
| one fresh frame, `dev` against the head (`s5-before-*` / `s5-*`) | 0 in 5 views | 0 in 5 views |
| frame after a selection drawn in place against one fresh frame of the selected scene (`sel.sh`, `selkeep-*`: `--select pad --keep footprint --dim`) | 0 in 5 views | 0 in 5 views |
| a selection that lights a new layer, drawn whole (`sel-*`: `--select footprint --dim`) | 0 in 5 views | 0 in 5 views |
| frame after a move of 30 shapes by (0.3, -0.2) mm drawn in place against a fresh frame (`move-*`) | 0 in 5 views | 0 in 5 views |
| rest frame of a split zoom gesture against a fresh frame (`zrest.sh`, `zr5-*`) | 0 in 5 views | 0 in 5 views |
| rest frame of 6 fractional pans against a fresh frame (`pansr.sh`, `p6-rest-*`) | 0 in 5 views | 0 in 5 views |
| rest frame after zoom 2.5 then 0.61, 2.5 then 1.3, 6 then 0.61 against a fresh frame (`look4/*-rest.png` / `*-exact.png`) | 0, 0, 0 | |

The edits change the picture (move: 36 pixels against the unedited board; selection with dimming: 1,182,602 pixels).

New unit tests: `a_selection_drawn_in_place_equals_a_whole_draw_of_the_selected_scene` and `an_edit_drawn_in_place_equals_a_whole_draw_of_the_edited_scene` (the busy scene with knockout, tinted and lit layers, dimmed, plain and mirrored; a highlight moves between shapes of a lit layer; a translate, a remove, a replace and an insert on separate frames). Both fail when the in-place draw is skipped on purpose (checked).

## The preview, judged by eye

Files in `C:/kelvin-build/tmp-speed-gpu/look4`: `out-pair.png` (preview left, exact frame right: zoom 2.5, rest, then a zoom-out step by 0.61), `out2-pair.png` and `out2-crop.png` (zoom 6, then out by 0.61, crop of the seam at 4 times), `in-pair.png` (zoom 2.5, then in by 1.3).

- Zoom out: no area shows plain background where the board has content (8 background pixels in the preview, at the corner; 0 in the exact frame; before this branch 812,550 of 1,296,000 pixels were plain background in the same frame, `look/out-pair.png`). The ring outside the kept picture comes from the overview, magnified 1.5 to 3.7 times: soft, with the level of detail of the fit view (pad numbers and small text missing there), aligned with the kept picture and the exact frame. The seam between kept picture and overview is a change of sharpness, not of position or colour.
- Zoom in: the kept picture covers the whole canvas; as before, slightly soft from the bilinear filter, aligned.
- Against `docs/design-bar.md`: the preview is a transient frame (at most 4 frames on the UHD 770, never on the RTX card); it keeps the board's layout and colours and shows no empty field, so the eye reads the gesture as continuous. Sharpness returns with the exact frame.

## Tests and checks

`cargo test --profile perf -p kelvin-render --lib`: 72 passed. `cargo check --profile perf --workspace --all-targets`: passes. `xtask comments`: 0 forbidden.

## bench-app

One whole run of `xtask bench-app` at head `c0d573fb9` (9 `cargo`/`rustc` processes of other agents at the start). The table is kept in `C:/kelvin-build/tmp-speed-gpu/scoreboard-app-run5.md` and `.json`; `docs/speed/scoreboard-app.*` is not changed on this branch. Canvas GPU rows on jetson, p50 / p95 / max ms, whole run (scene part p50 / p95 / max in brackets). "Run 4" is the last run of A3c (`scoreboard-app-run4.md`).

| Gesture | UHD 770 run 4 | UHD 770 run 5 | RTX run 4 | RTX run 5 |
| --- | --- | --- | --- | --- |
| pan | 16.6 / 21.2 (8.8 / 10.4 / 34.0) | 19.8 / 31.0 / 67.8 (9.7 / 13.2 / 45.9) | 1.2 / 4.0 (1.1 / 2.7 / 31.2) | 1.3 / 12.4 / 17.2 (1.1 / 11.6 / 14.0) |
| zoom step | 9.0 / 15.8 (0.0 / 5.1 / 40.1) | 6.7 / 10.0 / 57.7 (0.0 / 0.0 / 40.5) | 1.1 / 5.0 | 0.2 / 6.8 / 13.9 (0.0 / 6.3 / 12.8) |
| zoom to fit | 9.7 / 18.0 (0.0 / 6.4 / 25.9) | 8.2 / 20.2 / 50.3 (0.0 / 10.2 / 32.9) | 0.3 / 4.5 | 0.1 / 3.2 / 14.5 |
| click (selection) | 15.0 / 16.8 (0.0 / 0.0 / 34.4) | 10.0 / 12.6 / 50.6 (0.0 / 0.0 / 33.4) | 0.1 / 1.1 | 0.7 / 1.0 / 7.8 |
| drag of one footprint | 9.8 / 19.4 (0.0 / 0.0 / 28.2) | 20.3 / 26.8 / 49.2 (3.7 / 4.7 / 27.1) | 0.1 / 0.6 | 8.0 / 15.2 / 25.9 (6.6 / 13.2 / 21.8) |
| window resize | 10.8 / 21.8 (0.0 / 6.9 / 33.8) | 8.1 / 10.3 / 50.8 (0.0 / 0.0 / 33.6) | 1.5 / 2.6 | 1.7 / 8.6 / 13.5 |

- On the UHD 770 the scene p95 of zoom step and resize fell to 0.0 (the parts no longer reach the 95th percentile), zoom to fit p95 rose to 10.2 (the 12 ms parts, by design). The scene maxima of 33 to 46 ms are single whole draws: the first frame, and the frames whose key changes (the first selection, a layer that gets its first highlighted shape).
- **The drag rows are not comparable with run 4:** the drag scene of the bench changed in `dev` between the two runs (`ddd2d7fb3`, the footprint with the most pads), and in run 5 the drag changes the board scene on its frames (scene p50 3.7 ms on the UHD 770, where a whole draw costs 44 ms: the in-place path). On the RTX card the drag scene part is 6.6 / 13.2 ms, more than a whole draw there (2 ms in `pcb_bench`), and the RTX pan scene p95 is 11.6 ms against 2.7 in run 4 on a path this branch does not change. Both point at load from other GPU users during the run, but the RTX drag row must be measured again on a quiet machine: if the in-place draw of a large footprint is slower than a whole draw on the RTX card, the fix is to take the in-place path only when the estimated whole draw is over the part budget.
- The UI and composite part (Rune's UI pass, item A6) is 6.7 to 16.7 ms p50 on the UHD 770 and sets most of every UHD row.

## What is still over the bar, and why

- **A selection that changes the channel layout is a whole draw (44 ms on the UHD 770):** the first selection and the last deselection change `dim_normal`, which scales the coverage value of every normal shape on every layer (`c * DIM` written into an 8-bit channel); that value cannot be derived from the kept coverage without changing pixels, so all slices are drawn again. A selection that gives a layer its first highlighted shape (or takes its last one) moves the highlight channel pair of that layer and every channel after it. The second cause can be removed with highlight channels kept apart from the coverage channels (a stable slot per lit layer after all base channels, read by the composite with a second texel load, and a highlight pass for lit layers): same values, so exact; not built in the time limit. The first cause needs either a second set of slices kept with the other dimming (another 239 MB) or a full draw split over frames with the old picture shown meanwhile; neither meets "the exact picture in that same frame".
- **A net highlight** changes `dim_normal` the same way when it starts or ends; between two highlighted nets the damage covers every item of both nets, which on the GND net is most of the board.
- **The overview** is made from the widest exact view. After a colour change (the first selection, a layer colour, the bottom view) it is dropped until an exact frame at least as wide is drawn; a zoom-out preview in that time shows background outside the kept picture, as before this branch. A rebuild of the overview in idle frames at the fit view would need its own coverage set or would destroy the kept slices; not built.
- **The parts** of a split are 11 to 15 ms of GPU time each on the UHD 770; with Rune's UI pass (7 to 15 ms, item A6) those 4 frames are over 16.7 ms.
- **The first frame after open** is one whole draw (44 ms on the UHD 770), and by reading the code the app's second frame is another whole draw (not measured): on the first frame the renderer does not know the target format yet, so it composes into the target directly and has no kept board.
- `renderer.rs` has about 1,830 lines (1,576 before), over the 1,000-line guideline; a split into the draw core, the split draw and the in-place draw is a candidate for the polish phase.

## Notes for the merge

- `Placement` has new fields `overview_warp`, `overview_used`, `overview`, `pad2` (112 bytes); `board.wgsl` declares them and a third binding (the overview texture). `composite.wgsl` is unchanged (its struct is a prefix).
- `render_timings` and `render_png_moves` take `&mut Scene` and an edit callback (`kelvin_render::Edit`); they call `Renderer::sync` on each frame. Their callers are the two examples.
- `Scene` has a private damage list; `insert_all` resets it to "whole".
- The agent of `speed/drag` changes the cache key of `render_layers` (the target format): the key is now built in the same place with the hidden-layer bytes appended; the merge is a few lines.
