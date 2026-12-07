# One copy of the board: the design for the memory lanes after `pf-mem`

Status: design, written by lane `pf-mem` on 2026-12-06 and reworked the same day from the other end after the user's order of a thousand times ("set delusional targets 1000x better"): 100 MB at rest with jetson open (start 1,864 MB) and 150 MB peak during the open (start 2,040 MB). No code of this plan is written. The measurements are in `docs/progress/perf-pf-mem.md` (ledgers 1 and 2, the floor readings) and were taken with `crates/app/src/kprobe.rs` and `tools/mem/ledger.py`.

Answer first. The design below needs about **16 MB for the board itself** (jetson; today 109 MB) and about **50 MB of derived data on top** (today about 900 MB of heap and GPU allocations that hold the same facts again and again). That is a factor 14 on the data. The program around it does not shrink with the data: a window of this app with a 100-component board holds **290 MB at scale 1 and 574 MB at scale 2 today** (measured: `tiny1`, `tiny2`), of which about 224 MB at scale 1 is fixed cost (images 56, driver and runtime 45, heap 71, GPU 52) that no board design touches. So the windowed app reaches about **275 MB at scale 1 and 400 MB at scale 2** with the whole design (4.6 and 4.2 times better than the start, not 18), and **100 MB is reachable only without a window**: the command line and the agent session (`kelvin mcp`, `kelvin pcb ...`) with one jetson board open hold the model, the connectivity and the undo history, about 60 to 100 MB, and a streamed open peaks under 150 MB. The proof of each number is below.

## 1. The bytes the design itself needs (jetson)

The file is 84.8 MB of text. `xz -9e` makes it 9.2 MB. Of those, 376,804 UUIDs (376,771 distinct) are 16 random bytes each: 6.0 MB that no layout can shrink; everything else (all coordinates, nets, texts, properties, zone fills) is 3.2 MB of information. A fixed-layout copy that keeps every number exactly:

| Table | Count | Bytes each | MB |
| --- | ---: | ---: | ---: |
| UUID column (every item that has one, in table order) | 376,804 | 16 | 6.03 |
| Tracks and arcs: start, end (4 x i32), width index (u16), layer (u8), net (u16), flags (u8); arcs add a mid point in a side table (8 B) | 22,151 | 20 | 0.44 |
| Vias: position, padstack index (u16), net (u16), type and flags | 3,235 | 14 | 0.05 |
| Footprint templates: distinct geometries (shape, pad and text lists in local coordinates) | 194 of 1,125 | | |
| Template shapes (line: 2 points and width; other kinds in side pools) | 66,945 | 24 | 1.61 |
| Template pads (shape, size, drill, layers) | 2,004 | 120 | 0.24 |
| Footprint instances: position, angle, side, template index, field offsets | 1,125 | 96 | 0.11 |
| Pad instances: number (interned), net (u16), flags | 4,862 | 12 | 0.06 |
| Shape instances: only the UUID (counted above) and an optional net or layer override | 330,081 | 0 | 0 |
| Texts (3,411) and properties (11,259): interned strings and one record each | 14,670 | 16 + 28 | 0.67 |
| Zone fills: 523,351 points as i32 pairs, polygon ranges | 523,351 | 8 | 4.19 |
| Zone outlines and rules (125 zones, 1,091 corner points) | 125 | 200 | 0.03 |
| Nets (1,388), board graphics (310), dimensions (24), settings, stackup | | | 0.10 |
| Indexes of the tables (offsets, interned string pool) | | | 1.5 |
| **Total** | | | **about 16** |

Today the same facts take 108.9 MB at rest (ledger 2: `board parse and model`), 7 times more: 330,081 shapes of 232 B (76.6 MB) where 66,945 shapes of 24 B and 330,081 UUIDs carry them; a 320-byte slot for each of 25,386 tracks where 20 B carry a track; 16 B of `shapes` for each point of every polygon chain.

Reading the number: KiCad's own no-view figure for this board is 539 to 595 MB, so the information content of the board (9 MB compressed, 16 MB laid out for use) is 3 percent of what both programs hold. The rest is copies and indexes. That is the room this design takes.

## 2. One copy, read by everyone

The model of section 1 is the only copy of the board's facts. The painter, the picker, connectivity, the checks and the writer read it; none keeps a second copy of a coordinate. What each reader adds on top, and why it cannot be derived on demand:

