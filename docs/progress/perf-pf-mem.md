# Performance lane `pf-mem`: memory of the app at rest

Brief: `docs/briefs/perf-lanes.md`. Task: `~/kelvin-build/perf/tasks/memory.md`. Branch `t3/pf-mem-structures` (earlier `t3/pf-mem-ledger-compact-picks`), symlink `~/Honey/kelvin-wt/pf-mem`. Builds through `~/kelvin-build/pc-sh pf-mem '...'` (build dir `C:/kelvin-build/target-v02-pf-mem` since 2026-12-08; the scratch folder stays on D).

The user: "memory cant be this shit. Make memory AS EFFICIENT as possible." Target: under 600 MB at rest with jetson open. Baseline (indicative, loaded PC): 1,857 MB working set on the PC (Intel UHD 770 default adapter, `--size 1440x900 --scale 2`), 2,411 MB on the Mac (1,031 MB graphics). KiCad 10: 595 MB (PC, no view), 539 MB (Mac, no view), 1,638 MB with its board window (Mac).

## Neon cuts (since 2026-12-08, from `~/kelvin-build/perf/neon-mem/memory.md`)

Order from the orchestrator: cuts 0, 1, 2, then 4 before 3 (cut 3 waits until pf-drc is in `v02`), then 5 and later ones while a cut saves more than about 5 MB.

| Cut | Commit | Change | State |
| --- | --- | --- | --- |
| Shape | `060774e02` | large variants of `geom::Shape` boxed | in candidate `2318f3a33` |
| 0 | `ccbf0dfb2` | the probe no longer counts its own allocations | done |
| 1 | `5d59e5287` | silk provider indexes only judged layers, one tree | in candidate `2318f3a33` |
| 2 | `167840935` | silk carry keeps a 128-bit stamp per text | in candidate `2318f3a33` |
| 3 | none | one connectivity for design and scene | Later (agreed): both mutate theirs and build it differently; revisit after pf-drc round 5 |
| 4 | `47f60febc` | `EdaShape` cold fields boxed, `Drawing` 232 to 104 B | in candidate `2318f3a33` |
| 5 | `d20be68da`, `cc3007519` | sorted `LayerMap`, override bit masks, shared via padstacks, narrow snap index | in candidate `2318f3a33` |
| 8 | `dadcd9d16` | triangulation vectors exact size, `u32` flat triangle ids; the outline copy stays (a hash costs time on a hot lookup) | in the last candidate; gates below |
| 7 | `e911c5150` | a chain without arcs stores no shape pairs (`geom/point_shapes.rs`) | in the last candidate; gates below |

### Candidate `2318f3a33` against `v02` `cc4ac5bd9` (PC, jetson, 2026-12-08)

| Live heap, MB, 3 runs each | After the check | 45 s rest | Peak |
| --- | ---: | ---: | ---: |
| `v02` | 469.9 | 391.3 | 639 to 707 |
| candidate | 251.9 | 172.2 | 451 to 469 |

Merged into `v02` as `e7bd886b6`.

Live heap at rest by step, one run each, before the `v02` merge, MB: after the Shape change 329.8, silk judged layers 240.5, silk text stamp 237.8, `EdaShape` 196.0, maps, overrides, via padstacks and snap index 184.3. The silk stamp saved 2.7 MB where the report expected 26.

Pictures of `pcb_snap`, `v02` against the candidate: the same on all 8 sample boards. GPU time of a steady full redraw on jetson with and without `9a6c7049e` (Rune keeps no segments in the replay cache), 3 runs of 900 frames, p50: Intel UHD 770 4.40 to 4.52 ms without, 5.33 to 5.43 with; NVIDIA RTX 4070 Ti 1.14 ms both. Under the 1 ms line of the ruling.

Gates: engine tests 666 passed, 0 failed, 4 ignored; the silk marker test passes with `v02`'s provider; `drc-compare` on 12 sample boards 12 equal; `pcb-roundtrip` sample 116 identical, 1 equal to the `kicad-cli` re-save only, 0 different; comments 0. Time, best of 5: check after 45 s idle and an edit 1.10 to 0.72 s, `pcb drc` 1872 to 1642 ms, open and first check 1.19 to 1.31 s, whole-board check 1.27 to 1.38 s. The last two ran on a loaded PC and the medians disagree in direction: measure again.

Two points where the code differs from the report: a silk constraint without a minimum evaluates to a minimum of 0, so the active layer set takes every silk rule that is not ignored, whatever its value; copper layer ids run to 62, so the override masks are 64 bits wide.

Heap on jetson (PC, `perf` profile with `mem-probe`, `tools/mem/open_check.py`: `open`, one scoped `check` of C276, 45 s rest; one run each; exact live counters):

| Shape change | After `open` | After the check | At rest | Peak |
| --- | ---: | ---: | ---: | ---: |
| before (`2f49f76dd`) | 210.0 | 482.0 | 403.4 | 668.3 |
| after (`ccbf0dfb2`) | 222.0 | 408.3 | 329.8 | 562.0 |

Time on the same PC, best of 5 alternating runs, `perf` profile, before to after: `open` and first scoped check 1.06 to 1.01 s, whole-board check 1.03 to 0.98 s, `kelvin pcb drc` 1345 to 1310 ms. The two `pcb drc` reports (2,131 lines) are equal but for the creation line.

The +12 MB right after `open` is not real. That snapshot lands while the background build still allocates. Three runs each: right after `open` before 218.2, 230.4, 210.9 and after 215.1, 211.8, 211.8; 15 s after `open` with no other call, before 481.9 three times and after 408.3 three times (minus 73.6 MB, the after-check figure). Compare cuts on settled rows only.

### Last candidate: cuts 8 and 7 (PC, jetson, 2026-12-08; base `v02` `eecbc1090`, candidate `1d9b690fa`)

| Live heap, MB, 3 runs each | After the check | 45 s rest | Peak |
| --- | ---: | ---: | ---: |
| `v02` | 251.9 | 172.2 | 463 to 484 |
| candidate | 227.8 | 148.4 | 395 to 438 |

By cut, one run each, at rest: 172.2, then 166.4 with cut 8, then 148.4 with cut 7.

Gates: message compare 145 identical, 0 differ, 0 failed (also `v02` `cc4ac5bd9` against `2318f3a33`: 145, 0, 0); `triangulation-digest` and `connectivity-digest` equal on 8 boards; `zones-digest` equal on 26 boards; `drc-compare` 12 sample boards equal; `pcb-roundtrip` sample 116 identical, 1 equal to the `kicad-cli` re-save only, 0 different; the jetson `pcb drc` report equals `v02`'s. Time, 3 runs of probe builds on a loaded PC, base then candidate: open and first check 2.44 to 2.55 s then 2.52 to 2.66 s, whole-board check 3.44 to 3.95 s then 3.73 to 4.10 s, `pcb drc` 4.04 to 4.06 s then 3.40 to 4.12 s. The ranges of the last two overlap; nothing notable.

