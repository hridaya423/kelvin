# Plan 014: Per-layer coverage tile store (2D coverage VRAM on jetson: 502 MB to about a quarter, same pixels)

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and read its output before the next step. Read
> `docs/briefs/v02-fix-lanes.md` first: it has the machine, build and proof
> rules, and it wins over this file's command names. Your lane name is `p014`.
> Do not edit `plans/README.md`.
>
> **Drift check (run first)**:
> `git diff --stat a5a5909e7..HEAD -- crates/render/src/renderer crates/render/src/shaders/composite.wgsl`
> This plan was written at `a5a5909e7`. The follow-up of plan 004 (lane p004)
> merges before you start and edits `passes.rs` and `frame.rs`. Compare the
> "Current state" facts below against the live code. A moved line is not a
> mismatch. A changed fact (a second writer of the coverage array, a second
> reader, a changed composite loop) is: write it in your progress file and
> adapt the step, keeping the design of this plan.

## Status

- **Priority**: P1
- **Effort**: L
- **Risk**: HIGH (renderer core; the gate is pixel identity)
- **Depends on**: plan 004 and its follow-up (same files)
- **Category**: perf, memory
- **Planned at**: commit `a5a5909e7`, 2026-12-05

## Why this matters

The 2D renderer keeps one byte of coverage per pixel per visible layer in a dense texture array, four layers per RGBA slice. On `jetson-agx-thor-baseboard` at 2880x1744 with 100 visible layers that is 25 slices: 2880 x 1744 x 25 x 4 = 502,272,000 bytes of VRAM, held for as long as the board is shown. Most of it is zeros. Measured by lane p014 in step 1 (103 layers, fit view at 10.24 px/mm): 20,576 of 129,780 tiles of 64x64 hold any coverage. The count of 14,563 that the first version of this plan used was wrong for this view.

Plan 004 tried to shrink the array by drawing slices in chunks and failed for a good reason: the array must persist per layer between frames. Hover, drag and net highlight rasterize only the changed layers and recomposite all layers inside the damage rectangles, and the composite is not plain alpha-over (knockout groups, difference layers, one rounding to 8 bits at the end).

This plan keeps per-layer coverage across frames but stores only the tiles that can hold coverage. Expected on jetson, all layers shown, fit view: one 20,090,880 B scratch slice, the atlas pages for at most 1.12 times the truly covered tiles, and a table of about 0.5 MB. With 64-pixel tiles that is about 125 MB instead of 502 MB; the exact figure follows from the tile size that step 1b picks. A schematic like pic_programmer's goes from 140,636,160 B to about 33 MB. The composite also gets cheaper: today it fetches 25 texels per pixel before it knows a pixel is empty; with the store it reads 4 mask words per pixel and then only the layers present in that tile.

The bar: every settled frame is pixel-identical to the frame before this plan, on both adapters of the PC and on Metal. No number in this plan may be relaxed to "about the same".

## Current state (verified at `a5a5909e7`)

- `crates/render/src/renderer/buffers.rs:109-137`: `Coverage::new(device, size, slices, format, label)` makes one `D2Array` texture with a `D2Array` sample view and one `D2` view per slice. Used for three arrays: `coverage`, `lit`, `paint`.
- `crates/render/src/renderer/frame.rs:46-57`: `slices = visible.len().div_ceil(4).max(1)`; the array is remade when `capacity` changes or `slices` grows, which sets `new_targets`.
- `crates/render/src/renderer/frame.rs:94-122`: one `Tone` per visible layer. `head = [slice, lane, lit_slot, mode]` with `slice = channel / 4`, `lane = channel % 4`, `channel` = position in `visible`. `run = [count, plain, 0, 0]` on the first tone of each slice.
- **One writer**: `passes.rs` `draw_coverage_of(encoder, visible, slices, hidden, culled, regions, only)`. One render pass per slice. `whole = only.is_none() && matches!(regions, [(_, None)])`; a whole draw uses `LoadOp::Clear`, every other draw uses `LoadOp::Load` and clears the lanes it redraws inside each scissor (`clear_pipeline` or `clear_masked[mask]`). Lane `k` of a slice is written through pipelines with `ColorWrites` of one channel and `Max` blending (`mod.rs:365-427`).
- **One reader**: `shaders/composite.wgsl`, binding 2, bound in `mod.rs:694-725` (`draw_composite`). The loop:

