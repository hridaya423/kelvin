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
| `spawn_rebuild` duplicates the connectivity build | confirmed | read from the live structure on the engine thread in `ff2a58b94`; the counting test needs `KELVIN_AWAY=1` to take that path |
| Coalescing shape ids (2.32 M slots to 420 k) and building netname text when visible | not started | pf-open measured 39 % (jetson), 68 % (video), 75 % (vme-wren) of shapes hidden at fit |

## Critic `c-edit` on the candidate `4ea39ee2e` (`~/kelvin-build/critic/pf-edit.md`)

| Finding | Verdict | What changed, and the proof |
| --- | --- | --- |
| F1 net change carried in place leaves `Carried.nets` stale | confirmed | `Pcb::carry` patches the two net vectors (`046601a77`). `a_net_changed_in_place_keeps_the_net_tables_and_the_highlight_of_a_whole_build` (jetson, `KELVIN_AWAY=1`, 6 steps with undo and redo; highlight count, lit digest, `net_bounds`, ratsnest): fails with the patch off (`pad-net net 3: 101 lit against 100`), passes with it |
| F2 `Scene::query` sees a joined run as one box | confirmed | `query` tests each primitive of a run (`46d2169ef`). The critic's tests are `pcb/run_tests.rs`: two of the three fail without the fix (`only new [Some(Drawing(0))]`), all pass with it. The critic's app test of snap anchors is not ported: `board_anchors` is `query` plus the item's anchors, and the render test compares `query` |
| F2b the connectivity read joins the ratsnest before the carry | confirmed, and worse than read for a large footprint | read after the carry, bounded (`9d4f192bc`): command and carry on jetson 523 and 792 ms against 1,219 and 1,628 ms for the largest footprint when it only moved into the thread, 445 and 430 ms with the 50 ms bound; small edits 12 to 41 ms against 13 to 145 ms (PC under load; compare within one run) |
| pf-mem: the ratsnest lags a placement by 0.25 to 0.5 s | confirmed | the carry redraws the shown ratsnest when the engine's is ready within 50 ms (`9d4f192bc`). `the_frame_of_an_edit_shows_the_ratsnest_that_the_rebuild_will_show`: after a footprint move the new lines are in the frame (192, 41, 86 ms) where they came with the rebuild (241 to 288, 97 to 131, 136 to 153 ms); fails with the redraw off. A ratsnest slower than 50 ms (the largest footprint: 446 to 632 ms) arrives with the rebuild, as on `v02`. The deleted-item path (hand over) redraws too, but the test cannot read it: the app holds no `Pcb` between that frame and the rebuild |
| F9 the in-place rebuild keeps the old highlight (open on `bd519ab84`) | confirmed | `Shown::patched` clears the emphasis before `caught_up` (`f89c0f9da`). `a_selection_dropped_before_the_deferred_refresh_leaves_nothing_lit` (pic_programmer, footprint rotate and track move, warm-up first, asserts that the in-place path ran): without the fix 336 slots stay lit, with it 0. The critic's second point is fixed too: the in-place path applies the view it is given (colours, opacity, page); `a_scene_caught_up_in_place_shows_the_view_that_it_is_given` |
| F3 duplicate handles and a partly lit menu candidate | confirmed | a candidate lights every painted handle of its item, as KiCad brightens the whole item (`PCB_SELECTION_TOOL::highlightInternal`) (`3729260dd`). No other place takes emphasis from hit handles: selection, net highlight, hide and drag use `pcb.handles(item)` |
| F4 a lone `Polyline` slot would read as a run | confirmed (latent) | a board painter that emits a polyline panics in `paint_into`; which shapes are one primitive is an exhaustive `match` (`encode.rs`), tested against `encode` for all 14 variants (`46d2169ef`) |
| F5 the equality test is narrow | partly fixed | the digest now includes each entry's layer read sets; net steps have their own test. Still not covered: text, outline and zone-net edits, a flipped board, high contrast, a layer toggle between in-place edits, the hit index |
| F6 the progress file contradicted itself on `KELVIN_AWAY` | confirmed | fixed under "What remains" |
| F7 a test allocator in every app test run | confirmed | installed only with `--features count-allocs` (`046601a77`); the counting tests refuse to run without it |
| F8 `scene.rs` over 1,000 lines | confirmed | hit and query code in `scene/query.rs`, drag code in `scene/moving.rs`, tests in `scene/tests.rs`: 988 lines |

