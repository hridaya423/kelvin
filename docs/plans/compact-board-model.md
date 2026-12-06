# Compact board model and compact scene: the design for the memory lanes after `pf-mem`

Status: design, written by lane `pf-mem` on 2026-12-06. No code of this plan is written. Numbers come from `docs/progress/perf-pf-mem.md` (the ledger: jetson open at rest on the PC, Intel UHD 770, `--scale 2`, working set 1,864 MB, live heap 691 MB, GPU allocations 894 MB). Sizes of the model types are those of `board_mem sizes` (E2 table in `docs/progress/speed-memory.md`; the lane that executes an item re-runs it first, `cargo run --profile perf -p kelvin-engine --example board_mem -- sizes`).

The user's target is under 600 MB at rest. Read "Where the total lands" at the end first: it says what this plan reaches and what it cannot.

## The rules every item keeps

- Every file Kelvin writes and every number and order in an output stays byte-identical. The gates, run before the first edit of an item (record the numbers) and after each step: `cargo xtask roundtrip` (768 identical, 349 legacy, 3 known failures at E2), `cargo xtask pcb-roundtrip` (602 identical), `cargo xtask drc-compare` (equal 301, different 0), `cargo xtask zones-digest` (26 of 26), the fab comparisons, and the scene digests of `pcb_snap` (60 pictures, 0 different pixels).
- Picks stay as pinned by `shell::pick_pin_tests` (digests of pic_programmer, video, jetson).
- Items are plain structs with public fields, no trait objects (AGENTS.md). A layout change keeps the field names where it can, and moves a rare field behind one accessor where it cannot.
- No new dependency.

## (a) `ShapeLineChain` and `LineChain`: no arcs means no `shapes` vector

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

## (b) Footprints of one library part share their shapes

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

## (c) Hot and cold parts of the item types

### `BoardTrack` is 320 bytes because `Via` is

`enum BoardTrack { Track(Track), Via(Via) }`: `Track` is 68 B, `Via` 320 B (it holds `Shared<Padstack>`, `BTreeMap<PcbLayerId, ZoneLayerOverride>` 24 B, `Teardrop` and other fields). Jetson: 22,151 segments and 3,235 vias in one `Vec<BoardTrack>` of 25,386 x 320 B = 8.1 MB (E2: 10.0 MB with spare). With `Via(Box<Via>)` the enum is 72 B: 25,386 x 72 = 1.8 MB plus 3,235 x 320 = 1.0 MB: saving 5.3 MB on jetson (vme-wren: 5.3 MB too), and no spare slack per track. `BoardTrack::Via` is matched in 363 lines of 173 files, but a pattern `BoardTrack::Via(v)` with `Box<Via>` binds `v: &Box<Via>` and auto-derefs: most readers compile unchanged; constructors (`BoardTrack::Via(Via {..})`) need `Box::new`. Do this as a single mechanical commit; gates: roundtrip and the three API tests.

### `EdaShape`/`Shape` for line shapes

A footprint or board line is `Shape` (224 B): `EdaShape` holds `start`, `end`, `arc_center`, `arc_mid_data`, `bezier_c1`, `bezier_c2`, `corner_radius`, `poly: PolySet` (24 B empty), `stroke`, `fill`, `fill_color` (a `StrokeColor`), `proxy_item`, `stored_bezier_points: Option<Vec<V2>>` (24 B), then `Shape` adds `layer`, `has_solder_mask`, `local_solder_mask_margin`, `net`, `locked`, `uuid`. For `fp_line` (326,626 of the 330,081 jetson shapes) only `shape`, `start`, `end`, `stroke`, `layer`, `uuid` are non-default. Move `arc_center`, `arc_mid_data`, `bezier_*`, `poly`, `corner_radius`, `stored_bezier_points`, `fill_color` into `Option<Box<ShapeExtra>>` that is `None` for segments and rectangles without radius: `Shape` falls to about 100 to 110 B (to be measured: `size_of` after the move). Saving 330,081 x (232 - 110) = 40 MB on jetson, without any sharing. The readers of the moved fields are the arc, bezier and polygon code: count them with `rg "\.(arc_center|arc_mid_data|bezier_c1|bezier_c2|corner_radius|stored_bezier_points|poly)\b"` and make them go through `extra()` / `extra_mut()` accessors. (b) and (c) overlap: after (b) the 66,945 unique shapes make (c) worth 8 MB more; before (b), (c) alone gives 40 MB with a smaller reader set than (b). Recommended order: (c) first, then (b) when its reader audit is done.

### Other cold parts

`Pad` 400 B + `copper_props` map (6.5 MB for 4,862 pads): a padstack with the default copper props for every layer needs no map (an `Option<Box<BTreeMap>>`). `Footprint` 656 B x 1,125 = 0.7 MB: not worth it. `Zone` 256 B x 125: no. Text 232 B x 3,411 (+11,259 properties): 3.4 MB, later.