```wgsl
while i < place.layer_count {
    let run = tones[i].run;
    let texel = textureLoad(coverage, px, tones[i].head.x, 0);
    let end = i + u32(run.x);
    if run.y != 0 && all(texel == vec4<f32>(0.0)) { i = end; continue; }
    for (; i < end; i += 1u) {
        let head = tones[i].head;
        var cover = vec2<f32>(lane_of(texel, head.y), 0.0);
        if head.w == 0 && cover.x <= 0.0 { continue; }
        if head.z >= 0 { cover.y = lane_of(textureLoad(lit, px, head.z / 4, 0), head.z % 4); }
        let tone = tones[i];
        if head.w == 0 { out = over(out, tone, cover, px); continue; }
        if head.w == 1 { group = ...; group_tone = i; } else { group = group * (1.0 - cover.x); }
        if tone.paint.z != 0 { out = over(out, tones[group_tone], group, px); group = vec2<f32>(0.0); }
    }
}
```

  `px` is clamped to `place.used - 1` and flipped in x when `place.mirror != 0`, before any load. A plain layer (`head.w == 0`) with zero coverage does nothing. A knockout layer (`head.w != 0`) runs its group logic also with zero coverage.
- The four paths of `render_layers` (`frame.rs`) and when coverage must be valid:
  - **Full redraw** (`frame.rs:317-362`, `reuse == None`): every slice drawn whole, then `compose_board`. Sets `slices_key = Some(key)`: the array is valid for this view.
  - **Pan with reuse** (`reuse == Some(d)`): only the strips from `strips(d, size)` are drawn and composited; the composed board is shifted by `shift_board`. Sets `slices_key = None`: the array is stale outside the strips and nothing may read it until the next full redraw.
  - **Split redraw** (`frame.rs:259-316`, `pending`): slices drawn whole over several frames, then composited in bands into the spare board. `slices_key = None` from the start, `Some(pending.key)` at the end. While `pending` is set, `composite()` draws 0 layers.
  - **In-place redraw** (`in_place.rs:7-62`, needs `slices_key == key`): per damage region, `draw_coverage_of(..., &[(offset, Some(region))], Some(changed))` draws only the changed layers inside the region; then `compose_board` recomposites all layers inside the regions.
  - Two more readers of a valid array: the recompose path (`frame.rs:219-227`) and `composite()` with no ready board (`mod.rs:621-629`).
- `renderer/chunks.rs`: per layer, a bound per 64 primitives (`CHUNK = CULL_GROUP = 64`) and per 64 chunks. `Chunks::near(kind, views, into)` lists the chunks that can touch a clip rectangle; the padding is `NEAR_PAD_PX + CROSS_ARM * point_px + 1e-5 * distance`. The GPU cull only sees chunks from this list (`passes.rs:275-290`), so "a primitive draws nothing outside its bound plus this padding" is an invariant the renderer already depends on. While something is dragged (`self.moved_by != [0, 0]`) the list is every chunk, because the shader shifts moving primitives by the `moved` uniform (`coverage.wgsl` `placed`, `placed_tri`).
- The CPU copies of the primitives stay alive (`scene.layers[i].prims.items`, `.tris.items`); `render_layers` receives `scene: &Scene`. jetson: 2,874,154 primitives (44,909 chunks) and 569,203 triangles (8,894 chunks).
- `renderer/memory.rs`: `Memory { coverage: [u32; 3], targets, buffers }`, `coverage_bytes()`, `release_targets()`. Readers: `crates/app/src/canvas/compositor.rs:56` (the `canvas: gpu memory:` log line) and the parked-tab test in `crates/render/src/headless.rs:499-512`.
- `lit` and `paint` are separate `Coverage` arrays. This plan does not change them.
- Lane p004 may have left a note `docs/plans/coverage-tile-store.md` with measured tile occupancy at three zoom levels. Read it if it exists. Its numbers are inputs. Where its design differs, this plan wins.

## Design

### Data