Found after the candidate, by my own gates:
- No render run had followed `046601a77`, and `bd519ab84` had 3 failing render tests. Two compared a digest index that had moved. The third was a real gap in the layer-toggle tracking: a footprint field forced visible by a selection read no layer, so after a deselection a layer toggle could skip its repaint (`0b4a110e3`).
- The F1 test's track steps never changed a net, because KiCad's commit propagates a connected track's net back (the critic saw the same). The test now adds a via away from the board, changes its net and asserts the net (`f89c0f9da`).
- No app run had followed `9d4f192bc`: `a_move_drop_carried_on_the_command_thread_...` failed (6 ratsnest lines in the carry of the command thread against 0 on the frame). The test now states that difference and checks that the early lines are those of the rebuilt board (`5efeec16c`).

### Gates on `5efeec16c` (merge of `v02` `0b9bac3a4` is `51b45eb9f`; PC, perf profile)

| Gate | Result |
| --- | --- |
| `cargo xtask comments` | 0 forbidden |
| render tests (at `51b45eb9f`; render is unchanged since) | 142 passed, 0 failed, 5 ignored; shader cache 1 passed |
| app tests | 1931 passed, 1 failed, 45 ignored. The failure is `saving::tests::a_save_that_finds_the_backup_still_running_...`, whose 20 s limit a loaded machine exceeds |
| pixels, 39 scenes against a build of `v02` `0b9bac3a4` made in the same batch | 39 identical, 0 different |
| pick digests | `0xf80f084932fd317d`, `0x278bacdae5ad6075`, `0xc4e408dd49b51a5d`: the pinned three |
| GPU buffers of the jetson board scene (`the_gpu_buffers_of_the_jetson_board_scene`) | 158.7 MB on `v02`, 148.7 MB here; coverage 128.5 MB on both |
| F1 net test (Mac, debug, jetson; a via and a pad whose nets really change, 7 steps) | passes; with the patch off it fails: `first-via-net net 2: 637 lit against 638, bounds equal false`, `pad-net net 3: 101 lit against 100` |
| `an_edited_jetson_scene_equals_a_scene_built_from_scratch` | 12 of 12 steps equal inline (PC) and with `KELVIN_AWAY=1` (Mac, debug) |
| ratsnest test on the merged head | queued on the PC; the numbers in the F2b rows are from `9d4f192bc`, before the merge |

Clarification menu, one scene on pic_programmer (`--scene clarify-highlight`): `~/kelvin-build/perf/pf-edit/clarify-v02.png` lights the one stroke of the D11 reference under the pointer, `clarify-head.png` lights the whole text, as KiCad does.

The two `shell::saving` backup tests: 2 passed on `v02` (`559459be7`, 36 s) and 2 passed on this head (16 s), same PC and profile. The earlier "the backup did not end" is their 20 s limit on a loaded machine.

## Scene design (`neon2/scene.md`), step 1 and the verdicts so far

### Step 1: coalesced handles

Done in `pcb/mod.rs` (`paint_into`, `runs_on`), `scene.rs` (`Encoded::extend_runs`, `Scene::hit_test_by_prim`, `lit_words`) and the app's select and hover paths. `draw_glyphs` is unchanged: joining consecutive one-primitive shapes of one item with one layer, paint, level of detail and fade covers glyph strokes and every other run (pad copper, drill, outline segments), so the polyline form of the design is not needed. Polygons, polylines and images are never joined.

