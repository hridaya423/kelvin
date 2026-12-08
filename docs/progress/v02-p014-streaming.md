# v0.2 p014 round 2: streamed composite spike (Neon Finding 1) and three renderer items

Branches: spike `spike/band` (everything measured here, nothing merged); items `t3/p014-render-items` (on `v02` at `edbad0526`). The tile store branch `t3/coverage-tile-store-occupancy` is unchanged by this note (B1 fix `b8910fd7a`).

## Verdict

No streamed form meets the merge bar (0 px against its base, and no strip slower than today's base beyond noise on zoom, pan, drag, hover, CPU and GPU). Four forms were built and measured, all exact, none passes:

| form | pixels | worst strip against base (Intel UHD 770, jetson) | bytes of coverage while drawing (jetson 2880x1744) |
|---|---|---|---|
| A. 4 dense bands (436 rows) with the shader vertex snap | 0 px band against snapped full screen, Intel and RTX | hover CPU 7.2x, pan CPU 5.2x, full redraw 2x CPU 4.5x, pan GPU 2.8x | 130.6 MB (26 slices x 2880 x 436 x 4); 7 bands of 256: 76.7 MB |
| B. full-size scratch + one f32 accumulator, compute fold per slice | 0 px against base, Intel and RTX | GPU 3.7x to 4.3x on every redraw (330 to 370 ms against 76 to 98 ms), hover CPU 9.6x | 20.1 MB scratch + 120.5 MB accumulator = 140.6 MB |
| C. Neon as written: band scratch + band accumulator (256 or 436 rows), fold per slice | 0 px against snapped full screen (default adapter; Intel and RTX of the fold-in-bands test not rerun after the last edit) | CPU 4.7x to 6.3x on full redraws, GPU 3.6x to 5.1x, pan GPU 12x | 256 rows: 2.9 MB + 17.7 MB; 436 rows: 5.0 MB + 30.1 MB |
| D. release at settle: dense coverage during interaction, released when the board settles | identical to base (it is base) | no strip slower after the first frame; the first frame after a release costs a full redraw plus the allocation | at rest 0 B; peak 522.4 MB (26 slices), unchanged |

Form D is the one form that pays its extra work only on a full redraw. It saves resting bytes only. Interaction peak stays at today's value, and the first frame after a rest costs (jetson): Intel CPU 47 to 67 ms (steady 0.2 to 1.3 ms) and GPU 80 to 90 ms on the pan and hover strips whose steady frame is 3 to 8 ms; RTX CPU 17 to 21 ms and GPU 3.3 ms (steady 0.1 to 4 ms).

Why no streamed form can pass: the cached composite serves pan, drag and hover today because the coverage array stays resident. A form without resident coverage must rasterize every visible layer again in the damaged region. That costs one render pass per slice plus the fold (one compute pass per slice) and the final pass: the CPU cost follows the pass count, not the pixel count. Measured hover on Intel: 0.16 ms base against 1.2 to 1.6 ms for every streamed form. The GPU cost of the accumulator follows 24 B per pixel per slice read and written: 5.0 M px x 24 B x 2 x 26 slices = 6.3 GB per full redraw, which Intel UHD 770 takes in 330 to 385 ms. The cache-residency claim for the band accumulator does not hold on Intel: the 4-band fold (30 MB accumulator) took 355 to 408 ms, the full-size fold 329 to 369 ms.

## Road A, the shader vertex snap (the orchestrator's design, tested)

Hypothesis: a band pass needs a viewport offset; the GPU rounds each vertex to its sub-pixel grid from a different float sum than the full-screen pass, so a pixel whose centre lies within about 0.004 px of a triangle edge flips. Test: snap every vertex in `clip_of` (`coverage.wgsl`) before the viewport transform, in both the full-screen and the band pass.

Result: proven. Band against snapped full screen is 0 px on Intel UHD 770 and RTX 4070 Ti for pic and jetson at fit, 1.5x, 2x, 4x, 32x and the pan pair, rows 256 and 436, for both grids. Unsnapped, the same bands differ by 1 to 3 px (Intel pic), 0 to 3 px (RTX pic), 1 to 24 px (jetson), and by 5 to 30 px on Metal (jetson); the positions do not move with the band height.

Grids tried: `k/256 + 1/1024` (offset, the orchestrator's) and plain `k/256` (on grid; the vertices the GPU would round to anyway).

Price against today's base, full screen snapped (differing pixels of 5,022,720 / largest channel difference):

| scene | Intel offset grid | Intel plain grid | RTX offset grid | RTX plain grid |
|---|---|---|---|---|
| pic fit | 0 / 0 | 5 / 25 | 0 / 0 | 4 / 25 |
| pic 1.5x | 33 / 58 | 8 / 58 | 33 / 58 | 9 / 58 |
| pic 2x | 18 / 29 | 2 / 24 | 19 / 29 | 1 / 5 |
| pic 4x | 4 / 29 | 1 / 58 | 4 / 29 | 0 / 0 |
| pic 32x | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| pic pan | 11 / 29 | 2 / 29 | 12 / 29 | 1 / 4 |
| jetson fit | 218 / 97 | 17 / 94 | 226 / 98 | 11 / 94 |
| jetson 1.5x | 289 / 98 | 44 / 74 | 298 / 98 | 31 / 74 |
| jetson 2x | 164 / 75 | 23 / 75 | 173 / 75 | 11 / 75 |
| jetson 4x | 54 / 50 | 10 / 17 | 57 / 50 | 6 / 17 |
| jetson 32x | 4 / 72 | 2 / 33 | 4 / 72 | 1 / 18 |
| jetson pan | 58 / 48 | 12 / 5 | 65 / 48 | 6 / 5 |

Intel against RTX, same scene, before any snap: pic fit 38,518 px, pic 1.5x 45,200, pic 2x 39,336, jetson fit 173,917, jetson 1.5x 202,610, jetson 2x 182,004; with either snap the counts are the same to within 40 px. The three adapters do not agree with each other today, and the snap neither helps nor hurts that. The invariant is therefore "each adapter against its own base".

Not run: Metal with the snap (the Mac disk was under its floor while the PC was free), the 50-run Intel gate for the Clear defect, mirror frames, the translucent stack and Gerber knockout frames.

## Road B, the full-size fold

Scratch `Rgba8Unorm` of the full screen, one 4-layer slice rasterized into it (Load plus the clear triangle), folded into one accumulator buffer by a compute pass with the arithmetic and order of `composite.wgsl` (`fold.wgsl` appends to `composite.wgsl` so `over` is the same code), the final pass reads the accumulator and applies `to_linear` and the single quantization. A pixel whose four lanes are all zero is still read and written (an early out would cut the traffic; not built, because the CPU result already fails the bar).

0 px against base: pic and jetson, fit, 1.5x, 2x, 4x, 32x, pan; Intel UHD 770, RTX 4070 Ti and the PC default adapter. Group state of knockout layers crosses slices, so the accumulator is 24 B/px (rgb, group x, group y, group tone) = 120.5 MB at 2880x1744; 16 B/px needs the slice edges to fall on knockout group edges.

## Strips (perf profile, best of five, median ms per frame; the PC is shared with other lanes, so timings are indicative)


**Intel UHD 770, jetson** (median ms per frame, best of five; in brackets the ratio to base)

| strip | today's base CPU | today's base GPU | 4 dense bands (snap) CPU | 4 dense bands (snap) GPU | full-size fold CPU | full-size fold GPU | 4-band fold (Neon) CPU | 4-band fold (Neon) GPU |
|---|---|---|---|---|---|---|---|---|
| zoom strip | 1.22 | 89.8 | 2.90 (2.4x) | 102.3 (1.1x) | 1.92 (1.6x) | 368.6 (4.1x) | 5.91 (4.9x) | 355.0 (4.0x) |
| full redraw at 1x | 0.68 | 75.7 | 1.32 (1.9x) | 116.9 (1.5x) | 1.17 (1.7x) | 329.0 (4.3x) | 3.21 (4.7x) | 385.5 (5.1x) |
| full redraw at 1.5x | 0.65 | 97.9 | 2.15 (3.3x) | 133.3 (1.4x) | 1.07 (1.7x) | 361.4 (3.7x) | 4.07 (6.3x) | 407.6 (4.2x) |
| full redraw at 2x | 0.88 | 98.4 | 3.92 (4.5x) | 111.7 (1.1x) | 1.72 (2.0x) | 362.6 (3.7x) | 4.92 (5.6x) | 358.3 (3.6x) |
| pan strip | 0.92 | 7.7 | 4.77 (5.2x) | 21.5 (2.8x) | 2.26 (2.5x) | 16.8 (2.2x) | 4.46 (4.8x) | 93.5 (12.1x) |
| drag strip | 0.51 | 84.2 | 1.18 (2.3x) | 109.1 (1.3x) | 1.06 (2.1x) | 351.6 (4.2x) | 2.84 (5.6x) | 375.9 (4.5x) |
| hover/edit strip | 0.16 | 2.3 | 1.19 (7.2x) | 5.5 (2.4x) | 1.57 (9.6x) | 7.8 (3.4x) | 1.42 (8.7x) | 6.7 (2.9x) |

**Intel UHD 770, pic_programmer** (median ms per frame, best of five; in brackets the ratio to base)

| strip | today's base CPU | today's base GPU | 4 dense bands (snap) CPU | 4 dense bands (snap) GPU | full-size fold CPU | full-size fold GPU | 4-band fold (Neon) CPU | 4-band fold (Neon) GPU |
|---|---|---|---|---|---|---|---|---|
| zoom strip | 0.32 | 21.7 | 0.56 (1.7x) | 23.1 (1.1x) | 0.43 (1.3x) | 111.3 (5.1x) | 0.91 (2.8x) | 104.8 (4.8x) |
| full redraw at 1x | 0.30 | 18.3 | 0.46 (1.5x) | 18.7 (1.0x) | 0.38 (1.3x) | 106.2 (5.8x) | 0.83 (2.8x) | 105.1 (5.8x) |
| full redraw at 1.5x | 0.34 | 23.8 | 0.38 (1.1x) | 25.1 (1.1x) | 0.43 (1.3x) | 122.6 (5.2x) | 1.08 (3.2x) | 123.7 (5.2x) |
| full redraw at 2x | 0.37 | 23.7 | 0.42 (1.1x) | 25.4 (1.1x) | 0.52 (1.4x) | 127.4 (5.4x) | 1.05 (2.8x) | 126.3 (5.3x) |
| pan strip | 0.37 | 3.7 | 0.55 (1.5x) | 6.9 (1.9x) | 0.62 (1.7x) | 8.6 (2.3x) | 0.99 (2.6x) | 35.3 (9.5x) |
| drag strip | 0.32 | 20.0 | 0.53 (1.7x) | 22.5 (1.1x) | 0.49 (1.5x) | 117.1 (5.8x) | 0.92 (2.9x) | 114.9 (5.7x) |
| hover/edit strip | 0.25 | 2.5 | 0.38 (1.5x) | 3.2 (1.3x) | 0.47 (1.9x) | 4.1 (1.6x) | 0.49 (1.9x) | 4.5 (1.8x) |

**RTX 4070 Ti, jetson** (median ms per frame, best of five; in brackets the ratio to base)

| strip | today's base CPU | today's base GPU | 4 dense bands (snap) CPU | 4 dense bands (snap) GPU | full-size fold CPU | full-size fold GPU | 4-band fold (Neon) CPU | 4-band fold (Neon) GPU |
|---|---|---|---|---|---|---|---|---|
| zoom strip | 1.64 | 3.2 | 3.88 (2.4x) | 5.5 (1.7x) | 1.58 (1.0x) | 17.3 (5.4x) | 20.03 (12.2x) | 11.7 (3.7x) |
| full redraw at 1x | 0.84 | 2.2 | 1.37 (1.6x) | 5.4 (2.4x) | 0.91 (1.1x) | 17.2 (7.7x) | 11.73 (14.0x) | 12.2 (5.4x) |
| full redraw at 1.5x | 0.96 | 3.2 | 2.06 (2.1x) | 7.0 (2.2x) | 0.95 (1.0x) | 17.2 (5.3x) | 10.62 (11.1x) | 11.9 (3.7x) |
| full redraw at 2x | 1.63 | 3.9 | 4.34 (2.7x) | 5.9 (1.5x) | 1.52 (0.9x) | 18.1 (4.6x) | 5.77 (3.5x) | 13.5 (3.4x) |
| pan strip | 1.93 | 0.9 | 6.67 (3.5x) | 2.6 (3.0x) | 2.05 (1.1x) | 1.4 (1.6x) | 5.19 (2.7x) | 4.5 (5.2x) |
| drag strip | 0.71 | 3.8 | 1.25 (1.8x) | 7.4 (2.0x) | 0.97 (1.4x) | 18.2 (4.8x) | 2.52 (3.5x) | 13.3 (3.5x) |
| hover/edit strip | 0.23 | 0.1 | 1.12 (4.8x) | 0.6 (5.9x) | 1.31 (5.7x) | 0.7 (7.3x) | 1.32 (5.7x) | 0.7 (6.6x) |

**RTX 4070 Ti, pic_programmer** (median ms per frame, best of five; in brackets the ratio to base)

| strip | today's base CPU | today's base GPU | 4 dense bands (snap) CPU | 4 dense bands (snap) GPU | full-size fold CPU | full-size fold GPU | 4-band fold (Neon) CPU | 4-band fold (Neon) GPU |
|---|---|---|---|---|---|---|---|---|
| zoom strip | 0.26 | 0.6 | 0.56 (2.2x) | 1.3 (2.2x) | 0.40 (1.5x) | 5.7 (9.5x) | 0.92 (3.5x) | 3.4 (5.7x) |
| full redraw at 1x | 0.27 | 0.4 | 0.44 (1.6x) | 0.7 (1.8x) | 0.43 (1.6x) | 5.6 (13.6x) | 0.87 (3.2x) | 3.2 (7.8x) |
| full redraw at 1.5x | 0.28 | 0.7 | 0.56 (2.0x) | 1.4 (2.0x) | 0.41 (1.5x) | 6.3 (9.0x) | 0.89 (3.2x) | 3.8 (5.4x) |
| full redraw at 2x | 0.33 | 0.7 | 0.52 (1.6x) | 1.3 (2.0x) | 0.40 (1.2x) | 6.3 (9.4x) | 0.94 (2.9x) | 3.9 (5.8x) |
| pan strip | 0.38 | 0.3 | 0.56 (1.5x) | 0.8 (2.9x) | 0.52 (1.4x) | 0.5 (1.8x) | 1.05 (2.8x) | 7.3 (27.6x) |
| drag strip | 0.33 | 0.9 | 0.51 (1.6x) | 1.3 (1.4x) | 0.43 (1.3x) | 5.9 (6.3x) | 0.87 (2.6x) | 14.7 (15.5x) |
| hover/edit strip | 0.27 | 0.1 | 0.34 (1.3x) | 0.2 (2.8x) | 0.42 (1.6x) | 0.3 (3.1x) | 0.46 (1.7x) | 1.2 (13.8x) |

Metal (MacBook), 4 dense bands, before the cull fix (every layer culled every frame, so overstated): jetson CPU base against bands zoom 0.46 / 1.61, full redraw 1x 0.20 / 1.25, 2x 0.40 / 2.99, pan 0.55 / 3.45, drag 0.22 / 1.12, hover 0.05 / 0.88 ms; pic 1.2x to 2.7x. Metal has no timestamp queries in this harness.

The first fold and bands runs culled every layer on every frame while base culls only the layers that are mostly off screen; the tables above use the fixed versions that share base's choice on full redraws (in-place edits cull every layer, because the region draw needs all of them).

## Neon `render.md` Finding 1, point by point

| point | verdict | my number |
|---|---|---|
| 1 Approach (band scratch Rgba8 + vec4 f32 accumulator, fold per slice, one quantization) | changed | built as written (form C). Works only with a vertex snap in the shader; 0 px against snapped full screen. The accumulator is 24 B/px, not 16 |
| 2 Gain, resting coverage 0 MB | confirmed for the resting state | coverage 0 B at rest in forms C and D. Board 20.1 MB and the half-resolution overview stay |
| 2 Gain, transient 14.1 MB (7 bands) | changed | 2.9 MB scratch + 17.7 MB accumulator = 20.6 MB (256 rows); 5.0 + 30.1 = 35.1 MB (436 rows) |
| 2 Gain, accumulator inside L2/LLC | refuted on Intel | 4-band fold 355 to 408 ms GPU (jetson), base 76 to 98 ms |
| 2 Gain, CPU 0.15 to 0.40 ms per zoom, pan, drag frame | refuted | Intel jetson 4-band fold: zoom 5.9, pan 4.5, drag 2.8 ms; RTX zoom 20.0, pan 5.2, drag 2.5 ms; base 1.2 / 0.9 / 0.5 (Intel) and 1.6 / 1.9 / 0.7 (RTX) |
| 2 Gain, in-place edit 0.08 ms CPU, under 0.2 ms GPU | refuted | hover: Intel 1.4 ms CPU, 6.7 ms GPU; RTX 1.3 ms CPU, 0.7 ms GPU; base 0.16 / 2.3 and 0.23 / 0.1 |
| 2 Gain, layer toggle 5 to 12 ms on UHD 770 | refuted | a toggle is a full redraw: 385 ms (jetson fit, 4-band fold) |
| 3 Exactness, band origin makes the fragment arithmetic bit-identical | confirmed for the fragment shader | `d = (pos.xy + band.xy) - anchor` is exact; one band against dense is 0 px |
| 3 Exactness, whole pipeline identical | refuted as written | vertex positions pass the hardware viewport transform: unsnapped bands differ by 1 to 24 px (Intel, RTX) and 5 to 30 px (Metal). The snap fixes it and re-baselines base by 0 to 44 px (plain grid) |
| 3 Exactness, FMA contraction between compute fold and fragment composite | confirmed not a problem on Intel UHD 770, RTX 4070 Ti, PC default | full-size fold 0 px against base on all 11 scenes; Metal not run |
| 3 Exactness, `textureStore` against ROP export | not applicable | the final pass is a fragment pass |
| 3 Exactness, lit and paint | not streamed | both stay dense arrays (lit 4 lanes per slice, paint per painted layer); jetson targets 40.2 MB |
| 3 Exactness, Intel Clear defect | not rerun | every band and fold pass uses Load plus the clear triangle; the 50-run Intel gate was not run |
| 3 Exactness, mirror | not tested | the screen rectangles are flipped as in `compose_board`; no mirror frame was compared |
| 4 Falsifying experiment 1 (0 px on 1 LSB) | falsified as written, repaired with the snap | see Road A |
| 4 Falsifying experiment 2 (CPU under 0.3 ms on zoom and drag, toggle under 16 ms) | falsified | numbers above |
| 5 Where, order of steps | half-resolution overview landed alone: item below | `t3/p014-render-items` |
| 6 Risk, 7 bands against 4 bands | 4 bands measured, 7 not on the PC | 7 dense bands CPU only on Metal; the 7-band fold run was cut because it adds passes to a form that already fails |
| 6 Risk, Intel indirect-draw bug | not retested | `copy_cull_draws` kept; band culls use a view slot per band |
| 7.1 direct 8-bit blending refuted | not tested | |
| 7.2 f16 accumulator refuted | not tested | the accumulator is f32 |
| 7.3 compressed store refuted as primary | not decided by this spike | the streamed forms are not cheaper in CPU than the store's 5.8 to 38.5 ms critic numbers on the full-redraw strips only where the fold's own GPU cost is hidden (RTX, CPU 1.0x); on edit strips they are 4.8x to 9.6x |
| 7.4 unculled per-band geometry refuted | not tested | per-band culls of the layers base culls cost 1.5x to 4.5x CPU in form A |
| 9.1 UHD 770 time of 7 against 4 bands | answered for 4 bands | full redraw GPU 75.7 to 98.4 ms base, 116.9 / 133.3 / 111.7 ms 4 dense bands, 329 to 385 ms fold |
| 9.2 `textureStore` against ROP | not tested | not needed |

## Items on `t3/p014-render-items` (base `v02` `edbad0526`, all default off, settled frames unchanged)

1. `Renderer::cull`: buffers grow by capacity (`caps`: count plus one eighth, rounded to 1024), reallocate only when a count passes its capacity; the per-draw `n` word is rewritten in `start` on a count change. Test `an_edit_that_adds_prims_within_the_room_keeps_the_cull_buffers_and_the_picture_of_a_fresh_renderer` (the reallocation counter is in `Memory.cull_allocations`).
2. Visibility predicate table in `coverage.wgsl`: `VisPred` (layers, any_a, any_b as 128-bit sets, elements) in a 256-entry uniform at shared binding 5; `Look.spare` holds the predicate index plus one (0 = none); `View.visible_layers` and `View.elements` carry what is seen (`Renderer::set_visible_sets`, `Renderer::set_vis_preds`); `FORCE_VISIBLE = 0x40` in the emphasis byte overrides the predicate; the shader tests it in `zoomed_out()`, so the cull pass and every vertex entry honour it. Agreed field for lane pf-edit: write `Look.spare = id + 1` and keep the predicate table in sync; nothing else changes.
3. Page table: layer bind group binding 3 (`page_table`, vertex stage only, because of the eight storage buffers per stage limit); word 0 holds the entry count (0 = identity), entries follow; `physical(index)` maps `(table[page] << 8) | (index & 255)` in `prim_vertex`, `prim_lit_vertex`, `tri_vertex`, `tri_lit_vertex` (the plain entries the tint and lit pipelines use). `Renderer::set_page_table(layer, table)`. The listed entries read physical indices from the cull lists, and the lean lists were sorted by logical index: the scene side has to produce physical chunk ids when it wires this (note for pf-edit).
4. Half-resolution `overview`: taken out of this branch on the orchestrator's ruling (a blurrier margin in gesture frames is a visible change that no gate covers). It lives on `t3/p014-overview-half` (`1043d6126`) until it comes back with side-by-side snapshots.

Tests: `a_visibility_predicate_hides_a_look_until_its_layers_are_seen_and_a_forced_shape_ignores_it`, `a_page_table_that_undoes_swapped_pages_draws_a_tinted_layer_in_its_logical_order`; the render lib suite is 136 passed, 4 ignored on Metal.

## Commands

- Spike tests: `cargo test -p kelvin-render --lib bands_equal_the_dense -- --ignored --nocapture` and `fold_equals_the_dense_array_on_the_corpus`; env `KELVIN_SNAP=1|2`, `KELVIN_BAND_ROWS=n`, `KELVIN_FOLD=1`, `KELVIN_RELEASE_AT=5`.
- Strips: `cargo test --profile perf -p kelvin-render --test attack_cpu -- --ignored --nocapture` with `WGPU_ADAPTER_NAME=intel|nvidia`.
- Logs: `~/kelvin-build/tmp-p014/` was not used; the scratchpad logs are in `/private/tmp/claude-501/.../scratchpad/r2/` (volatile).

## Gates on `t3/p014-render-items`

`cargo check --workspace --all-targets` rc 0; `cargo xtask comments` 0 forbidden in 0 files; render lib suite 136 passed, 4 ignored on Metal. Not run: the new tests on Intel and RTX.

## Merge gates of `t3/p014-render-items` (head measured: `f94bdf2b3`, which is `dd47f3add` plus the merge of `v02` `0c935d397`; docs only)

Binaries built on drive C of the PC (`target-v02-p014`, perf profile) before the orchestrator moved the lane to drive D; every number below comes from those builds, base = `v02` `0c935d397` built in the same target directory.

(a) The four new tests on the PC: Intel UHD 770 4 passed, RTX 4070 Ti 4 passed (`cargo test -p kelvin-render --lib`, debug).

(b) Six-image pixel gate (`--scene board` and `board-dark`, jetson, video, pic_programmer, 1440x900 at scale 2, release binary of the app, everything at its default): 0 of 5,184,000 differing pixels in all 6 images on Intel and in all 6 on RTX (12 comparisons).

(c) Strips against base on jetson, 2880x1744 (`attack_cpu`, best of 5 per frame, medians in ms; Intel CPU/GPU base to items):

| strip | Intel CPU | Intel GPU |
|---|---|---|
| zoom | 1.263 to 1.383 | 89.5 to 90.5 |
| full redraw 1x | 0.777 to 0.658 | 75.9 to 75.5 |
| full redraw 1.5x | 0.837 to 0.729 | 99.3 to 98.0 |
| full redraw 2x | 1.370 to 1.003 | 100.8 to 98.1 |
| pan | 1.581 to 1.599 | 8.54 to 8.44 |
| drag | 0.650 to 0.606 | 84.9 to 83.6 |
| hover | 0.294 to 0.191 | 2.91 to 2.12 |

On RTX the first run showed items slower on six strips (hover CPU 0.086 to 0.197, full redraw 2x GPU 3.9 to 6.1). I ran base and items interleaved, three rounds of 7 repeats each; the medians of the three rounds (base / items, ms): GPU equal on every strip (zoom 2.89/2.91, redraw 1x 2.47/2.47, 1.5x 3.52/3.53, 2x 3.89/3.91, pan 0.835/0.849, drag 4.01/4.01, hover 0.098/0.077), one stray 20.5 ms GPU sample in items round 3 at 1.5x (not repeated in the other two rounds). CPU: zoom 1.227/1.248, redraw 1x 0.683/0.725, 1.5x 0.719/0.731, 2x 1.335/1.528, pan 1.577/1.649, drag 0.593/0.689, hover 0.165/0.170. The first RTX run was noise from the loaded PC. The CPU of the drag strip is 0.06 to 0.1 ms above base in all three rounds (0.564 to 0.606 base, 0.621 to 0.702 items) and the CPU of the 2x redraw 0.1 to 0.2 ms above: small, repeatable, and not explained yet; the GPU side is equal.

(d) The half-resolution overview. The caller is `Renderer::keep_overview`, called by `render_layers` after every frame that ends in a whole board (a full redraw, a settled in-place edit, a compose from kept coverage). It keeps a whole-board snapshot of the last settled view; `composite` draws it under the board while a gesture shows the board warped to the camera of the moment (`self.camera != board.camera`): the pixels outside the board texture's reach, when the user zooms out or pans away from the settled view, show that snapshot instead of the background. The user sees that margin made from a snapshot with half the pixels along each axis (bilinear 2x2 average of the board) where it was a 1:1 copy: during a zoom out or a pan that leaves the settled view, for as long as the exact redraw takes to arrive. No settled frame uses the overview, and the pixel gate above (b) is the proof for the default frames: 0 of 5,184,000 in 12 images. The transient frames of a gesture are not covered by a pixel gate; they change (blurrier margin). It saves 15.1 MB at 2880x1744 (20.1 to 5.0 MB). If the transient change is not wanted, the cut can go back out without touching the other three items.

### The RTX CPU gap of the drag strip and the 2x redraw (the orchestrator's merge blocker)

Cause: the measurement, not the code. The PC is an i9-13900K (8 fast and 16 slow cores) and was building for other lanes; an unpinned `attack_cpu` run lands on either kind of core. The same binary measured three times varied by up to 70 % on CPU (drag, base 0.43 to 0.66 ms; items 0.38 to 0.71).

Check that rules the new bindings out: a build with a switch that removes the page table binding and the predicate binding (experiment only, `t3/p014-variants`, never merged), unpinned, three rounds: no configuration separates from the spread of the others. Then base, items and items-without-both pinned to the fast cores (`ProcessorAffinity 0xFFFF`), same strip order in every process, three rounds of 7 repeats, RTX, jetson 2880x1744, CPU ms, median and range:

| strip | base | items | items without both bindings |
|---|---|---|---|
| zoom | 0.565 (0.51-0.76) | 0.600 (0.53-0.66) | 0.639 (0.57-0.73) |
| full redraw 1x | 0.192 (0.18-0.25) | 0.251 (0.23-0.26) | 0.253 (0.23-0.29) |
| full redraw 1.5x | 0.368 (0.24-0.41) | 0.392 (0.34-0.40) | 0.327 (0.25-0.39) |
| full redraw 2x | 0.713 (0.47-1.23) | 0.674 (0.61-0.68) | 0.646 (0.62-0.66) |
| pan | 0.715 (0.58-0.73) | 0.637 (0.60-0.65) | 0.587 (0.56-0.69) |
| drag | 0.310 (0.23-0.38) | 0.295 (0.27-0.33) | 0.341 (0.25-0.42) |
| hover | 0.062 (0.06-0.07) | 0.060 (0.06-0.06) | 0.064 (0.05-0.07) |

The drag strip and the 2x redraw are at or under base. GPU is equal on every strip. The one strip above base is the 1x redraw (+0.06 ms, with base's own range reaching 0.25); the build without both bindings shows the same value, so it is not them, and it is inside what the same binary moves between rounds. `vis_preds` is written only by `set_vis_preds` (never on the default path) and the `View` words travel in the one view write that every frame already makes.

## 522 MB, step (a): coverage only for layers with something in view (`t3/p014-view-channels`)

A layer gets a coverage channel only while one of its items can reach the window: per item bounds, with the proven-empty rectangle kept per layer so that a pan rescans a dropped layer only when the window leaves it. Knockout, tinted and image layers always keep theirs. Settled pixels are unchanged.

Allocation: the main array is sized when it is first made and resized only on the rest frame. Slices needed mid-gesture go to a second array (`more_coverage`). Reallocating the whole array mid-pan took 96 ms of CPU on the UHD 770 (17 ms on the RTX 4070 Ti); the second array takes that pan frame to 2.0 ms and 0.8 ms. Creating an array on the UHD 770 costs about 1.1 ms per 20 MB slice (30.7 ms for 522 MB).

Composite: the slice's array is the sign of its index, and a pipeline constant removes the second read while no second array is held. A `textureNumLayers` query inside the loop had cost 6 ms of GPU per full redraw on the UHD 770 (75.4 to 81.3 ms); a branch alone cost 1.5 ms.

Coverage bytes, 2880x1744, without and with (a), Mac:

| view | jetson | pic_programmer |
| --- | --- | --- |
| fit | 522.4 / 522.4 | 180.8 / 180.8 |
| 2x | 522.4 / 482.2 | 200.9 / 180.8 |
| 4x | 542.5 / 421.9 | 200.9 / 120.5 |
| 8x | 542.5 / 361.6 | 200.9 / 120.5 |
| 32x | 562.5 / 200.9 | 200.9 / 80.4 |

## 522 MB, step (b): rejected forms

- Copy form (full-screen scratch, bit copy of each slice's rectangle into an atlas): exact, but the copy alone costs p50 11.4 ms (p95 11.8) at jetson fit on the UHD 770, 4.5 ms at 0.5x, 19.9 ms at 2x. The orchestrator's bar was under 1 ms. RTX 4070 Ti: 6.7 / 0.38 / 0.95 ms.
- Whole-pixel viewport offset: 1 to 24 px differ on jetson (UHD 770 and RTX), 5 to 30 on Metal. The source is the fixed-function viewport transform rounding vertex positions from a different float sum, not a shader input.

What remains exact and copy-free is a rectangle anchored at the top left (today's viewport, a smaller target): `t3/p014-trim`.

## 522 MB, step (b): the anchored trim (`t3/p014-trim`, measured at `e7d403cc9`)

Slices whose layers all end above and left of one smaller size go to a third array. One trimmed size is used, only where it saves at least two full slices. Six-image gate against `v02` `3270d3098`: 0 differing pixels in 12 of 12. Lockstep tests at `a74bdcacf` (test-only commit on top): pass on the UHD 770 and the RTX 4070 Ti; both require the two sides to come to rest and to agree there. In the 200 ms split case the trimmed side rests after 14 still frames on the RTX and 7 on the UHD 770, the whole-slice side after 1.

Coverage MB on the PC, jetson and pic_programmer, 2880x1744, identical on both adapters:

| view | jetson | pic_programmer |
| --- | --- | --- |
| fit | 436.5 (522.4 whole, 22 slices trimmed) | 180.8 (no trim) |
| 0.5x | 284.3 (24 trimmed) | 110.9 (180.8 whole) |
| 2x | 502.3 (none trimmed, one spare slice held) | 180.8 |
| 32x | 221.0 | 80.4 |

UHD 770, jetson, three rounds pinned to the P cores, median frame in ms, base then trim: zoom strip GPU 84.5 to 88.4 (worst CPU frame 26.6 to 53.2), full redraw at 1x GPU 74.7 to 76.8, drag GPU 67.2 to 69.7, full redraw at 2x 95.1 to 95.4, pan 7.0 to 7.2, hover 2.2 to 2.3.

## Single-frame snapshots at 2x show an empty canvas on an integrated GPU

Not a fault in a running app. The first picture of a scene is split into parts when its estimated draw is over the frame budget (`renderer/frame.rs`, `opening`, since `d7e3d1244`), and `--snap` without `--at` renders one frame. On the UHD 770, pic_programmer at 1440x900 and scale 2 is empty after 1 and 2 frames and complete after 3 (`--at 0.034`); scale 1 and the RTX 4070 Ti are complete in 1. A running app keeps asking for frames while the renderer reports `pending()`. Snapshot commands that judge the canvas pass `--at 1`.

## Later

- Full redraw on the UHD 770, about 75 ms at jetson fit. Not measured per pass: `spike/redraw` holds a timestamp test (`the_gpu_time_of_each_pass_of_a_full_redraw_is_listed`) that has not run on the PC. Size and gain unknown.
- Resting coverage of 0 bytes (`t3/p014-rest`, `af71a3dc7`, unmerged): gives back a rested or hidden canvas's coverage. Measured as form D above: the interaction peak does not change, and the first frame after a rest costs 47 to 67 ms of CPU on the UHD 770.