| Reader | Today (MB, ledger 2) | In this design | What it adds and why |
| --- | ---: | ---: | --- |
| Painter, GPU records | prims 120 (GPU) + 115 (CPU copy), tris 19 + 18, slots 18, owners, hit index 25 | 10 | Footprint artwork is drawn by instancing: the 66,945 template shapes (1.3 MB) once on the GPU and a 32-byte instance record for each of 1,125 footprints; tracks come from a 25,386 x 24 B buffer (0.6 MB) that IS the model's track table in GPU layout (one array, uploaded, not copied); zone fills reuse the model's 523,351 points as the vertex buffer and add 569,203 triangles as 3 x u32 indices (6.8 MB). The 2.87 million prims of today exist only as the shader's loop count, never as 2.87 million stored records. |
| Painter, item maps | 58 | 3 | Handle of an item = its row in a table; `Owner`/`ItemId` are (table, row), 8 bytes, no hash map, no `Box<[Handle]>`. |
| Coverage and targets | 128 to 492 | 34 at scale 2 (12 at scale 1) | No persistent per-layer coverage. Drawing straight into the final 8-bit target is wrong: `composite.wgsl` blends all layers in `f32` and quantises once, and 8-bit blending after each layer drifts by 1 to 8 levels (neon2 `render.md`, section 7, dead end 1; a `Rgba16Float` accumulator fails the same way). The design is the band stream of `render.md` finding 1: coverage slices of a 2880 x 256 band (2.8 MB) fold into an `f32` accumulator of the same band (11.3 MB), the last slice writes the final pixels; 7 bands at scale 2. Memory: final target 19.9 MB + a half-size overview 5.0 MB + 14.1 MB transient scratch = 39 MB at scale 2, 12 MB at scale 1. A layer toggle redraws the bands (the plan 014 tile store, 125 MB, stays the fallback if the band pass cannot be held under the frame budget; the measurement on the UHD 770 is open, `render.md` section 9.1). |
| Picker | pick map 28, hit index 25, snap 39, owners 12.6, courtyard 22, uuid map 27, pick geometry 97 (cut) | 4 | One spatial index (an R-tree over the model's rows: 40,000 boxes x 24 B = 1 MB, as `geom/rtree.rs` has it) answers every point query; a footprint's artwork is tested in template space (the point transformed into the template: 686 shapes for a 0402 capacitor, microseconds); texts and hulls are computed for the few candidates and discarded (job 2 of this lane already does this); uuid to row is a sorted index over the UUID column (376,804 x 4 B = 1.5 MB, binary search); `painted(uuid)` is computed from the row; snap and courtyard are queries over the same R-tree, built on the first use. |
| Connectivity | 47 + triangulation cache | 6 | Nodes (type, row, layer, net: 12 B x 33,000 = 0.4 MB), overlap edges (about 100,000 x 8 B = 0.8 MB), the R-tree of section "Picker", cluster tables, ratsnest (1 MB). Zone fills are referenced by row, and the triangle index buffer of the painter is the triangulation: one triangulation for the painter, the pad-in-zone tests and DRC. |
| Checks and DRC | per run | per run | Work memory of a run, freed at its end (arena returned to the system). |
| Schematic and sheets | 24 | 6 | The same layout as the board (symbols as instances of library templates). |
| Undo history | small | small | Journal of changed rows, not copies of items. |

## 3. What the process around the data costs (measured floor)

Same probe, pic_programmer (100 components, so the board adds almost nothing):

| | scale 1 | scale 2 |
| --- | ---: | ---: |
| Working set | 289.7 MB | 574.4 MB |
| Images (kelvin-app.exe resident 32 MB, Intel driver DLLs 12, system) | 55.6 | 55.6 |
| Heap (live 28 MB, committed 70 MB: Rune 8.6, glyph atlas, wgpu, scene of a small board, 15 MB slack) | 70.4 | 70.8 |
| GPU allocations (coverage 46 and 177, targets 'kelvin board' 10.6 and 39.8, Rune retained layers 'kept instances', 'isolated group', 'kept regions' 20 and 69, offscreen 5.5 and 20.6, readback buffers 20 and 79 that only a headless run has) | 118.2 | 401.6 |
| Driver and runtime private memory, thread stacks (the rest) | 45 | 45 |

Fixed cost with the coverage and the headless readback taken out, scale 1: 289.7 - 46.3 - 20.3 = **223 MB** for a board that is almost empty. Of it, the images (56) and the driver and runtime memory (45) are not ours to change; the heap's 70 MB has about 25 MB that a leaner Rune and a trimmed wgpu pool could give back; the GPU's 52 MB of targets and retained layers shrinks with a cheaper retained-layer policy (about 20 MB). So even with a design that stores nothing for the board, a window of this program holds about 175 to 225 MB at scale 1 on this PC, and about 100 MB more at scale 2 (the targets and the retained layers are sized in pixels). **A window cannot be 100 MB with this stack.**

Without a window (`kelvin pcb drc`, `kelvin mcp`, the engine inside a test): no images of the GPU driver, no Rune, no wgpu; the executable's own resident pages (about 15 MB for the CLI) plus the data. Measured today: `xtask bench-phases` on jetson peaks at 753 MB (E2); `pcb upgrade --force` 432 MB. Model 16 + connectivity 6 + the file text read through a streaming parser (1 MB chunks, not the 84.8 MB string) + undo: about 40 MB of data on a 15 MB program: **55 to 100 MB at rest, 150 MB peak at the open** is within the design's reach for the command line and the agent sessions.

## 4. The total, step by step

Working set, jetson, PC, Intel UHD 770, `--scale 2`; each step's saving is the figure of the table in section 2 or the measured one named. Order matters: each step is possible only after the one it follows.

| # | Step | Saving MB | Resting MB |
| ---: | --- | ---: | ---: |
| 0 | Ledger 1 (start of the campaign), headless | | 1,864 |
| 0b | A window has no readback buffers (79 MB, headless only) | -79 | 1,785 |
| 1 | Job 2 of `pf-mem` (done, measured: working set 1,741 and 1,753 MB in two runs): no pick geometry (-97), no owners table (-13), compact `Picks` (-4) | -112 (heap, exact) | 1,673 |
| 2 | Plan 014, the tile store (lane p014, claims 123 to 125 MB for coverage) | -367 | 1,306 |
| 3 | The open's transients: stream the paint into the scene pools instead of `Painted` runs plus `Insert` lists plus pools (peak 905 MB against 580 at rest; slack 216 to 236 MB after the open is the freed peak, fragmentation, `HeapCompact` returns nothing) | -216 | 1,090 |
| 4 | (a) no `shapes` vector for arc-free chains, (c) `Via` boxed and `ShapeExtra` out of line (model, sections below) | -60 | 1,030 |
| 5 | (d) no CPU copy of the GPU records: the readers listed in (d) read the model (the painter repaints the one item) | -133 | 897 |
| 6 | (b) footprint templates and instances in the model (and the unique shapes are 24 B records, section 1) | -75 | 822 |
| 7 | The painter draws footprint artwork and pads by instancing the templates (shader and draw lists: lane p014's files), so the GPU holds 10 MB in place of 139 | -129 | 693 |
| 8 | One spatial index for picking, snap, courtyard and uuid lookup; hit index and the four tables above go (-25 -39 -22 -27 -24 left in Picks) | -137 | 556 |
| 9 | Connectivity references the model and the painter's triangulation | -41 | 515 |
| 10 | Band-streamed composite, no persistent coverage (section 2; replaces plan 014's 125 MB), Rune retained layers sized to the visible area | -110 | 405 |
| 11 | Schematic as templates and instances; fonts and glyph atlas shared; heap slack under 10 MB by arena per task | -35 | 370 |

Result for the window: about **370 to 400 MB at scale 2** and about **250 to 275 MB at scale 1**, against 1,864 MB: 4.7 to 5.2 times better at scale 2, 4.5 times at scale 1 (the start at scale 1 is 1,230 MB, `jet1`). The command line: 55 to 100 MB: 19 to 34 times better than the 1,864 MB of the window and 5 to 8 times better than today's CLI peak of 432 to 753 MB.

The floor, with its reason: 223 MB (scale 1) or about 325 MB (scale 2) is the process: images, driver, Rune and wgpu heaps, pixel-sized targets. It is not a bound of the data; it is a bound of the window stack as it is built. What would move it: a retained-layer policy that keeps no layer for a view that has not changed, a smaller Rune heap, and a native-window build that drops wgpu's second copies; none of them is in this lane's files.

## 5. What this lane has already done and what it asks of the others

Done in code (job 2, measured): -112.5 MB of live heap (exact counter), -139 / -105 MB of working set in two runs, no pick fill (18.5 s of CPU on the pick thread at open: `kelvin: pick geometry 22 ms` now), a pooled `Picks` build (open peak 957 to 905 MB).

Needs files outside this lane's list; each is a separate lane's work and none is edited here:

- Step 3, the open's transients: `crates/render/src/pcb/mod.rs` (`paint_runs`, `paint_into`, `commit_all`, `insert_runs`: runs of `Painted` hold `PaintedPrim` + `Encoded` (GpuPrim) for the whole board, then `inserts: Vec<Insert>` for all 2.87 million prims, then `Scene::insert_all` copies into the pools: about 128 + 110 + 50 + 31 + 87 + 72 + 45 MB at the peak), `crates/render/src/encode.rs`, `crates/render/src/scene.rs` (`insert_all`), `crates/render/src/scene/pool.rs`. Proposal: paint and insert in chunks of runs through `Scene::insert_more` (it exists for `show_items`), with the per-chunk vectors freed before the next chunk, and `Pool` growth by exact counts from a counting pass (the count of prims is known from `Encoded::len`). The scene digests (`dg.sh`) must stay equal; the open time must not rise: the parallel `insert_all` is what the chunking gives up, so insert chunks in parallel by layer. Owners: `pf-open` (paint, encode) and `pf-edit` (scene, pool, rebuild). The reading to prove it: the probe's `peak` and the heap summary (`slack`).
- Step 5, step 7, step 10: `crates/render/src/renderer/`, `crates/render/src/shaders/`, `scene.rs`: lane p014 and `pf-edit`.
- Steps 4 and 6: the engine lane after the engine lanes merge (the model layout).

## 5b. Reconciliation with the Neon investigations of 2026-12-06

Read: `~/kelvin-build/perf/neon2/open.md` (census, finding 2: compact model) and `render.md` (picture memory, sections 6 to 9). Both were checked against this lane's census (`tools/mem/ledger.py`, the probe readings) and against the board file itself where a count could be redone on this Mac.

What holds and is taken into the plan:

| Claim | Check | Result |
| --- | --- | --- |
| Board file 84,806,775 B; 330,081 footprint shapes; 523,351 fill vertices; 125 zones; 3,235 vias; 19,835 + 2,316 tracks | same counts in this lane's census | equal |
| Compact model 14.77 MB (hot 8.58, UUIDs 6.19) | this plan: 16 MB (UUIDs 6.03, hot 9.9) | agree within 8 %; the sections of both tables match line by line (zone fills 4.19 vs 4.24, footprints 2.7 vs 2.84, tracks and vias 0.5 vs 0.81) |
| `source_order` per top-level item and `f64` bit patterns kept so the writer reproduces tie order and `-0.0` | not in section 1 of this plan | taken: +4 B x 28,534 items = 0.11 MB, +8 B for each angle and ratio: 0.2 MB in total, section 1 total stays "about 16" |
| Immutable base, small edit overlay and tombstone set, 16 B undo record per edited item | this plan said "journal of changed rows" | the same design; taken as the mechanism |
| Zone fill chains have no arcs, so `shapes` is pure waste | same finding as (a) | equal |
| CPU copy of the scene (161.4 MB with the slots) can go; the open's 957 MB peak and the 292 MB of slack are one cause | this lane's ledger 2 and the pooled-`Picks` readings (peak 957 to 905, slack 292 to 216 to 236) | equal; this lane measured that `HeapCompact` returns nothing, so the fix is no transient, not a compaction |
| 99.8 % of footprints sit at a multiple of 90 degrees, so their artwork instances by a D4 transform with exact integers (`render.md` finding 4) | not checked in the file; the 2 odd footprints are named by the report | taken for the GPU side only; the model side stores local coordinates and one angle, which is the same fact |
| 65 % of the 2.87 M scene prims are stroke-font glyphs of text, 1.05 M of them hidden at fit zoom (`render.md` finding 4) | consistent with the 2,255,126 `KIND_SEGMENT` of ledger 2 | taken as the reason step 7 stores no prim per glyph |
| Persistent coverage 491.8 MB can go with a band-streamed composite; direct 8-bit blending and an `f16` accumulator break pixel identity (`render.md` finding 1, section 7) | this plan said "draw straight into the final target" | **taken and corrected**: the coverage row of section 2 and step 10 now use bands with an `f32` accumulator (39 MB at scale 2 instead of 60) |
| Overview target at half resolution saves 14.9 MB | not in this plan | taken into step 10 |
| 100 MB is not reachable for a window on this PC | same conclusion (section 3) | equal; the floor is the process |

Where the numbers differ, and why:

1. **UUIDs: 387,157 against 376,804.** Redone on the file: 387,157 is the count of quoted 36-character UUIDs of any kind; 376,804 are `(uuid "...")` items; 376,771 are distinct. The other 10,353 are `(members ...)` lines of groups (174 lines). They point at items that already have a UUID, so they cost a 4-byte row each (0.04 MB), not 16 bytes (0.17 MB). The model stores 376,804 x 16 B = 6.03 MB.
2. **Footprint prototypes: 195 against 194, and 77,742 against 66,945 shapes after sharing.** The report counts exact local geometry in the file text; this lane counted templates in the parsed model, where children are in board coordinates and a template must reproduce `T^-1(T(local))` with the writer's rounding. The difference is one prototype and 10,797 shapes: 0.26 MB at 24 B. It does not move any total. The report's key (file-local coordinates) is the safer identity for sharing because the writer then emits the stored numbers unchanged; the readers apply the instance transform with the parser's rounding. Both agree that the writer needs the instance, not the template, to be authoritative for the fields that differ.
3. **Claim "the writer writes `fp_line` without inverse transform".** In this port the parser moves footprint children into board coordinates (`FpFrame`) and the writer applies the inverse with rounding, so the claim is wrong for the code as it stands. The report listed this as its own unknown (`open.md` finding 2, risk 6). The consequence for this plan is the one already in item (b): a shared template stores local coordinates and the roundtrip gate proves that `T^-1(T(local)) == local` for every instance on the corpus.
4. **Whole-app total: 280 to 320 MB (`render.md` section 6) against 370 to 400 MB here at scale 2.** The report's subtotal for the PCB, render and engine subsystem is 98 to 139 MB, close to this plan's 140 to 170 MB of board-dependent memory. The gap is outside the board: the report's list has no line for the 45 MB of driver and runtime private memory and thread stacks (its only such line, the driver delta, is set to 0), and only 4 MB for the engine heap, where the probe on a 100-component board measures a 70 MB heap with 25 to 28 MB live (Rune 8.6 MB, glyph atlas, wgpu, a small scene) and 15 MB of slack. 124.6 MB for Rune and fonts at scale 2 and 57.6 MB for images are the same numbers as here. 280 to 320 + 45 + about 40 = 365 to 405 MB.
5. **The cache files (`.kmodel` 28 MB, `.kscene` 178 MB, `.kpic`).** They remove the parse and the paint from a warm open, which is a speed gain and the right answer for the open's transient. For memory they help only if the file is read in bounded chunks into the GPU staging ring and not mapped whole: pages of a mapped 178 MB scene count in the working set while they are mapped and touched. The plan keeps the 8 MB model and the 12 MB index in the process and streams the scene.
6. **Step order.** The report puts the quick wins first (lazy courtyard -21.7 MB, half-size overview -14.9 MB). They are in this plan as steps 8 and 10; the courtyard one is `core/mod.rs:903-915` (pf-open's file), listed under "For another lane" in the progress file.

Not checked here: the GPU times of the band pass on the UHD 770 (the report has none either), and the D4 instancing result on glyph rounding (`render.md` section 9.5); both belong to the lane that writes the shader.

## The rules every step keeps

- Every file Kelvin writes and every number and order in an output stays byte-identical. The gates, run before the first edit of an item (record the numbers) and after each step: `cargo xtask roundtrip` (768 identical, 349 legacy, 3 known failures at E2), `cargo xtask pcb-roundtrip` (602 identical), `cargo xtask drc-compare` (equal 301, different 0), `cargo xtask zones-digest` (26 of 26), the fab comparisons, and the scene digests of `pcb_snap` (60 pictures, 0 different pixels).
- Picks stay as pinned by `shell::pick_pin_tests` (digests of pic_programmer, video, jetson).
- Items are plain structs with public fields, no trait objects (AGENTS.md). A layout change keeps the field names where it can, and moves a rare field behind one accessor where it cannot.
- No new dependency.

### (a) `ShapeLineChain` and `LineChain`: no arcs means no `shapes` vector

### What is stored today

`geom/shape_line_chain/mod.rs`: `points: Vec<V2>` (8 B a point), `shapes: Vec<(isize, isize)>` (16 B a point on a 64-bit target), `arcs: Vec<ShapeArc>`. KiCad's `SHAPE_LINE_CHAIN` keeps `m_shapes` the same length as `m_points`, `(-1, -1)` (`SHAPES_ARE_PT`) for a point that is on no arc. A chain without an arc therefore costs 24 B a point where 8 B would do: two thirds of its points memory is `shapes`. `pcb/polyline.rs::LineChain` (the model's own chain: zone outlines, zone fills, shapes' polygons, text render caches) repeats the layout with public fields.

### What it costs on jetson

Measured at rest by the census (`tools/mem/ledger.py --grep`): stacks that contain a `ShapeLineChain` hold 94.9 MB, of which 93.4 MB are the pick geometry (cut by job 2 of this lane). What stays after job 2 is the chains of zone fills (523,351 points: 523,351 x 16 B = 8.4 MB of `shapes` in the board), the triangulation cache and the connectivity zone layers (they share one `Arc` of the cached set), the polygon sets of the courtyard session and of DRC runs. Expected saving after job 2: 8.4 MB (zone fills) + about 10 MB (cache and sets) = 15 to 20 MB on jetson; the lead's 42 to 50 MB was counted with the pick geometry still in. Before job 2 it is 55 MB more. On a board with large pours (vme-wren: 928,318 fill points) the zone-fill part is 14.9 MB. It also lowers the peak of a zone fill and of a DRC run, where whole polygon sets are copied.

### The invariant

`arcs.is_empty()` implies `shapes.is_empty()`. A chain with at least one arc has `shapes.len() == points.len()` as today. The accessors state the KiCad meaning for the empty case: `shape_at(i)` is `SHAPES_ARE_PT` when `shapes` is empty and `i < points.len()`.

### Readers that must change

Inside `geom/shape_line_chain/` the field is private; 73 mentions in `mod.rs`, 26 in `simplify.rs`, 2 in `query.rs` (grep `shapes`). Every one is one of four kinds:

1. Reads `self.shapes[i]`: becomes `self.shape_at(i)`.
2. Writes of a point (`push_back`, `insert`, `append`, `remove`, `replace`, `reverse`, `split`): when the chain has no arcs and the written point is not an arc point, the vectors stay empty; when the first arc enters (`push_back_arc`, `append` of a chain with arcs, `arc_to`), first fill `shapes` with `SHAPES_ARE_PT` for the existing points (`materialize_shapes`), then proceed as today. When the last arc leaves (`remove_shape`, `clear arcs`, `simplify` that drops arcs), drop `shapes` (`shed_shapes` at the end of each mutating method).
3. The size checks `shapes.len() != points.len()` of KiCad (`ArcCount`, `ShapeCount`, `Simplify` guards at lines 164, 337, 705 of `mod.rs`): KiCad treats a mismatch as "no shape info". Port them as `self.has_shapes() && self.shapes.len() != self.points.len()` for the mismatch and keep the result of the empty case equal to the old result of the all-`SHAPES_ARE_PT` case. Each of these three sites needs its own test with a chain of 0, 1, 2 and 5 points, open and closed, in both representations, comparing the returned numbers.
4. `cshapes()` (public, 12 callers: `api/src/pcb/query_shape.rs`, `import/common/chain.rs`, `router/pcb_tuning_pattern/mod.rs`, the chain tests): returns `Cow<[(isize, isize)]>`; callers that only index take `shape_at`. `from_parts` (3 callers: `query_shape.rs`, `brditems_text.rs`) normalises: if every pair is `SHAPES_ARE_PT`, store empty.

`LineChain` (public `shapes`; users: `pcb/polyline.rs` 11, `core/pcb_cleanup_graphics.rs` 5, `pcb/footprint_courtyard.rs` 3, `core/pcb_corner.rs` 3, `pcb/point_editor.rs` 3, `import_gfx/buffer.rs`, `pcb/model3d/*`, `fab/panel/outline.rs`, `ax/src/plugin.rs`): make the field private, give it the same accessors, and convert the callers in the same commit.

### Proof of identical output

- Unit tests that run every public method of `ShapeLineChain` on arc-free chains twice (the new representation and `materialize_shapes()` forced on) and compare the results point by point, `arcs` and `cshapes()` output included. The upstream tests in `geom/tests/test_shape_line_chain.rs` stay as they are and must pass.
- Gates: `roundtrip`, `pcb-roundtrip`, `zones-digest` (26 of 26), `drc-compare`, `oracle` for the kinds that build polygon sets (`gerber`, `svg`), fab comparisons.
- A debug assertion in `from_parts` and in the end of each mutator: `arcs.is_empty() == shapes.is_empty()`.

Order: first item of the model lane. Self-contained, no change outside the chain files and the `LineChain` callers.

### (b) Footprints of one library part share their shapes

### What is stored today

Jetson: 1,125 footprints from 73 library parts (`census_jetson.py`), 330,081 footprint shapes (`Drawing` 232 B each, `Shape` 224 B: 76.6 MB with the enum), 4,862 pads (400 B each plus the `copper_props` maps, 6.5 MB). After removing position, uuids, properties, nets and texts, the 1,124 ordinary footprints have 194 distinct geometries: 319,284 shapes become 66,945 (79.0 % repeat), 4,163 pads become 2,004 (51.9 %). The shapes are stored in board coordinates: `parse_footprint_body` passes an `FpFrame` to `parse_pcb_shape`, which turns the local `fp_line` points into board points once, at the parse.

### What KiCad's writer and every reader need

- The writer (`format_footprint`) writes the local coordinates back: the inverse of the frame, applied to the board coordinates, with KiCad's rounding. For a footprint at a multiple of 90 degrees the inverse is exact; at other angles `T^-1(T(local))` may differ from `local` by 1 nm, and KiCad's file has exactly that. Kelvin's roundtrip gate keeps this: the shared record must reproduce `T^-1(T(local))`, never the stored local, which is the same integers as today.
- Readers (the `.drawings` mentions: 882 lines in 296 files; DRC, courtyard, pick, paint, plot, export, sync, `ax`, 71 files in `engine/src/core` alone) read board coordinates from `footprint.drawings[i]`.

### Design

A footprint keeps its `drawings: Vec<Drawing>` API for readers and gets a second representation for the shapes that are the plain copy of a library part:

```
Footprint {
    drawings: Drawings,        // enum { Own(Vec<Drawing>), Shared(Arc<LocalDrawings>, frame, per-instance part) }
}
struct LocalDrawings { shapes: Box<[LocalShape]> }   // local coordinates, as read from the file
struct Instance { uuids: Box<[Kiid]>, nets/layer overrides only if any differ }
```

Keyed at the parse by the hash of the footprint's geometry text with position, uuids, properties and nets removed, plus the angle (a rotated copy has other board integers only if the frame is not a multiple of 90 degrees; for 0/90/180/270 the same `LocalDrawings` serves every instance, for another angle each angle is its own key). `Drawings::iter()` yields `Cow<Drawing>`: for `Shared` it builds the board `Drawing` from the local one, the frame and the instance part, with the same function the parser uses (`FpFrame` application), so the integers are the parser's integers.

What breaks sharing: any edit of a child shape (move, rotate, flip of the footprint changes the frame only and keeps sharing when the frame stays a multiple of 90 degrees; an edit of one child, a pad drag, a text edit, a footprint-editor change, `update_footprint_from_library` do not): the edit calls `drawings.make_own()` that expands the footprint into `Own` (the copy is what an edit already clones today, `Shared<Footprint>` is copy-on-write). A diff of two boards, DRC and the pickers see no change.

The cost of a read is one transform per shape per read; the heavy readers (paint at open, DRC copper and silk, courtyard) read each shape a few times, and a transform is two multiplies. Measure on `pcb_bench` before and after: no more than 3 % on the open and the DRC phase, else cache the board form per footprint for the footprints a reader touches (an `OnceLock` per footprint, dropped on a parked tab).

### Saving

Measured shapes: 330,081 x 232 B = 76.6 MB. Shared: unique shapes 66,945 x 232 B = 15.5 MB, plus per-instance uuids 330,081 x 16 B = 5.3 MB, plus a few small tables: 21 to 22 MB. Saving 54 to 55 MB of the board model (108.9 MB at rest). Pads: 2,004 unique of 4,163 would save about 6 MB more (pad uuids and nets per instance); later.
Boards with fewer repeats gain less (vme-wren: 28,335 shapes, 6.3 MB: little); a board of resistors and capacitors gains most.

### Readers to list before the first edit

`rg "\.drawings" crates xtask` (882 lines, 296 files). The change keeps `drawings` as a method returning an iterator and a slice-like view where indexing is needed (`ItemId::FpDrawing { footprint, drawing }` indexes by position: keep positions equal to the file order). Mutating readers (`drawings.push`, `drawings[i] = ...`, `retain`) go through `make_own()`. Count them first: `rg "drawings\.(push|insert|remove|retain|drain|clear|truncate|iter_mut|get_mut)|drawings\[[^]]*\] *="`.

### Gates

`roundtrip`, `pcb-roundtrip` (the whole corpus: every footprint re-saves), `oracle` kinds that read footprint shapes (`gerber`, `svg`, `pos`, `ipc2581`, `odb`, `step`), `drc-compare`, scene digests, `shell::pick_pin_tests`, and a new test that loads each corpus board with sharing on and with sharing off and compares the written file and `DrcInput` hash.

Order: after (a) and (c): it is the largest single model saving but also the widest reader set.

### (c) Hot and cold parts of the item types

### `BoardTrack` is 320 bytes because `Via` is

`enum BoardTrack { Track(Track), Via(Via) }`: `Track` is 68 B, `Via` 320 B (it holds `Shared<Padstack>`, `BTreeMap<PcbLayerId, ZoneLayerOverride>` 24 B, `Teardrop` and other fields). Jetson: 22,151 segments and 3,235 vias in one `Vec<BoardTrack>` of 25,386 x 320 B = 8.1 MB (E2: 10.0 MB with spare). With `Via(Box<Via>)` the enum is 72 B: 25,386 x 72 = 1.8 MB plus 3,235 x 320 = 1.0 MB: saving 5.3 MB on jetson (vme-wren: 5.3 MB too), and no spare slack per track. `BoardTrack::Via` is matched in 363 lines of 173 files, but a pattern `BoardTrack::Via(v)` with `Box<Via>` binds `v: &Box<Via>` and auto-derefs: most readers compile unchanged; constructors (`BoardTrack::Via(Via {..})`) need `Box::new`. Do this as a single mechanical commit; gates: roundtrip and the three API tests.

### `EdaShape`/`Shape` for line shapes

A footprint or board line is `Shape` (224 B): `EdaShape` holds `start`, `end`, `arc_center`, `arc_mid_data`, `bezier_c1`, `bezier_c2`, `corner_radius`, `poly: PolySet` (24 B empty), `stroke`, `fill`, `fill_color` (a `StrokeColor`), `proxy_item`, `stored_bezier_points: Option<Vec<V2>>` (24 B), then `Shape` adds `layer`, `has_solder_mask`, `local_solder_mask_margin`, `net`, `locked`, `uuid`. For `fp_line` (326,626 of the 330,081 jetson shapes) only `shape`, `start`, `end`, `stroke`, `layer`, `uuid` are non-default. Move `arc_center`, `arc_mid_data`, `bezier_*`, `poly`, `corner_radius`, `stored_bezier_points`, `fill_color` into `Option<Box<ShapeExtra>>` that is `None` for segments and rectangles without radius: `Shape` falls to about 100 to 110 B (to be measured: `size_of` after the move). Saving 330,081 x (232 - 110) = 40 MB on jetson, without any sharing. The readers of the moved fields are the arc, bezier and polygon code: count them with `rg "\.(arc_center|arc_mid_data|bezier_c1|bezier_c2|corner_radius|stored_bezier_points|poly)\b"` and make them go through `extra()` / `extra_mut()` accessors. (b) and (c) overlap: after (b) the 66,945 unique shapes make (c) worth 8 MB more; before (b), (c) alone gives 40 MB with a smaller reader set than (b). Recommended order: (c) first, then (b) when its reader audit is done.

### Other cold parts

`Pad` 400 B + `copper_props` map (6.5 MB for 4,862 pads): a padstack with the default copper props for every layer needs no map (an `Option<Box<BTreeMap>>`). `Footprint` 656 B x 1,125 = 0.7 MB: not worth it. `Zone` 256 B x 125: no. Text 232 B x 3,411 (+11,259 properties): 3.4 MB, later.

### (d) The CPU copy of the scene primitives

### What is held

`render::scene::Scene` keeps, for every layer, `Pool<GpuPrim>` (40 B) and `Pool<GpuTri>` (32 B) as `Arc<Vec<_>>`, beside the same bytes on the GPU. Jetson: 2,874,154 prims (2,255,126 segments, 556,011 polygon edges, 46,785 discs, 10,220 rects, 2,368 arcs, 1,125 crosses; 2,811,137 are segments or edges) and 569,203 triangles: 114.97 MB + 18.21 MB = 133.2 MB, plus the 8-byte slots (2,316,150 x 8 = 18.5 MB) and the owners; the census says 161.4 MB for "prims, tris, slots".

### Who reads the CPU copy after the upload

The readers are 9 places (`rg "\.prims\.items|\.tris\.items"` in `crates/render/src`):

1. `Scene::insert_all` (`scene.rs:454`): fills it. Needs it once.
2. The upload (`renderer/upload.rs:55,87`, `renderer/staged.rs:58`): copies it into the GPU buffer, at the build and for dirty ranges after an edit.
3. Slot bounds for the hit index (`scene.rs:473`): reads a slot's prims once at build.
4. Slot contents for the exact hit test (`scene.rs:714`).
5. In-place patch of a moved item (`scene.rs:888`), the full dirty marking (`scene.rs:1078`) and the sharing test (`scene.rs:939`, pointer comparison only).
6. The digest (`scene/digest.rs:19`): hashes the 48-byte records (kept for the tests and the pixel gates).
7. Schematic scene patch (`sch/patch.rs`, `sch/build.rs`): separate, small.

### Two ways

1. **Compact CPU form (no behaviour change).** A segment or an edge needs `p0`, `p1`, the width and the shape id: 16 + 4 + 4 = 24 B with the kind in a bit of the shape id, against 40 B. 2,811,137 x 16 B = 45.0 MB saved. The 63,000 other prims keep 40 B in a side pool. Triangles: 24 B of vertices + `edges` + `shape` = 32 B: no gain. Expansion to `GpuPrim` happens in the upload and in the readers 3, 4, 5, 6 (the digest keeps hashing the expanded 48-byte record, so the scene digests stay equal). The earlier lane estimated 34 MB for a 28 B record; with the `kind` folded into the shape id it is 24 B. Risk: the readers listed; gate: scene digests of 6 boards x 2 adapters, 60 `pcb_snap` pictures.
2. **No CPU copy.** Keep per slot only the range into the GPU buffer, and rebuild the prims of an item from the model when a reader needs them: readers 3 and 4 call the painter for the one item (`BoardScene::update_items` already repaints one item for an edit), reader 5 repaints the moved item, reader 2 uploads from the freshly painted prims, and compaction of the GPU pool copies GPU-to-GPU (`copy_buffer_to_buffer`). Saving 133 MB (prims and tris) and the dirty-range bookkeeping; the cost is a repaint per hit-test candidate (a hit test touches a handful of slots: measure at 10 to 50 µs each) and the digest then hashes at build time and after patches (it is used by tests and gates, not at run time). This is the larger change and touches `render/src/scene.rs`, `renderer/upload.rs`, `renderer/staged.rs`, `pcb/mod.rs`, `pcb/rebuild.rs`, `hit.rs`: those belong to `pf-edit`, `p014` and `pf-open` today; do it after they merge. Order: (1) first (self-contained in `scene.rs`/`pool.rs`), then (2) when `pf-edit` has merged.

### The GPU copy

`kelvin prims` is 120.2 MB on the GPU (115 buffers) and `tris` 19.1 MB. A 24-byte segment record on the GPU needs the vertex shader to read a second, narrower buffer: lane p014's files. 45 MB on the GPU on a UHD (system memory), nothing on a discrete card's working set.

### (e) A parked tab

A tab that is not shown is a whole `Box<State>` (`workspace/mod.rs: Tab { parked: Option<Box<State>> }`), swapped field by field (`Class::Tab`). A parked jetson tab keeps the heap of the shown one (the ledger: 691 MB, of which the scene copy 161, pick structures 141, connectivity 47, snap 39, uuid map 27, hit index 25) and the GPU buffers of its renderer (plan 004 released the coverage targets, not the buffers: `kelvin prims`, `tris`, cull lists, 150 MB). Two jetson tabs are about 1.4 GB of heap.

Design: park means "keep the document, drop what is derived":

1. On park: drop `Pcb` tables (pick geometry, picks, nets, boxes), the scene's CPU prims (after (d.1) they are 24 B), the hit index, the snap index, the courtyard session, the connectivity data and the zone triangulation cache. Keep the engine `Design` (board, schematic, undo), selection, view.
2. On return: rebuild what is derived through the open path (`Pcb::rebuilt` with the kept board): the board painter rebuild is 0.3 to 0.5 s on jetson and the first frame shows the last composed picture (plan 004 keeps one composed picture) until it is ready.
3. A parked tab then holds the model (109 MB, 50 MB after (a)-(c)), the schematic and the undo history: about 200 MB, from about 900 MB.

Saving: per parked jetson tab about 700 MB heap and 150 MB of GPU buffers. Not part of the resting total of one open board. Files: `shell/workspace/*.rs`, `shell/pcb.rs`. Gate: a test that parks and returns a jetson tab and compares the scene digest and the picks of `pick_pin_tests`.

## Notes on the arithmetic

- Steps 1 to 3 use measured figures (ledger 2, floor readings, plan 014's own claim). Steps 4 to 11 use the byte counts of sections 1 and 2 and the readers counted in the item designs below; each lane that executes a step re-measures with the probe and replaces the figure in this table.
- The headless readback buffers (79 MB at scale 2, 20 MB at scale 1) are in every headless reading of this campaign and in the user's 1,857 MB figure; a window has none. Both numbers are given where it matters.
- The Mac's 2,411 MB (1,031 MB graphics) could not be re-measured (the MacBook has 14 GB free disk, below the build floor); the PC ledger is the one this plan is built on. Metal's graphics figure holds the same coverage array and buffers, so steps 2, 5, 7 and 10 apply to it unchanged.


## Call-site counts (measured by grep on 2026-12-06, branch tip of pf-mem)

| Access | Lines | Files |
| --- | ---: | ---: |
| `.drawings` | 848 | 281 |
| `.pads` | 1,090 | 357 |
| `.number` | 583 | 256 |
| `fpid` | 333 | 125 |
| `.uuid` | 3,317 | 643 |
| `Kiid` | 3,638 | 646 |

A shared footprint template changes the meaning of `.drawings` and `.pads` (children stored in the footprint frame, read through the instance transform): 1,938 lines in about 500 files, which is the collision surface of the six engine lanes. Interned strings change `.number` and `fpid` readers only where they compare or print: 916 lines in about 330 files, mostly through `Deref<Target = str>` with no edit at the call site. A UUID table changes `Kiid` in 3,638 lines and saves nothing inside the model (a `Kiid` is 16 B in the struct, a table index is 4 B only if the model moves to an arena; the saving already taken was in the lookup maps).