- **Grid**: the screen in tiles of `TILE` pixels. Step 1b measured and picked `TILE = 32` (atlas bytes at 32 are 0.72 to 0.76 of those at 64 on jetson at fit and 4x). The formulas below are written for 64; with 32 a page of 4096 x 1024 pixels holds 4,096 slots, the shifts and masks change with it, and jetson has 4,950 tiles per layer at 2880x1744 (90 x 55). `cols = size.0.div_ceil(64)`, `rows = size.1.div_ceil(64)`, `tile = ty * cols + tx`, in the unmirrored pixel space the composite already uses for `px`. The grid follows `size` (the used size), not `capacity`.
- **Scratch**: one `Rgba8Unorm` 2D texture of `capacity` size, usages `RENDER_ATTACHMENT | TEXTURE_BINDING | COPY_SRC`. It replaces the array as the target of `draw_coverage_of`. It holds one slice (four layers in four lanes) at a time and has no meaning between passes.
- **Atlas**: one `R8Unorm` `D2Array` texture, usages `RENDER_ATTACHMENT | TEXTURE_BINDING | COPY_SRC | COPY_DST`. A page is 4096 x 1024 pixels: 64 x 16 slots of 64x64, 1,024 slots, 4,194,304 B. Slot `s`: `page = s >> 10`, `col = s & 63`, `row = (s >> 6) & 15`. If a redraw needs more pages than `device.limits().max_texture_array_layers`, the page height doubles (32, 64, 128 slot rows) until it fits; the row shift travels in the table header. A unit test covers the slot arithmetic for every height.
- **Slots on the CPU**: per layer index (the index into `self.layers`, stable across visibility changes) a `Vec<u32>` of `cols * rows` entries, `0` = no tile, else `slot + 1`. An allocator: bump counter plus a free list, `reset()` at every full redraw.
- **Table on the GPU**: one read-only storage buffer of `u32`, written from the CPU slots:
  - words 0..4: `cols`, `tiles`, `words` (mask words per tile, `visible.div_ceil(32)`), page row shift;
  - then `tiles * words` mask words: bit `i` of tile `t` is set when channel `i` (position in `visible`) must be visited at tile `t`: it has a slot there, or it is not plain (`mode != 0`);
  - then `visible * tiles` slot words, `[i * tiles + t]`, same `0` or `slot + 1`.
- **Blit**: a new pipeline (new file `shaders/tiles.wgsl`) that copies rectangles from the scratch into atlas pages. Target `R8Unorm`, no blending. Instance data comes from a vertex buffer with `step_mode: Instance` (two `Uint32x4`: source x, source y, destination x, destination y; width, height, lane, 0), drawn as a 4-vertex strip. The vertex stage places the destination rectangle on the page in pixels; the fragment stage does `textureLoad(scratch, vec2<i32>(position.xy) + offset, 0)` and returns the lane. Use a vertex buffer and `buffer.slice(range)`, not `instance_index` with a first instance: the first instance is then always 0 on every backend.

### Composite

```wgsl
let tile = u32(px.y >> 6) * cols + u32(px.x >> 6);
for (var w = 0u; w < min(words, (place.layer_count + 31u) / 32u); w += 1u) {
    var bits = table[4u + tile * words + w];
    while bits != 0u {
        let i = w * 32u + countTrailingZeros(bits);
        bits &= bits - 1u;
        let head = tones[i].head;
        let slot = table[slots_at + i * tiles + tile];
        var cover = vec2<f32>(0.0);
        if slot != 0u { cover.x = textureLoad(atlas, slot_origin(slot - 1u) + (px & vec2<i32>(63)), i32(page_of(slot - 1u)), 0).r; }
        if head.w == 0 && cover.x <= 0.0 { continue; }
        ... the body of today's inner loop, unchanged, from the `head.z` line on ...
    }
}
```

`over()`, the group logic, the final `to_linear` and the output stay byte for byte.

### Occupancy (which tiles a layer may touch)

Computed on the CPU, conservative: a tile outside the set must have zero coverage. Rule, per layer, per kind (primitives, triangles), for a list of screen rectangles (the whole screen, the pan strips):

