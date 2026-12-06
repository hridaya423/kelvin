# Coverage tile store

## Problem

The 2D renderer keeps one byte of coverage per pixel per visible layer, in an `Rgba8Unorm` array with four layers to a slice. Most of it is zero. The array must outlive the frame, because hover, net highlight, drag and edit rasterize only the changed layers and recomposite all of them (`docs/progress/v02-p004.md`, step 3 audit).

## Measurements

A throwaway counter in the app read the array back after a settled redraw, 1440x900 at scale 2 (target 2880x1744, 45x28 = 1260 cells of 64x64 per layer). "Dense" is today's array.

| Board, zoom | Layers | Dense bytes | Occupied tiles | Tile bytes | Cells any layer uses | Layers per cell, median / max |
| --- | --- | --- | --- | --- | --- | --- |
| jetson, 160% (open) | 100 | 502,272,000 | 25,339 | 103,788,544 | 945 | 23 / 58 |
| jetson, 1218% | 106 | 542,453,760 | 16,788 | 68,763,648 | 1260 | 12 / 29 |
| jetson, 20815% | 109 | 562,544,640 | 12,179 | 49,885,184 | 1260 | 9 / 16 |
| pic_programmer, open | 36 | 180,817,920 | 5,414 | 22,175,744 | 796 | 3 / 20 |
| pic_programmer, 5 steps in | 39 | 200,908,800 | 4,398 | 18,014,208 | 1260 | 3 / 12 |
| pic_programmer, 12 steps in | 39 | 200,908,800 | 2,078 | 8,511,488 | 1260 | 2 / 2 |

Can the CPU predict the occupied cells before drawing? Both tries failed:

| Prediction | jetson tiles at the three zooms | CPU time |
| --- | --- | --- |
| 64-item chunk bounds (`renderer/chunks.rs`) | 56,188 / 111,788 / 115,920 (2.2x to 9.5x real) | negligible |
| Every item's own bounding box | 26,255 / 19,878 / 13,635 (1.04x to 1.18x real) | 42 / 29 / 28 ms, one thread |

Chunks hold items in insertion order, so their boxes span the board. Item boxes are tight but cost several frames on every zoom step. **The GPU has to find the occupied cells after rasterizing.**

## Data layout

- **Scratch:** one `Rgba8Unorm` slice at target size (20,090,880 bytes at 2880x1744). Rasterization happens here with today's pipelines, viewport and view uniforms.
- **Pool:** an `R8Unorm` 2D array, 2048x2048 per slice, 1024 tiles and 4 MiB per slice. A tile is one layer's 64x64 cell. Cells are aligned to the target, so a texel maps 1:1 to a pixel.
- **Table:** a storage buffer, `u32` tile index per (tone, cell): 504 KB for 100 tones.
- **Masks:** per cell, 128 bits naming the tones that have a tile. The CPU supplies a second mask of knockout tones.
- **Free list:** a storage buffer with an atomic count.

## Compaction

After each slice is rasterized, three steps run:

1. Compute: for each cell and lane, is any texel nonzero?
2. Compute: for each occupied (tone, cell) without a tile, pop one from the free list, write the table and mask, and append a copy job. For an empty one with a tile, push it back. Write an overflow flag if the list runs dry.
3. One instanced indirect draw copies each job from the scratch to its pool tile (`textureLoad` of one lane into an `R8Unorm` attachment, no blend).

The indirect arguments need the Intel D3D12 workaround that `cull` already has (draw from a copy of the arguments).

## Composite

The fragment shader walks the set bits of `mask | knockout` in tone order, reads the table entry, and loads one texel from the pool. The loop body is today's: same `over`, same group accumulation, one conversion to 8 bits at the end.

Per fragment today: one `textureLoad` per slice (25 to 28 on jetson). Tiled: 4 to 8 mask words, then one table read and one `textureLoad` per layer present in the cell: median 23 at open, 9 when zoomed in. At open this is about as much work as today; zoomed in it is less. Measure it at step 2 below.

## Each path