| Measure (jetson, perf profile, PC) | Before | After |
| --- | ---: | ---: |
| slots (handles) of the board scene | 2,318,669 | 460,956 |
| resident CPU bytes of one built scene, without the hit index | 241.9 MB | 196.2 MB |
| resident with the hit index | 266.8 MB | 213.1 MB (minus 53.7 MB) |
| `HitIndex::build` (second build, warm) | 179 ms | 46 ms |
| `BoardScene::build` | 1,467 to 1,819 ms | 1,568 to 1,778 ms (no change; noise) |
| gate: pixels of the 39 snapshot scenes (13 scenes x 3 boards) | base | 39 identical, 0 different |
| gate: `pick_pin_tests` digests (pic_programmer, video, jetson) | `0xf80f084932fd317d`, `0x278bacdae5ad6075`, `0xc4e408dd49b51a5d` | the same three |
| gate: render tests | 131 | 133 passed (two added this lane) |
| gate: `an_edited_jetson_scene_equals_a_scene_built_from_scratch` | 12 steps equal | 12 steps equal, inline and with `KELVIN_AWAY=1` |

Verdict on the design's falsifier: slots under 500,000: confirmed (460,956). Saving of at least 60 MB: confirmed, 53.7 MB on the CPU scene and 10.0 MB of GPU buffers, 63.7 MB. My earlier estimate of 17 to 24 MB for the GPU half was wrong. The design's "`HitIndex::build` 190 to 35 ms": confirmed (179 to 46 ms).