1. Walk the group bounds and chunk bounds with the predicate of `Chunks::near`, unchanged, to find the chunks that can touch the rectangles.
2. **Item padding comes from the shader, not from `near`.** (As built in step 1b: the box bounds where each fragment function can be non-zero, which is tighter than what the vertex stage emits, because the vertex stage emits an oversized triangle and the fragment stage discards outside the support. The derivation per kind is in `docs/progress/v02-p014.md`.) `near` pads every item by `NEAR_PAD_PX + CROSS_ARM * point_px`; that is right for a cull list and far too wide for tiles (on a sheet scene, where `lod_scale` is 1.0, it marked 27,955 tiles where 1,364 hold coverage). A fragment exists only inside the quad or triangle that the vertex stage emits. For each kind (`segment_vertex`, `arc_vertex`, `disc_vertex`, `rect_vertex`, `cross_vertex`, the lean path, `tri_out`), compute on the CPU the screen box of what the vertex stage emits, from the same inputs (view scale, `min_line_px`, `point_px`, the pads written in the shader), and add 2 pixels of slack for float differences. Write the derivation per kind in the progress file, with the shader lines it rests on. Only crosses carry the arm term.
3. Chunk shortcut: a chunk whose padded bound covers at most `CHUNK_TILES` tiles marks them all without a walk. Its padding must cover every item in it: keep per chunk what the padding needs to know (for example whether the chunk holds a cross), computed where the chunk bounds are computed. Otherwise walk the chunk's 64 items.
4. A segment or a triangle whose box covers more than `EXACT_ABOVE` tiles (32; step 1c measured 8 and 32: tile counts within 2.6% of each other, and 8 costs 12 to 24% more time at fit) marks only the tiles that its padded shape can touch: for a segment, the tiles whose rectangle is within the padded half width of the centre line; for a triangle, the tiles not fully outside one of its three padded edges. Short items keep the box, so the cost stays with the long ones. (Measured in step 1b with the exact test on every item: occupancy over truth falls from 1.392 to 1.013 on jetson at 32x, at four times the CPU; the limit of 8 tiles keeps the gain where items are long and the cost off the fit view.)
4a. A bound marks only tiles in which it overlaps a drawn rectangle. `NO_BOUND` marks every tile of the rectangles. `EMPTY_BOUND` marks nothing.
5. While `self.moved_by != [0, 0]`, every bound is joined with itself shifted by `moved_by` (in `i64`, an overflow counts as `NO_BOUND`). This covers the shader's `placed`.
6. A layer with `hidden[i]` gets no tiles (it is not drawn today either).
7. Layers run on `std::thread::scope` threads when the call would walk more than 300,000 items, on at most 8 threads (step 1c: starting 32 empty threads costs 1.1 to 1.2 ms, 8 cost about 0.4 ms).

In the in-place path there is no occupancy walk: every tile that meets a damage region is allocated for every changed layer.

### How each path uses the store

- **Full redraw and split redraw**: `reset()` the allocator before the first slice. Then per slice, in the frame that draws the slice: compute the occupancy of its four layers over the whole screen and give every marked tile a slot (so a split redraw spreads the CPU work over its frames, as it spreads the GPU work); scratch pass (`LoadOp::Clear`, the same draws as today); blit passes, one per atlas page that the slice's tiles touch, `LoadOp::Load`, one instance per tile, whole tiles clipped to `size`. Write the table at the end of each call with the slots made so far; nothing composites before the last slice.
- **Pan with reuse**: the same, with occupancy limited to the tiles that meet the strips. The store then holds only strip tiles, exactly as the array is stale outside the strips today; `slices_key = None` already keeps every other reader away.
- **In-place**: before any pass is encoded, allocate the missing tiles of every changed layer under every region. Per region and slice with a changed lane: scratch pass (`LoadOp::Clear`, the changed layers only, scissor = region), then blit. A tile that had a slot before this call: one instance for `tile ∩ region`. A tile that got its slot in this call: its first instance is the whole tile (clipped to `size`); later regions add `tile ∩ region`. Write the changed layers' slot rows and the mask words once, after all regions.
- **Atlas size**: `wanted(n) = (n + 512).div_ceil(slots per page).max(1)` pages. The store remembers `need`, the slot count of the last finished full redraw. Before the first slice of a full redraw: keep the atlas when `wanted(need) <= pages <= wanted(need) + 1`, else make a new one with `wanted(need)` pages (1 page when there is no `need` yet; no copy, everything is blitted again). Whenever the free slots do not cover the tiles of the next slice or of an in-place call: make an atlas with twice the pages, or the pages the call needs if that is more, and copy the old pages with `copy_texture_to_texture` (the `lit` array does this in `frame.rs:65-75`); the copy is encoded after the blits already encoded into the old atlas and before the next blit. After the last slice of a full redraw: when `pages > wanted(count) + 1`, make an atlas of `wanted(count)` pages and copy the used pages into it (a full redraw hands out slots from 0 upward, so the used slots are the first `count`). A scene at rest after a full redraw therefore holds at most `wanted(count) + 1` pages.
- A tile that an edit empties keeps its slot until the next full redraw. That is correct (its texels are zero) and bounded by the swept area of the edit.

### Rules that prevent the known traps