## (d) The CPU copy of the scene primitives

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

## (e) A parked tab

A tab that is not shown is a whole `Box<State>` (`workspace/mod.rs: Tab { parked: Option<Box<State>> }`), swapped field by field (`Class::Tab`). A parked jetson tab keeps the heap of the shown one (the ledger: 691 MB, of which the scene copy 161, pick structures 141, connectivity 47, snap 39, uuid map 27, hit index 25) and the GPU buffers of its renderer (plan 004 released the coverage targets, not the buffers: `kelvin prims`, `tris`, cull lists, 150 MB). Two jetson tabs are about 1.4 GB of heap.

Design: park means "keep the document, drop what is derived":

1. On park: drop `Pcb` tables (pick geometry, picks, nets, boxes), the scene's CPU prims (after (d.1) they are 24 B), the hit index, the snap index, the courtyard session, the connectivity data and the zone triangulation cache. Keep the engine `Design` (board, schematic, undo), selection, view.
2. On return: rebuild what is derived through the open path (`Pcb::rebuilt` with the kept board): the board painter rebuild is 0.3 to 0.5 s on jetson and the first frame shows the last composed picture (plan 004 keeps one composed picture) until it is ready.
3. A parked tab then holds the model (109 MB, 50 MB after (a)-(c)), the schematic and the undo history: about 200 MB, from about 900 MB.

Saving: per parked jetson tab about 700 MB heap and 150 MB of GPU buffers. Not part of the resting total of one open board. Files: `shell/workspace/*.rs`, `shell/pcb.rs`. Gate: a test that parks and returns a jetson tab and compares the scene digest and the picks of `pick_pin_tests`.

## Where the total lands

(Arithmetic uses the first ledger; the post-cut reading of job 2 is in the progress file. All numbers are working set MB on the PC, UHD, `--scale 2`, headless.)

| Step | Change | Resting working set |
| --- | ---: | ---: |
| Ledger 1 (today) | | 1,864 |
| Headless-only buffers (readback ring and readback, 79 MB) are not in a window | -79 | 1,785 (the figure of a real window) |
| Job 2 of `pf-mem`: no pick geometry at open (-97), compact `Picks` (-12), no footprint owners table (-12.6) | -122 | 1,663 |
| Plan 014 (lane p014): coverage 492 MB to about 125 MB | -367 | 1,296 |
| (a) no `shapes` for arc-free chains | -15 | 1,281 |
| (c) `Via` boxed -5, `ShapeExtra` -40 | -45 | 1,236 |
| (b) shared footprint geometry (after (c): the unique shapes are cheaper too) | -50 | 1,186 |
| (d.1) 24-byte segment record on the CPU | -45 | 1,141 |
| (d.2) no CPU prim copy at all (instead of d.1: -133 of the prim and tri copies) | -88 more | 1,053 |
| (d, GPU) 24-byte record on the GPU | -45 | 1,008 |
| Courtyard session lazy (-22), snap index compact and lazy (-39 to -20), uuid maps shared (-27 to -13) | about -70 | about 940 |

The floor of the design: what stays whatever is done is the program and driver images (60 MB), the unexplained private memory (218 MB, to be split by ledger 2: part of it is the allocator and the thread stacks), the model (50 to 60 MB after (a)-(c)), the connectivity and zone triangulations (47 MB; they hold the same polygons as the board: sharing them with the model would save another 20), the painter's item map and owners (60 MB: a dense `u32` item number would halve it), the hit index (25), the schematic (24), Rune and fonts (25), the GPU buffers of prims, tris, board, instances (about 300 MB with the 24-byte record). Sum: about 850 to 950 MB.

**Under 600 MB is not reachable with this design.** The structure that sets the floor is the second copy of the picture's geometry: 2.87 million prims on the GPU (120 MB), the same on the CPU (until d.2), the per-layer coverage (125 MB at best), the painter's maps, and the connectivity with its own copy of the zone polygons. KiCad's own board window on the Mac holds 1,638 MB; its no-view figure (539 to 595 MB) has no GPU and no scene. To get under 600 MB with a view, the picture itself has to shrink: draw the 2.8 million segments and edges of footprint artwork from a shared instanced record (a footprint is 20 to 700 segments repeated by transform: instances of one `LocalDrawings` with a transform, drawn by instancing on the GPU: this turns 120 MB of prims into about 25 MB and removes the CPU copy of it), and keep the coverage per tile with shared uniform tiles. That is the same sharing as (b) applied to the renderer; it is the next design after this one, and it is the only route that gets within sight of the target. An honest bound for the resting figure of one jetson window with everything above done: about 900 MB; with instanced footprint drawing and the tile store sharing uniform tiles, about 600 to 700 MB.