| Path | With tiles |
| --- | --- |
| Full redraw | free every tile; per slice: clear the scratch, rasterize four layers, compact |
| Split redraw | the same over several frames; the scratch is free again after each slice's compaction. Bands composite from the pool |
| Pan strips | free every tile (old coverage is already unused: `slices_key = None`); rasterize and compact the strip cells only; composite the strips |
| In-place redraw | rasterize the changed layers into the scratch inside the damage rectangle; compaction copies only pixels inside the rectangle, into the layer's tile (new tiles zeroed first); a tile that becomes all zero is freed |
| Recompose | composite from the pool |
| Layer toggle | full redraw, as today (the tone list changes); a hidden layer takes no tile |
| Zoom | full redraw |

`lit` and `paint` stay dense: both are already sized to the layers that need them.

## Capacity, eviction, worst case

A tile lives until a full redraw, a pan, or an in-place redraw that empties it. The pool does not shrink while its canvas is shown; `release_targets` drops it.

The CPU cannot know the count before a full redraw, so:

- **Full redraw:** size the pool at the last count plus half. Copy the overflow flag and count back, and swap the new board in only when they arrive, one to three frames later. The old picture stays up meanwhile, as it does during a split redraw today. On overflow, grow and draw again. **This adds latency to zoom and layer toggles.** It is the main cost of the design and the thing to decide before building.
- **In-place and pan strips:** never wait. The CPU keeps an upper bound (count so far plus rectangle cells times changed layers, a few thousand tiles at most). Above capacity, take the full-redraw route.
- **Worst case:** every cell on every layer is 100 x 1260 x 4096 = 516 MB, more than dense. When the count says tiles plus scratch exceed three quarters of dense, draw that view with the dense array, which is today's code.

The alternative without the readback latency is the per-item CPU estimate, spread over worker threads. It costs 28 to 42 ms single-threaded on jetson and has not been tried threaded.

## Why settled frames stay identical

1. Rasterization is unchanged: same target size, viewport, uniform, pipelines and blend.
2. The copy loads UNORM8 and stores UNORM8 with no blend, and the composite still reads coverage with `textureLoad`.
3. A tone with no tile in a cell has zero coverage there. `over` returns `under` for zero coverage, for normal, diff, tinted and image layers.
4. Knockout tones are visited in every cell, with or without a tile: a group takes its colour from the last add tone seen and is applied at its last tone, empty or not.
5. The composite runs once over all layers, so rounding to 8 bits still happens once.
6. A board swaps in only after its overflow flag reads clear.

Highlight coverage must be a subset of layer coverage (point 3 skips its read). Step 2's test checks that.

## VRAM

Coverage plus scratch, from the table above:

| Board, zoom | Today | Tiled (tiles rounded up to 4 MiB slices, plus scratch) |
| --- | --- | --- |
| jetson open | 502 MB | 25 slices 105 MB + 20 MB = 125 MB |
| jetson 1218% | 542 MB | 17 slices 71 MB + 20 MB = 91 MB |
| jetson 20815% | 563 MB | 12 slices 50 MB + 20 MB = 70 MB |
| pic open | 181 MB | 6 slices 25 MB + 20 MB = 45 MB |
| pic 12 steps in | 201 MB | 3 slices 13 MB + 20 MB = 33 MB |

The table, masks and job list add under 1 MB. Headroom of half again raises jetson open to about 180 MB.

## Order of work

Each step leaves the app correct.

1. **Occupancy compute only.** Run step 1 of compaction after today's dense redraw and check it against a readback in a test. No rendering change.
2. **Masks drive the composite on the dense array.** The composite visits `mask | knockout` and still reads the dense array. Byte equality with today on the headless suite and the 44-case snapshot set proves the order and knockout rules. Time the composite.
3. **Pool, table and copy for full redraws, behind a test switch.** Include the overflow flag and the delayed board swap. Byte equality again. The app still ships dense.
4. **Split, recompose, pan strips** on the pool.
5. **In-place redraws** on the pool, with the capacity bound. Measure hover.
6. **Turn it on** with the dense fallback, count the memory in `Renderer::memory`, delete the switch.