After that the branch took `v02` again (`f42455cb4`, pf-fill's triangulation fix among it): type-check of engine, api, ax, render and xtask, 604 focused engine tests passed 0 failed, comments 0 (Mac). The PC gates above were not repeated on that head.

For a reviewer, first: `geom/point_shapes.rs` must answer as the `Vec` did (its random-edit test, and `from_clipper_path`, which writes through `set` so that clipper output stays compact); the `arc_entries_mut` callers must only change entries that name an arc; `ZoneLayer::tri` finds a flat id across empty polygons (its test in `connectivity/items.rs`).

## Later (wind-down of 2026-12-08: the lane closes after cuts 8 and 7)

Not started or not finished. MB figures of cuts 9 to 14 are the estimates of the report (`~/kelvin-build/perf/neon-mem/memory.md`), not measurements of this lane.

| Item | Expected gain on jetson | Size or note |
| --- | --- | --- |
| Cut 3: one connectivity for the design and the scene | 17.9 MB until the first edit | both mutate theirs and build it differently; revisit after pf-drc round 5 |
| Cut 8, second half: share the fill outline points between `Zone::fills` and the triangulation cache | 4.2 MB | changes the model's chain type |
| Cut 8: the outline copy of `ZoneTriangulations` as a hash | 4.2 MB | costs time on a hot lookup; changes a diagnostic text |
| Cut 9: compact `ConnectivityData` | 17 MB (estimate) | about a day |
| Cut 10: schematic loaded on first use of a board-only open, compact `SchItem` | 12 to 24 MB (estimate) | 1.25 days |
| Cut 11: packed R-tree in `LayerTrees` and `DrcRtree` | 4.5 MB at rest, about 25 MB at the DRC peak (estimate) | KiCad's R-tree order must stay |
| Cut 12: `pcb::expr::ItemId` to 8 bytes | 3 MB (estimate) | under the 5 MB line |
| Cut 13: stroke text as segment lists during DRC | 15 to 22 MB at peak (estimate) | peak only |
| Cut 14: footprint geometry templates | 14 MB (estimate), more with the GPU instancing of p014 | 3 to 4 days, many readers |
| Router `pns_item::Item`: box `Via` and `Solid` | about 10 MB while routing (estimate) | pf-router's files |
| Courtyard facts read by the courtyard session, `pcb_courtyard_conflicts` and the DRC scene | 22 to 44 MB | needs `ExprBoard::with_courtyards` from pf-drc; see the structures section below |
| `SnapIndex` built on first use | not measured | would add a hitch on the first hover |
| Pick caches clear whole at 512 entries (`f804aa901`, from pf-edit) | not measured | if a hover or click on jetson is notably slow, keep the cap and evict a part |
| Open and first check, candidate `2318f3a33` against `v02`: 1.19 to 1.31 s best of 5 on a loaded PC | accepted by the orchestrator, not separated from noise | untested guess if it is real: the silk text stamp formats each text before it hashes it |

## For the investigator (2026-12-07, the lane is paused)

Subject: the memory of an agent session (`kelvin mcp`) on jetson, and one blocked change of the app window. Order of the orchestrator for the next cuts: bytes per item down, not shorter lifetimes, each with its KiCad-order invariant pinned (`cargo xtask drc-compare`, `connectivity-compare`, `connectivity-digest`, the engine's `ax::tests` and `pcb::drc` tests).

### Census at rest: one `open`, one scoped `check`, 45 s rest

How measured: Mac, `kelvin` built with `--profile perf --features mem-probe`, `tools/mem/open_check.py`, one run. Exact counters: live heap 617.0 MB at rest, 695.5 MB just after the check, peak 898.8 MB; this run was on `2fba98246` (since reverted), where the model alone after `open` was 215.1 MB. The same run before that commit: 585.8 at rest, 664.3 after, peak 851.2. The rows below are a sampled census (one stack per 131,072 bytes) grouped by function name with `tools/mem/scene_account.py`. Its estimate was 409 MB against 617 MB live, and every row is scaled by 1.508, so a row is approximate.

| Structure | MB at rest | Part of the DRC scene |
| --- | ---: | --- |
| board and schematic model | 203 | no |
| silk text shapes | 145 | yes |
| DRC R-trees and their entry lists | 117 | yes |
| connectivity and ratsnest | 100 | yes |
| uuid item map (`board_items`) | 18 | yes |
| triangulations | 10 | yes |
| other | 23 | mostly |

The 8 and 16 MB blocks and the stacks under rayon lose their callers: the R-tree rows are attributed by function (`RTree`, `DrcRtree`), not by owner. That they are the silk layer trees of `SilkHits` is an inference (the zone trees are cleared by the idle release); no counter confirms it.

### Bytes per item

Measured on the PC (`size_of`, a temporary test): `Shape` 120 B, `ShapeSegment` 24 B, `ShapeLineChain` 112 B, `ShapePolySet` 88 B, `ShapeArc` 80 B, `ShapeCompound` 24 B (the `Vec` header). One stroke of a silk text is one `Shape::Segment` in a `Vec<Shape>`: 120 B for 24 B of data, plus the slack of a `Vec` grown by `push`. The enum is as large as its `LineChain` variant.

From the type definitions, not measured: an `RTree<u32, i32>` node has 8 branches of 24 B (rect 16 B, link 8 B), about 200 B; `PendingRect` is 20 B, and `LayerTrees` keeps one per entry beside the tree that holds the same rect and id. Number of entries, node fill and `Vec` slack: not measured. Connectivity bytes per item: not measured.

### Attempts so far

| Attempt | Result |
| --- | --- |
| Idle release of `RunCaches` after 30 s (in `v02`) | Frees zone trees, zone segments and narrow spots. Does not free the silk text shapes: `SilkHits::texts` holds a second `Arc`. An edit and scoped check after 30 s idle: 3.3 to 3.9 s against 1.2 to 2.0 s (Mac, loaded, three rounds). |
| Deferred scene build (`2fba98246`) | Reverted (`96fa626d2`). Later on open plus first check (PC best of 5: 1.05 to 1.12 s), 31 MB more after the check, 48 MB higher peak. |
| `SilkHits::texts` as `Weak<Shape>` (uncommitted) | Test red on the old code (223 text shapes still held after the release, pic_programmer), green on the new (0); `ax::tests` 55 passed, 2 ignored (PC, debug; the count includes the temporary size test). Not measured: MB on jetson, and the time of a check after idle, which the orchestrator requires before it counts. Argument, not measurement: it should add no rebuild, because after an idle release `RunCaches` is empty and the next update already builds every text shape anew; the old copies are only compared by address. |
| Rune: release the kept regions and kept instances at rest (`0543422c4`) | 63,444,688 bytes on jetson. Blocked: 4 pixels off by 1/255 in the two sampled frames after a rest. Narrowing below. |
| `keep_opaque_regions(false)` | Rejected: 10 to 12 ms more GPU per frame on the PC UHD 770. |
| Small-block heap (PC churn census) | No change made. |
| `bigalloc`, mimalloc | Removed by ruling; refuted for memory. |

### The 4 pixels (`0543422c4`)

Mac (Apple GPU, the app draws with wgpu there), jetson, `--scene board-page-fit --size 1440x900 --scale 2`, the steady frame at 3 s, each configuration against a draw without the replay cache:

| Configuration | Pixels that differ |
| --- | ---: |
| kept regions only (no replay) | 0 (also 0 against a draw with neither cache) |
| replay as shipped | 4 |
| replay without constant quads / without `uncover` / without shadows / without rects | 4 each |
| replay without segments (`KIND_SEGMENT` left out of `kept_kind`) | 0 |

The pixels are (1335 or 2101, 1559 or 1659). Small round segments (about 4 x 4 px, alpha 0.28) are held there. The difference is in a steady window without any release: it is a property of the replay cache that the release only exposes for the frames until the cache is full again. Why a replayed segment rounds differently is not known. The PC was not tested. Next step, not done: drop `KIND_SEGMENT` from `kept_kind` (`vendor/rune/src/render/replay.rs`), run `tools/mem/rest_surfaces.py`, expect 0 differing frames after the rest, and check the bytes that replay still holds and the cost of the segments in the uber shader.

### Code paths (under `crates/engine/src`, line numbers of this branch)

| Structure | Where |
| --- | --- |
| Scene and its idle release | `ax/scene.rs:32` `Scene`, `:110` `idle_wait` |
| silk text shapes | `pcb/text_polygons.rs:117` `effective_shown_text_shape`; `geom/shape.rs:66` `Shape`; `geom/shape_compound.rs:11`; `pcb/drc/cache.rs:123` `RunCaches`, `:187` `clear`, `:208` `text_shape`; `pcb/drc/silk_clearance.rs:191` `cached_entry_shape`, `:316` `SilkHits`, `:415` `text_shapes`, `:452` `candidates_from` |
| R-trees | `pcb/drc/rtree.rs:48` `ItemWithShape`, `:96` `DrcRtree`, `:101` `PendingRect`, `:108` `LayerTrees`, `:249` `insert_shapes` (reuses base trees), `:292` `into_layer_trees`; `geom/rtree.rs:6` `MAXNODES`, `:92` `Node`, `:173` `compacted`; `pcb/drc/silk_clearance.rs:239` |
| connectivity | `pcb/connectivity/mod.rs:54` `ConnectivityData`; `pcb/connectivity/items.rs:26` `CnAnchor`, `:196` `CnItem`, `:407` `CnList`; `pcb/connectivity/ratsnest.rs:77` `RnNet`; `ax/scene.rs:332` `take_connectivity`, `carry_connectivity` |
| uuid item map | `core/mod.rs:1646` `board_item_map` |

pf-drc (`t3/drc-maintained`) changes `ax/scene.rs`, `ax/check.rs` and `pcb/drc/cache.rs`; it does not touch `silk_clearance.rs` or `pcb/drc/rtree.rs`. The orchestrator merges pf-drc first; this lane merges `v02` after it.

Found on the way, for the check lane: the first `save` of a session writes `.kicad_pro`, and the scoped check after the next edit rebuilds the scene in full (17.7 s against 1.4 s, Mac, loaded).

### Probe commands

Environment for every run on the Mac: `KELVIN_OFFLINE=1 KELVIN_REF=$HOME/kelvin-ref KICAD_CLI=$HOME/kelvin-build/kicad-install/bin/kicad-cli KICAD_STOCK_DATA_HOME=$HOME/kelvin-build/stock/share/kicad`. Copy a project out of `~/kelvin-ref` and `chmod -R u+w` the copy first.

- Probe build: `~/kelvin-build/lane-cargo pf-mem build --profile perf -p kelvin-cli --features mem-probe --bin kelvin`
- Census: `python3 tools/mem/open_check.py <kelvin> <copy>/jetson-agx-thor-baseboard.kicad_pro <prefix>`, then `tools/mem/scene_account.py <prefix>.rest-sites.report`. The report is about 370 MB: delete it after.
- Report format: `H` live, blocks, peak; `C` size classes; `S` sampled stacks of live blocks; `P` of the peak. `tools/mem/ledger.py <report>` for an app report.
- Time of open plus first check, before and after, PC, best of 5: `~/kelvin-build/pc-sh pf-mem 'bash tools/mem/open_check_pc.sh <before commit> > $TMP/open-check.log 2>&1; grep run $TMP/open-check.log'` (builds `kelvin` twice; it swaps `crates/ax/src`, `crates/cli/src`, `crates/engine/src` for the before build). Jetson there: `C:/kelvin-build/perf-boards/`.
- A whole session (open, checks, edits, save, idle): `tools/mem/mcp_session.py <kelvin> <copy .kicad_pro> <prefix>`. It saves the board.
- The window at rest: `tools/mem/rest_surfaces.py <kelvin-app> <project folder> <scratch>` (about 600 MB of frames: delete after).

### Uncommitted in the worktree

- `crates/engine/src/pcb/drc/silk_clearance.rs`: `SilkHits::texts` holds `Weak<Shape>`, compared by address; a test-only `live_texts`.
- `crates/engine/src/ax/scene.rs`: one test-only line, `Scene::cached_entries` counts those live texts, so the existing idle-release test covers it.

## State

**Closed 2026-12-08** (wind-down). Candidate `2318f3a33` is in `v02` (`e7bd886b6`). Last candidate: cuts 8 and 7, branch head `t3/pf-mem-structures`. What was not done is under "Later".

## To measure after the current batch (from pf-edit through the orchestrator, 2026-12-08)

`f804aa901` caps each pick cache at 512 entries and clears the whole cache at the cap, so a board with more than 512 texts refills these caches again and again. The values stay correct. Measure hover and click pick time on jetson. If it suffers, keep the cap and evict a part or the oldest entries, not the whole cache. The test that failed on it now compares cached values with the board (merged on `v02`).

## Corrections to the brief (what the code shows)

- `PickGeometry` and its `fill` are in `crates/engine/src/core/pcb_select_point.rs` (engine), not in `crates/app/src/shell/pcb_select_point.rs` (no such file). It is not in any other lane's list: this lane edits it. The app side is `Pcb::geometry`, `spawn_pick_fill` and `spawn_pick_warm` in `crates/app/src/shell/pcb/tables.rs` and `shell/tools/board.rs`.
- The 330,081 footprint shapes of jetson are not in one footprint: the biggest holds 10,797; 267 instances of `C_0402_1005Metric` hold 183,162 (686 each). `census_jetson.py` (`~/kelvin-build/perf/memory/`): 1,125 footprints from 73 library parts; after removing at, uuid, properties, nets and texts, 194 distinct geometries; 79.0 % of the shapes (319,284 of the 1,124 normal footprints become 66,945) and 51.9 % of the pads repeat.

## Tools (committed)

- `crates/app/src/kprobe.rs`, feature `mem-probe` of `kelvin-app` (`--features mem-probe`): a counting global allocator (live bytes, blocks, peak, log2 size classes), a byte-sampled stack census of the live heap (mean gap `KPROBE_RATE`, default 128 KiB; a live block of size s carries weight s / (1 - exp(-s/rate))), a 20 ms timeline of the live heap with the census kept at the highest peak, wgpu's allocator report (names and sizes of GPU allocations), and on Windows the working set split by region type and by module (`VirtualQuery`, `QueryWorkingSetEx`). `KPROBE_REST=<s>` writes the report that many seconds after the first full frame to `KPROBE_OUT` (stderr if unset); `KPROBE_EXIT=1` exits after it.
- `tools/mem/ledger.py`: reads a report and prints the ledger (owners of the heap by rule, GPU by name, the rest by region).
- `crates/app/src/shell/pick_pin_tests.rs`: picks of pic_programmer, video and jetson at a grid of points, cold against complete, and a digest per board.

`unsafe`: the probe's `GlobalAlloc` forwards each call to `System` with the same layout and pointer, and updates counters around it. Its obligation is that `dealloc` and `realloc` see the layout and pointer that `System` returned; the probe adds no allocation of its own to the user's block. Test: `kprobe::tests::live_bytes_follow_a_large_block_and_the_census_names_its_stack` (feature `mem-probe`). The `VirtualQuery` and `QueryWorkingSetEx` calls pass buffers of the sizes they are told.

## Ledger 1: jetson at rest, PC, Intel UHD 770 (the default adapter), headless, `--size 1440x900 --scale 2 --fps 30 --frames 6000 --realtime`, report 30 s after the first full frame

Program: v02 at `e68d4ba1d` plus the probe (`perf` profile, `--features mem-probe`). Raw report: `~/kelvin-build/tmp-pf-mem/base1.report` (Mac), `D:/kelvin/build/tmp-v02-pf-mem/runs/base1.report` (PC). Command: `D:/kelvin/build/tmp-v02-pf-mem/run_probe.sh <exe> <tag> jetson-agx-thor-baseboard`, then `python3 tools/mem/ledger.py <report>`. One run, machine loaded: bytes are exact (counters), owners are a sampled census scaled to the exact live heap.

| What | MB |
| --- | ---: |
| Working set (`K32GetProcessMemoryInfo`) | 1,864.4 (peak working set 2,040.2) |
| of it: private pages resident | 1,803.7 |
| of it: image pages resident (`kelvin-app.exe` 32.3, Intel driver DLLs about 12, the rest system DLLs) | 59.8 |
| of it: mapped | 0.9 |
| Private resident, split: heap live (exact counter, 785,623 blocks) | 690.8 |
| Private resident, split: GPU allocations of wgpu's allocator report (UHD memory is system memory) | 894.4 |
| Private resident, split: left (allocator slack and fragmentation, thread stacks, driver CPU memory, the probe's own sample table): not yet split, see the heap summary line of ledger 2 | 218.5 |

Heap by owner, 690.8 MB (stack census at 128 KiB mean gap, scaled by 1.008):

| Owner | MB | Code |
| --- | ---: | --- |
| Scene prims, tris, slots (CPU copy of the GPU buffers; `GpuPrim` 40 B, `GpuTri` 32 B) | 161.4 | `render::scene::Scene::insert_all`, `new_slot` |
| Board model after the parse (footprints 74 of it) | 108.9 | `engine::pcb::parser` |
| **Pick geometry** (`rendered` and `text_covers` polygon sets, `hulls`) | 97.1 | `engine::core::pcb_select_point::PickGeometry` (83.2 + 10.2 of it is `ShapeLineChain::clone` inside `rendered`) |
| Board painter: item map, slot owners, handles | 53.8 + 6.7 | `render::pcb` (hashbrown map 24.7, slot owners 17.8, `Box<[Handle]>` 7.0) |
| Connectivity and zone triangulations | 46.7 | `engine::pcb::connectivity` |
| Snap index | 39.4 | `engine::core::pcb_snap::SnapIndex::build` |
| **Pick map** (`Picks`) | 31.6 | `app::shell::pcb::tables::picks` |
| Board item map (uuid) | 27.2 | `engine::core::board_item_map` |
| Hit index of the scene | 25.2 | `render::hit::HitIndex::build` |
| Schematic and sheets | 23.7 | `engine::sch`, `render::sch` |
| Courtyard session | 21.7 | `engine::core::pcb_courtyard_conflicts` |
| Rune and UI (glyph atlas, instances) | 20.5 | |
| **Footprint owners** | 12.6 | `app::shell::tools::board::footprint_owners` |
| Fonts | 5.0 | |
| Engine other, unmapped | 4.7 + 4.1 | |

Peak of the open (timeline thread, 20 ms): live heap peak 963.4 MB at about 1.55 s after the start, while the scene is built (census at the peak: scene prims and painter scratch about 596, board model 108, pick map 100 (the table is built twice then), connectivity 62). The rest value is 690.8 MB: the open holds about 270 MB more than the rest.

GPU allocations (wgpu allocator report, 894.4 MB): coverage 491.8, prims 120.2, readback ring 59.4 and readback 19.8 (**headless runs only**: a window has neither), board textures 39.8, kept instances 32.5, Rune isolated groups 25.4, offscreen 20.6, kept regions 20.6, tris 19.1, cull lists 13.2, look ids 10.1, images 7.9, rest list 3.4.

Reading: the working set is 48 % GPU allocations, 37 % heap, 3 % program and driver images, 12 % not yet split. The coverage array (plan 014, lane p014) is 26 % of the whole. Of the heap, 97 + 32 + 12.6 MB (pick geometry, pick map, footprint owners) are this lane's first cut, 161 MB is the scene copy, 109 MB the model.

`pf-open`'s fact: the pick geometry fill runs after the first frame and is a large part of the 39.8 s of process CPU of one jetson open (here: `kelvin: pick geometry 18,460 ms` wall on a loaded machine). Cutting the fill removes that CPU too.

## Pin of the picks (recorded on the unchanged code, `bc131afe1`, before the first edit of job 2)

`shell::pick_pin_tests` (run with `cargo test --profile perf -p kelvin-app --bin kelvin-app pick_pin -- --nocapture`, about 13 min on the loaded PC): for each board a grid of 40 x 28 points over the footprint boxes, the centre of every footprint, every 1/2-cap-th pad, every 1/3-cap-th track middle, at two accuracies (1,000 and 100,000 nm); `tools::board::point` per point, first with the geometry cold, then after `complete_pick_data` (the old complete fill). The two must be equal, and the FNV-1a digest of every line (the point, the kept candidates with their ids and labels in order, the `more` list) must equal the one recorded here.

| Board | Points x 2 accuracies | Lines with a pick | Digest |
| --- | ---: | ---: | --- |
| pic_programmer | 1,800 x 2 | 2,947 | `0xf80f084932fd317d` |
| video | 2,897 x 2 | 5,253 | `0x278bacdae5ad6075` |
| jetson | 3,560 x 2 | 6,289 | `0xc4e408dd49b51a5d` |

Time of the test passes on the unchanged code (test build of the loaded PC, indicative): jetson cold 248 s, complete 430 s for 7,120 clicks (35 and 60 ms per click: the pick fill does not make a click faster in this test; the click is dominated by the scene hit test and `decide`).

## Job 2, step 1: no pick geometry kept at open, bounded caches, compact `Picks`, no footprint owners table (commit `f804aa901`, pin goldens `343e6bb61`)

What changed (lines of the shared files are named):

- `crates/engine/src/core/pcb_select_point.rs` (this lane's file): `PickGeometry::prepare(board)` builds only the text hit boxes; the cached polygon sets (`rendered`, `text_covers`, `text_areas`, `own_covers`) hold at most `CACHE_ENTRIES = 512` entries each and clear when full (they are pure memoisation of functions of the board, the item and the margin). `fill` stays (it is the old complete fill that the tests compare against).
- `crates/app/src/shell/pcb/tables.rs`: `spawn_pick_fill` calls `prepare` and builds no footprint owners table; `Carried.owners` is gone; `Picks` is `keys` (in order) + `by_key` (indexes sorted by key) + `starts` + `items`: 24 B a key in place of 32 B and a hash table; `get` does a binary search. Only `Picks` and `spawn_pick_fill`/`Carried` changed in this file.
- `crates/app/src/shell/pcb.rs` (`pf-edit`'s file): two deletions only: the import `use super::tools::board::footprint_owners;` (line 37) and the method `Pcb::footprint_owners` (lines 701 to 703).
- `crates/app/src/shell/tools/board.rs`: `footprint_owners` removed; `single_footprint_of` finds the owner footprint from `pcb.painted(&id)` (the item whose own uuid is `id`; a `Footprint` item is its own owner).

Proof that picking is unchanged: `shell::pick_pin_tests` on the edited code: pic_programmer 2,947 hits digest `0xf80f084932fd317d`, video 5,253 `0x278bacdae5ad6075`, jetson 6,289 `0xc4e408dd49b51a5d`: the same three digests as on `bc131afe1`; the cold pass equals the complete pass on all three boards (1 passed, 286 s). Cold click cost on jetson in that test: 184 s for 7,120 clicks cold against 81 s with the geometry already built (the machine was loaded; the first click of each footprint computes its hull and its texts: about 14 ms more per click when every click lands on an unseen footprint; the hover already warms the candidates through `spawn_pick_warm` before the click).

## Ledger 2: the same run after job 2 step 1 (`f804aa901`), two runs (`cut1`, `cut2`; reports in `~/kelvin-build/tmp-pf-mem/`)

| Measure | Ledger 1 (`base1`) | `cut1` | `cut2` | Change |
| --- | ---: | ---: | ---: | ---: |
| Working set MB | 1,864.4 | 1,725.4 | 1,759.8 | -139 / -105 |
| Heap live MB (exact) | 690.8 | 578.3 | 578.2 | **-112.5** |
| Heap blocks | 785,623 | 517,773 | 517,715 | -267,900 |
| Heap peak MB (open, scene paint at about 1.6 s) | 963.4 | 957.3 | 965.7 | 0 |
| `kelvin: pick geometry` thread, wall | 18,460 ms | 22 ms | 23 ms | |
| Pick geometry owner | 97.1 | 0.4 | 0.8 | -96.7 |
| Footprint owners | 12.6 | 0 | 0 | -12.6 |
| Pick map | 31.6 | 25.4 | 26.0 | -6 |
| Everything else (scene 161, model 109, painter 58, connectivity 47, snap 39, uuid map 27, hit 25, courtyard 22 to 25, schematic 23, Rune 19, fonts 5) | | unchanged within the census error | | |

The heap fell by exactly what job 2 held (112.5 MB), and the working set by about the same, less the spread of a loaded machine (two runs of one binary differ by 35 MB).

**The new finding: allocator slack.** The probe's heap summary (`HeapSummary` of the process heap): allocated 606.5 MB, **committed 898.5 MB**, so 292 MB (`cut1`) and 295 MB (`cut2`) are committed beyond the live blocks. This is the largest holder with no owner in ledger 1. The heap peaks at 957 MB during the open (the scene paint: `BoardScene::paint_into` builds `Vec<GpuPrim>` runs and polygon scratch of about 128 + 110 + 50 + 31 MB, then `insert_runs` copies them into the scene pools while both are alive; the pick table is built as a hash map of one `Vec` for each id, 74 MB at that moment), then 380 MB are freed, and Windows' heap keeps the freed segments committed because live blocks are interleaved. Private resident memory (1,667 MB) minus the heap committed (898 MB) leaves 768 MB for the GPU allocations (894 MB reported, of which about 126 MB are not resident: the headless readback buffers) and the driver.

So the ledger of `cut1` (working set 1,725.4 MB):

| Holder | MB | Share |
| --- | ---: | ---: |
| GPU allocations resident (wgpu report 894.5 MB; about 768 MB resident, the rest of it is in the readback buffers that no window has) | 768 | 44.5 % |
| Heap, live blocks, named by owner in the table above | 578.3 | 33.5 % |
| Heap slack (committed minus allocated, the open's freed peak) | 292.0 | 16.9 % |
| Images (kelvin-app.exe 32 MB, Intel driver, system DLLs) | 57.6 | 3.3 % |
| Mapped | 0.9 | 0.1 % |
| Sum | 1,696.8 | 98.3 % |
| Difference to the working set (the heap's committed pages that are not resident cannot be split from GPU memory in this reading) | 28.6 | 1.7 % |

The named holders (live heap by owner, GPU by allocation name, slack, images) sum to within 1.7 % of the working set.

`KPROBE` now also compacts the heaps after the report and prints the working set again (`W2`, `Y2`): the next run says how much of the slack a compaction returns (Windows' `HeapCompact`), i.e. whether it is fragmentation or only committed.

## Job 2, step 2: `Picks` built into one pooled list (commit `0b...` see `git log`): the open's peak and the slack

`tables.rs::picks` built a `HashMap<Kiid, (usize, Vec<ItemId>)>`: one `Vec` for each of 400,000 ids, 74 to 100 MB at the open's peak and 400,000 small blocks that fragment the heap. Now `Building` keeps the ids in order, one `(head, tail)` pair for each and one pool of `(ItemId, next)` links, and `Picks::packed` writes the final arrays. Proof: `shell::pcb::tables::tests::the_packed_pick_table_holds_what_the_hash_map_of_vectors_held` copies the old algorithm into the test and compares every entry on pic_programmer and video (1 passed); `pick_pin_tests` unchanged digests (run on step 1).

Readings (probe, jetson, scale 2, UHD; `cut3` to `cut6`; four runs):

| Reading | Step 1 (`cut1`, `cut2`) | Step 2 (`cut3`, `cut5`, `cut6`) |
| --- | ---: | ---: |
| Heap peak at the open, MB | 957, 966 | 907, 905, 904 |
| Heap committed minus allocated after the open (slack), MB | 292, 295 | 218, 216, 236 |
| Working set at rest, MB | 1,725, 1,760 | 1,740, 1,741, 1,753 |
| `HeapCompact` at rest (`W1` against `W2`, taken before the stacks are resolved) | | 1,741.1 to 1,741.1 and 1,753.1 to 1,753.1: **it returns nothing** (largest free block 2.4 to 4.8 MB): the slack is fragmentation, not a trim that was never asked for |

One run in four (`cut4`) held 81 MB more live heap: a `HashMap`-derived `Vec` collected inside `Engine::open_early` (`in_place_collect`) that was still alive at 30 s; it is not from this lane's code. For `pf-open`.

The working set at rest did not move with the peak (the freed peak is committed but the pages are not all resident), the slack is the heap's committed excess; the next cut is the peak itself (step 3 of `docs/plans/compact-board-model.md`).

## Floors (probe, same program): what a window holds with an almost empty board

| Reading | pic_programmer, scale 1 (`tiny1`) | pic_programmer, scale 2 (`tiny2`) | jetson, scale 1 (`jet1`) | jetson, scale 2 (`cut5`) |
| --- | ---: | ---: | ---: | ---: |
| Working set MB | 289.7 | 574.4 | 1,229.8 | 1,741.2 |
| Images resident | 55.6 | 55.6 | 57.9 | 57.6 |
| Heap live / committed | 28.1 / 70.4 | 28.2 / 70.8 | 580.4 / 831.4 | 580.1 / 825.3 |
| GPU allocations (wgpu report) | 118.2 | 401.6 | 372.6 | 894.5 |
| of it headless-only readback buffers | 20.3 | 79.2 | 20.3 | 79.2 |
| of it coverage array | 46.3 | 177.2 | 128.4 | 491.8 |

Scale 1 against scale 2 on jetson: 1,230 against 1,741 MB. A window at scale 2 needs 574 MB for a 100-component board; at scale 1, 290 MB.

## For another lane (from this lane's readings)

| Lane | File | Finding | Size |
| --- | --- | --- | ---: |
| `pf-open`, `pf-edit` | `crates/render/src/pcb/mod.rs` (`paint_runs`, `commit_all`, `insert_runs`), `scene.rs::insert_all`, `encode.rs` | The open's peak: runs of `Painted` (`PaintedPrim` + `Encoded`) for the whole board, then `Vec<Insert>` for all 2.87 million prims, then the pools; freed afterwards, 216 to 236 MB stay committed. This lane only made `insert_runs` free each run's `PaintedPrim` list as it goes (see its commit); the real fix is to paint and insert in chunks with exact pool sizes, and to give `Insert` f32 `lod`/`fade` (40 B to 24 B). | peak 905 MB against 580 at rest |
| `pf-open` | `Engine::open_early` (`crates/engine/src/core/mod.rs:903`) | An 81 MB `Vec` collected from a `HashMap` that is alive at rest in one of four runs; the courtyard session (22 MB) and the snap index (39 MB) are prepared there at open. | 81 + 22 + 39 |
| p014 | `crates/render/src/renderer/` | `kelvin cull list` 13.2, `look ids` 10.1, `image` 7.9, `rest list` 3.4, `board` 39.8 (two RGBA8 targets at scale 2), `offscreen` 20.6, Rune `kept instances` 32.5, `kept regions` 20.6, `isolated group` 25.4. | 174 at scale 2 |

## Job 2, step 3: the board scene frees each run's painted prims while it builds the inserts (commit `bc92ceb29`, `render/src/pcb/mod.rs`, outside this lane's list: `insert_runs` and `commit_all`)

Two probe runs (`cut7`, `cut8`), jetson, scale 2, same program with the one change:

| Reading | cut6 (before) | cut7 | cut8 |
| --- | ---: | ---: | ---: |
| Live heap peak MB | 904.4 | 811.6 | 807.4 |
| Peak working set MB | 2,035.3 | 1,955.1 | 1,954.1 |
| Working set at rest MB | 1,753.1 | 1,738.3 | 1,704.1 |
| Heap slack MB (committed - allocated) | 235.6 | 223.7 | 221.0 |
| Live heap at rest MB | 580.5 | 579.2 | 579.0 |

Peak -93 to -97 MB, slack -12 to -15 MB, rest unchanged on the heap (the working set at rest varies by 15 to 35 MB between identical runs). Tests: `cargo test -p kelvin-render --lib` 130 passed, 4 ignored; app `board_rebuild_tests` 12 passed. The rest of the peak is `Painted.encoded` (GpuPrim) + `Vec<Insert>` + the pools filled at the same time; removing those needs the streaming open of `render.md` finding 2 (design in `docs/plans/compact-board-model.md`).

## Neon design `render.md` (2026-12-06): each claim checked against this lane's readings

Verdicts: confirmed, refuted, changed (with this lane's number). Readings are `cut6` to `cut8` (jetson, scale 2, headless harness) unless named.

| Claim | Verdict | Number here |
| --- | --- | --- |
| Persistent coverage 491.8 MB, boards 39.8 (2 x 19.9), prims 120.2, tris 19.1, cull 13.2, look ids 10.1, rest 3.4, image 7.9 | confirmed | wgpu allocator report of `cut6`, same figures |
| Readback ring 59.4 + readback 19.8 = 79.2 MB exist only in a headless run | confirmed | already in this file (floors table) |
| `offscreen` 20.6 MB is one of Rune's idle surfaces | refuted | it is the headless target of `vendor/rune/src/tooling/headless.rs:154` (`Offscreen::with_format`): a window has a swap chain instead. With the readback pair it makes 99.8 MB that only the harness holds; the user's 1,857 MB figure comes from this harness |
| `kept regions` 20.6 MB, `kept instances` 32.5, `isolated group` 25.4 are Rune retained state | confirmed, with owners | `kept regions` = `Occlusion::make_texture` (`render/occlusion.rs:260`), one viewport-sized texture, held because `crates/app/src/canvas/compositor.rs:205` calls `keep_opaque_regions(true)`; `kept instances` = `Replay` texture (`render/replay.rs:567`), packed rows of the instance quads of the UI, built on integrated GPUs (`Replay::new` checks `IntegratedGpu`, the UHD 770 is one); `isolated group` = `layers.rs:585 make_target`, one texture for each retained or spare layer target |
| Their section 6 totals: whole app 280 to 320 MB | changed | 365 to 405 MB at scale 2; the report has no line for the 45 MB of driver and runtime private memory and for the 25 to 40 MB heap of Rune, wgpu and the glyph atlas that a 100-component board already holds (floors table) |
| 100 MB for the whole process is under the floor | confirmed, with a harder bound | images 55.6 MB + driver and runtime private memory 45 MB = 100.6 MB are resident in the process with a 100-component board (`tiny1`), before one byte of heap, one target, or the swap chain. The report's bound (57.6 + 19.9 + about 20 = 77 to 98 MB) ignores the 45 MB |
| The 6 structures it replaces hold 199.8 MB (cut1) | confirmed | snap 38.8, item map 26.7, hit index 24.7, courtyard 23.7, `Picks` 27.4 (it quotes 25.4 before the pooled build, 31.6 at base), painter maps and items 62.6 (it quotes 60.5): 203.9 |
| `HitIndex` is 25.2 MB and the scene copy dropped it on clone (select 26 ms, 106 MB) | confirmed for the size (24.7); the clone cost is pf-edit's reading | no change here |
| One board R-tree can replace `HitIndex` with identical answers | changed | the app picks through the painted primitives (`HitIndex` over scene handles, `text_hits`, hull tests): glyph strokes, LOD, fade, layer visibility and draw order of what is on the screen. An R-tree over board items answers by board geometry. Equality of the two is a product decision (what a click on a gap between two letters means), not a proof; the test the report asks for (every item of jetson and pic_programmer, old against new) would measure the difference, not remove it. The memory is cut instead by coalescing handles (finding 4 of the report: 2.32 M handles to 0.42 M gives about 5 MB), which keeps the answers |
| `BoardItemMap` + `Picks` + `SnapIndex.ids` (67.6 MB) become one sorted table of 0.93 MB (tier A) | changed | `BoardItems` is now a sorted vector (below): 12 MB for the 366k ids, tier B of the report. Tier A (46,508 ids, the rest found by a scan of the footprints) is possible for ids the user clicks, but `Picks` and the snap index are keyed by every footprint child (330,081 lines are snap targets), so they need tier B |
| `SnapIndex::ids` about 15 MB | changed | about 11 MB by arithmetic (`HashMap<Kiid, u32>`: 524,288 buckets x 21 B); the rest of the 38.8 MB is `BoxIndex` (32 B a box for 360k boxes, 11.5 MB, plus a 25 % over-allocation of the ground level that `collect` kept from the 40-byte entries: fixed below) and the 12-byte `Key` per item (4.4 MB) |
| `Courtyard` 21.7 MB eager at open and on every edit | confirmed (23.7 here) | built on first use below |
| Zone triangulations on the CPU can go after the GPU upload (part of 46.7 MB) | refuted | stacks that hold a triangulation: 15.1 MB, not a part that the GPU copy makes redundant: the same `Arc` set is the input of connectivity (pad in zone) and of DRC, and the painter reads it. It can be made smaller (indexed triangles: 569,203 x 12 B plus 523,351 x 8 B = 11 MB for 15), not dropped |
| CPU scene copy 161.4 MB can go (readers: upload, stage, hit index, `drawn_as`, `share_with`, digest) | changed | the sizes are right (prims 115, tris 18, slots and looks 28). The reader list misses the writers that make the copy the authority: `Scene::translate_all` and `rewrite` (`scene.rs:888` and `895`) change prims in place through `Arc::make_mut`, `Pcb::rebuilt` and `share_with` give a clone the same pools, and the edit path of pf-edit patches them. Dropping the copy means each of those writes goes to a GPU buffer through a queue, so it is a change of `scene.rs`, `renderer/upload.rs` and `renderer/staged.rs` together (pf-edit and p014); design in the plan |
| Streaming open with a 16 MB staging ring: peak 957 to 75 to 95 MB, slack 292 to 15 MB | changed | peak and slack are the same fact (a heap that commits to its transient peak). Measured here: freeing the painted-prim lists during the insert build cut the peak from 904 to 808 MB (slack 236 to 221 MB); the large rest (`Painted.encoded` 110, `Vec<Insert>` 50, the pools 160) goes only with the streaming open. 75 to 95 MB is not reachable on jetson: the board model alone is 109 MB today, 16 MB in the design, and connectivity 47 to 6 |

## Orders of 2026-12-06 (the Neon design): steps taken, with the working set before and after

Same harness every time (jetson, scale 2, `--realtime`, report 30 s after the first full frame). The PC runs about ten lanes, so the working set at rest moves by 15 to 35 MB between identical runs; the heap counters are exact. Reports: `~/kelvin-build/tmp-pf-mem/cut6..cut12.report`.

| Step | Commit | Live heap MB | Heap peak MB | Process-heap slack MB | Working set at rest MB | Peak working set MB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| cut6: pooled `Picks` | `0b..` | 580.5 | 904.4 | 235.6 | 1,753.1 | 2,035.3 |
| cut7, cut8: painted prims freed while the inserts are built | `bc92ceb29` | 579.2, 579.0 | 811.6, 807.4 | 223.7, 221.0 | 1,738.3, 1,704.1 | 1,955.1, 1,954.1 |
| cut9, cut10: + courtyard on first use, `BoardItems` sorted vector, snap ground level, allocations of 16 KiB and more from `VirtualAlloc` (`bigalloc.rs`) | `ed...` | 629.8, 625.1 (an 85 MB copy of the board file is held by the history thread, see below) | 818.7, 819.0 | 117.3, 103.0 | 1,754.7, 1,752.1 | 1,911.4, 1,897.6 |
| cut11, cut12: + the history baseline copied by the system, no 2 x 85 MB buffers | this commit | 542.9, 543.0 | 807.2, 807.4 | 114.4, 104.1 | 1,673.5, 1,636.1 | 1,809.5, 1,868.0 |

From cut6 to cut12: working set at rest 1,753 to 1,636 to 1,674 (-80 to -117 MB), peak working set 2,035 to 1,810 to 1,868 (-167 to -225 MB), live heap -37.5 MB, process-heap slack 236 to 104 to 114 MB.

### 1. Courtyard session on first use (`core/mod.rs`, `pcb_courtyard_conflicts.rs`; the order's item 1)

`prepare_board_lookups_later` no longer builds the courtyard session; `moving_conflicts` builds it when the first drag or query asks, as it already did after every edit. Heap -23.7 MB (the row `courtyard session` of the census is gone). Tests: `core::pcb_courtyard_conflicts_tests` (all 6), `route_tests::a_dragged_footprint_reports_the_footprints_whose_courtyards_it_overlaps`, `edit_speed_tests` courtyard test (ignored, run below for the first-drag cost). Cost: the first drag after an open or an edit builds the session instead of finding it ready; measured below.

### 2. `BoardItems` as a sorted vector (`core/mod.rs`; item 2, the part that is exact and local)

`HashMap<Kiid, ItemId>` plus `HashMap<Kiid, Vec<ItemId>>` became two parallel vectors sorted by uuid and a small `BTreeMap` for the 33 uuids that two items share (`first` item kept, as before). Same answers for `get`, `contains_key`, `sharing`: `core::board_items_tests` compares the old algorithm (copied into the test) with the new one for every item of video, pic_programmer and jetson (passes). Heap -15.1 MB (11.6 MB for 366,000 ids of 32 bytes; lookup is a binary search). The `Picks` table and the snap index keep their own key columns: merging them needs one revision for the three, which is the design of the plan (section 2), not a local change. `SnapIndex::build` no longer keeps the 25 % spare capacity of its ground level (`collect` reused the 40-byte entries): -8.9 MB.

### 3. Allocations of 16 KiB and more from `VirtualAlloc` (`crates/app/src/bigalloc.rs`; the order's first item, "heap slack")

The process heap was 836 MB committed for 607 MB allocated after the open: a block of 16 KiB to 512 KiB (the paint runs, the `Painted` vectors, the pool growth, the `Picks` pool) freed after the open leaves holes between the small blocks that stay, and `HeapCompact` returned nothing (measured earlier). `bigalloc::Paged` is the global allocator (all builds, the probe wraps it): a block of `size >= 16 KiB` and `align <= 64 KiB` comes from `VirtualAlloc(MEM_RESERVE | MEM_COMMIT)` and goes back with `VirtualFree(MEM_RELEASE)` when freed; everything else is `System`. Process-heap slack 236 to 104 to 114 MB (the rest is the small-block heap: 102 MB allocated, 206 committed), peak working set -167 to -225 MB. Non-Windows builds route nothing (`ALIGN_LIMIT` 0).

Proof obligations of the `unsafe` code, and the tests that catch their failure (`bigalloc::tests`, 3 passed on the PC):
1. The route of a block depends only on `(size, align)` of its layout, and `GlobalAlloc` gives `dealloc` and `realloc` the layout of the allocation, so a block is freed by the allocator that made it. Test: reallocation across the threshold in both directions for 8 sizes each way, contents compared (`blocks_keep_their_bytes_across_the_paged_threshold_and_come_back_zeroed`).
2. `VirtualAlloc` returns zeroed memory at a multiple of the 64 KiB allocation granularity, so `alloc_zeroed` needs no clearing and alignments up to 64 KiB hold; larger alignments take the `System` path. Test: zeroed blocks of 3 sizes for alignments 1 to 128 KiB (`zeroed_blocks_are_zero_and_aligned_blocks_keep_their_alignment`).
3. `VirtualFree(base, 0, MEM_RELEASE)` frees the whole reservation, and `ptr` is the base that `VirtualAlloc` returned (no block is cut). Test: 1,000 blocks of 256 KiB allocated, written and freed (`a_thousand_paged_blocks_are_given_back`).
4. `realloc` within the same pages returns the same pointer; any other change copies `min(old, new)` bytes to a new block and frees the old one, as `GlobalAlloc::realloc` allows. Same first test.
Cost: a `VirtualAlloc` call for each block of 16 KiB or more (a few thousand during an open); the first touch of a page faults it in as the heap's pages do.

### 4. The history baseline held two 85 MB buffers for as long as git hashed them (`autosave.rs`, `vcs/recovery_offer.rs`)

The probe found a block of 85.9 MB allocated by `std::fs::read` in the thread `history-open`, alive at the report (30 s) in cut9 and cut10, with a second copy made by `run_with` (`input.to_vec()`) while git read it through a pipe: 170 MB at the open's peak, and up to the time `git hash-object -w --stdin` finished (more than 30 s on the loaded PC). Now the thread copies each document with `fs::copy` (kernel copy, no heap, before it signals that the files are read, so a save cannot change the baseline), then `LocalHistory::store_file` has git hash the copy by path (`--stdin-paths`, the same call `blobs_on_disk` makes) and the copy is removed. Same blob hash: `vcs::tests_savers::a_file_is_stored_as_the_blob_that_its_bytes_make` (300,000 bytes, the bytes and the file give the same blob; a missing file gives none). Live heap at rest cut10 625 to cut11 543 MB; this was the "81 MB Vec alive in one of four runs" of the earlier note.

### 5. Rune's four idle surfaces: who allocates them, and can the app release them at rest (the order's item 4)

| Surface (scale 2) | Owner | Why it exists | Release at rest without a changed pixel? |
| --- | --- | --- | --- |
| `offscreen` 20.6 MB (+ `readback` 19.8, `readback ring` 59.4) | `vendor/rune/src/tooling/headless.rs:154`, `Offscreen::with_format` | the headless harness draws into this target; a window has a swap chain | not in a window at all: 99.8 MB that only the harness holds (the numbers of the user's 1,857 MB figure come from it) |
| `kept regions` 20.6 MB | `render/occlusion.rs:260` `Occlusion::make_texture`, switched on by `crates/app/src/canvas/compositor.rs:205` (`keep_opaque_regions(true)`) | keeps the inside of large opaque UI rectangles between frames, so a frame copies them instead of drawing them | yes: `keep_opaque_regions(false)` frees it; the next frame draws the regions as the first frame does. The cost is UI draw work in every frame that changes the UI; unmeasured on the UHD 770, so not switched here |
| `kept instances` 32.5 MB | `render/replay.rs:567`, built when `Replay::new` sees an integrated GPU (the UHD 770 is one) | replays the instance quads of unchanged UI | the same: `Replay::free` exists (called at `replay.rs:423` to `458`); an idle trim `Renderer::release_idle` that calls it and drops the kept texture is a Rune change of about 20 lines and a policy of the app (call after the last frame of a burst); not written here, since Rune is vendored and its pixel tests need their own run |
| `isolated group` 25.4 MB | `render/layers.rs:585` `make_target`: one texture for each retained or spare layer target | effects, blurs and isolated opacity groups of the UI | the spare targets (`layers.spare`) can go at rest; the retained ones are drawn every frame |

Together at scale 2: `kept regions` + `kept instances` 53 MB can be released at rest; with the target/readback artefacts of the harness, 153 MB of the 1,636 are not a window's. At scale 1 these are a quarter of that.

### 6. Schematic of an unopened tab (22.6 MB), CPU copy of the scene (162.5 MB), zone triangulations (15 MB): what was found, not changed

- The schematic (15 sheets) is loaded by `Engine::open_early` beside the board (`rayon::join` at `core/mod.rs:721`) and lives in `Design.schematic`; the file that decides when to load is `crates/app/src/shell/open.rs` (pf-open's). The engine side of lazy loading is one `OnceLock` in `Design` and every reader of `design.schematic` goes through the accessor; about 40 call sites outside `sch/`; the AX queries (`netlist`, `review`) need it at once. Not changed: it needs pf-open's agreement and a test per reader. Saving 22.6 MB heap (and the load time of 15 sheets).
- CPU copy of the scene: 162.5 MB (prims 115, tris 18, slots and looks 28). Readers and writers are listed in the verdict table above; the writers make it the authority for edits, so removal is one change of `scene.rs`, `renderer/upload.rs`, `renderer/staged.rs` and the edit path (pf-edit and p014 together). Design: the GPU buffer is the only store; the painter re-paints the item on an edit (it does already: `patch.paint`) and writes the new records with `queue.write_buffer` into the slot's range; a free-list of ranges replaces the pool's; `holds_encoded` and `share_with` go. Measured saving 162.5 MB heap; not started here, since each of the five files is held by another lane.
- Zone triangulations: 15.1 MB at rest. Not a CPU copy of the GPU's: the same `Arc` set is read by connectivity and DRC (pad in zone) and by the painter. Possible: index the vertices (569,203 triangles x 12 B + 523,351 x 8 B = 11 MB for 15). Not started.

First-drag cost of the lazy courtyard session (ignored test `edit_speed_tests::the_courtyard_shades_of_a_drag_on_jetson_equal_those_of_a_fresh_cache`, PC, perf profile, loaded): first position 122 ms (the session is built), the next 39 positions 1.6 to 2.9 ms. Before this step the session was built in the background after the open and after every edit, so the first drag after either found it ready. A drag that starts within a second of an edit now stops once for 122 ms. Remedy for the frame lane (not done: the call is in the move tool of `shell/`, pf-edit's files): build the session when a footprint is picked with the move tool active, on the engine thread beside the pick; the memory stays at 0 until then.

## Gates and tests run this turn

| Check | Result |
| --- | --- |
| `cargo test -p kelvin-render --lib` (after the `insert_runs` change) | 130 passed, 4 ignored |
| app `board_rebuild_tests` | 12 passed |
| engine `board_items courtyard` filter | 21 passed, 1 ignored (the timing test, run separately above) |
| engine `vcs::tests_savers` | 16 passed (includes `a_file_is_stored_as_the_blob_that_its_bytes_make`) |
| app `bigalloc` | 3 passed |
| `shell::pick_pin_tests` (before the latest steps; picks unchanged by them: `Picks` untouched since) | goldens as recorded |
| `cargo xtask roundtrip`, `pcb-roundtrip`, `drc-compare`, `zones-digest`, scene digests | not run: no step touched parsing, writing, DRC, fills or painted output. The paint order of the scene (`insert_runs`) is covered by `board_rebuild_tests` and the render lib tests; a pixel gate on `pcb_snap` is not run here |

Files outside this lane's list that were edited: `crates/render/src/pcb/mod.rs` (`commit_all`, `insert_runs`), `crates/app/src/shell/pcb.rs` (two deletions), `crates/app/src/shell/tools/board.rs`, `crates/app/src/shell/mod.rs` (two lines), `crates/engine/src/core/mod.rs` (the item table, the courtyard line), `crates/engine/src/core/pcb_courtyard_conflicts.rs`, `crates/engine/src/core/pcb_snap.rs` (ground level), `crates/engine/src/vcs/recovery_offer.rs` (`store_file`), `crates/app/src/autosave.rs`, `crates/app/src/main.rs` (the allocator).

## Round 3 of 2026-12-06 (orders of the orchestrator after the critic's branch point `1b64c7027`)

### For pf-edit and pf-open: the CPU copy of the scene (162.5 MB) and the open's peak

Checked first that nobody builds it: `pf-edit/docs/progress/perf-pf-edit.md` says of the paged slab "not built, not refuted" (its own measure: the scene's pools are about 100 MB of the 1.1 GB of one edit); `pf-open/docs/progress/perf-pf-open.md` has the parallel layer-by-layer upload (`02a20a170`) and no streamed or copy-free upload; its allocator test (mimalloc) is refuted for memory (+200 to 650 MB of peak), which also withdraws this lane's earlier remark that mimalloc could return the small-block slack. So the design below is nobody's yet. One lane builds it; the proposal is pf-open (it owns `renderer/upload.rs` and `staged.rs` and the open's order) for the open half and pf-edit for the edit half, in this order, each step landing alone.

What the copy is, measured (`cut11`, jetson, scale 2): prims 115 MB (2,874,154 `GpuPrim` x 40 B), tris 18 MB (569,203 x 32 B), slots and looks 28 MB (`Slot` 2.3 M x 8, `look_of`, `emphasis`), cull and rest lists are GPU only. At the open's peak (`cut8` peak snapshot, 789 MB): painter maps 332, scene 246, model 113, connectivity 65, `Picks` 28.

| Step | Lane | What | Saves | Needs |
| --- | --- | --- | --- | --- |
| 1 | pf-open | `insert_runs` and `commit_all` free what they have consumed (done in `bc92ceb29`, peak 904 to 808 MB) and `Painted.encoded` is freed run by run as `insert_all` copies it into the pools: `insert_all` takes `&[&Encoded]` today; take `Vec<Encoded>` and drop each part after its slots are written | about 110 MB of the peak | `scene.rs::insert_all` (pf-edit's file, a local change) |
| 2 | pf-open | `Vec<Insert>` (2.87 M x 16 B = 46 MB) is built and consumed by `insert_all` in one pass over parts: build the insert of a run when its part is copied, no list for the whole board | 46 MB of the peak | same |
| 3 | pf-open | the pools are reserved from the counts of the painted runs (exact: `by_layer` of `insert_all` already computes `prim_ends`), not grown; `Painted` runs are painted and committed in groups of runs so that at most a group is alive: the layout does not change because slots and pool offsets follow run order | the rest of the 246 MB of the peak and the slack of the growth | `pcb/mod.rs::paint_runs` (this lane edited `commit_all` and `insert_runs` there; `paint_runs` and `paint_into` are free) |
| 4 | pf-open then pf-edit | the copy-free scene: the pools of `Scene` become a GPU buffer plus per-chunk bounds; an edit repaints the item (it does already: `patch.paint`) and writes its records with `queue.write_buffer` into the slot's range; the free list of ranges stays on the CPU (16 B a range). Readers of the CPU records to change, all in `scene.rs` and the renderer: `insert_all`, `insert_more`, `rewrite` (`scene.rs:714`), `translate_all` (`888`, `895`), `slot_bounds` (`695`, read by `HitIndex::build` and `bounds`), `holds_encoded` (`583`, read by `pcb/mod.rs:652` `drawn_as`), `share_with`, `digest` (test only), `renderer/upload.rs:55,87`, `renderer/staged.rs:58,59` | 133 MB (prims, tris) + 28 MB (slots, looks) | p014's `Renderer::sync` and a device handle in the open job (`Arc<wgpu::Device>`, `Arc<wgpu::Queue>`); a device loss or a tab moved to another adapter repaints the scene from the model (one open worth of paint, 0.5 s) |

What would break and the test that shows it: pixels (`pcb_snap`, 60 pictures, 0 different pixels) and the scene digest (`edit_counts_tests::an_edited_jetson_scene_equals_a_scene_built_from_scratch`) before step 1 and after each; `translate_all` and the drag of a footprint (it shifts prims in place on the CPU copy today; with step 4 the shader's `moved.xy` carries the drag and the CPU copy is not needed, as `render.md` says, but `rewrite` after the drop must write the final records). `pf-edit`'s "Layout for pf-open" (the scene image) stays valid for steps 1 to 3; step 4 changes its second column, as its author wrote.

### 1. The first drag after an open or an edit (the order's item 1)

Before: the first drag position cost 122 ms (the session was built then). Now the session is built on a thread when the pointer enters a footprint (`tools/hover.rs`: three lines in `update`, `tools/courtyard.rs`: `warm`; both pf-edit's files, smallest edit), kept warm across edits while it is used (`prepare_board_lookups_later` re-requests it when the last use is under 10 s old), and released 10 s after its last use (the thread leaves and the cache is cleared). Engine: `Engine::warm_courtyards`, `pcb_courtyard_conflicts::{warm, keep_warm, CourtyardCache::current}`; the tests are `a_warmed_session_answers_the_first_query_at_once_follows_an_edit_and_goes_when_it_is_idle` (engine, with 400 ms in place of 10 s) and the ignored `the_first_drag_position_after_a_warm_up_costs_what_the_later_ones_cost` on jetson (numbers below when the PC run is in).

### For pf-edit (written because the order says to)

`crates/app/src/shell/tools/hover.rs`, in `update`: if the new hover is a footprint, `super::courtyard::warm(s)`. `crates/app/src/shell/tools/courtyard.rs`: `pub fn warm(s: &State)`, no-op unless the board is shown and courtyard collisions are on. Nothing else of the move tool changes: `courtyard::init` at `start_move` finds the session ready, `shades` reads it as before.

### The warm courtyard session, measured (PC, jetson, perf profile, loaded)

| | Before | After |
| --- | ---: | ---: |
| First drag position (`edit_speed_tests`) | 122 ms | 4.5 ms (the next five: 2.3 to 2.8 ms; before: 1.6 to 2.9 ms) |
| Session built | on the drag | in the background in 200 ms after the pointer enters a footprint |
| Small board, first query after the warm-up | | 0.31 ms |
| Resting heap | session absent | session absent until a footprint is hovered; released 10 s after its last use |

The remaining 4.5 ms against 2.7 ms of the later positions is the first move of the footprint's courtyards in the cached copy (`cached.board.footprints[index]` is replaced once).

## `neon2/scene.md` checked against this lane's ledger (orchestrator's order of the same day)

Units first: the report's "MB" is 10^6 bytes in the byte arithmetic (2,874,154 x 40 B = 114.97 MB, 133.2 MB for prims and tris together) and the ledger's is 2^20 (cut11: 127 MB for the same bytes, 162.5 MB for prims, tris, slots, looks and emphasis). The comparison below converts; a difference under 5 % is "confirmed".

| Line of the report | Verdict | This lane's number |
| --- | --- | --- |
| Scene CPU at rest 250.5 MB = `scene prims, tris, slots` 162.5 + `render (other)` 56.2 + painter maps 7.0 + hit index 24.8 | confirmed | the same rows of `cut11`, sum 250.5 (2^20 units) |
| Peak: 247 scene + 237 painter + 52 render = about 536 MB | confirmed | `cut11` peak snapshot (t = 1,493 ms): 247.0, 237.0, 51.8 |
| 2,874,154 `GpuPrim`, 569,203 `GpuTri`, 2,316,150 slots | confirmed | same counts in `cut` reports and the scene digest |
| 1 `PrimPage`: 117.8 MB for 11,500 pages | confirmed | 2,874,154 x 40 B = 109.6 MB (2^20), GPU `kelvin prims` 120.2 (64 KiB rounding of 109 buffers) |
| 2 `TriPage`: 18.7 MB | confirmed | 17.4 MB of bytes, 19.1 on the GPU |
| 3, 4 `PageDir`, `PageChunks`: 0.11 and 1.65 MB | not checkable against the ledger (today's `Chunks` and `Lists` sit in `render (other)`) | consistent: 13,780 x 120 B = 1.65 MB |
| 6 slot records: today slots 18.5 + look_of 9.3 + owners 18.5 = 46.3 MB; after, 32 B x 420,000 = 13.44 MB | confirmed (today), changed (after) | today: 2,316,150 x 8, x 4 and x 8 B is right. After: the 420,000 holds only if text is coalesced to one slot per text item and the footprint editor is left out: see the `FpDrawing` line |
| 7 `ItemTable`: 373,000 x 32 B = 11.94 MB against 55 to 70 MB | confirmed | `board_items` has 376,804 ids with a uuid (366,000 as items in `all_items`); today `render (other)` 56.2 + painter maps 7.0 = 63 |
| 11 `HitGrid`: 24.8 MB falls to 4.95 MB because handles fall 5.5 times | **refuted, changed to about 16 to 18 MB** | `HitIndex::build` keeps one box for each slot and each 32 prims of a slot (`CHUNK = 32`, `chunk_boxes_of`), and the grid is `sqrt(boxes)` cells a side with at most 512: for 2.3 M or for 0.5 M boxes it stays 512 x 512, so the cell is the same (about 0.35 mm on jetson). The 24.8 MB are 5.9 M entries at 4 B (first chunk) plus 2 x 262,144 offsets: 2.6 cells for each of 2.3 M boxes. A text item as one slot has boxes of 32 consecutive segments (3 characters, about 3 x 1 mm): about 37 cells each, 59,000 boxes for the 1.88 M glyph segments = 2.2 M entries, a third of the text's 4.9 M today, not a fifth. Measure `entries.len()` after step 1 of the report's landing order before counting on 5 MB; with box-per-item the grid would have to be finer |
| 12 `NarrowPickLru`: pick on painted primitives without the CPU copy, 256 items, 0.25 MB | changed (the cost, not the memory) | the memory is right. A narrow pick on an item that is not in the cache repaints it: pf-edit measured `patch.paint` 3 to 45 ms for an edit (the big footprints at the top); a hover over a footprint today costs 0.04 ms. The first hover over each item would cost its paint. It needs the candidates painted when the pointer rests (or at selection), and the pin digests prove the answers, not the latency |
| Phase 1b: coalescing all `FpDrawing` of a footprint into one slot (CPU 32.8 to 8.1 MB) | changed | the board view never selects one `FpDrawing` alone (`hover.rs:66`: `!host.footprint_editor` maps it to its footprint), so it holds there; the footprint editor does select single shapes, so it keeps per-shape slots (its scenes are one footprint) |
| Scene CPU after phase 1 = 32.8 MB (the gate "scene CPU at most 38 MB") | changed | 32.8 + 12 (the corrected hit index) = about 45 MB; the gate would fail at 38 MB, pass at 50 |
| Mapped cache unmapped after the upload so it is not in the working set | confirmed in principle | `UnmapViewOfFile` removes the pages from the working set; the standby copy is system cache, not the process. Not measured here |
| Peak open scene portion 48 MB (32.8 resident + 16 MB ring) | changed | with the corrected hit index 60 MB; the other 140 MB of the open's peak (`Painted.encoded`, `Vec<Insert>`, pools) go with the ring, as the report says |
| `Scene` floor 7 to 8 MB of metadata | confirmed as the floor of the design | not reachable on a board of 330,081 footprint shapes before phase 1b |

The split of the work stands as the orchestrator wrote it: pf-edit coalesces the handles and builds the slabs; this lane joins at step 5 (narrow pick, end of the CPU copy) and owns 6c. A design note for 6c is below; nothing of the slab or the coalescing is started here.

## Round 3, item 4: an MCP session on jetson (Mac, `kelvin mcp`, perf profile with `mem-probe`, light reports per step)

Machine: the MacBook (loaded by other lanes), `tools/mem/mcp_session.py`. Live heap is the exact counter; resident is `ps rss`.

| Step | Live heap | Peak heap | Resident | Time |
| --- | ---: | ---: | ---: | ---: |
| started (the project loads in the background at start) | 605.9 MB | 637.7 MB | 966 MB | |
| after `open` | 713.3 MB | 1,038.9 MB | 1,227 MB | 14.1 s |
| after `check` (whole board DRC) | 995.3 MB | 1,457.4 MB | 1,859 MB | 46.9 s |
| after `edit` (move C276) | 1,158.6 MB | 1,457.4 MB | 1,738 MB | 0.7 s |
| after `save` | 1,012.0 MB | 1,457.4 MB | 1,793 MB | 27.3 s |

Finding: nothing of the painter, the render scene or the pick tables is alive (stacks containing `kelvin_render`, `pick`, `snap`, `hit`: 0.0 MB). What is alive after a check is the DRC scene that `prepare_check` builds in the background after every open and every edit (`ax::scene`, held by `Engine::ax_cache`): `RunCaches` (silk text shapes about 190 MB scaled, zone R-trees about 45 to 120 MB, zone segments 22 MB), a second `Board` handle, the connectivity data carried to the next scene, and, right after an edit, the old and the new scene together (1,159 MB).

Cut tried (this commit): `RunCaches::clear()` after the session has been idle for 30 s (`ax::scene::release_when_idle`, a thread that holds a `Weak` of the slots and checks every 5 s). The caches are keyed by content and rebuilt lazily for the region that the next check reads, so the next check is correct; test `the_shape_caches_of_a_scene_are_released_when_the_session_is_idle_and_the_next_check_agrees`.

### Item 4, second session run with the idle release (Mac, same driver, a build of `81a8e2839`)

| Step | Live heap | Resident | Time |
| --- | ---: | ---: | ---: |
| started | 785.3 MB | 1,102 MB | |
| after `open` (the background scene is still being built) | 1,215.5 MB | 1,636 MB | 11.2 s |
| after `check` of the board | 1,005.9 MB | 2,064 MB | 35.4 s |
| after `edit` | 1,013.1 MB | 2,136 MB | 0.07 s |
| `check` of the moved part (scene already built in the background) | 1,013.1 MB | 2,136 MB | 0.00 s |
| after `save` | 1,023.1 MB | 2,300 MB | 5.8 s |
| 45 s idle (caches released) | 948.1 MB | 1,966 MB | |
| `edit` and `check` of the part after the idle | 1,049.2 MB | 2,073 MB | 2.7 s |
| 45 s idle again | 981.5 MB | 2,078 MB | |

The Mac was loaded by other lanes, so the readings of the first and the second run differ by 100 to 400 MB at the same step; read the trend, not the digit.

Verdict:
- The idle release frees 75 MB of about 1,020 MB (7 %) and costs 2.7 s on the first check after it (it was 0.00 s with warm caches). That is a bad trade on its own, and it is kept only because the next row below is not done: the silk hits (`SilkHits`, 83 MB of the 378 MB sampled census at idle, about 215 MB after scaling) are still held by the scene, as are the board model (parse sites 100 MB sampled, about 260 MB scaled) and the DRC R-trees (about 170 MB scaled).
- The heap at idle is about 950 MB against the target of 100 MB. The model and the scene are the two holders. The model is the compact-board-model plan. The scene is the speed design of the check lane: `prepare_check` runs a whole-board DRC (35 to 47 s of CPU on the Mac) in the background after every open and every edit so that the next `check` returns at once.
- Decision for the orchestrator (not mine to make: it trades the 0.00 s check for memory): build the scene on the first `check` of a session instead of at `open`. A session that never checks then holds the model and the connectivity only (the first run's `started` row, 606 MB, was the model plus a scene in progress). The cost is the first `check`, 35 s once, as in `kelvin pcb drc`.

One-shot commands (Mac, `tools/mem/peak_rss.py`, peak resident from `getrusage`): `pcb drc` 987 MB in 23.9 s, `pcb export svg` 402 MB in 1.9 s, `pcb export gerbers` 452 MB in 7.4 s, all on jetson. The load of jetson into the model costs about 400 MB resident before any command work, against the target of 150 MB at open.

## Round 3: items 2 and 3 (PC, perf profile with `mem-probe`, loaded machine)

### Item 2: the Rune kept surfaces (`keep_opaque_regions`)

`Occlusion` keeps 20.6 MB of regions and `Replay` 32.5 MB of instances so that a frame after rest is a replay. A/B on the PC, jetson open, 300 frames each, two runs each (`tools/mem/frames.sh`, `KPROBE_NOKEEP=1` switches `keep_opaque_regions(false)`):

| | ui+composite GPU mean (ms) | p50 | p95 | scene GPU mean |
| --- | ---: | ---: | ---: | ---: |
| kept (default), run 1, run 2 | 4.07, 4.18 | 4.35, 4.35 | 4.67, 5.26 | 0.07, 0.08 |
| `keep_opaque_regions(false)`, run 1, run 2 | 14.04, 16.85 | 13.97, 16.35 | 22.14, 22.14 | 0.06, 0.14 |

Verdict: **not switched off**. Without the kept regions every frame draws the whole interface again and costs 10 to 12 ms more of GPU time, against 20.6 MB. A release of both at rest and a rebuild on the first input would need a Rune change (`Renderer::release_idle`, not written) and a first frame under 4 ms, which the rebuild does not reach (it is the no-keep frame: 14 to 17 ms). The 53 MB stay.

### Item 3: the small-block heap (`KPROBE_RATE=1048576`, `churn1`, `tools/mem/churn.py`)

Blocks under 16 KiB: 2,529 MB allocated over the run and freed, 123.1 MB alive at the report, in a heap that is about 206 MB committed. Sites that allocate and free the most (MB allocated, 0.0 alive):

| Site | MB |
| --- | ---: |
| `Gal::draw_segment` from `draw_glyphs`, `bitmap_text`, `paint_shape`, `stroke_text_fudged` (point vectors of text strokes and shapes) | 178.5 + 94.0 + 75.2 |
| clipper: `point_in_polygon`, `simplify2`, `execute_tree`, `add_paths`, `convert_to_cl`, `import_poly_path` | 174.1 + 118.1 + 84.1 + 66.0 + 65.0 + 50.0 + 36.1 |
| `sphere_vertices` of the 3D gizmo (symbol folded by the linker; transient at the open) | 111.2 |
| `sexpr::parse` of the schematic | 64.0 |
| `StrokeGlyph::transform`, `get_text_as_glyphs` | 38.0 + 27.0 |

Sites whose blocks stay (the 123 MB): rayon thread structures 32 MB, `Pad::new` per-layer `BTreeMap` nodes 14 MB, `Via::new` 9 MB, triangulation 8 MB, footprint body 6 MB, scene `Handle` boxes 6 MB, pad shapes 4 MB.

Verdict: the transient sites are inside ported code (the GAL painter, the clipper port) and in render paint; their churn is fixed-size small blocks that the heap reuses at once, and the holes that cost committed memory come from the survivors being interleaved with them across 16 threads. An arena for the open would mean to change those ported files on every lane that edits them; not done. What would work, in order: (1) the 23 MB of `BTreeMap` nodes of padstacks go with the compact model (a pad with no per-layer override holds none), (2) allocate the survivors of the parse in one pass per thread (the footprint body is already one `Vec` per footprint), (3) a per-thread scratch `Vec` in `Gal::draw_segment`. None is measured to move the committed minus allocated figure; I did not start them. The slack figure itself is not a working-set figure (earlier: committed but not resident), so the gain of any of them is stated as peak working set when it is measured.

## Round 3: the orchestrator's rulings after the critic (head `1b64c7027`: merge after fixes, 0 blockers, 4 important, 4 minor)

`v02` at `8b31d38f3` is merged into this branch (two conflicts: `engine/Cargo.toml` features, `render/src/pcb/mod.rs` where pf-open's trace marks and this lane's `&mut runs` both stand).

| Finding | Ruling | What was done |
| --- | --- | --- |
| F1 history baseline | fix all | `LocalHistory::baseline_of` copies into `<history folder>/baseline-copies/<pid>-<random id>` with `create_new` (no symlink followed), a guard (`BaselineCopy`) removes the copy on success, error and panic; a failed copy falls back to `fs::read` and `store_blob` as `v02` does; `sweep_baseline_copies` at open removes copies older than one hour (a copy of a live process lives seconds to minutes; the hour is the measure of "dead process" without a process table call or `unsafe`). Tests: `a_baseline_that_could_not_be_copied_is_read_and_stored_as_the_same_blob`, `a_copied_baseline_is_stored_as_the_blob_of_its_bytes_and_the_copy_goes_on_every_path` (success, drop, panic, missing file), `a_planted_link_at_the_destination_of_a_copy_is_not_followed` (unix), `copies_of_a_dead_process_are_swept_at_open_and_a_fresh_one_stays`. |
| F2 first drag 122 ms | done in round 3 item 1 | the courtyard session is built when the pointer enters a footprint (hover tool, `courtyard::warm`), off the frame thread, kept warm after edits while used, released after 10 s idle. Engine-side times on jetson: session build 199.8 ms on its own thread; the drag query after it 4.5 ms first, then 2.7, 2.3, 2.8, 2.7, 2.8 ms (`the_first_drag_position_after_a_warm_up_costs_what_the_later_ones_cost`). Frame times of the UI thread were not driven in the app: the numbers are those of the query that a drag frame makes. The critic's 11-step equality test is now `the_lazy_courtyard_session_equals_a_fresh_engine_after_every_kind_of_edit` (387 answers equal) and an exchange of footprints is covered by `a_warm_courtyard_session_follows_an_exchange_of_footprints_as_a_fresh_engine_does`. |
| F3, F4 `bigalloc` | default (b): out | `bigalloc.rs`, its three tests and the global allocator are removed from the app and the command line (the probe wraps `System`). The critic measured 11.3 us against 0.11 us for a 16 KiB block and 33.5 against 1.0 us at 64 KiB, and 3,755 such blocks in one `item.move`; this lane's own table shows the working set at rest 1,704/1,738 to 1,752/1,755 MB with it (inside the 15 to 35 MB spread of one binary) and the peak working set 1,955/1,954 to 1,911/1,898 MB (n = 2). The only gain was the peak working set (about 50 MB of 1.9 GB, 2.6 %), not "process-heap slack": that counter fell by construction because blocks of 16 KiB and more left the process heap. The slack and the 1,753 to 1,636 MB headline are withdrawn as claims of the allocator; the 1,636 to 1,674 MB readings stand as readings of the branch before this commit (history copy, courtyard, tables). No timings of the allocator on and off were taken: the ruling sets (b) as the default and no threshold was found that the evidence supports (the heap already sends blocks over 512 KiB to the OS). The `unsafe` code and its proof obligations (section 3 above) are gone with it. |
| F5 sorted vectors | count and time | Counters (temporary, not committed; `lookup-counters.patch` in the scratch folder) on the Mac with jetson: `BoardItems::get` and `contains_key` are called **0 times** by the 24 edits of `the_engine_time_of_each_edit_on_jetson` (move, rotate, flip, undo, redo, lock, delete, track edits, three rounds), and `Picks::get` and `BoardItems` are called **0 times** by 7,120 clicks on jetson, 5,794 on video and 3,600 on pic_programmer. They run in `Pcb::on_board`/`picked()` once per selected id and per frame while something is selected, and from 36 engine call sites that the edit and click paths above do not reach (open, `ax` paths). Cost per lookup 114 to 179 ns against 26 ns (critic): one selected id 0.2 us a frame; 10,000 selected ids 1.8 ms against 0.26 ms of the 8.3 ms frame; select-all on jetson 72 ms against 10 ms, both already outside the frame budget. The sorted form stays (1.6 MB against about 10 MB for a hash of 400,000 keys); select-all is the one case over budget and needs the per-frame result cached in the selection (pf-edit's file `pcb.rs`, written under "For pf-edit"). |
| F6 `single_footprint_of` | equal to `v02` | `single_footprint_of` takes the lowest footprint index among the painted items with that id that are a footprint, field, pad, drawing, zone or point of a footprint (what `footprint_owners` of `v02` listed; groups and table cells were never in it). Test `the_footprint_of_a_selection_is_the_one_that_v02_found_also_where_an_id_is_shared` compares every id of pic_programmer, and of a copy in which a track shares the uuid of a pad, against a copy of the `v02` algorithm, for one id, three ids of one footprint, and ids of two footprints. |
| F7 `pick_pin_tests` 286 s | split | default suite: `a_click_on_a_small_board_picks_the_same_with_a_cold_and_with_a_filled_pick_table` (pic_programmer, 150 points, 4 s); the three digests are `#[ignore]`: `cargo test --profile perf -p kelvin-app --bin kelvin-app a_click_on_pic_programmer_video_and_jetson -- --ignored --nocapture` (about 5 min on the PC). pf-edit's scene step 1 gate is this command. |
| F8 hull cache of 512 | sized from a sweep | A sweep of 7,120 click points over jetson inserts 31,913 to 34,297 entries into the five caches of `PickGeometry` and clears them 60 to 62 times (every 550 inserts); video 2 clears in 2,384 inserts; pic_programmer none in 687. A repeat after a clear costs the entry again (a cold click 26 ms against 11 ms warm, pick fill figures above). A real session passes 512 distinct keys in one cache only after the pointer has been over about 512 distinct footprints or texts at one zoom; I have no trace of a real session, so the sweep is the upper bound. The cap stays at 512: it holds the five caches to about 2.5 MB; a cap of 4,096 would cost up to 20 MB for a case that a sweep of the whole board, not a session, reaches. |
| Not yet run | on the final commit | see "Final gates" below. |

## Design note for the orchestrator (2026-12-07): two shared per-board structures, patched by the footprint diff (no code yet)

Read: pf-drc `docs/progress/perf-pf-drc.md` section "Round 4: the maintained state" (commit `be2b243b6`: `Vec<Arc<Courtyard>>` kept in the scene), pf-edit `docs/progress/perf-pf-edit.md` ("For another lane": `SnapIndex::build` 41 MB, `board_item_map` 33 MB, `each_child_id` 21 MB rebuilt per edit), and this tree's `core/mod.rs`, `pcb_courtyard_conflicts.rs`, `pcb/expr/mod.rs`.

### What the 122 ms are (measured, one `fresh()` of the courtyard session on jetson, Mac, test profile, 213 ms in all; the same split in a debug-ish profile, so read the shares)

| Step of `fresh` | ms | Per footprint, patchable by a diff? |
| --- | ---: | --- |
| board copy (tracks and zone fills dropped) | 1.0 | yes (Arc clones) |
| design and net settings loaded, **`Courtyard::build` of 10,000 footprints** | 101.2 | yes: depends on one footprint and `max_error` only |
| `ExprBoard::with_courtyards` | 7.5 | per-footprint vectors inside `ExprState` (`pad_shapes`, `net_ties`), the courtyard R-tree and `items_by_uuid` are lazy `OnceLock`s |
| component classes | 1.4 | no (reads rules and the board's classes) |
| `DrcEngine::new` (rules compile) | 22.1 | no: pf-drc keeps it in the scene and re-compiles on a rules, settings, keepout or layer change |
| **`footprint_bboxes`**: `expr.bounding_box` of 10,000 footprints | 80.1 | yes: one footprint each |

So 181 of 213 ms (85 %) are per-footprint derived data that a diff patches; 30 ms are the rules engine and the expression board.

### Structure 1: `FootprintFacts`, one `Arc` vector per board, owned by the engine
- Content, aligned with `board.footprints` by index: `{ uuid, courtyard: Arc<Courtyard>, bbox: Box2I }` plus one stamp `max_error`.
- Readers: this lane's courtyard session (`Cached.footprint_bboxes` and the courtyards of its `ExprBoard`), pf-drc's scene (`Vec<Arc<Courtyard>>` of `be2b243b6`), `pcb_courtyard_conflicts`, `zone_fill` (`parts.courtyards`), `ExprBoard::new` (builds the same vector with `par_iter` per board). Each reads `Arc` clones; none writes.
- Patched where: in the `Engine`, in the one place that installs a new board after `apply_batch`, `undo`, `redo`, `commit_draft` and `exchange` (before `prepare_board_lookups_later` and before any reader can ask), by a diff of the old and the new `board.footprints`: a footprint whose pointer is equal to the old one keeps its entry (`Arc::ptr_eq` on the shared footprint: a false "changed" costs a rebuild, a false "unchanged" cannot happen because a changed footprint is a new allocation); a changed one gets `Courtyard::build` and `expr.bounding_box` (about 10 and 8 us each on jetson). The diff is O(footprints) pointer compares (10,000: some 10 us). Undo and redo restore a stored board whose entries are the same pointers, so the diff finds them equal.
- Non-local changes: board open or reload, `max_error` changed by the project file, a footprint list that is not aligned (add, delete or reorder: indices shift) → rebuild all, in parallel as `ExprBoard::new` does, off the caller's thread, and readers wait for the stamp of their revision as `RevisionCache::get` does today. A rule change (`.kicad_dru`, net classes, keepouts) changes no courtyard (the shape reads one footprint and `max_error`); it changes pf-drc's `DrcEngine`, not this structure. Layer-set changes: `Courtyard::build` reads F.CrtYd and B.CrtYd only, to be proven by the walk below, not assumed.
- Bytes on jetson: courtyards 21.7 to 23.7 MB (measured in this lane's ledger) are held once by the session and, per scene, again by pf-drc, and a third time inside every `ExprBoard` that a DRC or a fill builds; with the shared vector once: minus 22 to 44 MB (the second and third copies; not measured as such), plus 0.16 MB for the 10,000 boxes (16 B each).

### Does fix 3 go away by construction?
Partly, and the part that goes is the larger one. With structure 1 patched per edit, 181 of the 213 ms are never spent after an edit (a track edit leaves every footprint pointer equal: nothing is rebuilt; a footprint move rebuilds one entry: some 20 us). What stays is the 30 ms of `DrcEngine::new` and the expression board, 3.6 times a 8.3 ms frame. That goes only if pf-drc's kept engine (its plan item 1: rules, clearance bound, memo kept in the scene while rules, settings, keepouts and layers are unchanged) is the one the session uses; then the session after an edit is `Cached` with a patched `board` and facts, and `ExprState` entries of the changed footprint reset (`pad_shapes[f]`, `net_ties[f]`, and the lazy `courtyard_index` rebuilt on first use, 1 to 2 ms). Until that engine is shared, the session needs a background rebuild of the 30 ms after an edit, which the warm thread of this lane already does when the pointer has been over a footprint in the last 10 s. So: build structure 1 first (it removes 85 %, and a track edit costs nothing); the 30 ms go with pf-drc's engine; the background warm stays as the fallback until then. I will not claim "never rebuilt" before the equality walk below passes with the engine shared.

### Structure 2: `ItemIndex`, one sorted table of uuid to item per board
- Today's private copies of "uuid to item" (jetson, 366,000 ids): `BoardItems` 12 MB (sorted `keys` and `items`, this lane); `Picks` 27.4 MB (uuid to painted items, with their order; `app/shell/pcb/tables.rs`); `ExprState.items_by_uuid` (a `HashMap<Kiid, ItemId>` built lazily by every `ExprBoard` that is asked for an item by uuid; about 16 MB when built, estimated from the key and value sizes, not measured); `Sought` and `Names` in pf-drc's scene (not measured by me, pf-drc to fill); `board_children` (`each_child_id`, 21 MB per pf-edit, rebuilt per edit) and `SnapIndex` ids (the snap index is 38.8 MB; its ids are a part of it).
- Content proposed: exactly `BoardItems` as it is today: `keys: Vec<Kiid>`, `items: Vec<ItemId>`, `shared` for duplicated ids. **No box and no layers column**: every reader that needs a box or the layers derives it in O(1) from the item and the board (`item_bbox`, `layer_set`), and a stored copy would cost 20 B x 366,000 = 7.3 MB and a write per move for no reader that cannot compute it. If pf-drc names a hot path where the derivation is slower than the table read, add that one column then, measured.
- Patch: an edit that keeps every collection's length (move, rotate, flip, property edits, undo and redo of them) changes no key and no `ItemId`: nothing to patch, the table is carried by `Arc` to the new revision (today it is rebuilt: 33 MB of garbage per edit). An edit that appends (a track added at the end) appends sorted keys through a small overlay (a sorted vector of at most a few thousand entries, one more binary search per lookup, merged into the base by a background thread when it passes 1 % of the base). A delete or an insert in the middle of a collection shifts the indices of everything after it: that is non-local, rebuild in the background as today (a router deleting a middle segment pays it). The diff is the same footprint, track, zone and drawing pointer diff as structure 1, computed once and handed to both.
- Readers that must change: `board_item_map` and `Engine::board_items` (here), `Picks` keys (use the table's rank as the key and drop its own `keys` array: 5.9 MB), `ExprState.items_by_uuid` (read the table: minus about 16 MB per expression board), pf-drc's `Sought` and `Names`, pf-edit's lookups in `prepare_board_lookups_later`.
- Bytes on jetson: one table 12 MB + overlay < 1 MB, in place of 12 + about 16 + `Sought`/`Names` (pf-drc) + the 5.9 MB of `Picks` keys: minus at least 22 MB, and no per-edit rebuild of 33 MB.

### Order and the test that comes first
1. The equality walk (before any code): on pic_programmer, video and jetson, a seeded random walk of 40 edits with undo and redo (move, rotate, flip, delete, add track, delete track, exchange footprint, property edit), and after every step: structure 1 equals a fresh build (Debug text of every courtyard, every box) and structure 2 equals a fresh `board_item_map` (every key, item, and shared list); the walk's seed is printed and fixed.
2. `FootprintFacts` patched in the engine; the courtyard session, `pcb_courtyard_conflicts` and `zone_fill` read it. Measure: first drag after a footprint move and after a track edit, and the memory at rest.
3. `ItemIndex` carried by `Arc` for the same-length edits; overlay for appends; `Picks`, `items_by_uuid`, `Sought`, `Names` read it.
4. pf-drc's engine shared with the session (30 ms), only after pf-drc has its interface written.
Scene step 6c's `SnapIndex` and `PickGeometry` per-edit update uses the same diff and comes after 2 and 3.

Open questions for pf-drc (no answer needed before my code starts): does the scene diff hand out the pointer diff, or may the engine compute it once? Does `Names` hold a box per item (then structure 2 needs the box column)?

### Final gates on the candidate (code head below; later commits touch `docs/` only)

| Gate | Result | Machine |
| --- | --- | --- |
| Pixel gate: `board-page-fit` with `--at 12`, jetson, pic_programmer and video, scale 1 and 2, the scene commit of `v02` (`render/src/pcb/mod.rs` of the second parent of the merge) against this branch, same tree otherwise | **6 of 6 PNGs byte-identical, 0 differing pixels** (jetson 634,719 and 1,996,789 bytes; pic_programmer 249,187 and 584,973; video 576,765 and 1,458,431); judged by eye: jetson at scale 1 shows the board (`~/kelvin-build/tmp-pf-mem/pixel/at-jetson-agx-thor-baseboard-new-1.png`). A first run with `--snap` alone passed on pic_programmer and video but showed an empty canvas for jetson (the board is outside the default view and the snapshot is taken at the first frame): it proved nothing for jetson and is not counted | Mac, headless (no window), perf profile |
| App tests `autosave` (30 tests, among them `the_documents_as_opened_go_into_the_history_store_at_the_open_without_a_commit`), `a_click_on_a_small_board_...`, `the_footprint_of_a_selection_is_the_one_that_v02_found_also_where_an_id_is_shared` | 33 passed, 0 failed, 26.2 s | Mac, dev profile |
| Engine tests: baseline copy (3 plus the dead-process sweep, the planted link is `cfg(unix)`), `BoardItems` against the hash maps on three boards and on boards with duplicated uuids, the 11-step lazy courtyard equality, the exchange of footprints, the warm courtyard session, `store_file` | Mac 12 passed (one more with the unix link test); PC 11 passed, 0 failed, 42.2 s | Mac and PC (Windows) |
| `cargo check --workspace --all-targets` | exit 0, no warning from a file of this lane | Mac |
| `cargo xtask comments` | `0 forbidden in 0 files` | Mac |
| `shell::pick_pin_tests` three digests (ignored) | **not equal on the Mac for jetson**: 6,290 hits, `0x664e124f4f73f289` against the golden 6,289, `0xc4e408dd49b51a5d`; pic_programmer (2,947, `0xf80f084932fd317d`) and video (5,253, `0x278bacdae5ad6075`) equal. The goldens were recorded on the PC. Forcing the old unconnected-mark rule of pf-open (`flash_reads_connectivity` true) leaves the Mac digest at `0x664e...`, so that change is not the cause. Platform (fonts of text hit boxes) is the likely cause and is not proven: the check on the PC at the candidate is running. Until it passes the three digests are not claimed | Mac (PC pending) |
| Not run on the final commit | `roundtrip`, `pcb-roundtrip`, `drc-compare`, `zones-digest`: no step of this lane touches parsing, writing, DRC results, fills or painted output beyond the pixel gate above | |

### Second candidate (after the orchestrator's read of `3995bffe7`): `v02` at `9a539d1b7` merged, idle watcher changed

- Merge `5a3131d7a`: `render/src/pcb/mod.rs` kept pf-open's `if trace::enabled()` guard around the "scene: painted" mark and this lane's `let mut runs` / `commit_all(&items, &mut runs)`.
- The idle watcher of the DRC scene (`ax/scene.rs`): it sleeps until the release is due (`State::idle_wait` returns the time left, `TICK` while a scene is being built), clears the shape caches, sets `watching = false` and ends; the next `request` starts it again. Functions and items touched in that file: `State` (fields `used`, `released`, `watching`; consts `IDLE`, `TICK`), `State::touch`, `State::idle_wait` (new), `State::store` (calls `touch`), `request` (starts the watcher), `release_when_idle` (new, holds a `Weak<Slots>` while it sleeps), `scene` (calls `touch` on a hit), and two `#[cfg(test)]` helpers `Scenes::built` and `Scenes::watching`, `Scene::cached_entries`. Outside that file: `RunCaches::clear` and a `#[cfg(test)] RunCaches::entries` in `pcb/drc/cache.rs`; test `the_shape_caches_of_a_scene_are_released_when_the_session_is_idle_and_the_next_check_agrees` (release after 0.4 s in test, the watcher ends, an edit and `prepare_check` start it again). Fault found by that test and fixed: the first version of `idle_wait` ended the watcher while the first scene was still being built.
- Gates at code head `3ce7c013d` (Mac): pixel gate 6 of 6 identical with `board-page-fit --at 12` (jetson 634,719 and 1,996,789 bytes, pic_programmer 249,187 and 584,973, video 576,765 and 1,458,431), 33 app tests passed, `cargo check --workspace --all-targets` exit 0, `xtask comments` 0 forbidden.
- Head `aa0de38ac` (adds the watcher fix and its test; touches `engine/src/ax/scene.rs` and `engine/src/ax/tests.rs` only): engine tests 13 passed, `cargo check --workspace --all-targets` Finished, `xtask comments` 0 forbidden. The pixel gate and the app tests were not rerun for these two files (the render and the app do not read the DRC scene).

## Structures branch `t3/pf-mem-structures` (on `783a81662`): courtyard facts, first cut (2026-12-07)

**Read this first: every "Mac, test profile" time in this section is from unoptimized code** (`dev`/`test` build the workspace crates at opt-level 0), and it overstates by 4 to 20 times. Optimized (`perf` profile, Mac, load average 9, `edit_speed_tests` ignored tests, 2026-12-07 08:28): item table rebuild on jetson **23.2 to 25.3 ms** for 376,771 keys (not 282 ms); courtyard facts build **3.2 ms** (not 11.4); patch after a footprint move **0.40 ms** (not 7.6), after a track move 0.40, after undo 0.42 and 0.73. The 216 ms split of the session build has not been repeated optimized: use it for shares only. Consequence for structure 2: a 24 ms rebuild on a background thread is worth a carry or an overlay only if a frame waits for it; the frame times of the placement frames decide.

### Corrections to the design note
- jetson has **1,125 footprints** (376,771 items), not 10,000: the "10k footprints" of pf-drc's note and of my arithmetic was wrong. The split of one `fresh()` of the courtyard session on jetson (Mac, test profile, 216 ms; each step measured on its own this time): board copy 1.0, design settings 0.5, net settings 0.9, **courtyards 69.0** (serial), expression board 6.4, component classes 1.2, **DRC engine 19.8**, **footprint boxes 75.2** (serial). The first split lumped settings and courtyards (101 ms): the settings cost 1.4 ms.
- The **box column is dropped from structure 1.** `footprint_bbox` is not a function of the footprint: `text_bbox` expands text variables, and `${R1:VALUE}` or a title-block variable reads other footprints and the board; it also needs an `ExprBoard` for the pad shapes. A diff by footprint pointer cannot invalidate it exactly, and exactness is the rule. The boxes stay computed by the session (75 ms serial; parallel per footprint is a separate cut: `expr.bounding_box` takes `&self` and is `Sync`, but my one try on the loaded Mac gave 255 to 168 ms with noisy query times, not a number to show, so it is not in).
- `pf-drc`'s note wants courtyards as `Vec<Arc<Courtyard>>` indexed by footprint, valid for a board value with the same footprint order, and a uuid index with boxes and layers. The first matches `CourtyardFacts::courtyards()`. The second needs the box and layers columns that the orchestrator wants proved by a measurement first.

### What is built: `CourtyardFacts` (`core/board_facts.rs`)
- One entry per footprint: the `Shared<Footprint>` it was built from (a clone of the `Arc`, never an address) and `Arc<Courtyard>`; one `max_error`. `Engine::courtyard_facts()` keeps one per revision and patches the previous one: entry reused when `Shared::ptr_eq(held, board.footprints[i])`, found by index when the uuid list is in the same order, by uuid otherwise (add, delete, reorder); `max_error` changed: all rebuilt. Facts of revision N patched against N+k work for any k because the held `Arc` keeps the old footprint alive, so its address cannot be reused.
- The two conditions of the orchestrator, in the types and by reading. (1) The entry holds the `Shared<Footprint>`. (2) `Shared<T>` has `Arc::make_mut` as its only way to mutate (`pcb/shared.rs`: the `Arc` field is private; `DerefMut` and `iter_mut` call `make_mut`; no `get_mut`, no `as_ptr`, no `unsafe`). With the facts holding a clone, `make_mut` clones, so the facts never see an in-place change. Every write to `board.footprints` in the engine, classified: container operations (`design.rs` lines for insert, remove and replace of a footprint in the list: move or drop entries, never mutate one: handled by the uuid path); item writes through `Shared::deref_mut` (`pcb_item::move_item` and every command that edits a footprint, `pcb_repair.rs` loops): `make_mut`, safe by (1); writes on a copy of the board (`checks.rs` moved footprints of a DRC run, `pcb_global_teardrops.rs` filled board, `ar_autoplacer.rs` own board): a copy, the facts are not shared with it; new boards (parser, `pcb_clipboard.rs`, `circuit.rs`): fresh entries. No path rebuilds the vector from parsed data while the facts exist except an open or reload, which makes a new `Engine`.
- Walk (`board_facts_tests.rs`): a seeded random walk of 40 steps (move, rotate, flip, delete, move a track, undo, redo) on pic_programmer and video; after every step the facts equal a fresh build (Debug text of every courtyard) and at most one courtyard is rebuilt for a move, rotate, flip, undo or redo, none for a delete or a track edit; the same walk with the facts asked for only every 3rd and 7th step (patch across revisions that nobody asked about); facts of pic_programmer patched against video and back (a pointer of another board is never taken for this one: all rebuilt), a changed `max_error` rebuilds all, an unchanged one rebuilds none; placing three footprints, an exchange of all of them, undo and redo on a synthetic project (`pcb_tests.rs`). 4 tests passed. Not in the walk because the courtyard column cannot reach them: a text-variable or title-block change (courtyards read shapes and `max_error` only: `Courtyard::build`), a board reload within one `Engine` (there is none: a reload is a new `Engine`).
- Cost on jetson (`the_courtyard_facts_of_jetson_cost_a_build_once_and_a_pointer_diff_after_an_edit`, Mac, test profile, parallel): build 11.4 ms for 1,125; after a footprint move 7.6 ms (1 rebuilt; the first patch also builds the uuid-free fast path and the pointer scan); after a track move 0.65 ms (0 rebuilt); after undo of a track move 0.73 ms; after undo of a footprint move 0.95 ms (1 rebuilt). The session's own serial courtyard build is 69 ms of its 216.

### What is not built yet
- The session, `pcb_courtyard_conflicts` and the DRC scene do not read the facts yet: the session wants `ExprBoard::with_courtyards(Vec<Arc<Courtyard>>)`, which is pf-drc's `be2b243b6`; I take it with a cherry-pick when pf-drc's branch is merged, to avoid two edits of `pcb/expr/mod.rs` and `drc/geometry.rs`. Expected on jetson after that: the session build after a track edit loses the courtyards (69 of 216 ms), still 147 ms; the boxes (75 ms) and the DRC engine (20 ms) are the rest.
- Structure 2. The cost that it replaces, measured: the background rebuild of `board_item_map` after every edit takes **282 ms** for 376,771 keys on jetson (Mac, test profile, five runs 280 to 293 ms; a perf-profile figure is owed from the PC), on a thread of its own per edit; a reader that needs the table within that time (a click after an edit) waits for it. A router that appends a track per segment starts one such rebuild per segment, so they overlap. For the edits that keep every collection and every footprint's children the same (move, rotate, flip, property edits, undo and redo of them, the large majority) the table does not change at all and can be carried by `Arc`: that case needs no overlay and replaces the whole 282 ms. The overlay is for appends only; I will build the carry first and the overlay only if a measured append rate in a routing session shows the rebuild in a frame.

### After the orchestrator's review of the candidate (2026-12-07, `v02` `12cf575c4` merged in)
- Idle watcher (`555e0519a`): `State::touch` takes the `Arc<Slots>` and starts the watcher itself, so every store and every served hit is watched; a scene that `scene()` built was never watched before. A check served by an already built scene does not refill the run caches (only `Scene::build` writes them). PC `ax::tests`: 53 passed, 0 failed, 2 ignored. Mac: the release tests passed.
- Courtyard facts walk (`dd98fc016`): 60 steps; adds paste of a copied footprint, an edit after an undo (the redo stack is dropped) and undo-then-redo, and fails if one of the nine kinds never changed the board. 3 tests passed (Mac).
- Reference corpus: the Mac's `~/kelvin-ref` directories are read-only now, files writable; the shared-id pick test passes unchanged.
- Pick digest: PC equals the goldens on all three boards (jetson 6,289, `0xc4e408dd49b51a5d`), so the branch changed no pick. Mac gives jetson 6,290 / `0x664e124f4f73f289` also with no `.kicad_prl`; the differing line is still to be named from the two dumps (`KELVIN_PICK_DUMP`, `ed71663f7`).

### UI-thread frame times of a footprint drag on jetson (owed since the second candidate)
`tools/mem/first_drag.py <app> <project folder> <scratch>`: headless app (no window), `--scene bench-drag` (the footprint with the most pads, U21) with a pointer script, `--realtime` at 60 fps, 2880x1800; the per-frame CPU time of the UI thread from `--trace`. Mac, `perf` profile, `575515d17` plus the script, load average 4 to 7, three runs. All three moves were checked on captured frames (a first version of the script sent the move key as a physical key, which the app ignores, so two of its "drags" were only pointer motion; the key is a `type` event now).

| window | first frame, ms | max, ms |
|---|---|---|
| drag right after the open | 1.0 to 1.1 | 11.0 to 11.2 |
| **first drag after an edit, move key, pointer at rest** | **51.5 / 53.8 / 52.2** | the same frame |
| first drag after an edit, pointer moved first (hover warm-up) | 10.8 / 11.1 / 12.0 | 13.9 to 15.7 |
| the frames of a placement (the edit) | 2.4 to 3.5 | 12.2 to 16.7 |
| idle | 0.8 to 1.2 | 1.2 to 7.6 |

- The one stall is the courtyard session built on the UI thread when nothing warmed it: a keyboard move with the pointer at rest. With the warm-up it is 11 ms.
- **Structure 2 (item index): neither the carry nor the overlay is built.** The 24 ms rebuild runs on its own thread and no frame around a placement waits for it (12 to 17 ms max, the same as other work in those frames). Not measured: a routing session that appends a track per segment.
- Seen on the way, not memory, not attributed: after a placement the ratsnest lines still point at the footprint's old position at 0.25 s and 0.5 s and have caught up at 1 s (frames of the script above, jetson, headless). My merged commits touch no ratsnest or connectivity line in `shell/pcb.rs` or `canvas/compositor.rs`; I did not compare with a build from before them.

### The Mac's 6,290 pick hits: the Lato font (proven 2026-12-07 morning)
- jetson has 72 texts in the outline font Lato; pic_programmer and video have none. The PC has Lato installed, the Mac does not.
- One Mac test process, same code, jetson: without Lato (`Font 'Lato' not found; substituting 'Verdana Regular'`) 6,290 hits, `0x664e124f4f73f289`; after loading the PC's ten Lato files, **6,289 hits, `0xc4e408dd49b51a5d`, the PC golden**. 13 of 7,120 lines differ between the two. One of them (line 2217, point 248.938995, 101.457527 mm, accuracy 100000) is a hit only without Lato: the text `USB-C 2 (J3)` on User.Eco1, whose box in the substitute font reaches the point.
- It is KiCad's behaviour (a missing font is substituted), so the old goldens were a property of the machine.
- Does Kelvin find Lato on a Mac that has it: yes. With the files in `$HOME/Library/Fonts` (a temporary HOME) and no explicit load, `find_font_report("Lato")` reports no substitution. It reads the font folders through `fontdb`, not CoreText: `/Library/Fonts`, `/System/Library/Fonts`, the font assets under `/System/Library/AssetsV2`, `/Network/Library/Fonts`, `~/Library/Fonts`. A font that only a font manager activates from another folder would not be found (not tested).
- The pin test now strips every `(face "...")` from its copy of the board, so it does not depend on installed fonts, and its name says so.

### The move tool and the courtyard session (`2afa2b4c9`, 2026-12-07)
The 52 to 63 ms first frame of a keyboard move was the courtyard session built on the UI thread after the 10 s idle drop (3 s after a placement: 13 to 17 ms; 15 s after: 52 to 89 ms; before the fix, Mac, `first_drag.py`). The move and router-drag tools ask for the shading without waiting; a cold session builds on the courtyard thread and the shading follows. A placement is judged by nothing in KiCad or here, so a release before the build lands places the part as a warm move does (test).

Tests: engine `courtyard_build_tests` (open, edit, undo, idle drop: no build on the caller, then equal to a warm session) with 26 courtyard engine tests passed; the ignored jetson drag comparison passed; app `courtyard_tests`, `inline_drag_tests`, `smart_guides`, `pick_pin_tests` 20 passed; the ignored jetson budget test passed once the board lookups are built:

| jetson, Mac, perf profile, load 14 to 20 | key frame ms | first move frame ms | shading equals a warm session |
|---|---|---|---|
| project just opened | 5.0 | 7.0 | yes |
| after a placement | 5.4 | 7.1 | yes |
| after an undo | 4.9 | 13.8 | yes |
| after 12 s idle | 5.7 | 6.7 | yes |

`first_drag.py` after the fix, three runs, load 7 to 9, first frame ms: after open 1.0 / 1.0 / 1.3; key 3 s after a placement 10.6 / 10.8 / 10.8; key 15 s after 11.1 / 12.4 / 12.8; pointer moved first 12.6 / 11.2 / 13.0.

### A move within milliseconds of an edit: the board lookups are not the wait
- At open the lookups (item table, snap index) are unreachable by a user: done at 745 / 728 / 783 ms after start, first full frame at 845 / 817 / 855 ms (`KELVIN_OPEN_TRACE=1`, three runs).
- After an edit they take 100 to 300 ms on jetson (item table 25 to 80, snap index 75 to 170), so a key can come before them.
- With `m` 20 ms after the placing click one frame takes **126 to 186 ms** (load 7 to 9; up to 616 ms at load 26 to 40). Temporary marks (removed) show what it waits for: `on_key` calls `finish_board_rebuild()` (since `532c37b6c`), which waits for the board scene rebuild after the edit. Marked runs at load 26 to 40: that wait 492 / 328 / 563 ms; the lookups wait after it 43 / 0.6 / 0.2 ms. In a fourth run at load 18 the rebuild was done 172 ms and the snap index 209 ms after the edit. So faster lookups alone cannot bring this frame under 16 ms. The rebuild is the scene patch and `scene.build_hit_index()` (`shell/pcb.rs`, `Pcb::built`); the pick tables are built on their own thread. **Not changed: reported to the orchestrator.**

Gates on `ff2f967a5` (`v02` `3c4275b1c` merged, Mac, perf profile, 2026-12-07 20:20): app `courtyard_tests`, `inline_drag_tests`, `smart_guides`, `pick_pin_tests`, `autosave` 51 passed, 2 ignored; the two ignored jetson tests passed (frame budget: key 3.2 to 5.1 ms, first move 4.8 to 9.6 ms; pick pin 2,947 / 5,253 / 6,292 hits, all three digests); engine `courtyard`, `ax::tests`, `vcs::tests_savers` 98 passed, 4 ignored; `xtask comments` 0 forbidden. Not run: `roundtrip`, `pcb-roundtrip`, `drc-compare`, `zones-digest`.

## Round 3, restart of 2026-12-07: the Rune kept surfaces are released at rest

Replaces the verdict of "Item 2" above ("The 53 MB stay"): they stay while the window draws and go after 10 s without a frame. `Renderer::give_back` (`vendor/rune/src/render/layers.rs`, the call a window at rest already makes) now also drops the kept opaque regions (`Occlusion::release`) and the kept instances (`Replay::release`). The next frame draws every region and keeps it again. A headless script reaches the same call with the mark `rune:rest` (`tooling/headless.rs`); the headless harness never rests by itself.

Mac (Apple GPU, drawing with wgpu), jetson, perf, `--scene board-page-fit --size 1440x900 --scale 2`, `tools/mem/rest_surfaces.py`:

| | Before | After a rest |
| --- | ---: | ---: |
| Bytes of kept regions and instances | 63,444,688 | 0 until the next frame |

- Pixels: two runs of the same pointer script, one with the rest mark, 150 frames compared. After the rest, 2 frames (the frame of the rest and the next sampled one) differ in 4 pixels by 1 of 255 in the bottom bar, in both repetitions; the other 27 later frames are identical. A frame before the rest (0.7 s or 0.8 s, the board canvas while it uploads) differs between two runs without a rest too.
- UI thread: first frame after the rest 1.2 ms (1.5 ms without a rest); pointer moving in the second after it, max 3.4 ms (8.2 ms without).
- Not measured: the GPU time of the one frame that rebuilds. Metal has no timestamp query inside encoders. The nearest figure is the PC UHD 770 frame without kept regions, 14 to 17 ms ("Item 2"): one such frame after 10 idle seconds.
- Not run: Rune's own tests; a real window at rest (no window on a user's desktop).

## Round 3, restart: the agent session builds the DRC scene on first use

Only a scoped check (`parts`, `box`, `near`) reads the scene; a whole-board check does not. `open` and `kelvin mcp PROJECT` no longer build it, and an edit or an undo refreshes it only once a check has asked for one (`Ax::refresh_check`, `Scenes::wanted`). Test `no_scene_is_built_until_a_scoped_check_asks_and_later_edits_refresh_it`; `ax::tests` 54 passed, 2 ignored (Mac).

Mac, jetson, `kelvin mcp`, perf with `mem-probe`, `tools/mem/mcp_session.py`, one run each, live heap (bytes / 10^6):

| Step | Before | After |
| --- | ---: | ---: |
| started | 639.7 | 214.1 |
| after `open` | 827.6 | 233.1 |
| after a whole-board `check` | 1,076.3 | 424.5 |
| after `edit` | 1,084.1 | 429.6 |
| after the first scoped `check` | 1,084.1 | 846.2 |
| after `save` | 1,093.7 | 855.7 |
| 45 s idle | 1,015.2 | 777.2 |
| `edit` and scoped `check` after the idle | 1,252.5 | 1,135.7 |
| 45 s idle again | 1,173.9 | 934.5 |
| peak of the run | 1,612.0 | 1,384.3 |

Resident (`ps`) after the whole-board check 2,006 MB before, 733 MB after; at the last idle 2,010 before, 666 after.

The cost: the first scoped check of a session pays the build, 18.0 s here (load average 58) where it was 0.00 s for an agent that had waited out the background build. An agent that checks at once after `open` waited for that build before too. Later edits keep the scene current as before. This is a speed-for-memory trade of the check lane's design (`v02-ax.md`, "Built in the background"); it is one commit and can be left out of a merge.

Found on the way, not caused by this and not changed: the first `save` of a session writes `.kicad_pro`, and the scoped check after the next edit rebuilds the scene in full (17.7 s against 1.4 s; a second save, which writes only the board, does not). The idle release of the shape caches adds about 2 s to the first scoped check after 30 s idle (3.3 to 3.9 s against 1.2 to 2.0 s, three rounds).

### The orchestrator's three numbers for the deferred build (`2fba98246`): it fails them

One `open` and one scoped `check` (`parts: [C276]`) at once, `tools/mem/open_check.py`.

| | Before | After |
| --- | ---: | ---: |
| (1) heap just after the first scoped check (Mac, `mem-probe`, one run) | 664.3 MB | 695.5 MB |
| (1) heap at rest, 45 s later | 585.8 MB | 617.0 MB |
| (2) peak heap through that check | 851.2 MB | 898.8 MB |
| (3) open + first check, PC, perf, best of 5 (`open_check_pc.sh`) | 1.05 s (0.29 + 0.76) | 1.12 s (0.26 + 0.86) |
| (3) median of the same runs | 1.09 s | 1.16 s |

The change was after in every one of the five pairs. Its only gain is for a session that never runs a scoped check. Recommendation: drop it.

### The DRC scene by structure (Mac, jetson, at rest after one scoped check)

Heap sites of a sampled census, scaled to the exact live heap (617.0 MB; the model before the check is 215 MB, so the scene is about 402 MB). The sampled estimate was 409 MB against 617 MB, so each row is approximate.

| Structure | MB |
| --- | ---: |
| silk text shapes (`SilkHits::texts` keeps them after `RunCaches::clear`) | 145 |
| DRC R-trees and their entry lists (the silk layer trees kept for reuse) | 117 |
| connectivity and ratsnest | 100 |
| uuid item map (`board_items`) | 18 |
| triangulations | 10 |
| other | 23 |

Reverted on the orchestrator's word ("revert `2fba98246`, agreed"): the code of that commit is gone from the branch; the numbers above stay.
