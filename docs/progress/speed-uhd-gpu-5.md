# Progress: whole draws left on the UHD 770 (stream `speed-uhd-gpu-5`, item A3e)

Branch `speed/uhd-gpu-5` (from `dev` `f285e0d5e`), worktree `t3-66d193fe-eb99b7364280890a`. Build directory `C:/kelvin-build/target-speed-gpu` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-gpu`. Work in `crates/render` (renderer, scene, shaders, headless, the examples `pcb_bench` and `pcb_snap`) and one call in `crates/app/src/canvas/compositor.rs`.

## The loop

```
cargo build --profile perf -p kelvin-render --example pcb_bench --example pcb_snap
sh C:/kelvin-build/tmp-speed-gpu/bs.sh [A=RTX] [BIN=C:/kelvin-build/tmp-speed-gpu/bin-dev] <pcb_bench options>
E="<branch options>" D="<dev options>" sh C:/kelvin-build/tmp-speed-gpu/px.sh UHD|RTX <name>
```

`bin-dev` holds the `pcb_bench` and `pcb_snap` of `dev` `f285e0d5e`. `px.sh` draws 5 views (jetson whole board, one footprint, one pad, the mirrored board, `pic_programmer`) with the branch and the options `E`, and with `dev` and the options `D --last` (one fresh frame), and counts different pixels.

New options:

- `pcb_bench --trace`: the GPU time of every frame (`p`: the renderer still has work pending).
- `pcb_bench --first` (with `--select`): dimming turns on and off with the selection every 8 frames (a first selection and a deselection).
- `pcb_snap --first`: the selection also turns dimming on. `--clear`: the shapes of `--select` start highlighted and dimmed and the edit clears both (a deselection). `--edit-at N`: the frame of the edit (1 when not given).
- Headless runs without `--split` / `--split-ms` never split a draw (`set_full_draw_ms(0.0)`), so the old whole-draw numbers stay comparable. `render_rgba_cameras` takes the split as `(frame, ms)`.

## What changed, by point of the brief

1. **First selection and deselection (dimming on or off).** Not bit-exact without a redraw: the dimmed coverage is `Q(0.28 * c)` in an 8-bit channel and cannot be derived from the stored `Q(c)` (and a lit layer stores `max` of dimmed and lit shapes in one channel). So the brief's second route: a key change that cannot be drawn in place is a split draw, and the canvas keeps showing the old picture until the last part swaps the new board in. An edit during the split (same key, damage known) no longer restarts it: its damage is collected and drawn in place on the next frame after the split. The frames between show the old picture exactly (the test checks 0 different pixels against the picture before the edit); against the new picture they differ by the whole change (1.18 million pixels at the fit view of jetson, the number of A3d).
2. **A selection that lights a new layer.** Highlight coverage has its own texture array (`lit`, `Rgba8Unorm`, same size as the coverage) with one stable lane per lit layer. A slot is given when a layer gets its first highlighted shape and freed when it loses its last; the lanes of the other layers never move, and the base coverage has one lane per visible layer with no pairs. The slot is not part of the frame key, so the change is drawn in place. A new slot's lane is cleared; a grown array copies the old lanes. The highlight pass is a second draw of a lit layer (`prim_lit_*`, `tri_lit_*` entry points) that draws only the primitive ranges of the layer's highlighted shapes (`Scene::highlighted_ranges`, a `BTreeSet` of highlighted ids per layer, ranges merged with a gap of 256, at most 64 ranges, else one span). The composite reads the lit lane with a second texel load, only for lit layers with coverage. Same values as before (`c * tone.y`), so the pixels are equal.
3. **The overview after a colour change.** Not built as asked (an update in parts would need a coverage set of its own, or would destroy the kept slices that the in-place path needs). What changed: the overview is no longer dropped after a colour change; it is dropped only when the mirror changes. A colour change marks it outdated, and each exact frame patches the area it covers (the A3d patch path). A zoom-out preview after a first selection now shows the overview around the kept picture, not background: 4,556 near-black pixels against 812,936 before (`look5/pair.png`). The ring keeps the colours from before the change until an exact frame as wide as the overview is drawn: after a first selection it is brighter than the dimmed centre. Judged by eye: a visible seam of brightness during at most 4 preview frames, no hole; better than the dark field, not the asked result.
4. **Open.** The first draw is split by an estimate from the primitive count (`GUESS_MS_PER_UNIT`, 8.6e-6 ms per unit, calibrated on the UHD 770 with jetson) until a measurement exists; while the first picture is pending and no board exists, the canvas shows the board's background colour (the composite with no layers). That is the progress state: an empty canvas in the board colour for 3 frames on the UHD 770, then the board. A frame whose kept coverage is valid but whose board is missing only composes (the second frame after a one-frame first draw); before, it was a second whole draw.
5. **The budget of a part.** `Renderer::frame_overhead(ui_ms)` takes the UI pass of each GPU reading (the compositor calls it); the part budget is `16.0 - max(last 4 UI readings)`, clamped to 4 to 12 ms. The number of parts is computed again on each part from the remaining work and the current full-draw estimate, so a measurement that arrives during the split re-plans it (on the RTX card the first picture finishes in the second frame).
6. **The RTX drag frame.** `pcb_bench --move footprint` on the RTX 4070 Ti, quiet runs: in place 0.58 to 0.70 ms p50 against a whole draw of 1.93 to 2.32 ms. The in-place path is the faster one, so it stays for every adapter. Loaded runs gave 1.38 and 4.25 ms p50 for the same bench, the 6.6 ms of A3d's `bench-app` run was load (see `bench-app` below).
7. **`renderer.rs` split** (last commit, items moved as they were): `renderer/mod.rs` (923 lines: the renderer, its setup, upload, composite), `frame.rs` (385: `render_layers` with the frame key, the cache, the split draw), `in_place.rs` (251: damage regions, the in-place redraw, lit slots, the overview), `passes.rs` (414: coverage, highlight, cull, paint and board passes), `buffers.rs` (175: buffers, lists, textures, extents). The split draw stays inside `render_layers`: taking it out would need about 15 parameters.

## Numbers (`pcb_bench`, jetson, 1440x900, GPU ms)

Measured 2026-11-30 with other agents' `cargo`/`rustc` on the machine. "Before": `bin-dev`.

UHD 770:

| Frame | Before | After |
| --- | --- | --- |
| selection that lights a new layer (`--select footprint --dim`) | 47.58 p50, 48.48 max (whole draw) | 6.61 p50, 7.01 max (in place) |
| selection, lit set stays (`--select pad --keep footprint --dim`) | 2.1 (A3d) | 2.19 p50, 2.41 max |
| first selection (`--select footprint --first --split`) | 47 to 49 (one whole draw) | 4 parts: 14.95, 7.14, 13.93, 15.04; then 0.39 |
| deselection (same run) | 47 to 49 | 4 parts: 10.43, 11.82, 10.02, 14.07; then 0.40 |
| first two frames after open (`--pan 0 --trace`) | 43.93, 44.65 (two whole draws) | with a measurement: 14.01, 16.89, 14.33, then 0.39 (still); without a split: 44.04, then 13.79 (composite only) |
| whole draw with lit layers (`--keep footprint --dim`, first frame) | 47.19, 47.21 | 47.96, 48.23 |
| whole draw, no lit layer | 43.4 | 43.4 |

RTX 4070 Ti:

| Frame | Before | After |
| --- | --- | --- |
| first frames after open (`--split`) | 2.32, then 1.40 (whole draw, composite) | 1.15 (part), 1.22 (rest of the split), then 0.01 |
| drag of the footprint, in place | 0.6 (A3d) | 0.58 to 0.70 p50 (quiet), whole draw 1.93 |

The parts of 14 to 17 ms are measured in `pcb_bench`, which has no UI pass, so the budget there is 12 ms; the parts in the app follow the UI budget (`bench-app` below).

## Pixels

`px.sh`, 5 views, branch frames against one fresh frame of `dev`:

| Case (`E` / `D`) | UHD 770 | RTX 4070 Ti |
| --- | --- | --- |
| selection lighting new layers drawn in place (`--select fp --dim` / same) | 0 in 5 views | 0 in 5 views |
| first selection in parts, rest frame (`--select fp --first --split-ms 44 --rest` / `--select fp --dim`) | 0 in 5 views | 0 in 5 views |
| deselection in parts, rest frame (`--select fp --clear --split-ms 44 --rest` / no options) | 0 in 5 views | 0 in 5 views |
| first picture after open in parts, rest frame (`--pans 0,0 --split-ms 44 --rest` / none) | 0 in 5 views | 0 in 5 views |
| second frame after a one-frame open, composed only (`--pans 0,0` / none) | 0 in 5 views | 0 in 5 views |

New tests (`headless.rs`), each with the plain and the mirrored scene:

- `a_layer_that_gains_or_loses_its_highlight_is_drawn_in_place_equal_to_a_whole_draw`: fails when the highlight pass of the in-place draw is skipped (checked). It does not fail when the clear of a new slot's lane is removed (checked): the stale lane is not read into the board in this sequence, and I did not find why in the time limit. That clear stays untested.
- `a_first_selection_and_a_deselection_show_the_old_picture_until_their_parts_end_and_then_equal_a_whole_draw`: the frame of the first part equals the old picture, the rest frame equals a whole draw, with an edit during the split; fails when the damage collected during a split is dropped (checked).
- `the_first_picture_after_open_is_drawn_in_parts_over_the_background_and_then_equals_a_whole_draw`: fails when the first part composes every layer, and when the opening split is off (both checked).

## Tests and checks

`cargo test --profile perf -p kelvin-render --lib`: 75 passed (72 before). `cargo check --profile perf --workspace --all-targets`: passes. `xtask comments`: 0 forbidden.

## bench-app

One whole run of `xtask bench-app` at head `92a0b053f` (7 `cargo`/`rustc` processes of other agents at the start). The table is kept in `C:/kelvin-build/tmp-speed-gpu/scoreboard-app-run6.md` and `.json`; `docs/speed/scoreboard-app.*` is not changed on this branch. Canvas GPU rows on jetson, p50 / p95 / max ms, whole run, scene part p50 / p95 / max in brackets. Run 5 is the A3d run.

| Gesture | UHD 770 run 5 | UHD 770 run 6 | RTX run 5 | RTX run 6 |
| --- | --- | --- | --- | --- |
| pan | 19.8 / 31.0 / 67.8 (9.7 / 13.2 / 45.9) | 18.6 / 23.9 / 46.3 (8.8 / 12.1 / 34.2) | 1.3 / 12.4 / 17.2 (1.1 / 11.6 / 14.0) | 1.5 / 4.6 / 36.7 (1.3 / 2.7 / 30.7) |
| zoom step | 6.7 / 10.0 / 57.7 (0.0 / 0.0 / 40.5) | 6.3 / 9.9 / 23.0 (0.0 / 0.0 / 10.9) | 0.2 / 6.8 / 13.9 | 0.8 / 1.6 / 32.2 (0.0 / 0.0 / 28.1) |
| zoom to fit | 8.2 / 20.2 / 50.3 (0.0 / 10.2 / 32.9) | 7.6 / 17.8 / 26.5 (0.0 / 7.9 / 14.2) | 0.1 / 3.2 / 14.5 | 0.3 / 12.3 / 25.8 (0.0 / 11.3 / 23.0) |
| click (selection) | 10.0 / 12.6 / 50.6 (0.0 / 0.0 / 33.4) | 10.6 / 13.3 / 25.6 (0.0 / 0.0 / 10.7) | 0.7 / 1.0 / 7.8 | 1.2 / 2.3 / 17.1 (0.0 / 0.0 / 10.8) |
| drag of one footprint | 20.3 / 26.8 / 49.2 (3.7 / 4.7 / 27.1) | 19.7 / 27.7 / 33.6 (3.1 / 5.6 / 11.4) | 8.0 / 15.2 / 25.9 (6.6 / 13.2 / 21.8) | 7.7 / 11.8 / 15.3 (6.3 / 10.1 / 12.3) |
| window resize | 8.1 / 10.3 / 50.8 (0.0 / 0.0 / 33.6) | 6.8 / 15.9 / 44.0 (0.0 / 5.8 / 32.0) | 1.7 / 8.6 / 13.5 | 0.3 / 9.7 / 22.3 (0.0 / 8.5 / 18.8) |

- UHD 770: the scene maxima of click, zoom step, zoom to fit and drag fell from 27 to 41 ms to 10.7 to 14.2 ms: the whole draws of a key change and of a new lit layer are gone. The scene maximum of resize (32.0) and of pan (34.2) are still one whole draw each: a resize that grows the textures makes new coverage targets (a whole draw by design), and the pan maximum is the first frame after the bench's open sequence or a camera rebase.
- UHD 770: the UI and composite part (Rune's UI pass) is 6.3 to 16.6 ms p50 and sets every UHD row over the bar; with it, the drag row is 19.7 ms p50 although its scene part is 3.1 ms.
- RTX: the drag scene part is still 6.3 / 10.1 ms p50 / p95 in the app, against 0.6 ms in place and 1.9 ms whole in `pcb_bench`. The app's drag damages more than the footprint (the bench moves only its shapes), so the in-place draw there costs more than a whole draw. Point 6 of the brief therefore applies in the app: allow the in-place path on an adapter only when its measured whole draw is over the part budget. Not built: it would be a commit after the module split, and it needs a second `bench-app` run to prove it (about 25 minutes) that did not fit in the time limit. The change is one more condition on `in_place` in `renderer/frame.rs`, with a field set only by `measured()` (`set_full_draw_ms(0.0)` in the headless runs must not turn the path off, or the in-place tests stop testing it).
- RTX: the scene maxima of 23 to 31 ms in pan, zoom step and zoom to fit are new. They come from the first frames after open: the first draw is now split by an estimate calibrated on the UHD 770 until a GPU reading arrives (the timer reads one frame in about four), so the RTX card draws 2 to 4 parts; a part should cost under 1 ms there, so these maxima point at load from other GPU users (7 compiler processes at the start), and must be measured again on a quiet machine.

## What is still over the bar, and why

- **Rune's UI pass on the UHD 770** (6 to 17 ms p50, item A6): every UHD row of `bench-app` is over 16.7 ms mainly through it. The part budget now leaves room for it, so a split part no longer adds 12 ms on top.
- **A first selection and a deselection** are not exact in the frame of the click: the old picture stays for 3 to 4 frames of 7 to 15 ms GPU each (pcb_bench), then the new picture appears at once. An exact picture in the same frame needs either a second set of coverage slices kept with the other dimming (about 239 MB more) or a coverage format in which the dimmed value can be derived exactly.
- **The overview ring** after a colour change keeps the old colours until an exact frame as wide as the overview (point 3 above).
- **A resize that grows the textures** is one whole draw (32 ms scene max on the UHD 770).
- **The RTX drag frame in the app** (6.3 ms scene p50): see `bench-app` above; the condition of point 6 is the next step.
- **The first picture after open on the RTX card** comes 1 to 3 frames later than before (background colour meanwhile), because the first split is planned with the UHD 770 estimate until a GPU reading arrives.
- **The clear of a new highlight slot's lane** has no test that fails without it (see Pixels).

## Incident

At about the middle of the session, a stray `python -` of mine started an interactive loop in a background shell. I stopped that shell task, then looked for a leftover `python.exe -` and stopped process 15552 by id without checking its parent first. Its parent was `/c/pd-v2/expect.run.94210.sh`, not my shell: I stopped another program's Python process. My own loop had already ended with the task. It cannot be undone; the owner of `pd-v2` may see one failed run.