What changed from the design's text (all three exactness points):
- **Pick and hover.** `Scene::hit_test` still returns one entry per slot. A coalesced slot would have changed two answers of the app: the union box of the hit shapes that `gather_under` uses for `Hit.bounds`, and the area that `hover.rs` uses to break ties between two items at the same pixel distance (one stroke's box against the whole text's box). `Scene::hit_test_by_prim` answers per primitive for a slot that is a run (several primitives, no triangles, no polygon edge): the distance and box of the primitive, as the old one-primitive handle did. `board::under` returns the box; `Hit.scene_box` joins them; `hover.rs` ranks by the box it is given. The three pick digests (PC, run from pf-mem's `pick_pin_tests`, copied in and not committed) match, and the whole app test run at `a77450b8e` gives 1889 passed, 3 failed, 38 ignored (1,321 s): `board_display_tests::the_board_draws_the_drawing_sheet_...` (a `remove_dir_all` of its temp directory; passes alone), and two `shell::saving::tests` (`a_quit_without_edits_waits_for_a_running_backup_in_a_live_window`, `a_save_that_finds_the_backup_still_running_...`: "the backup did not end" within 20 s, also alone; a git history backup, no scene code; I did not run them on `v02`, so I cannot say they are not mine). An earlier run at `79c174a7c` had two other failures (`edits_made_while_a_rebuild_runs...`, `a_third_edit_key...`): the bounds fault of `caught_up` described below, fixed at `56fbc9e64`; both pass.
- **Candidate menu.** The handles of a `Candidate` (the lit shapes of a clarification menu) are now the coalesced slots, so a text lights as a whole where it lit only the strokes under the pointer. Cosmetic, in a menu; the snapshots are listed with the gates above.
- **`Scene::clear_emphasis`** visits `lit_words` (the words that turned non-zero since the last clear) in place of every word: O(lit), as the design says. `lit_words` is a superset of the non-zero words by construction (`write_emphasis` and `set_moving` record a word when it leaves zero); `Scene::clone` copies it.
- Two tests needed a change: `a_board_scene_patched_on_a_thread_...` hid handles 0..400 and 400..800 by number; with 461 k slots on the preview board the numbers are out of range, so it hides the first and the second half of the slots (`Scene::slot_count`).

Also fixed on the way (not in the design): `BoardScene::caught_up` left the scene bounds at the union of the old and new boxes after a move (two app tests that compare the drawn digest of an edit that waits beside a rebuild failed on it); it now recomputes the bounds from the items, as `patched` does. A track whose net changes is carried in place (`Pcb::carry` refused it before; the repaint reads the net at paint time): the track and big-footprint steps no longer fall back to `BoardScene::patched`. Measured on the engine-thread path (`KELVIN_AWAY=1`, jetson): the background window of a track move 0.95 to 1.36 GB before, 0.60 GB after; undo of it 0.46 GB; the small-footprint move 0.48 GB; the big footprint 6.8 GB (before 8.3 to 10.9 GB); 12 of 12 steps equal to a scene built from scratch.

### Verdicts on the findings of `scene.md`

| Finding | Verdict | Reason |
| --- | --- | --- |
| 4, step 1 (coalesce handles) | confirmed, with the changes above | 2,318,669 to 460,956 slots; pick digests and snapshots unchanged |
| 4, step 3 (`VisPred`, paged slab, layout.rs) | not started | waits for p014's renderer; `renderer/upload.rs` and `staged.rs` are mine from `405290ceb` |
| 2 (a layer toggle without repaint) | changed: 495 ms to 27 ms is measured and the remaining 27 ms are the items that read the toggled layer; the mask in `Look` is the way to 0.05 ms | see the table of the first design |
| 1 (one paged slab for the GPU buffers, the cache file and picking) | not tested | no code yet; step 3 |

### Interface for pf-mem's `FootprintFacts` and `ItemIndex` (what the engine-side lookups of this lane need)

`prepare_board_lookups_later` (engine, `core/mod.rs:918`) builds four things on a thread per revision: `board_child_counts`, `board_item_map`, `SnapIndex::build`, and the courtyard session. After pf-mem's change:
- `board_item_map` and `each_child_id` become reads of `ItemIndex`. They need: `lookup(uuid) -> ItemId`, `children(uuid) -> impl Iterator<ItemId>` (the footprint's pads, drawings, zones, points, groups; today `board_child_counts`), and the "shared" list of duplicated ids, each against the board revision they were built for. The same-length edits carry the `Arc`.
- `SnapIndex::build` keeps three tables, all of one board: `keys` (`view_keys`: one positional key per item), `ids: HashMap<Kiid, u32>` (uuid to index in `keys`; this is a second copy of `ItemIndex` and goes away when the rank of `ItemIndex` is the index), `boxed: BoxIndex` (an R-tree over one box per item), `unboxed`. What it needs from the pointer diff: the list of changed footprint indices, the changed track, drawing and zone indices (the diff the engine computes where it installs the board). With that list the snap index removes and re-inserts the boxes of the changed items (a track move: one entry; a footprint move: the footprint, its pads, its drawings), keeps `keys` while the collection lengths are equal, and rebuilds only when a length changed (`ItemIndex` says so). `BoxIndex::new` builds a packed tree today; it needs an `update(index, old_box, new_box)` or a rebuild of the packed tree from the carried `boxed` vector with the changed entries replaced (the second is a sort of 366,000 boxes, about 40 ms; the first is O(change)).
- Scene step 6c (`PickGeometry::carried`) already takes `old` and `new` boards and uses `kept_places` (uuid map of the whole list) to decide which footprints are kept: with the diff and `ItemIndex` it takes the changed indices directly and the O(footprints) hash maps of `kept_places` go away.
- Not asked, but a reader of the diff in my lane: `Pcb::carry` (app) compares `same_lists`, `same_footprint_parts` and the track uuid per id. With the diff it needs no comparison of its own.

## Last items (2026-12-08, closed under the wind-down)

| Item | State | Number |
| --- | --- | --- |
| Ratsnest in the edit frame, rerun on the merged head `0d98cddaf` | done | footprint moves show the new lines in the edit frame at 31, 18 and 18 ms; the rebuild comes at 63, 56 and 54 ms |
| `a_pick_cache_carried_over_...` failed on `v02` after the 512-entry cache cap | merged (`8147b8891`) | no wrong value; the test compared which entries a capped cache holds |
| Select all: the shown selection was looked up on every call (`t3/pf-edit-selection`) | merged (`095a3004e`) | jetson, 28,093 selected: 30.8 ms per call to 0.022 ms |
| The first pointer move of a move tool started right after a placement (`t3/pf-edit-lookups`) | last candidate | jetson, `tools/mem/first_drag.py`, 5 before and 5 after on the loaded PC, `v02` `4a7ffb4e7` against the candidate: median 205 ms to 93 ms (before 187, 179, 586, 205, 227; after 73, 82, 93, 298, 101) |

### The carried item table and snap index

The engine rebuilt both from nothing after every edit (`kelvin-board-lookups` thread), and the first pointer move of a tool waited for them. `core/lookup_carry.rs` now carries them:

- `touch_of` is the one place that reads an edit's `Diff`: a changed board or project setting, an added or removed board item, or an id that is no uuid means a rebuild; otherwise the modified ids.
- `Lineage` holds that answer for each revision step: at most 64 steps and 16,384 ids (256 KB of ids). A step with more ids is a rebuild, and the oldest steps are dropped to stay under both limits. A revision that no step leads to (a rewound draft, a dropped step) means a rebuild.
- `BoardItems::still_holds` keeps the item table only when the board has the same ids in the same places: all board-level lists, and the children of each touched footprint.
- The snap index is carried only over the item table that it was built over: it holds a `Weak` of that table, and a rebuilt table means a rebuilt index.
- `SnapIndex::patch` (`core/pcb_snap/index.rs`) rewrites the boxes of the touched items, and of every item whose box reads the board (a text that names another item, a dimension, a table, a text box, a barcode, a group), then the tree above them. A changed key means a rebuild.
- In a test or debug build each carried value is compared with a fresh one, and a difference panics.

Memory: the carried state is the same two values that were held before. On jetson: item table 376,771 entries, 12.1 MB; snap index 19.2 MB (6.2 MB of tree boxes, 13.0 MB the rest). New: a list of the boxes that read the board (41 numbers on jetson) and the revision steps (above). While a patch runs on an index that another reader still holds, its tree boxes are copied.

Each rule has a test in `core/lookup_carry_tests.rs` that was seen to fail with the rule switched off (debug test build): added, removed, board settings, project settings, unreadable id, untracked revision, table shape, snap keys, footprint boxes that read the board, group boxes. With the added, removed, untracked, footprint or group rule off, the cross-check itself panics (`the carried snap index differs from a fresh one`). For the settings reasons the shape check or the always-recomputed set still gives a right answer, so only the test of the reason fails.

| Gate (PC, perf profile) | Result |
| --- | --- |
| `core::lookup_carry`, `core::pcb_snap`, `core::board_items`, `core::effects`, ignored ones included, on `800a10f0a` | 23 passed |
| carried against fresh after every edit on seven demo boards, jetson among them | equal on all. 46 of 48 edits carried. On `complex_hierarchy` the diff of the footprint move and rotate lists added items, so both rebuild. `interf_u` refuses the rotate (duplicate uuid), which the test skips |
| engine `core::` and `ax::` (head before the last two merges of `v02`) | 987 passed, 1 failed: the writer census on `save.rs`, fixed on `v02` by `c76038495`; it passes in the run of the first row |
| app tests matching `snap`, `move`, `undo` (same head) | 220 passed |
| `cargo xtask comments` | 0 forbidden |

## Critic `c-edit3` on `6f2bdb09c` (`~/kelvin-build/critic/pf-edit-3.md`): merge after fixes

| Finding | What changed |
| --- | --- |
| B1, B2: `Lineage::snap` checked the old index against the table of the current revision, which might just have been rebuilt, so a diff that says "modified" while uuids or places change (delete and add in one batch, `item.replace`, Change Footprints, `board.repair_board`) panicked or left a stale index | confirmed. The critic's fix is applied: the index is carried only over the item table it was built over. With that line switched off five tests fail (out of bounds in `Key::view`, and the cross-check), with it they pass |
| M1: a variant's field value that names another item was not seen | fixed (the critic's change) |
| M2: `pcb_snap.rs` over 1,000 lines | the index is `core/pcb_snap/index.rs` (410 lines); `pcb_snap.rs` is 734 |
| M3: no size bound on the kept steps | 16,384 ids, tested by `the_kept_steps_hold_a_bounded_number_of_ids` |
| M4: no test changed a uuid or a place under a "modified" diff | `a_modified_diff_that_moves_an_item_in_its_list_keeps_neither`, and the critic's tests in `core/lookup_carry_attack_tests.rs` |

The critic's probes that call `patch` as the old code did (`release_build_behaviour_*`, `brute_*`) are not kept: they measure the old call, not the fixed path. No timing was repeated in this round; the carried-edit count on the seven boards is in the gate below.

| Gate (PC, perf profile, `5d93829b6`: the fixes on `v02` `3eb1c1534`) | Result |
| --- | --- |
| `core::lookup_carry` (with the attack tests), `core::pcb_snap`, `core::board_items`, `core::effects`, ignored ones included | 33 passed |
| carried against fresh on the seven demo boards | equal; 46 of 48 edits carried, as before the fix |
| engine `core::` and `ax::` | 1000 passed, 0 failed, 15 ignored |
| `kelvin-app` test build | compiles |
| `cargo xtask comments` | 0 forbidden |

## What remains

Nothing is in progress after the last candidate; see "Later". `KELVIN_AWAY=1` is a switch of this lane's own ignored tests (`edit_counts_tests.rs`, `sent_away`): it sends the edit through the engine thread as the app does. No product code reads it.

## Later

Measured or read, not done, under the wind-down of 2026-12-08.

- The first pointer move after a placement is still 73 to 298 ms (median 93), over the 16 ms interaction budget. In the trace of the lookup thread `board_child_counts` runs before the lookups (about 27 ms), then the item table check takes 22 to 28 ms and the snap index 19 to 43 ms (traced before pf-mem's snap layout was merged). `still_holds` runs twice for one edit, once for the table and once for the index: a small change.
- An edit that adds or removes a board item rebuilds both lookups, as before, so a move right after a delete or a routed track still waits for the full build. The same holds where a move itself adds items (`complex_hierarchy`; teardrop regeneration is the likely cause, not checked).
- `t3/pf-edit-first-move` (`8ea3a0245`): a Move pressed while the board is rebuilt does not wait for the rebuild. Not sent: 5 before and 5 after runs of `tools/mem/first_drag.py` showed no gain (median worst frame 227 ms against 230 ms), because the slow frame of that script is the first pointer move, not the key. App suite on it: 1928 passed, 6 failed (version-control job timeouts, backup timing, a Windows file lock), none in code it changes.
- Layer toggle 27 ms (a visibility mask in `Look` and `coverage.wgsl` is the way down).
- Select a footprint, 24 ms median; not sampled.
- The 0.3 ms and 1 MB edit target; paged slabs (scene step 3); text built when visible. No paged layout lands from this lane, so "Layout for pf-open" above is final for it.

## What a reviewer should attack first

0. `core/lookup_carry.rs`: a change to the board that no `Diff` names, or that bumps no revision, now survives a carry where the full rebuild used to repair it. Connectivity writes net codes without a commit (no box reads them). The other place is `box_reads_the_board` in `pcb_snap.rs`: a box that depends on something outside its own item and is not in that set.
1. `Entry.anys` and the flip test in `BoardScene::set_visibility`: a pad or via whose flash set is empty never repaints; check that `any_flash_visible` records the set before it returns, in every path of `paint_pad` and `paint_via` (the equality test `layers_hidden_and_shown_one_at_a_time_draw_the_content_of_a_whole_build` covers the preview board only, not blind vias or a locked pad).
2. `BoardScene::caught_up`: it repaints only zones, the outline and the items repainted since the last patch; an edit whose ids include a footprint zone or a table drawing relies on `Pcb::carry` refusing what it cannot repaint in place (`same_footprint_parts`).
3. `BoardScene::caught_up` now applies the view and restyles, as `patched` does; check a colour or opacity change between the engine's edit and the deferred refresh in the app, which only a render test covers.
4. The connectivity read on the engine thread (`engine.design().connectivity()` blocks until the ratsnest thread is ready): check it cannot wait on the thread that holds the engine.