- **One write per buffer range per call.** `queue.write_buffer` data lands before the encoder runs, so two writes to one range in one `render_layers` call show only the last one to every pass. Every blit of a call takes its own range of the instance buffer. The table is written once per call, with its final content. The existing code does the same for view uniforms (`VIEW_STRIDE` slots).
- **Allocate before a slice's passes.** The slots of a slice (or of an in-place call, for all its regions) are assigned, and the atlas is grown, before the first pass of that slice (or call) is encoded.
- `composite_bind = None` whenever the atlas or the table buffer is replaced.
- New passes take `timestamp_writes` the way the coverage pass does at your starting commit (`self.render_stamps()` after plan 004).
- No Rust comments. New Rust files stay under 1,000 lines; `mod.rs` is at 841 lines, so the store goes into new files.

### Why the pixels cannot change

1. **Raster**: the scratch pass issues the same draws with the same view uniform, viewport, scissor, pipelines and `Max` blending into an `Rgba8Unorm` target of the same size. Inside every region the texel bytes equal today's. `LoadOp::Clear` replaces the lane clears; both give zero before the draws.
2. **Blit**: an `Rgba8Unorm` lane value `k / 255` written to `R8Unorm` rounds back to `k`. A pixel-aligned rectangle covers exactly its pixels.
3. **New tile in the in-place path**: the tile had no slot, so the layer's coverage in it was zero. An edit changes nothing outside its damage regions. The scratch is zero outside the scissor. So a whole-tile blit writes the true coverage.
4. **Composite**: a layer is visited when it has a slot at the tile or is not plain. A plain layer without a slot has `cover.x == 0`, which today hits `continue`. Visited layers run in the same order with the same arithmetic. A knockout layer without a slot runs with `cover.x == 0.0`, as it does today on a zero texel.
5. **Occupancy**: it uses the predicate that culling uses. Step 1 also checks it against the real rasterizer.

Point 5 is where a reviewer will attack. Treat the truth test of step 1 as the foundation of the whole plan.

## Commands you will need

| Purpose | Command |
| --- | --- |
| Check | `~/kelvin-build/pc-sh p014 'cargo check -p kelvin-render -p kelvin-app --all-targets'` |
| Render tests | `~/kelvin-build/pc-sh p014 'cargo test -p kelvin-render'` |
| One test | `~/kelvin-build/pc-sh p014 'cargo test -p kelvin-render tiles'` |
| App binary | `~/kelvin-build/pc-sh p014 'cargo build --bin kelvin-app'` |
| Comments gate | `~/kelvin-build/pc-sh p014 'cargo xtask comments'` |
| Second adapter | prefix the app or test command with `WGPU_ADAPTER_NAME=NVIDIA` (default on the PC: Intel UHD 770) |
| Metal | `~/kelvin-build/lane-cargo p014 test -p kelvin-render tiles` (step 6 only; delete `~/kelvin-build/target-p014` after) |

Pixel harness of lane p004, on the PC under `D:/kelvin/build/tmp-v02-p004` (copies of the scripts on the Mac: `~/kelvin-build/tmp-p004/`): `snaps.sh <tag> <exe>` renders 44 cases of `pic_programmer` and `jetson-agx-thor-baseboard` at 1440x900 scale 2; `paths.sh <tag> <exe>` renders pan, hover, drag, edit and zoom strips on both adapters, in the normal mode and with `KELVIN_FULL=1` (every frame a full redraw); `cmp.py` compares. Copy the scripts into your own `$TMP` and change their root; do not write into p004's folder. p004's progress file (`docs/progress/v02-p004.md`) lists the cases that vary between two runs of one binary (jetson dragmid, editstrip-dark, panmid, panstrip; pic-panmid; pic-panstrip under load; the schematic check status pill in pic-drag and pic-editsettled). A differing case counts as noise only when you have shown that one binary gives two pictures for it and that its settled frames are identical.

## Scope

**In scope**

- `crates/render/src/renderer/tiles.rs` (new: grid, occupancy, allocator; CPU only)
- `crates/render/src/renderer/store.rs` (new: scratch, atlas, table buffer, blit pipeline)
- `crates/render/src/shaders/tiles.wgsl` (new), `crates/render/src/shaders/composite.wgsl`
- `crates/render/src/renderer/mod.rs`, `frame.rs`, `passes.rs`, `in_place.rs`, `chunks.rs`, `buffers.rs`, `memory.rs`
- `crates/render/src/headless.rs` (tests and the memory assertions)
- `crates/app/src/canvas/compositor.rs` (the `canvas: gpu memory:` line only)
- `docs/progress/v02-p014.md`

