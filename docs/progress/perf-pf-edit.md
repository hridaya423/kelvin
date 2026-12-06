# Performance lane `pf-edit`: the edit path and the frames

Lane `pf-edit` of the performance campaign of 2026-12-06 (`docs/briefs/perf-lanes.md`). Worktree `/Users/hridyaagrawal/Honey/kelvin-wt/pf-edit`, build directory `C:/kelvin-build/target-v02-pf-edit` on the PC, scratch `D:/kelvin/build/tmp-v02-pf-edit`, profile `perf`. Board: jetson-agx-thor-baseboard unless named.

Target: an edit command and the frame that shows it under 16 ms; every interactive frame (pan, zoom, hover, select, drag, net highlight, layer toggle) under 8.3 ms of CPU; a cost that follows what changed and what is visible, not the size of the board.

## Tools

- `crates/app/src/shell/edit_counts_tests.rs`: the ignored test `what_an_edit_and_a_frame_copy_on_jetson`. It carries a counting global allocator (test builds only) and prints one `kcount` line per edit phase and per frame kind: wall time, allocations and bytes of the UI thread, of every other thread, and each allocation of 128 KiB or more (`u` for the UI thread, `t` for another thread), which is where a duplicated vector shows. Run: `~/kelvin-build/pc-sh pf-edit 'cargo test --profile perf -p kelvin-app --bin kelvin-app -- --ignored --exact shell::edit_counts_tests::what_an_edit_and_a_frame_copy_on_jetson --nocapture'`.
- `D:/kelvin/build/tmp-v02-pf-edit/snaps.sh <exe> <outdir>`: 13 board scenes on jetson, video and pic_programmer (light theme), PNG per scene. Baseline: `D:/kelvin/build/tmp-v02-pf-edit/base-png` from `C:/kelvin-build/perf-bin/kelvin-app.exe` (v02 at `5f4439333`, before this lane).

## Profile

Counts from `what_an_edit_and_a_frame_copy_on_jetson` on the PC (perf profile, jetson board, the machine runs ten lanes, so times are indicative and counts are exact). Run of 2026-12-06 at v02 `e68d4ba1d` plus this lane's counting test only (before any change).

| What | Wall (ms) | Copies and allocations |
| --- | --- | --- |
| edit command and its carry on the frame (move track, small footprint, big footprint, delete, net change) | 10 to 90 | UI thread 8k to 88k allocations, 1 to 25 MB; engine thread and rayon 20 to 100 MB, 17 to 43 allocations of 128 KiB or more |
| background rebuild of the scene after each edit (`Pcb::rebuilt`) | 150 to 310; 930 to 1480 for the big footprint | 1.1 GB per edit, 380 to 640 MB of it in allocations of 128 KiB or more (500 to 580 big allocations); 8.3 to 9.5 GB for the big footprint |
| install on the frame (`install_board`) | 0.5 to 4 | 3.1k allocations, 0.45 MB |
| full `ConnectivityData::build` per edit, started again by `spawn_rebuild` | 80 to 130, 890 under contention | all cores, the engine already holds the live data |
| hover (`first_hit`) | 0.04 | 10 allocations |
| hit test (`hit_test`) | 1.0 | 6k allocations on rayon workers |
| select a footprint | 26 | 6.4k UI allocations, 522k on other threads, 106 MB |
| deselect | 0.7 | |
| highlight a net | 2.3 median, 43 first | 2.9k UI allocations, 30 MB on other threads |
| layer toggle (`show_layers`) | 495 | 10.7M allocations, 2.8 GB, 1,786 big |
| drag a big footprint (`translate_all`) | 0.03 | |
| zoom (`set_zoom`) | 0.00 | |

Phases inside the background rebuild (`kprobe`, ms): `patch.plan` 7 to 19, `patch.items` 28 to 40, `patch.order` 6 to 15, `patch.paint` 3 to 45, `patch.rewrite` 0.4 to 45, `patch.bounds` 2.5, `rebuild.connect` 16 to 24, `connectivity.build` 80 to 130.

Reading: no frame kind except the select and the layer toggle is near the 8.3 ms budget on its own. The layer toggle repaints every item that reads visibility (nearly all) and tessellates each again. The select spends its time in `select_footprints` and the hit index, which a clone of the scene dropped before this lane. Every edit pays for a scene that is rebuilt in the background even when the carry already drew the edit in place, and for a connectivity build that the engine already has.

## Findings

Numbers: jetson, perf profile, loaded PC (times indicative; counts exact). "before" is the profile above, "after" the run of the named commit.