**Out of scope**

- The `lit` and `paint` arrays, the board, spare and overview textures.
- Budgets and the cost model (`PART_BUDGET_MS`, `FRAME_MS`, `units`, `CLEAR_UNITS`, `LAYER_PIXELS_PER_UNIT`).
- `coverage.wgsl` fragment and vertex code. The raster must not change.
- The order of primitives in a layer, the 40-byte primitive record.

## Steps

### Step 0: Baseline

1. Run the drift check. Write the result in the progress file.
2. Build `kelvin-app` at your starting commit, copy the binary to `$TMP/base.exe`.
3. Run `snaps.sh base` and `paths.sh base` with it on both adapters. Record the `canvas: gpu memory:` lines for jetson and pic_programmer.

**Verify**: 44 pictures per adapter and every strip exist; the jetson line reads `coverage 2880x1744x25 = 502272000 bytes`.

### Step 1: Occupancy and its truth test (no rendering change)

1. `tiles.rs`: `TILE`, the grid, a tile bit set per layer, and the occupancy function of the Design section. `chunks.rs`: take the padding and mapping out of `near` into a shared function; `near` must return the same lists as before (keep or add a unit test that pins it on synthetic chunks).
2. Unit tests without a GPU: tile rectangle arithmetic at the screen edges; occupancy with the chunk shortcut is a superset of occupancy with every item walked; `NO_BOUND`, `EMPTY_BOUND`; the shift rule for `moved_by`.
3. **Truth test** (GPU, in `headless.rs`, both adapters): draw the dense array as today, read every slice back, and assert that every non-zero texel of every layer lies in a tile of that layer's occupancy. Scenes: `pic_programmer` board and schematic, jetson (through `KELVIN_REF`, skip with a printed line when the corpus is absent), and the two files in `crates/render/src`. Cameras: fit, 4x and 32x at two centres each, one pan-strip set, one frame with a drag offset.
4. Measure once, on jetson at fit, 4x and 32x: occupied tiles by the truth, by the item walk, and by the chunk shortcut with `CHUNK_TILES` 4 and 16; the number of items walked; the wall time of the occupancy call. Set `CHUNK_TILES` to the largest of the two values whose tile count is within 10% of the item walk's. If the call walks more than 300,000 items at fit view, run the layers on `std::thread::scope` threads (the pattern of `mod.rs:455-472`) and measure again.

Step 1 was done on 2026-12-05 with the padding of `near` (result: `CHUNK_TILES = 16`, threads on; 26,155 tiles at fit against 20,576 true). Step 1b replaces the padding.

**Verify**: the truth test passes on Intel and on NVIDIA. The table of step 4 is in the progress file.

**STOP for this plan** if the truth test finds coverage outside the occupancy and the item walk has the same miss: then `near` itself is not conservative and culling already drops geometry. Write the scene, camera, layer, primitive and both bounds in the progress file and report. Do not widen the padding to make the test pass.

### Step 1b: Tight padding, tile size, and what the truth says (no rendering change)