| Lead | Verdict | Gain | Commit |
| --- | --- | --- | --- |
| A layer toggle repaints every item that reads visibility (`repaint_where` on `deps::VISIBILITY`) | confirmed, changed: the painters read the toggled layer's visibility only for a locked shadow, a footprint side, text and zones; the pad and via reads were over wide (any flash layer) | layer toggle 495 ms and 2.8 GB to 27 ms and 141 MB (F.Cu); 10.7 M allocations to 0.5 M. Each `Entry` records the layers it read (`layers`), the sets it asks "is any visible" about (`anys`, a pad's or via's flash layers) and a physical-layer flag; a toggle repaints an item only when one of its reads can flip | `67fb05412`, `d9db703a2` |
| Hit index dropped by `Scene::clone`, rebuilt on every edit (172 MB of allocations) | refuted as a win: a retained, shared index saved 170 MB of the background rebuild but made the edit carry about twice as slow (50 ms) for a reason I could not isolate; reverted | none | `446ad053d` |
| Copy-on-write copies of the scene pools on the engine thread (`drawn` clone) | refuted: a hollow `drawn` scene moved no number | none | `446ad053d` |
| `plan` allocates 3 uuid vectors and 3 hash maps per edit | confirmed, small: 70 MB of 1.1 GB; the plan compares in place | about 6% of the rebuild's bytes | `67fb05412` |
| `board_items` builds an 18 MB vector three times per edit (`nets`, `connect`, `picks`) | confirmed, small: an iterator, and `connect` skips the scan when no flash changed | 54 MB per edit | `446ad053d` |
| `spawn_rebuild` runs a second `ConnectivityData::build` per edit (80 to 130 ms, 890 ms contended) | confirmed; the edit through the engine thread now reads the live connectivity on the engine thread (`Carried.connected`) and the rebuild uses it | see "Edit through the engine thread" below | `ff2a58b94` |
| `BoardScene::patched` is O(board) for an edit that the carry already drew in place | confirmed; an edit carried in place (`Carry::Picks`) catches up only the zones, the outline and the items repainted since the last patch (`BoardScene::caught_up`) | see below | `ff2a58b94` |

### Where the 1.1 GB of one edit goes (sampled, `KELVIN_SITES=1`, stride 997)

The background rebuild allocates 1.0 to 1.2 GB and 1.5 to 1.7 M blocks for a track move; the scene's own pools are about 100 MB of it. The blocks come from, in order of samples on `move-track#1`: the pick tables carried for the new board (`tables::picks` 197 samples, footprint hulls and boxes: `footprint_hull::bounding_hull`, `text_to_polygon`, `text_bbox`, `Clipper64::execute` about 600 samples together), and the full `ConnectivityData::build` (`add_cluster`, `search_connections`, about 180 samples). These are not the render scene. The pick tables belong to lane `pf-mem`; the connectivity read is this lane's (done for the engine-thread path).

## For another lane

- `pf-mem`: the largest allocation count of an edit is the carried pick tables. `Carried::fresh` and `PickGeometry::carried` recompute footprint hulls with Clipper for every footprint on every edit (`footprint_hull::bounding_hull` → `transform_oval_to_polygon`, `text_to_polygon`, `Clipper64::execute`: about 600 of 1,600 samples). Only the edited footprints' hulls change. Also `tables::picks` calls `board_items` (now an iterator in this lane's change: the one-line edit in `tables.rs` is mine).
- Engine (`pf-drc` or the engine lane): per edit the engine rebuilds `SnapIndex::build` (41 MB), `board_item_map` (33 MB), `each_child_id` (21 MB) in `prepare_board_lookups_later`, and `Shared<Footprint>::deref_mut` clones a footprint's drawings 111 to 148 times (20 to 26 MB) on a track move.
- `p014` (renderer): `Renderer::cull` recreates its buffers and bind groups whenever a layer's primitive or triangle count changes, and `Renderer::composite` creates a bind group for every warped zoom frame. Static reading, not measured here.

## Layout for pf-open

State: **changing** (no paged slab exists; this is the layout of the scene as it is on `2e8f36395`). pf-open can serialize these now; a later change of mine to a paged layout would change the second column, not the first.

Flat plain data already (`Pod` or `Copy`, no pointers): per layer `prims: Pool<GpuPrim>` and `tris: Pool<GpuTri>` (`Pool.items` is one `Vec<T>`; `dirty` and `base` are runtime state and are not part of the image); `emphasis: Pool<u32>`; `looks: Pool<Look>`; `look_of: Pool<u32>`; `slots: Vec<Slot { code: u32, start: u32 }>`; `free_slots: Vec<u32>`; `BoardScene.owners: Vec<Owner(u64)>`.

Not flat today (needs a flat form in the image): `Pool.free: BTreeMap<u32, Vec<u32>>` (free ranges by length; write as `Vec<(len, start)>` sorted, rebuild the map on load); `Scene.listed: HashMap<u32, (Range<u32>, Range<u32>)>` (write as a `Vec<(slot, prims.start, prims.end, tris.start, tris.end)>` sorted by slot); `Scene.big_bounds: HashMap<u32, (V2, V2)>` (sorted `Vec<(slot, [i32; 4])>`); `Scene.look_ids: HashMap<[u32; 3], u32>` (derived from `looks`, rebuild on load); `PlacedImage` with `Arc<Image>` (store the pixels apart); `BoardScene.items: HashMap<Owner, Entry>` with `Entry { handles: Handles (One or a Vec), deps: u8, layers: Lset(u128), anys: [Lset; 2], bounds }` (write as sorted `Vec` of fixed records plus one flat `Vec<Handle>` that the records index; `layers` and `anys` were added by this lane in `67fb05412` and `d9db703a2` and are needed for a layer toggle after a cached open to repaint only what it must); `BoardScene.layers: HashMap<(i32, Paint), LayerId>` and `Built { view, pixels_per_nm, uuids }` (small).

Not in the image: `index: OnceLock<HitIndex>` (rebuilt after the map, 172 MB of allocations, 25 MB resident; it is a function of the slots), `staged`, `damage`, `moving`, the scratch vectors.

Version number: none yet. I will add one `u32` constant next to the image type when the paged layout lands; until then treat the image as unversioned.

## Investigator's design (`neon2/render.md`, Finding 5 and parts of 4), point by point

| Claim | Verdict | My number |
| --- | --- | --- |
| A layer toggle repaints about 360 k items because every painter sets `deps::VISIBILITY` | changed: the flag was wide, but the painters read the visibility of the track's own layer only for a locked shadow (the layer's visibility is a `LayerStyle` bit in `restyle_layer`); pads and vias read it through the flash-any test, which flips rarely | 495 ms and 2.8 GB to 27 ms and 141 MB with a read-set per item and a flip test per "any" read. Not yet 0.05 ms: the items that still read the toggled layer (footprint side, text, zones, locked shadows, pads whose flash set shrinks) repaint; a visibility mask in the `Look` table is the remaining step and needs `coverage.wgsl` (lane p014) |
| A paged slab with free lists makes an edit O(change) and deletes `Pcb::rebuilt` | not built, not refuted: the scene's own pools are about 100 MB of the 1.1 GB of one edit; the sampled blocks are mostly the carried pick tables and the full connectivity build (see above), so deleting `Pcb::rebuilt` alone does not reach 1 MB while those stay | the carry in place already costs 8.4 k UI allocations (3.7 MB) for a track; the background rebuild is the 1.1 GB |
| `Scene::clone` drops the hit index and `select` rebuilds it | confirmed as a cost (172 MB, 83 blocks at 0.5 MB); retaining the index in the clone did not pay (carry about twice as slow, not isolated) | reverted, `446ad053d` |
| `spawn_rebuild` duplicates the connectivity build | confirmed | read from the live structure on the engine thread in `ff2a58b94`; the counting test needs `KELVIN_AWAY=1` to take that path; run blocked by the disk floor, see "What remains" |
| Coalescing shape ids (2.32 M slots to 420 k) and building netname text when visible | not started | pf-open measured 39 % (jetson), 68 % (video), 75 % (vme-wren) of shapes hidden at fit |

## What remains

- Not verified on the PC: the effect of `ff2a58b94` on an edit through the engine thread (`Carried.connected`, `caught_up` in the engine-thread path). The equality test passes with `caught_up` on the inline path (12 steps equal, `bu8fu27q4`); the run of `KELVIN_AWAY=1` was refused at the disk floor of drive D (14.8 GB of 15 GB). Commands to run: `KELVIN_AWAY=1 cargo test --profile perf -p kelvin-app --bin kelvin-app -- --ignored --exact shell::edit_counts_tests::an_edited_jetson_scene_equals_a_scene_built_from_scratch --nocapture` and the same with `what_an_edit_and_a_frame_copy_on_jetson`.
- The 0.3 ms and 1 MB edit target is not reached; the floor is not proven. Measured pieces of it: 1.0 to 1.2 GB per edit, of which the pick tables carried for the new board (Clipper hulls of every footprint), the full connectivity build and the engine's lookups (`SnapIndex`, `board_item_map`) are most; the scene pools about 100 MB.
- The layer toggle is at 27 ms, not 0.5 ms (see the table).
- Select a footprint costs 24 ms median (hit-test ranges and 1.2 M allocations of other threads); not sampled yet (the sampler exists: `KELVIN_SITES=1`).
- Built-when-visible text and shape-id coalescing: not started.
- `cargo xtask comments` ran clean at `446ad053d` (0 forbidden); run again after the last edits.

## What a reviewer should attack first

1. `Entry.anys` and the flip test in `BoardScene::set_visibility`: a pad or via whose flash set is empty never repaints; check that `any_flash_visible` records the set before it returns, in every path of `paint_pad` and `paint_via` (the equality test `layers_hidden_and_shown_one_at_a_time_draw_the_content_of_a_whole_build` covers the preview board only, not blind vias or a locked pad).
2. `BoardScene::caught_up`: it repaints only zones, the outline and the items repainted since the last patch; an edit whose ids include a footprint zone or a table drawing relies on `Pcb::carry` refusing what it cannot repaint in place (`same_footprint_parts`).
3. `Shown::patched`'s in-place path skips `restyle()`; `update_items` restyles only when the layer count changes.
4. The connectivity read on the engine thread (`engine.design().connectivity()` blocks until the ratsnest thread is ready): check it cannot wait on the thread that holds the engine.