1. Replace the item padding by the shader-derived boxes of the Design section. The truth test must pass on both adapters. Add frames that attack the new padding: lines thinner than `min_line_px` at a far zoom, crosses on a sheet scene at three zooms, wide arcs, rotated rectangles, text, a drag offset, a mirrored scene. Show again that the test can fail (shrink one kind's box by 2 pixels, see misses, restore).
2. Target: occupancy at most 1.12 times the truth's tile count on jetson at fit, 4x and 32x, and on the pic_programmer schematic at fit and 4x. If one kind keeps it above that, name the kind and its share. (Result of step 1b: 1.106 to 1.392, slanted segments are 53 to 77% of the excess. Step 1c adds rule 4 of the Design section. The bound that step 3 checks is in bytes.)
3. Tile size: from the truth readback, count the tiles that hold coverage for `TILE` 32 and 64 on jetson and on the pic_programmer board at fit, 4x and 32x, and compute the atlas bytes (tiles x TILE x TILE). Pick 32 when its bytes are at most 0.8 times those of 64 at fit and at 4x on jetson; else 64. With 32, a page is still 4096 x 1024 pixels (4,096 slots) and `CHUNK_TILES` is measured again with 16 and 64.
4. Also count, per camera, the tiles whose texels are all one non-zero value. Report the number only; nothing uses it in this plan.
5. Measure the occupancy table again (tiles, items walked, wall time with and without threads).

**Verify**: truth test on Intel and NVIDIA with real counts; the tables in the progress file; `cargo xtask comments` passes.

### Step 1c: Long items, the shortcut's edge term, and the walk's fixed cost (no rendering change)

1. Rule 4 of the Design section (`EXACT_ABOVE = 8`), with the truth test on both adapters and the proof that it can fail (shrink the segment test by 3 pixels, see misses, restore).
2. The chunk shortcut pads by 3.5 pixels. An edge's box grows by `max(far * 4.8e-7, 0.5)`, which passes 1.5 pixels when the far end is more than about 3,100,000 pixels from the view centre. Make the shortcut's padding cover it from the chunk bound's farthest corner, and add a unit test with such an edge.
3. The walk costs 1.28 ms on the pic_programmer board at fit for 28,288 items, and that board pays it on every zoom frame. Find where the time goes with per-phase timers in a test (setup and allocation per layer, the chunk scan, the item walk, the tile marking) and remove what is not the walk: keep the per-layer bit sets and work lists in the store between calls, no per-call allocation that scales with layers or tiles. Report the phases before and after, same machine, one run of 5 each.
4. The tables again: occupancy against truth, items walked, time.

**Verify**: truth test on Intel and NVIDIA with real counts; `cargo xtask comments` passes.

### Step 2: The store beside the dense array

The dense array stays the raster target in this step. Its slices are the blit source. Memory gets worse for one step; correctness of the new parts gets proved alone.

1. `store.rs`: atlas, allocator use, table buffer, blit pipeline and bind groups (one per slice view in this step). `tiles.wgsl`.
2. In `render_layers` and `draw_in_place`: compute occupancy and slots as the Design section says for each path, and after each slice's raster pass blit that slice's tiles from the slice into the atlas.
3. `composite.wgsl` and the composite bind group: binding 2 becomes the atlas, a new binding carries the table. The loop becomes the mask walk.
4. Unit tests: the allocator (bump, free, reset, growth, slot arithmetic for every page height); the mask (a not-plain channel is set in every tile); instance clipping at the right and bottom screen edges.
5. GPU test: after a full redraw and after an in-place redraw, read back the atlas and the dense array and assert that every slot equals its tile of its layer's lane, and that every tile without a slot is zero in the dense array.

**Verify**: `cargo test -p kelvin-render` passes on both adapters with real counts. `snaps.sh step2` against `base`: 0 differing pixels on every settled frame, both adapters. `paths.sh step2`: every strip's frames equal `base` in the normal mode and in the `KELVIN_FULL=1` mode, noise judged by the rule above. Open at least the jetson full view, a zoomed view, the hover case and the drag case in light and dark and judge them yourself.

**STOP for the later steps** on a settled-frame difference that is not shown to be noise.

### Step 3: One scratch slice replaces the array

1. `self.coverage` goes. `draw_coverage_of` renders every slice into the scratch with `LoadOp::Clear` and no lane clears; the blit reads the scratch. `clear_pipeline` and `clear_masked` stay only if `lit` still uses them.
2. The scratch is remade when `capacity` changes (`new_targets`, as the array today). A growing layer count no longer makes new targets.
3. `Memory`: report the scratch, the atlas (pages, page size) and the table as coverage bytes; update `release_targets`, the log line in `compositor.rs` and the parked-tab test. The log line must still let a reader compute the bytes from the sizes it prints.
4. Remove what nothing reads any more (`Tone.run` and its loop, the slice and lane of `Tone.head` if the Rust side no longer needs them, in Rust and in WGSL together).
5. The GPU test of step 2.5 loses its dense array: keep the part that can still run (read back the scratch after one slice and compare the blitted slots).

**Verify**: the same gates as step 2 (`snaps.sh step3`, `paths.sh step3`, tests on both adapters). Coverage bytes from the log line, for every case of the 44, computed from the sizes it prints. The bound for every settled case is the formula `scratch + (wanted(count) + 1) x page bytes + table`, with `count` the occupied tiles that the log line prints. With 32-pixel tiles jetson must come out under 135,000,000 at every camera of the 44 and of step 1b (before: 502,272,000; step 1c computed 122,932,192 at 4x as the worst). Expected from step 1c's counts: pic_programmer's board about 46 MB (before 180,817,920), its schematic about 29 MB (before 140,636,160). No case of the 44 above its base value. Write each number and its arithmetic.

### Step 4: Skip what has no tiles

1. A layer with no tile in the drawn rectangles is not culled and not drawn. A slice whose four layers have none gets no scratch pass and no blit.
2. Record, from one run each of `base` and this step on jetson and on pic_programmer: the count of raster passes and blit passes for a full redraw at fit and at 32x, the GPU scene time samples that the timer of plan 004 prints, and for the zoom strip of `paths.sh` the CPU time of `render_layers` per frame (the occupancy walk is new CPU work on every full redraw; a board small enough to redraw fully on every zoom frame pays it on every zoom frame). The times are indicative; the pass counts and the items walked per frame are the proof. If the walk on a zoom frame of pic_programmer exceeds 300,000 items, say so first in your report.

**Verify**: the gates of step 2 again (`step4`). The pass counts are in the progress file.

### Step 5: Recomposite without raster when only the look changes

Today a colour or opacity change of a layer, and a layer switched on or off, redraw every slice. With the store, coverage depends only on the view, the size, and each layer's primitives.

1. Split the frame key into a coverage part (view, size, mirror, per visible layer: its index and `hidden`) and a look part (the tones). When nothing was edited, the board is kept, the store is valid and only the look part differs: rewrite the tones and the table masks and call `compose_board` for the whole screen. No raster pass.
2. A layer switched on: compute its occupancy, allocate, raster and blit that layer alone, rebuild the table for the new channel order, recomposite. A layer switched off: free its slots, rebuild the table, recomposite.
3. Tests: a headless test that changes one layer's colour, then hides and shows a layer, and compares each picture with the picture of a renderer that did a full redraw (`redraw_all`) of the same state: 0 differing pixels. Count the raster passes in the test (0 for a colour change; only the slices of the shown layer for a switch).

**Verify**: the gates of step 2 again (`step5`), plus the new test on both adapters. The `layer hidden` cases of the 44 are identical to `base`.

**STOP for this step only** if the split-redraw state (`pending`) or the overview picture cannot be kept consistent with a recomposite-only frame: leave the behaviour of step 4 for that case, say which case, and finish.

### Step 6: Metal

On the MacBook: `~/kelvin-build/lane-cargo p014 test -p kelvin-render tiles` and the truth test. Exit code 75 means the disk floor: say so in the report and skip. Delete `~/kelvin-build/target-p014` after the run.

**Verify**: the tests pass on Metal with real counts.

## Done criteria

- Truth test and store tests pass on Intel UHD 770, RTX 4070 Ti and Metal.
- 44 cases x 2 adapters: 0 differing pixels on settled frames against the lane's own base, for the last step's binary. Every strip of `paths.sh` equal in both modes, noise shown by the rule.
- Coverage bytes meet the bound of step 3 in every case, computed from the sizes in the log line; no case above its base value.
- `cargo xtask comments` passes; `cargo check --workspace --all-targets` passes.
- The progress file has: the occupancy table of step 1, the byte arithmetic per case, the pass counts, every decision, and what a reviewer should attack first.

## STOP conditions

- The truth test fails through `near` itself (step 1).
- A settled-frame pixel difference you cannot show to be noise. Stop the steps after it; do not ship a tolerance.
- A device limit blocks the design on one of the three adapters (an `R8Unorm` render target, a read-only storage buffer in the fragment stage, 4096-pixel textures). Write the limit and the adapter.
- A STOP stops that step and the steps that build on it, not your report.

## Maintenance notes

- Lead for a later plan, measured in step 1b with 32-pixel tiles: the share of occupied tiles whose texels are all one non-zero value is 11% on jetson at the app's fit view (8,656 of 75,804), 34% at 4x (29,638 of 88,230) and 83% at 32x (33,984 of 40,872). Tiles of one value could share one slot per value; the working zoom would then hold a fraction of its atlas. It needs the GPU to say which tiles are uniform (a reduction and a readback), copy-on-write for the in-place path, and the same pixel gate.

- Scenes with at most four visible layers held one slice before; they now hold the scratch plus their tiles. Record the numbers of the smallest case you measure.
- The `lit` array can move into the same store later (a highlighted layer's tiles are a subset of its coverage tiles). Not in this plan.
- The scratch could be shared by the renderers of a split view. Not in this plan.
- A later plan shrinks segment records from 40 to 28 bytes (`plans/README.md`, Results of 005). It touches `coverage.wgsl` and the pools, not the store.
