# Lane pf-open: open to first frame (campaign of 2026-12-06)

Branch `t3/pf-open-frame-speed`, lane link `~/Honey/kelvin-wt/pf-open`. Build dir on the PC `C:/kelvin-build/target-v02-pf-open`, scratch `D:/kelvin/build/tmp-pf-open` (scripts in `~/kelvin-build/tmp-pf-open`: `env.sh`, `snap.sh`, `cmp.py`, `ot.sh`, `run.ps1`).

## Tools added (commits `ed1cebbf3`, `61f93325d`)

- `kelvin_engine::trace::mark(label)`: prints `trace <ms> <thread> <label>` to stderr when `KELVIN_OPEN_TRACE` is set; marks in `Engine::open_early`, `load_board`, the connectivity build, the ratsnest thread, `shell/open.rs` (scene thread, join, connect, hit index, upload, renderer thread), first frame.
- Scene `board-dark` (Board view, `Appearance::Cold`) for the pixel baselines (`snap.sh <tag>` writes jetson, video, pic_programmer in `board` and `board-dark`; `cmp.py` counts differing pixels).

## Facts established before any change

- The earlier lanes already did the structural parse work: `pcb/board_pieces.rs` parses a board in pieces on rayon and joins in file order (test `piece_parse_equals_serial_parse`), the board scene starts at the parse through the `Early` hook, `Sheets::new` runs beside it, the hit index is built beside the upload.
- Base binaries (v02 head `5f4439333`, no marks): `D:/kelvin/build/tmp-pf-open/base/{kelvin-app,open_times}.exe`.
- `open_times` on jetson with another build running beside it (indicative): `stages` parse 235 to 274 ms, zone triangulation 243 to 270, items 52, search 34 to 40, propagate 5 to 18, ratsnest 34 to 44, schematic 97 to 118, project 3 to 5, libraries 3 to 10. `open` 544 to 623 ms (connectivity ready +40 to 50), drop 95 to 131 ms. `conn` (connectivity with triangulation before the ratsnest) 298 to 335 ms for 30,281 items. So the bare engine open is about 0.55 s, not the 3.8 s of the scoreboard of 2026-11-29 (that scoreboard is stale).
- The app, `kelvin-app <pro> --size 1440x900 --scale 1 --snap x.png --first-pixels` (the bench-app method), loaded PC (about 14 rustc running): engine 552 to 1,230 ms, first sheet scene 38 to 89 ms, board scene 68 to 101 ms; "first frame" 6.6 to 8.7 s after the process start, first full frame 7.0 to 10.1 s, board upload 123 to 377 ms, pick geometry 2.4 to 4.7 s. The 7 s are not explained by those phases: the trace build (second build, running when the PC became unreachable) shows where they go.

## Leads, verdicts so far

| Lead | Verdict | Evidence |
| --- | --- | --- |
| parallel parse | already done (pieces) | `board_pieces.rs`, speed-parse.md |
| `parse_pieces` clones seed board and maps per piece | small (read: 128 pieces x about 6k allocations, spread on all cores) | not measured |
| `Inputs::from_connectivity` walks 32 layers per pad and via | read: inserts `(uuid, layer)` for every layer the item is not on; readers (`via_flash_layer`, `pad_flash_layer` in `paint/geometry.rs`) test `is_on_layer` before the set, and only PTH pads and vias with a mode other than KeepAll/StartEndOnly read it. About 1M dead entries on jetson (to be counted) and `connect` repaints every item that has an entry | to measure |
| open waits on the ratsnest thread (`engine.design().connectivity()` in `open_on`) | read: yes, blocks | to measure |
| two renderers one after the other on the GPU thread | read: yes (`open_on`), marks added | to measure |
| zone fills re-triangulated with earcut in the encoder | read: yes (`paint/zone.rs` emits `Shape::Polygon`, `encode.rs::polygon` runs earcut) | to measure |

## Measurements (PC loaded to 93 % CPU by other lanes: wall times are indicative, counts are not)

`pcb_bench <jetson pcb> --builds 3 --connect --digest` (baseline binary, v02 head):

| Part | Value |
| --- | --- |
| parse (one thread of the bench, pieces on rayon) | 160 to 200 ms |
| connectivity (bench, with zone triangulation) | 296 to 418 ms |
| scene build, 3 builds | 361 / 400 / 445 ms; 109 layers, 3,440,838 primitives |
| of one build (marks) | items listed 0, painted 210 ms, committed +138 ms, restyled +9 ms |
| hit index | 188 to 194 ms |
| repaint of the marked vias and pads (`update_items`) | 466 items, 20 to 32 ms |

`Inputs::from_connectivity` after the change: 2.0 ms and 12,771 marks (`pcb_bench`). Digest of the scene with `--connect` equal to the baseline digest (`cmp` of the files, 109 layer hashes). The old loop called `flash_layer` for every pad and via on all 32 copper layers; its time was not measured before the change (computed: every pad and via times 32 layers instead of only the items that read the marks).

App open of jetson (`kelvin-app <pro> --snap --first-pixels`, base binary): process start to `open_on` start 3.5 to 3.9 s (Rune and GPU start under that load), engine open 0.55 to 1.2 s, board scene 68 to 101 ms after the engine, first frame 6.6 to 8.7 s after the process start; total process CPU of one run 39.8 s (of it the pick fill, which runs after the first frame and is lane pf-mem's).

## Changes

| Commit | Change | Evidence |
| --- | --- | --- |
| `ed1cebbf3`, `61f93325d` | trace marks and `board-dark` scene | baseline PNGs |
| next | `Inputs::from_connectivity`: marks only for items that read them (`flash_reads_connectivity`); pin test `the_unconnected_marks_are_the_old_marks_of_the_items_that_read_them` | scene digest equal; 2.0 ms |
| next | renderers of the open thread made in parallel | trace marks `gpu thread:` |

## Open timeline on the C: drive (the earlier 3.5 to 3.9 s before `open_on` were disk waits)

The runs above on `D:` (hard disk, with other lanes linking beside) showed seconds between the marks. The same binary with exe, board copy and outputs on `C:` (NVMe), `--realtime --fps 60 --frames 150` (the window path, headless), jetson, two runs, marks in ms after `main`, CPU in process CPU ms:

| Step | run 1 | run 2 |
| --- | ---: | ---: |
| `open_on` starts | 63 | 73 |
| empty shell first frame | 208 | 172 |
| GPU device and parts received (`kelvin-open-gpu`) | 255 | 223 |
| `load_board` start, read done (85 MB) | 123, 182 | 171, 269 |
| parsed | 328 | 426 |
| scene start, connectivity start | 366 | 457 |
| scene painted, commit end, restyled, built | 634, 849, 887, 939 | 698, 874, 886, 937 |
| connectivity built, engine open done | 727, 809 | 759, 804 |
| open_on: connected, then upload (wait for renderer to uploaded) | 1003, 1022 to 1177 | 965, 974 to 1108 |
| `open_on` done, first full frame | 1196, 1277 | 1119, 1181 |

CPU at the marks (run 1): 0.1 s before the parse, 1.7 s after it, 7.1 s when the engine open is done, 9.1 s after the upload. The upload of the board (`Renderer::sync`, 134 to 155 ms) costs 1.05 s of CPU: that is `renderer/upload.rs` (per layer `scan_layer`, `chunks.write`, `lean.sort`), not this lane's file. In the headless `--snap` mode the upload takes 17 ms (no real device), so only the realtime mode shows it.

So what stands before `open_on` is 63 to 73 ms (runtime, settings, Rune); the GPU device arrives at 223 to 255 ms, beside the parse, and is not on the critical path. The 3.5 s were I/O waits of the exe, the board copy and the shader cache on the hard disk under other lanes' builds.

## Allocator experiment (not adopted)

`mimalloc` as the global allocator of `kelvin-app` (feature build, jetson `--snap --first-pixels`, same machine, interleaved): process CPU between the start of the connectivity build and the end of its algorithm (scene beside it) 3.9 s with the system allocator, 2.8 s with mimalloc (-27 %); `open_on` done 0.93 to 1.02 s against 0.75 to 0.79 s. Peak working set 1,336 to 1,378 MB with the system allocator, 1,578 to 2,025 MB with mimalloc (`MIMALLOC_PURGE_DELAY=0` does not lower it: 1,581 to 1,596 MB). The memory target (600 MB) is worth more than 150 ms: not adopted, removed again. For lane pf-mem: allocation contention is a real cost of the parallel phases (a custom arena for the scene build or fewer small allocations would give part of it without the resident growth).

## Chunked read (not adopted)

`read_exact_at` on 8 MB chunks in parallel for the 85 MB board: read 59 to 65 ms against 72 ms serial (marks), 280 ms of CPU; no gain worth keeping, removed. `mmap` would need `unsafe` and a new direct dependency (`memmap2` is only transitive).

## Parallel scene commit (tried, reverted)

`insert_runs` (layer keys by run-length segments), the slot plan of `Scene::insert_all` (chunked prefix sums) and the look ids (segments) were made parallel with the same first-appearance order; digests equal on jetson, video, pic_programmer. Marks painted to committed on jetson, interleaved: serial 87 and 99 ms, parallel 122 and 147 ms (`insert_runs` list 28 to 35 ms against 28, slot plan 5 against 12, looks 20 against 11). `pcb_bench` build p50 on pic_programmer 10 to 11 ms against 11 to 23 ms. The three serial loops are cheap beside the cost of waking the pool on a loaded machine: no gain, reverted. The serial tail is not the lever; the time of the commit is the 3.4 M primitives written once (137 MB) and the contention with the connectivity build.

## Hit index adopted after the install (tried, reverted)

`open_on` returned a join handle and the shell adopted the index when it finished. Realtime runs (`--realtime`, jetson, 4 interleaved pairs): `open_on` done 987 to 1,007 ms (base) against 991 to 1,259 ms; first full frame 1,045 to 1,071 ms (base) against 1,180 to 1,457 ms. The index (about 190 ms of CPU on all cores) now competes with the install and the first frame; built beside the GPU upload it hides in the wait for the device. Reverted.

## Board read beside the project open (kept)

`Engine::open_early` starts `std::fs::read` of `<project>.kicad_pcb` on a thread before `Project::open`; `load_board` uses the bytes when the path equals the one the project resolves, else reads as before (errors unchanged). `--realtime`, jetson, 6 interleaved pairs (order alternates), marks `load_board: parsed` in ms after `main`: 262 308 257 445 246 231 (mean 291) against 336 270 363 414 367 249 (mean 333): the parse ends 40 ms earlier on average; first full frame 1,342 1,197 1,485 1,426 1,269 1,026 (mean 1,291) against 1,577 1,200 1,716 1,423 1,432 1,011 (mean 1,393). The PC was loaded by other lanes: the spread inside one binary is 1,000 to 1,700 ms, so only the parse mark is a clean number.

## Libraries beside the connectivity build (kept)

`LibraryManager::for_project` ran serially before the connectivity build on the open thread (23 ms in the marks: 447 to 471 against the build start at 496). It now runs on a scoped thread; the build starts at the mark of the engine prologue.

## What the timeline says (jetson, `--realtime`, C: drive, 32 threads, others running)

`open_on` start to first full frame is about 1.0 s (0.92 to 1.7 s over 12 runs, binary-independent spread); with the GPU device ready at 0.22 to 0.26 s it is not on the critical path. The critical path is: board read (60 ms), parse (150 ms), prologue (50 ms), the scene build beside the connectivity build (about 480 ms, 7.5 s of CPU on about 11 cores), the join and `connect` (50 ms), the GPU upload (130 to 155 ms, 1.05 s of CPU) and the install frame (60 to 100 ms). Total process CPU at the end of `open_on`: 9.1 s.

## Hidden shapes at the fit scale (measured, not changed)

`KELVIN_OPEN_TRACE=1 pcb_bench-e` counts the primitives that the scene paints although `lod >= view_scale(pixels_per_nm)` hides them at the fit scale (`PRIMS_ALL`, `PRIMS_HIDDEN`): jetson 39 %, video 68 %, vme-wren 75 %. They are painted, encoded (earcut for zone polygons), committed and uploaded at open and drawn by no frame until the user zooms in. The design that removes them from the first frame: a partial scene at open (`paint_into` drops prims with `lod >= scale`), then `rebuild_board(BoardChange::Whole)` after the first frame (`frame_drawn`). Not built: it needs a flag in `ViewOptions` and `same_painting` (crates/render/src/pcb/mod.rs, shared with pf-edit's rebuild path), a trigger in `shell/mod.rs`, and the pick geometry would be built twice (`carry_over` stops the fill and returns no carry for `Whole`). Estimated gain on jetson: scene build 480 ms to about 300 ms and the upload 1.05 CPU-s to about 0.65 CPU-s, so about -25 % of the open; vme-wren up to -70 %. Risk: a zoom before the rebuild ends shows a partial scene. Left for the orchestrator to decide with pf-edit.

## Upload profile (`renderer/upload.rs`, not this lane's file)

`GpuParts::uploaded` to `Renderer::sync` on jetson: 130 to 155 ms wall, 1.05 s of process CPU. Buffer writes (`chunks.write`) per layer dominate (308 to 476 ms summed over layers, serial in the layer loop); `scan_layer` and `lean.sort` follow. The temporary timers were reverted.

## Findings table

| Lead | Verdict | Gain | Commit |
| --- | --- | --- | --- |
| open is 7.9 s (scoreboard) | stale: bare engine open 0.55 s; app `open_on` start to first full frame 0.92 to 1.7 s on C:, 1.0 s typical; 3.5 s before `open_on` were hard-disk waits (D:) under other lanes' builds, 63 to 73 ms on C: | measurement | `ed1cebbf3`, `64c65480f` |
| `Inputs::from_connectivity` walks 32 layers per pad and via | confirmed | marks 12,771 (items that read them), 2.0 ms; scene digest equal | `eb932de8c`, pin test `35130e2f5` |
| renderers made one after the other | refuted as a gain (parallel creation slower); beside the parse already | reverted | `1ae901ea5` |
| board read before the project open | confirmed, small | parse ends 40 ms earlier (mean of 6 interleaved pairs) | `1ae901ea5` |
| libraries on the open thread before the connectivity build | confirmed, small | 23 ms off the critical path | `266d7f05b` |
| allocator (mimalloc) | refuted for memory (+200 to 650 MB peak) | -27 % CPU in the parallel phase | reverted |
| chunked parallel read | refuted | none | reverted |
| parallel scene commit | refuted (slower: 122 and 147 ms against 87 and 99 ms) | none | `c0d21ca2c` |
| deferred hit index | refuted (first full frame 130 to 390 ms later) | none | `a50e14f18` |
| hidden shapes painted at open | confirmed, not built (see above) | up to 25 % (jetson), 70 % (vme-wren) | open |
| `earcut` of zone polygons in the encoder | counted (trace counters), not the open's critical path | see counters | `b6a61c30a` |

## For another lane

- pf-edit or renderer owner: `renderer/upload.rs` writes buffers serially per layer (308 to 476 ms summed, 1.05 CPU-s on jetson): a per-layer parallel upload (staging buffers filled on rayon, one queue submit) would take the 130 to 155 ms upload to the 50 ms range.
- pf-mem: allocator contention in the parallel phases costs 27 % of the CPU (mimalloc A/B), at +200 to 650 MB of peak; a scene-build arena or fewer small allocations would give part of it.
- pf-drc / pf-fill: zone triangulation in the connectivity build is about 1.5 to 2.5 CPU-s on jetson, the largest piece of the engine open.
- Scoreboard: the 7.9 s and 3.8 s numbers of 2026-11-29 are stale; the open is 1.0 s on C: with the NVMe, 0.55 s for the bare engine.

## Floor

On jetson the critical path is board read 60 ms, parse 150 ms, prologue 50 ms, scene beside the connectivity build about 480 ms (7.5 CPU-s on 11 of 32 cores), join and connect 50 ms, upload 130 to 155 ms, install frame 60 to 100 ms: about 1.0 s. The 0.8 s target is reachable only with the hidden-shape cut (-0.25 s) or a parallel upload (-0.1 s); not reached by what was kept. The CLI board load (parse alone, 0.15 s on 32 threads) stays above the 0.1 s target: the piece parse is already parallel and the file read is 60 ms.

## What a reviewer should attack first

1. `Inputs::from_connectivity` (`paint/mod.rs`): `flash_reads_connectivity` must match every reader of `unconnected` in `paint/geometry.rs`; the pin test compares with the old loop on three boards only.
2. The board prefetch in `Engine::open_early`: the guess `<project>.kicad_pcb` is used only when it equals the resolved board file; a project that names another file reads again (double read, no wrong data).
3. The libraries scoped thread: its result is joined after the connectivity build; an error path must not leave the thread running.
4. `trace.rs` `process_cpu_ms`: two `unsafe` calls (`libc::getrusage`, `GetProcessTimes`). Proof obligation: the out-parameters are properly sized, owned stack values (`MaybeUninit<rusage>`, `FILETIME`) that the call writes before they are read, and the result is read only after a success return; the test `the_process_cpu_time_grows_with_work` (trace.rs) would fail on a zero or non-growing value. Only active under `KELVIN_OPEN_TRACE`.

# Round 2 (targets of 2026-12-06 14:55: a thousand times)

## What a cache could skip (jetson, `--realtime`, C:, marks of the earlier runs)

Critical path of a cold open, in ms after `open_on` start: read 60, parse 150, prologue 50, scene beside connectivity 480, join and connect 50, upload 130 to 155, install frame 60 to 100 (about 1,000 in all). What a cache of the drawn scene removes: parse, prologue (the engine open runs on in the background), scene build, connect: about 740 ms of the 1,000. What stays: the GPU device (arrives at 223 to 255 ms after `main`, beside the parse), the read of the scene entry (about 140 MB), the upload of it (130 to 155 ms, 1.05 CPU-s, `renderer/upload.rs`, not this lane's file), the install frame. So a scene-only cache moves the first frame from about 1.0 s to about 0.35 to 0.45 s (computed from the marks; measured below). The 1 ms picture needs the GPU device (223 to 255 ms after `main` on a cold process): from `open_on` it is a texture upload of one image; no file in this lane draws an image to the canvas yet.

Digest of the 85 MB board (Mac M4, one thread, `rustc -O`): SipHash 22.8 ms, a four-lane multiply-xor hash 5.1 ms (the lane hash of `scene/preview.rs`, parallel over 1 MiB blocks in `checksum`).

## Design of the entry (what is built)

- Entry: `<cache base>/kelvin/scenes/<key>.scene`. Cache base is `user_cache_base()` (the same root KiCad's cache uses, `KICAD_CACHE_HOME` or `%LOCALAPPDATA%` or `~/Library/Caches` or `$XDG_CACHE_HOME`), a Kelvin subfolder, never beside the design.
- Key: checksum of canonical project path, size and modification time of the project file and of `<project>.kicad_pcb`, Kelvin's version, pointer width, and the `Debug` text of the `ViewOptions` base (palette, theme, display options, contrast factor). Stat and not the digest of the board bytes: the entry shows a preview only (non-interactive, replaced by the real scene at install, never used for pick, save, DRC or export), the line the investigator draws (`neon2/open.md`: size, mtime and a sample may justify the unverified picture, never the model). A same-size, same-mtime edit would show the old picture for the open's duration; nothing else reads it.
- Content: the drawn part of the `Scene` (`scene/preview.rs`): flags, background, lod, layer order, per layer style, knockout, diff, palette, `GpuPrim` and `GpuTri` blocks, then the emphasis, look and look-of pools; all fixed layout little-endian blocks read straight into the typed vectors (no parse), every block folded into a checksum written at the end. 16 bytes of fit extent with their own checksum in front.
- Validation (tests in `scene/preview_tests.rs` and `shell/preview_tests.rs`): cut at every length, one changed byte at every place, another version or magic, a length that claims more than the file holds (no allocation), a scene with images (no entry), a stale key (project, board or looks changed), a failed read removes the file. Eviction: newest 6 entries kept (jetson about 140 MB each), written once after the first frame (1.5 s later, `.part<pid>` file then rename), never overwritten.
- Not built (verdicts on `neon2/open.md` below): memory mapping (`memmap2` is in `Cargo.lock`, it would need `unsafe` for `Mmap::map`; the entry is read into the typed vectors in one pass, 1 memcpy), BLAKE3 over the whole board (the key stays stat based for the picture), the model file, the picture file.

## Round 2 measurements: the preview entry (jetson, PC loaded by about 20 other build and test processes, `--realtime`, headless, C:)

Entry written by the first run after the first frame: 144,797,792 bytes (`7d520b6dac749da6.scene`, 109 layers, 3.44 M primitives). Alternating warm (entry present) and cold (entry removed) runs of one binary (`appP`), ms after `main`:

| Run | Preview shown (warm) | Preview read done | Preview uploaded | Full first frame warm | Full first frame cold |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 539 | 348 | 519 | 4,285 | 2,108 |
| 2 | 1,293 | 859 | 1,168 | 2,590 | 1,581 |
| 3 | 1,479 | 752 | 1,433 | 2,717 | 2,023 |

Reading: the first picture of a board opened before comes 1.2 to 3.9 times earlier than the full first frame of a cold open on the same loaded machine (best case 539 ms against 2,108 ms), but the full first frame of the warm run comes later (the preview upload, 1.05 CPU-s and more, and the 145 MB read compete with the real open for cores; the machine's load makes each number two to three times the quiet-machine numbers of the section above). The preview is not the 1 ms picture and not the 10 ms first frame: the floor under it is the GPU device (223 to 255 ms after `main` on a quiet machine), the read of 145 MB (about 95 ms in run 1) and the upload of the same data (130 to 155 ms of wall, 1.05 CPU-s, `renderer/upload.rs`). To reach 10 ms the upload must be of data that is already in GPU layout and mapped (the `Stager` tables precomputed, `neon2/open.md` finding 1), and the picture of the first millisecond needs a texture of the last frame (5 MB), drawn by a canvas path that does not exist yet (`Renderer` can draw `Shape::Image`; no scene of this lane holds one). Next change in the tree (`appQ`): the preview renderer is made before the two real renderers on the renderer thread (they waited on three renderer creations); timeout of 300 ms for the entry read.

## Verdicts on the investigator's design (`neon2/open.md`, `neon2/render.md`)

| Claim | Verdict | Evidence |
| --- | --- | --- |
| open F1: a content-addressed cache of model, scene and picture; BLAKE3 over the board; mapped, not parsed | changed: the scene is cached (read into the typed vectors in one pass, checksum per entry, stat key, preview only). The model file, the BLAKE3 key, `memmap2` and the picture file are not built | the line between stat key (picture only) and digest (model) is kept; the model cache needs the compact model of pf-mem to be worth its size (a mapped `Board` is not possible with the boxed structs); `Mmap::map` needs `unsafe` |
| open F1: key audit (board bytes, project, prl, wks, `pcbnew.json`, colors, version) | partly confirmed | the entry key holds project and board stat, the `Debug` text of palette, theme, display options and contrast, version; it does not hold `.kicad_prl` visibility, the drawing sheet bytes or net colors (the entry is a preview, replaced at install; a changed visibility shows the old layers for the open's duration); a verified scene entry needs those |
| open F1: digest floor 3 to 5 ms | confirmed for one thread on the Mac (a four-lane hash, 85 MB, 5.1 ms; SipHash 22.8 ms) | `h.rs` microbenchmark, M4 |
| open F3: integer number parser, SIMD structural scan | too small as stated for the number part: 3.1 M numbers at about 30 ns is 93 CPU-ms of 1,600 (6 %), about 9 ms of the 150 ms wall (computed, not measured); the structural scan is the part with a gain and is not built | needs `unsafe` vector code and a corpus-wide equality test; not started |
| open F4: hidden shapes at fit (39 to 75 %) | confirmed (my counters: jetson 39 %, video 68 %, vme-wren 75 %) | `KELVIN_OPEN_TRACE` counters of `PRIMS_HIDDEN` |
| open F4: connectivity decoupled from `open_on` | not verified, measured instead that it is not the longest branch: connectivity built at 727 to 759 ms, the scene at 937 to 939 ms; its gain would be the 1.5 to 2.5 CPU-s of zone triangulation that competes with the scene build | needs a change of `Engine::open_with`; contention gain not measured |
| open F4: one zone triangulation for `encode.rs` and `connectivity/algo.rs` | not verified | exactness needs `drc-compare` on the corpus |
| render F2: streamed open in batches of 4,096 items, no CPU copy | not verified, changed for my path: the CPU scene is read by the hit index, the edit path (`carry`, `holds_encoded`) and `Scene::clone` (pf-edit); the preview entry is already block-per-layer and can be streamed into the upload layer by layer | peak working set of the open measured 1,336 to 1,378 MB (system allocator) |
| render F4: about 1.05 M netname and pad-number segments hidden at fit, not built at open | plausible, same order as my count (1.34 M of 3.44 M primitives hidden at fit on jetson, of which netnames are the largest class); not built | `paint/track.rs`, `paint/pad.rs` emit them with the lod of the label; a deferred emission needs the Tier 2 pass of open F4 |
| render F2: the schematic of an unopened tab loads on first use | not verified | `Sheets::new` runs beside the parse (97 to 118 ms in `open_times`), not on the critical path; its cost is CPU contention |

## For another lane (round 2)

- `renderer/upload.rs`, `renderer/staged.rs` (p014 and pf-edit): the upload of a 145 MB scene is 130 to 155 ms of wall and 1.05 CPU-s on a quiet machine, serial per layer (`chunks.write` 308 to 476 ms summed). Per-layer parallel `scan_layer`, `lean.sort` and `chunks.write` is the largest single saving left on every open, warm or cold (`neon2/open.md` estimates 40 to 50 ms).
- `Renderer`: a path that draws one image of the canvas size (5 MB, 1 ms upload) would give the first-millisecond picture of the design; the entry would store the last frame next to the scene.
- pf-mem: the preview doubles the scene in memory and on the GPU until the install (145 MB each); a mapped read would remove the copy.

## Round 2: preview renderer first (`appQ`), same alternating method, loaded PC

| Run | Preview shown | Full first frame warm | Full first frame cold (same pair) |
| --- | ---: | ---: | ---: |
| 1 | 3,314 (the process was late: first frame at 2,150) | 4,475 | 1,614 |
| 2 | 1,273 | 2,613 | 1,221 |
| 3 | 551 (parts 254, entry read 283, uploaded 533) | 2,251 | 3,290 (late start: first frame at 1,066) |

On the one pair that started at the normal speed (run 3 warm, cold 1 and 2): the first picture of a board opened before is at 551 ms against 1,221 to 1,611 ms for the full first frame of a cold open (2.2 to 2.9 times earlier). The cost: the full first frame of the warm run is 1.0 s later than the cold one on this loaded machine (2,251 to 2,613 against 1,221 to 1,611): the preview upload (about 3.5 CPU-s on this machine) and the 145 MB read share the cores with the real open. A user sees the board 0.7 to 1.0 s earlier and can use it 1.0 s later. Not decided in the lane: the switch is `entry_path` returning `None` (no entry, no preview). What would remove the cost: fewer bytes in the entry (the shapes hidden at fit are 39 % of them on jetson), an upload that does not cost 1 CPU-s per 145 MB (the renderer's `upload.rs`), and a quiet machine to measure on (the PC ran about 20 other processes during every number here).

## Gates (HEAD of round 2)

- Pixels: `snap.sh after2` (board and board-dark; jetson, video, pic_programmer) against the baseline PNGs: 0 differing pixels of 5,184,000 in all 6.
- `cargo xtask comments`: 0 forbidden in 0 files.
- `kelvin-render --lib -- inputs_tests scene::preview`: 8 passed. `kelvin-engine --lib -- trace piece_parse`: 8 passed. `kelvin-app --bin kelvin-app -- shell::preview` (Mac): 6 passed.
- `cargo xtask roundtrip`: not run; the parser is not changed in either round (the board read is prefetched and handed to the same `load_board`; the piece parse equals the serial parse by the test above).

# Round 3 (orchestrator's verdict: the entry is the scene, not a picture of it)

## Key audit: what the drawn scene is a function of (read from the code)

| Input | Where it enters | In the key |
| --- | --- | --- |
| board bytes | `core/mod.rs load_board`, painted by `BoardScene::build` | yes, BLAKE3 over all of them (`update_rayon`) |
| `ViewOptions` base: palette, theme, display options (`pcbnew.json`), contrast factor (`kicad_common.json`), colors | `shell/open.rs` `base`, `State::look` | yes, the `Debug` text of `base` |
| layer visibility, active layer | derived from the board's layers and `.kicad_prl` | yes through the board bytes and the `.kicad_prl` bytes |
| `.kicad_pro` (net colors, text variables, drawing sheet path, board design settings) | `Project::open`, `board_view` | yes (every `.kicad_pro`, `.kicad_prl` and `.kicad_wks` file of the project folder, name and bytes, sorted) |
| drawing sheet bytes | `board_page_sheet` reads `project.board_drawing_sheet_file` | only when the sheet lies in the project folder; a sheet outside it is a gap (closing it needs the key after `Project::open`) |
| embedded fonts | inside the board bytes | yes |
| system font files for a named font | `paint/text.rs` (investigator's line 499) | gap: not hashed; the stroke font is part of the build id |
| Kelvin's version and build | `CARGO_PKG_VERSION`, the length and modification time of the running executable (a changed painter changes the executable) | yes |
| entry format, pointer width | `KEY_TAG`, `size_of::<usize>()`, the file's magic and version | yes |
| libraries (`fp-lib-table`, `.kicad_mod`) | not read by the scene (placed footprints are inside the board bytes) | no, by reading `LibraryManager::for_project` (tables only) |
| window size, scale | the entry holds the scene, not pixels | no |

Tests (`shell/preview_tests.rs`): one byte of each of the board, `.kicad_pro`, `.kicad_prl`, `.kicad_wks`, a second `.kicad_wks`, the looks text each give another path; a file the scene does not read (`notes.txt`) and a changed modification time give the same path; a board that cannot be read has no path.

## Parallel upload of the open (done, `3fabb216d`)

`GpuParts::uploaded` stages the layers with `Stager::stage_whole` (the path of the edit) and `Stager::stage_from` now maps the layers on rayon (`par_iter`), so `scan_layer`, `lean.sort`, the chunk table and the buffer writes of 109 layers no longer run one after the other. `upload.rs`'s serial `upload` stays for scenes that keep images and for what the staged path refuses. Test `headless::tests::layers_staged_in_parallel_draw_the_same_pixels_as_layers_uploaded_one_after_the_other` (Metal on the Mac): 6 layers, a palette, tints, 900 shapes, 400x300 pixels, equal bytes. For pf-mem: nothing about the CPU copy of the scene was changed (`Scene::layers[].prims.items` is still held); the staged path reads it as before.

## For pf-edit (hidden shapes at open)

Counters: `PRIMS_ALL` and `PRIMS_HIDDEN` in `crates/render/src/encode.rs` (counted in `paint_into` when `KELVIN_OPEN_TRACE` is set; the `painted` mark of `BoardScene::build` prints them): primitives painted although `lod >= view_scale(pixels_per_nm)` hides them at the fit scale: jetson 39 %, video 68 %, vme-wren 75 %. Run: `KELVIN_OPEN_TRACE=1 pcb_bench <board.kicad_pcb> --builds 1` (example `crates/render/examples/pcb_bench.rs`). The cut must keep `rebuild.rs` `same_painting` stable (a flag in `ViewOptions` is part of it) and must not double the pick geometry (`carry_over` stops the fill and returns no carry for `BoardChange::Whole`).

## Round 3 measurements: serial upload (`appQ`) against parallel staged upload (`appR`), jetson, cold (no entry), `--realtime`, C:, PC loaded, alternating

"Upload" is the time from the mark `open_on: waiting for renderer` to `open_on: uploaded` (the renderer thread's wait plus `Renderer::sync`), process CPU over the same interval in brackets.

| Pair | serial | parallel |
| --- | ---: | ---: |
| 1 | 240 ms [1.1 CPU-s] | 1,207 ms (the GPU device arrived 1.5 s after `main`: wait, not upload) |
| 2 | 126 [0.8] | 80 [0.5] |
| 3 | 119 [0.8] | 98 [0.6] |
| 4 | 152 [1.1] | 74 [0.9] |

Over pairs 2 to 4: mean 132 ms serial against 84 ms parallel (-36 %, 48 ms). The first full frame does not show it above the noise of the loaded machine (serial 1,806 / 1,502 / 1,029 / 1,386 ms, parallel 2,696 / 1,421 / 1,764 / 1,382: the spread comes from the connect phase and the device arrival, which differ by 0.4 to 0.9 s between runs of one binary). Kept: 48 ms of the interval, pixel-identical by test; the wall of a layer is still serial inside (the largest layers dominate), so further gain needs the chunk and lean tables precomputed (the entry holding them) or the per-layer scan split.

Floors measured on their own in these runs (loaded machine): the GPU device arrives 209 to 509 ms after `main` (`gpu thread: parts received`, process start to window device; the app could start the device creation before the window opens only if Rune exposes it earlier: not tested), the open thread starts at 54 to 187 ms after `main`; the entry read of 145 MB took about 95 ms (round 2, run 1); the upload alone is 74 to 98 ms now.

## What round 3 did not do, and why

- Item 1 (the entry installed as the real scene, no scene build) is not built. The real scene is `BoardScene` + `Pcb` + `Scene`: item-to-slot tables (`items`, `owners`, `built`, `Tables`, `Handle` lists), the hit index inputs, `look_ids`, free slot lists. Lane pf-edit changes those structures in place right now (its commits `446ad053d`..`ff2a58b94` touch `carry`, `rebuild`, `Pcb::connect`), and the equality proof the verdict asks for (an edit after a cached open leaves the same scene as after a cold open) needs a serializer of all of them and the edit tests of that lane on top. Starting it on a moving target would produce a second copy that diverges. What exists for it: the key (BLAKE3, audited, tested), the block format with its refusal tests, and the parallel upload. The next step is the serializer of the tables, written after pf-edit's structures settle.
- Item 3 (mapped, not read): not built; needs `memmap2` and one `unsafe` call (`Mmap::map`) with its proof obligation, and the scene's `Pool` holds `Arc<Vec<T>>`, so a mapped entry needs a pool over a borrowed slice first (`scene/pool.rs`, pf-edit's file area).
- Item 6 (the 1 ms picture): not built (the order of the verdict puts it after 1 to 4).
- Item 7: the entry path that returns `None`, the writer's 1.5 s sleep and `show_preview` are still the only consumers of the round 2 preview, which stays until the verdict on it. Moving the write to install-idle and close is left with it.

## Round 4, A3: design note of the cache core `crates/engine/src/cache/` (before any code)

Status 2026-12-06 23:50: design only; no cache code is written. Sources read: `neon2/host.md` Finding 2 (unverified; its claims are marked), `crates/engine/src/pcb/connectivity/algo.rs` (`zone_fill_entry`, `cache_zone_triangulations`, `zone_layer_items`), `geom/shape_poly_set/triangulate.rs` (`cache_triangulation_with`), `project/pcm.rs` (`user_cache_base`), my scene entry code (`render/scene/preview.rs`, `app/shell/preview.rs`).

### What is stored

1. `.ktri`: the triangulation of each filled zone layer. The input is exact: the fill outlines `(points, closed)` of `(zone, layer)` and the call `cache_triangulation_with(true, false)`. The value is `ShapePolySet::triangulated_polys` (`Vec<TriangulatedPolygon>`: `source_outline: i32`, `triangles: Vec<Tri{a,b,c: i32}>`, `vertices: Vec<V2>`), nothing else. The loader rebuilds the fill poly set from the outlines (needed anyway), installs the triangulation and sets its validity hash with `checksum()` (a crate-private `install_triangulation`; the failed-hash case is never stored: only a successful triangulation is written). Jetson: 523,351 fill vertices, about 525,000 triangles, 13 MB (computed by host.md; I count again when the writer exists). Saves the 243 to 270 ms wall (1.5 to 2.5 CPU-s) of the open (my round-3 measurement), minus the load.
2. `.kconn`: not in the first cut. Reason: `ConnectivityData` holds `Vec<CnItem>` with `ItemGeometry::Pad(Box<PadShapes>)`, an `RTree` and `Arc<ZoneLayer>` objects that pf-edit edits in place; a read-only mapped form does not fit them, and a state that is rebuilt in 2 to 4 ms from a flat form (host.md, computed, not measured) is not worth a second format before `.ktri` is proven. What `.kconn` can carry first is the part that the exports read without the item graph: `pad_flash_mask`, `net_changes`, clusters, ratsnest edges (host.md: 4.8 MB, computed). I build it second, behind a measurement of what `pf-exports` and `pf-open` read after `connect_for` on the jetson board, and only if it removes at least 50 ms.
3. The scene entry `KLVNSCN2`/`KELVNSCN` is a third kind of the same core (block format, checksum, key, directory, bound). It stays on the lane branch; it moves onto the core when step 4 starts.

### Key (one function in the core, `cache::Key`)

BLAKE3-256 over, in this order: kind tag and its `FORMAT` number, the engine build id (executable length and modification time, the rule of my scene key: a changed algorithm cannot meet an old file), pointer width, then the kind's inputs, each with its length. Inputs per kind:

- `.ktri`: per `(zone index, layer id)` in job order the `closed` flags and every `V2` of the fill outlines, little endian, with the ring lengths. This is the exact input of a pure function. It does not need the board bytes: a track, a footprint or a silkscreen edit leaves it equal, and a re-save of a board by KiCad (new bytes, same fills) hits. First version: one entry per board holding all zone layers (one key over all fills); an edit of one fill misses the whole entry. If measurement shows that partial reuse matters (a refill of one zone), the entry splits per fill, with an index; not before.
- `.kconn`: the key of the connectivity input, to be fixed when it is built (the copper items and net table; the first version may take the BLAKE3 of the board bytes plus the project side files, as my scene key does, which is conservative and misses on every edit).
- scene: the key of `app/shell/preview.rs` (board bytes, side files, sheet, fonts, looks, version) unchanged.

Cost: BLAKE3 with rayon of 4 MB of fill vertices is 1 to 2 ms (computed from the 10 ms I measure for the 85 MB board bytes with `update_rayon`).

### Dependencies (each justified)

- `blake3` (CC0-1.0 or Apache-2.0 or Apache-2.0 with LLVM exception: Apache-2.0 is GPL-3-compatible; already in `Cargo.lock` at 1.8.7 and already in `crates/app/Cargo.toml` on my branch with the `rayon` feature). Why: the key must be collision-resistant over 85 MB and fast; std has `DefaultHasher` (SipHash 1-3, 64 bits, about 1.5 GB/s on one core: 57 ms for the board, no parallel mode). The engine crate gets the same dependency; no new package enters the lock file.
- `memmap2`: not for `.ktri`/`.kconn`. A 13 MB file is read with `std::fs::read` in about 3 ms (page-cache copy); mapping saves that copy and costs an `unsafe` call plus the SIGBUS hazard of a file truncated by another process while mapped. So the cache core has no `unsafe` for the small kinds. `memmap2` is only for the scene entry (144 MB there: read 30 to 50 ms, measured on the PC), with the one `unsafe` call and the proof obligation of the round-4 item 3, in `render`, not in the engine core. (`memmap2` is in `Cargo.lock` already.)
- `bytemuck`/`zerocopy`: not added. `Tri` and `V2` decode with `chunks_exact(4).map(i32::from_le_bytes)` in safe Rust (about 1 ms per 10 MB, autovectorised); a `Vec<u8>` has no alignment guarantee, which is what `bytemuck::cast_slice` needs, so the decode copies, which the structures need anyway (`Vec<Tri>` owned by the board).

### File format and validation (safe Rust; hostile or damaged file = `Err`, never a panic, the engine rebuilds)

- Header of 64 bytes: magic `KLVNCCH1`, kind (u32), `FORMAT` (u32), the 32-byte key (the file name holds it too; the header repeats it), payload length (u64), element counts per section (u32 each, at most 8 sections). Then the sections, then the block checksum (the lane-hash of `scene/preview.rs`, moved into the core, over 1 MiB blocks in parallel: it detects damage, it is not a signature; the key is the identity).
- Reading: file length against header (a claimed length larger than the file is refused before any allocation: no `Vec::with_capacity(claimed)`; capacity comes from the file length divided by the element size), checksum, then the referential checks: every `Tri` index `< vertices.len()`, every `source_outline < outline count`, counts that overflow `checked_mul`, finite values. The 50,000-case damage lab of `scene/preview_tests.rs` (cut at every length, byte flip at every place, claims, checksum re-signed over bad content) is ported to each kind as a test (`cache/tests.rs`), plus a test with `KELVIN_NO_CACHE`.
- Exactness: a hit must produce the same board state as a miss. Gate: for the 26 corpus boards with zones, the digest of `triangulated_polys` (Debug text hash) of a warm load equals the cold one, and `cargo xtask oracle` over gerber/svg/pdf/odb outputs is byte equal cold against warm (host.md's falsifying experiment). Run on the whole corpus before the row is called done.

### Storage, bound and cleanup

- Place: `user_cache_base()/kelvin/state/v1/<kind>/<first two hex of key>/<key hex>.<ext>` (`ext` = `ktri`, `kconn`, `kscene`). `user_cache_base()` (`project/pcm.rs`) already honours `KICAD_CACHE_HOME`, then `LOCALAPPDATA`, `~/Library/Caches`, `XDG_CACHE_HOME`. `KELVIN_CACHE_DIR` overrides the base, `KELVIN_NO_CACHE=1` switches the cache off (read and write), and so does `KELVIN_OFFLINE`-style test runs set `KELVIN_NO_CACHE` where a gate compares cold output. Never next to the board, never in the project.
- Writes: a temporary file in the same folder, `sync_data` is not called (a lost file is a miss), then `rename`: a reader never sees a half file; on Windows a rename onto an open file fails, then the writer drops its temporary file (the entry exists). The write runs on a low-priority thread after the first frame and never on the open path.
- Bound: total size of the state folder at most `KELVIN_CACHE_MAX_MB` (default 1024; the jetson set is about 13 MB `.ktri` + 144 MB scene, so about six boards). After each write the writer lists the folder (one `read_dir` walk of at most a few hundred files) and removes the oldest by modification time until the total is under 80 % of the bound; a hit sets the file's modified time to now (`File::set_modified`, std) so that the order is least recently used. Stray `tmp-*` files older than ten minutes go in the same sweep. The sweep also deletes the folders of old formats: `<base>/kelvin/scenes` (the round-2 preview folder: this is where the 144 MB entry of the PC lives; only my lane branch ever wrote it, `v02` has no `scenes` folder) and every `v<N>` folder under `state` with `N` below the present one.
- The disk floor of this machine (AGENTS.md: 20 GB on drive C, now 10 GB) is a rule for builds, not for the product; the product bound above is its own. Lanes set `KELVIN_CACHE_DIR` to their scratch folder in every gate run, so that no run fills drive C.

### Other versions

`FORMAT` and the build id are in the key and the header, so an old binary never opens a newer file as its own (different key, different name) and a new binary misses on an old file and sweeps it (older `v<N>` folders, files with another `FORMAT` in the header when found). Two binaries on one machine (two worktrees) therefore do not share entries by design; the cost is one cold run per binary. A released build has one binary, so it shares across runs.

### What I need decided

1. First cut `.ktri` only, key over the exact fill vertices, one entry per board (my plan), or per-fill entries from the start. I recommend one entry now.
2. `.kconn` only after the measurement named above (50 ms threshold), as a read-only flat form for the exports; no `ConnectivityData` replacement while pf-edit changes it.
3. The core contains no `unsafe` and adds no package. Say so if you want `memmap2` in the engine as well.

### Order of the work

(1) `cache/` core: `Key`, header, safe reader with refusal tests, writer, folder, bound and sweep, `KELVIN_NO_CACHE`. (2) `.ktri` read/write wired at `cache_zone_triangulations` with `install_triangulation`; exactness gate; jetson open before and after on the PC (cold, warm). (3) the scene entry moves onto the core (my lane branch only). (4) `.kconn` if the measurement allows.

## Round 4: verdicts on `neon2/scene.md` Finding 3 (the `.kscene` v2 cache), point by point against my entry and key

Compared with `render/scene/preview.rs` (`KELVNSCN` v1, lane branch only) and `app/shell/preview.rs`. Every claim is the investigator's, unverified except where I say "measured".

| Point of Finding 3 | Verdict | Reason |
| --- | --- | --- |
| One mapped file, `memmap2` `Mmap::map` the only `unsafe` | confirmed in shape, decided later | My entry is read with `fs::read` (95 ms for 144.8 MB, measured round 3). Mapping removes that read; it needs `Pool<GpuPrim>` over a borrowed slice (`scene/pool.rs`, pf-edit's file) and the per-malformed-class tests. Decision at scene step 4 with the measurement against `fs::read` (orchestrator). |
| Per-section BLAKE3 and a header hash | changed: adopted | My file has one whole-file lane hash over 1 MiB blocks. Section hashes allow reading Fit-tier pages before the Detail tier is checked. The cache core (A3) now uses BLAKE3 for the envelope as the orchestrator ordered; sections stay inside one payload hash until the Fit/Detail split exists. |
| `geom_key` / `sheet_key` / `ratsnest_key` split with partial validity | confirmed as the right shape, not built | My key is one hash: board bytes, whole side files, sheet, fonts, looks. A palette or theme change changes `looks` and misses (today `Debug` of `ViewOptions`), so the claim "theme change = 0 miss" is true for the design, false for my entry. It needs a restyle path on the cached tables: `BoardScene::restyle()` (`pcb/mod.rs:685`), `set_visibility` (`:705`) and `restyle_for_active_layer` (`:729`) exist; I did not verify that a scene installed from the entry survives them (the point of step 4). |
| `.kicad_pro` canonical subset instead of whole file | confirmed as less conservative; mine is safe, theirs misses less | I hash `.kicad_pro`, `.kicad_prl`, `.kicad_wks`, `.kicad_dru` whole (name and bytes, sorted). A `.kicad_prl` rewrite (KiCad writes it on every close: layer visibility, window state) therefore misses although it does not change geometry. The canonical subset cuts that miss; it needs a parser of exactly the keys `BoardScene::build` reads (a key-audit gate: a test that flips each key of the subset). |
| `.kicad_dru` only when `track_clearance == ShowWithViaAlways` | confirmed, not adopted | `paint/track.rs` reads clearances only in that mode. I hash `.kicad_dru` always (added in round 4); conservative. Narrowing is a risk with no measured gain on default settings. |
| Fonts: system font files for `(face "...")` when not embedded | confirmed | Same input as my `font_names`/`font_files`: four bold/italic combinations through `fontconfig::find_font`; the test of fonts is in `shell/preview_tests.rs` (passes on the Mac). Neon adds `(path, face_idx, len, mtime)`; mine hashes the file bytes (stronger, costs the font read). |
| Sheet outside the project folder | mine closes a gap theirs lists as `NO` (`sheet_key`) | Mine resolves the sheet through `Project::open(..).board_drawing_sheet_file` and hashes its bytes wherever it lies. Test passes on the Mac. |
| Layer visibility, palette, active layer, window size are not in `geom_key` | refuted for my entry, not for the design | Mine includes `looks` and the visibility inputs; see the split above. |
| `unsafe` only at `Mmap::map`; safe validation with `try_cast_slice` | confirmed for the validator, changed for the casts | My validator is safe Rust without `bytemuck`: after the checksum, every `shape < look_of.len()` (rayon), finite floats, counts via `checked_mul`; errors `PreviewError::Shape`. `bytemuck` is not needed until the pools are mapped. |
| Fuzz lab: 50,096 cases, 0 panics | ported (tests pass on the Mac: render 11, app 8) | `scene/preview_tests.rs`: cut at every length, byte flip at every place, oversize length claim, version and magic, images refused, re-signed content with a bad shape / look / non-finite value, and `fifty_thousand_random_damages_are_refused_without_a_panic` (xorshift; four damage kinds: byte, truncate, overwrite-with-max, append). The lab's "misaligned offsets" kind has no counterpart (my blocks have no offset table). |
| Write-behind from `FirstFrameSettled` / `Save` / `Close` instead of the 1.5 s sleep | confirmed, same fault in mine | `shell/preview.rs` still sleeps `WRITE_AFTER` (1.5 s) on the writer thread. The `.ktri` writer of A3 already runs at the first full frame (`shell/mod.rs`) and the scene entry moves to that trigger when it moves onto the cache core. |
| LRU 2 GiB | changed | Mine keeps the newest 6 files (`KEPT`). The A3 core bounds by bytes (1 GiB constant, oldest by modified time down to 80 %, a hit refreshes the time). |
| Warm reopen 11 to 15 ms (computed) | not verified | Needs step 4; lab numbers (Apple M4 Pro, warm cache) say 3 to 6 ms for the map plus page faults. Windows: cold page cache, `PrefetchVirtualMemory` is untested. |
| `mapped_at_creation` upload vs `queue.write_buffer` | not measured yet | Next item on the order list; needs both GPUs (RTX 4070 Ti, UHD 770) on the PC. |

## Round 4: verdicts on `neon2/host.md` Finding 3 (cold parse) and Finding 2 (state files), point by point

| Claim | Verdict | Evidence |
| --- | --- | --- |
| Eager newline pass costs 33 to 51 ms (Mac lab) and is wasted on valid files | confirmed as a cost, done | Removed: `Lexer` carries an uncounted range `(open, start)` and counts newlines only in `line()`, which `error()` calls. Test of the error line and offset (nine places, five breakages, two piece sizes, six corpus boards) passes on the old code and on the new (Mac, 55 s and 188 s). The orchestrator's brief says "line numbers lazily"; host.md's own sketch (`line` from the start of the file) would count 85 MB on every error of a valid piece, mine counts only the gap. |
| `find_line` 26 ms on one thread, 4.9 ms with parallel SWAR | done, number not yet measured on the PC | `find_newline` (word at a time) and one probe per piece in parallel (`map_pieces`), the sequential skip rule kept. |
| Giant zone (8.77 MB, 10.3 %) is an Amdahl wall at 20 ms of lex | open | My parse is 914 ms on one thread, so the zone piece alone is about 94 ms of work on the PC; the thread scaling before A2 was 539 / 289 / 195 / 191 / 135 ms at 2/4/8/16/32 threads (PC loaded, best of 4). 135 ms at 32 threads is above the zone's 94 ms, so the zone is not the wall yet; it becomes the wall when the rest falls below 94 ms. Splitting at `(filled_polygon` is only worth it after A2 shows the new number. |
| `parse_nm_fast`: 53 ms to 10 ms, 0 of 3,099,041 mismatches, 6 fall back | done, equality proven | `parse_nm_fast` (`lexer.rs`): `-?d{1,4}(.d{1,6})?`, `|int| <= 2146`, else `from_chars` + `ki_round`. Test `the_fast_number_parser_equals_the_double_parser_on_every_corpus_number_and_on_edge_cases`: every numeric-looking token of every corpus board plus 34 edge tokens plus 2,000,000 random decimals: 0 differences, and the fast path takes at least 70 % of the tokens. |
| 56 clones of `seed: Board` and the four maps are 15 to 30 ms | not done, not shown | A clone of the seed per piece is 56 clones only with `threads*4` pieces on a 14-thread Mac; my PC count is `min(rest/PIECE_BYTES, threads*4)`. A borrowed seed needs `Parser.board: Option<Board>` to become a base + overlay: a larger change than the measured cost supports until the allocator profile (below) shows the clones. |
| Cold parse floor with the present `Board` is 55 to 75 ms | refuted for this PC | 135 ms at 32 threads before A2, 195 ms at 8, 914 ms serial (PC loaded by 15 lanes, perf profile). The 1.39 million allocations (454 MB) are the cost that host.md assumes at 25 to 45 ms; the thread scaling flattening after 8 threads (195 to 191 ms at 16) shows the allocator or memory bandwidth, not lex. The Mac lab number is not transferable. |
| `.ktri`/`.kconn` content-addressed state files | partly confirmed | `.ktri` done (A3). `.kconn` as a read-only flat form only behind the 50 ms measurement. |
| `mmap` instead of `fs::read` for the board (10 ms Mac, up to 50 ms Windows) | not done | The board is read once on a thread beside `Project::open` since round 1 (60 ms on the PC measured round 3); `String::from_utf8_lossy` copy 74 ms (measured in the profile test: `pprof bytes ... utf8 copy 73.9 ms`) is the larger piece: a borrowed `&str` after one validation (`from_utf8`, 4 ms in the lab) would remove it; the parser takes `&str`. Next candidate. |
| Lazy connectivity in `Engine::open` | not mine | `pf-exports` owns it (`LoadedBoard::connect_for`). |

## Round 4, A2 (cold parse) and A3 (`.ktri`): what is built and what it measured

Commits on `t3/pf-open-frame-speed`: `4b1834b20` (A2), the cache core and `.ktri` (`ktri` wiring `71bf9c11a`). All numbers: jetson board (84,806,775 B), the PC loaded by every lane at once, perf profile, so only the direction and the order of size count.

### A2

Built: lazy line numbers (the `Lexer` holds an uncounted range, `line()` and `error()` count it; `parse_pieces` takes the lexer at the open parenthesis instead of an eager line), parallel word-at-a-time `find_line` (one probe per piece on rayon, the sequential skip rule unchanged), `parse_nm_fast` for board units. Not built: borrowed seed (the clone of the seed per piece is 367,000 of the 1,755,000 allocations of a piece parse, about 18 CPU-ms, 2 to 3 ms of wall on eight threads: not worth a base-plus-overlay `Board`), split of the giant zone (it is about 94 ms of the 135 ms at 32 threads; the thread scaling after A2 is 750 / 500 / 263 / 182 / 129 / 107 ms at 1/2/4/8/16/32 threads in one run, 430 / 276 / 204 / 122 / 156 / 117 ms in the other: the machine noise is larger than the zone effect).

Gates:
- error line and offset of broken boards (`a_broken_board_reports_the_line_and_offset_of_the_serial_parse_in_any_piece_size`, 6 corpus boards, 9 places, 5 breakages, piece sizes `PIECE_BYTES` and 4096): passes on the present code (before the change, 54.8 s on the Mac) and on the new code (Mac).
- `parse_nm_fast` equals the double parser (`the_fast_number_parser_equals_the_double_parser_on_every_corpus_number_and_on_edge_cases`): every numeric-looking token of the corpus, 34 edge tokens (0.29, -0.000001, 199.999999, 0.1234565, 1e-3, NaN, inf, +1, 2147, 9999, ...), 2,000,000 random decimals with 0 to 7 fractional places: 0 differences; at least 70 % of the tokens take the fast path.
- `piece_parse_equals_serial_parse` and the lexer test pass (Mac, `cargo test -p kelvin-engine --lib -- a_broken_board_reports the_fast_number piece_parse lexes`: 5 passed).
- `cargo xtask roundtrip` not yet run on the new parser (768 / 349 / 3 counts): next on the PC.

Timing (jetson, PC loaded; test `where_the_time_of_the_board_parse_goes`, the old binary built from `6a3d81621`'s four parser files and the new one built from the head, 3 + 3 alternating runs of the default pool): pieces parse old 149.5, 169.7, 185.7, 173.7, 120.6, 158.3 ms (mean 159.6, min 120.6), new 127.5, 131.8, 111.1, 112.2, 102.6, 90.7 ms (mean 112.7, min 90.7): mean -29 %, min -25 %. The serial parse (one thread, includes `parse_nm_fast`) is too noisy to say anything: old 580 to 996 ms, new 490 to 1,452 ms. Allocations unchanged (1,387,618 serial; 1.755 million with pieces).

### A3 (`crates/engine/src/cache/`, `.ktri`)

Built as in the design note and the orchestrator's changes: `Cache` (folder, key, 64-byte header, BLAKE3 trailer with `update_rayon`, temporary file by `create_new` under a random name, rename, silent failure), `Key::builder` over kind, FORMAT, build id (executable length and modified time: two builds of one commit differ, one installed binary agrees with itself across restarts, a different build is a miss, never a wrong hit), pointer width and the inputs; `sweep(bound)` (constant `BOUND_BYTES` 1 GiB, argument for tests, oldest by modified time down to 80 %, temporary files older than ten minutes, a hit refreshes the time); `ktri` (`key` over the fill vertices per (zone, layer) with a Merkle step, `encode`, `decode` with checks: counts against remaining bytes before any allocation, `checked_mul`, source outline `< ring count`, every triangle index `< vertices`, block lengths consumed exactly); `Cache::open()` is `None` under `KELVIN_NO_CACHE`, uses `KELVIN_CACHE_DIR` if set, is `None` when `offline::network_is_forbidden()` (`KELVIN_OFFLINE=1`, which `.cargo/config.toml` sets for `cargo test`, `cargo xtask` and `--scene` runs), else `user_cache_base()/kelvin/state/v1`. No `unsafe`, no `memmap2`, no `bytemuck`, one new direct dependency: `blake3` with `rayon` (already in the lock file).

Wiring: `with_stored_triangulations` in `pcb/connectivity/algo.rs` around `ConnectivityAlgo::build` (the open path) and around `cache_zone_triangulations` (DRC job, exports): a hit installs the triangulation into `board.zone_triangulations` (`ShapePolySet::install_triangulation` sets the validity hash with `checksum()`), a miss computes as before and defers the write (`ktri::defer`); the app writes after the first full frame on a thread (`shell/mod.rs`), the CLI writes once before it exits (`cli/main.rs`: a deliberate synchronous write of 20 to 70 ms on a cold run, because a CLI process that exits cannot write later; say if you want it removed).

Tests (18 in `cache::tests`, pass on the Mac): round trip; absent; cut at every length and byte flip at every place (refused, never a panic); damaged entry removed; a valid file under another key's name refused (`key of another input`); equal triangles after decode; key moves with every vertex, zone, layer, ring boundary and kind; a fill that was never triangulated comes back as not stored; 50,000 random damages of a payload (refused or decoded to valid indices, 0 panics); a checksummed payload with a triangle outside its vertices or a source outside the fill refused; a claimed count of `u32::MAX` allocates nothing; 8 threads x 20 writes of one key leave one good entry and no temporary file; a write onto an entry that another handle holds open fails quietly and leaves no temporary file; the sweep (oldest first, down to four fifths, old temporary files only); and the corpus test: on every corpus board with triangulated zones (at least 10), a warm open (no new computation: the pending-write count is 0) installs triangulations equal to the cold ones (digest of the `Debug` text of every triangulated polygon, per (zone, layer), with the source outlines).

Measurement (jetson on the PC, `open_times`, the cache folder on the lane's scratch, loaded machine):

| Step | no cache | cache miss (cold, writes) | warm |
| --- | ---: | ---: | ---: |
| `cache_zone_triangulations` (stages) | 310 / 302 / 262 ms | 288 ms (+22 ms write, off the open path in the app) | 42 / 33 / 92 ms |
| `Engine::open` + connectivity ready | 917 / 1573 / 1418 ms | 943 ms | 978 / 567 / 588 ms |

The entry is 9.1 MB. The warm 33 to 42 ms is the key hash, the read, the decode, rebuilding the fill poly sets and the `ZoneLayer` index. The edited-board case the orchestrator asked about: one fill vertex changed in a copy of the board, the old board's entry present: the triangulation takes 288 ms (the same as no cache: the miss costs only the key hash, below the noise), the write 67 ms, and the second run hits (123 ms: a loaded run). So after a refill of one zone and a save, the next open misses the whole entry and pays the full 243 to 300 ms once; per-fill entries are not worth it unless users refill one zone and reopen often (that is a product question, not a measurement).

Not done in A3: the oracle gate cold against warm (`cargo xtask oracle` gerbers, svg, pdf, odb) over the whole corpus; the scene entry on the core; `.kconn` (needs its 50 ms measurement); deletion of old `v<N>` folders (no older folder exists yet).

### Why a wrong hit of `.ktri` is impossible (orchestrator's point 3, three lines)

1. What identifies the algorithm: the key holds the kind and its `FORMAT`, the package version, `KELVIN_ENGINE_SOURCE_HASH` (the hash of every file under `crates/engine/src`, made by `crates/engine/build.rs` at each build: a changed triangulation or rounding changes it, two builds of one commit agree), the pointer width, and the executable's length and modified time (a developer's two builds of one commit then miss each other, which costs one cold run and never a wrong hit; a release that stamps one fixed mtime still differs by version and source hash).
2. What identifies the input: BLAKE3 over every fill vertex of every (zone, layer) with the zone index, the layer, the ring count and the ring lengths (the exact input of `cache_triangulation_with(true, false)`; closed flags are not hashed because `fill_outlines_poly_set` closes every ring).
3. What the header check adds: the file name is only an address; the header repeats the key and `Cache::get` compares it (a valid file copied under another key's name is refused: test `a_file_with_a_valid_header_and_checksum_under_the_name_of_another_key_is_refused`), then the BLAKE3 trailer over header and payload (damage), then `decode` checks every count, index and length against the file and the board's own ring counts before an index is used.

## Round 4, after the orchestrator's decisions: oracle gate, write rule, GPU upload, device start, one triangulation

All binaries of this section: built in `D:/kelvin/build/target-v02-pf-open` (drive C was falling toward its floor) except the oracle `xtask` copy, built on C before the move; every program and board copy ran from `C:/kelvin-build/tmp-pf-open/run` (drive C). The PC was loaded by other lanes.

### `.ktri` oracle gate: no cache, cold (writes), warm, over the corpus (`KELVIN_CACHE_DIR` in the scratch, `KELVIN_CACHE_WRITE_NOW=1` on the cold run, which holds many boards)

The per-case lines of each gate (without timings) are equal in all three modes. The `xtask` copy of this run was built from the snapshot taken about 02:14, before the 02:15 merge of `v02`, so its cache code is that of `d104f948f`; these numbers are not those of a later head.

| Gate | Result in every mode | Cold run: hits / misses / writes | Warm run: hits / misses / writes |
| --- | --- | --- | --- |
| `drc-compare` | 72 report lines equal | 13 / 145 / 115 | 128 / 30 / 0 |
| `fab-export-compare odb` | equal 132, different 0, known KiCad failures 3 | 42 / 21 / 21 | 63 / 0 / 0 |
| `fab-export-compare ipc2581` | equal 133, different 0, known 3 | 42 / 21 / 21 | 63 / 0 / 0 |
| `fab-export-compare gencad` | equal 74, different 16 (the baseline) | 22 / 22 / 22 | 44 / 0 / 0 |
| `fab-export-compare ipcd356` | equal 46, different 0 | (counted in the log) | (counted in the log) |
| `plot-compare` | `Equal: 433`, 2 KiCad failures | no cache line: does not reach the cache | |
| `oracle drc` | 301 stored, 6 failed | does not run the engine | |

The 30 misses of the warm `drc-compare` are boards without a stored entry (a fill set with no successfully triangulated fill is not written). Not run: the whole `fab-export-compare` (3,000 s timeout in the uncached run; the commands that build connectivity are the four above; `drill`, `pos`, `stats` were not repeated cold against warm) and `pcb-scene-compare` (it needs `CARGO_TARGET_DIR` and a second program; not repeated).

### CLI write rule (point 2): always write

`open_times stages`, no cache / cold (write) / warm, `cache_zone_triangulations` ms and the write ms:

| Board (`.kicad_pcb`) | triangulation, cold | write | triangulation, warm | entry |
| --- | ---: | ---: | ---: | ---: |
| pic_programmer (0.6 MB) | 16 to 22 | 2 to 3 | 1 to 2 | 0.2 MB |
| royalblue54L_feather (3.5 MB) | 33 to 55 (no cache 29 to 30) | 4 | 3 to 4 (first 18) | 1.3 MB |
| cm5_minima (3.3 MB) | 32 to 38 (no cache 32 to 38) | 3 to 4 | 3 to 4 (first 18) | 1.3 MB |
| jetson (85 MB) | 156 to 205 (no cache 164 to 217) | 11 to 15 | 13 to 17 | 9.4 MB |

The write costs at most about 18 % of what the next run saves (pic: 3 of 15; royal and cm5: 4 of 26 to 30; jetson: 15 of 150 to 200), so the rule is "always". A failed write changes no exit code and no output: `write_pending` returns nothing and runs after the output is written; test `a_cache_folder_that_cannot_be_written_changes_nothing`.

### Upload: `write_buffer` against `mapped_at_creation` (`examples/upload_modes`, Vulkan, 160 to 167 MB, best of 5 after the first)

| GPU, buffers | `write_buffer` | mapped, one thread | `write_buffer`, creates and writes on rayon |
| --- | ---: | ---: | ---: |
| RTX 4070 Ti, 109 x 1.5 MB | 68.6 ms | 82.5 ms | 67.6 ms |
| RTX 4070 Ti, 8 x 20 MB | 72.2 ms | 81.2 ms | 62.8 ms |
| UHD 770, 109 x 1.5 MB | 43.6 ms | 45.9 ms | 44.8 ms |
| UHD 770, 8 x 20 MB | 51.3 ms | 56.7 ms | 38.2 ms (median 71) |

Verdict on the claim of `neon2/scene.md` (mapped upload saves a copy): refuted on both GPUs; mapped is never faster. A parallel mapped fill is not possible through `wgpu`'s safe API (`WriteOnly<[u8]>` is not `Send`). `write_buffer` stays.

### GPU device start at `main` (the two times)

Standalone (a process that only makes an instance, adapter and device, Vulkan): ready 380 to 900 ms after start. In the app (jetson, `gpu thread: parts received`): 199 and 312 ms after `main` in the two warm launches, 1,708 ms in the first launch after the build. The renderer is first needed at about 1.4 to 1.7 s (`open_on: waiting for renderer` is 1,582 ms in launch 2), so the device is not on the critical path of this open: an earlier start gains nothing. Refuted as a gain; not built (Rune owns the device).

### One triangulation for the scene and the engine: OPEN (owner: pf-open; starts when pf-edit declares its render path stable)

The encoder runs `earcut` on 1,734 polygons (572,671 points), 401 to 498 ms of thread time on jetson, inside the parallel paint (`items listed` to `painted` is 190 to 300 ms of wall). Using the engine's triangulation instead would need: the partition grid's cut vertices (not on the rings) mapped back to boundary edges for the `edges` bits and the slit rule, and the same pixels on all 26 boards with a different triangle set. The upper bound of the saving is the thread time divided by the pool, about 30 to 50 ms of wall, for a change of the render path that pf-edit owns. Not started, not closed.

### Board file read twice: analysis only

`autosave::as_opened` reads the documents again on its own thread while the board scene builds; `open_on` waits only for that read (`wait_until_read`), which ends long before the scene (about 480 ms) in the traces. Not on the critical path; the engine does not keep the bytes it parsed. Not changed.

## Round 4: A3 after critic c-open (`~/kelvin-build/critic/pf-open-a3.md`)

Trust: the cache folder is trusted at the level of the user's own profile, and a forger with write access there is out of scope (orchestrator's ruling on F2; the same sentence is in `docs/plans/2026-12-03-kelvin-v02-design.md`, section "Derived-data cache", on `t3/pf-open-a3`).

## Round 4: `.kconn` against its 50 ms condition: not built

`open_times stages`, jetson, 12 runs, `perf` profile, `t3/pf-open-a3` at `a1194ccd9`, on the Mac at a load average of 30 to 43 (indicative). Lowest of the 12: items 22 ms, search 38 ms, propagate 3 ms; search runs from 38 to 224 ms with the load, and 7 of the 12 are over 50 ms. A `.kconn` entry could replace the pair search only (the item list is built from the live board either way). The PC measured the search at 34 to 40 ms in an earlier round. Both quiet readings are under 50 ms, so the condition is not met. Open again only if a quiet machine shows the search over 50 ms.

## Later (rule "When to stop", `4ba6fbf1b`)

| Item | Measured gain | Size of the change |
| --- | --- | --- |
| One triangulation for the scene and the engine | at most 30 to 50 ms of wall on jetson's open | the render path of zone fills: map the partition's cut vertices back to boundary edges, then equal pixels on 26 boards |
| `.kconn` (stored connection pairs) | at most the pair search, 34 to 40 ms on jetson | a new cache kind and the install of pairs into the item list |
| Mapped upload, earlier GPU device | none measured (refuted) | none |
| `memmap2` or a second read of the board file | the read is off the critical path | an `unsafe` map with the truncation hazard |

## Round 5 (branch `t3/pf-open-utf8`, off `a1194ccd9`, `v02` merged)

### Board text: validated in place

The open path never copied the text: `String::from_utf8_lossy` borrows valid bytes, and the 74 ms of round 4 was my profile test calling `into_owned`. The cost was real all the same: the lossy scan goes byte by byte. jetson (85 MB), lowest of 9 on the Mac at load 56: `from_utf8_lossy` 160.6 ms, `from_utf8` 3.3 ms. `richio::utf8_text` validates once and converts lossily only invalid bytes; used by `load_board`, the DRC job and the project plate. Pin: unit test against `from_utf8_lossy` on 4,000 invalid inputs; `pcb-open-save` (opens through `Engine::open`): 214 saved boards byte-equal to `kicad-cli pcb upgrade`, output line for line equal to the run without the change (its 300 project-file differences are in both). `roundtrip` 767/349/3 with and without; it does not reach this path.

### First picture of a board opened before

`.kpic` entry in the cache core: the board canvas as the last open drew it, 1440x872 = 5.0 MB. Key: board bytes, `.kicad_pro/.prl/.wks/.dru`, drawing sheet, font files, palette, theme, display options, ratsnest settings, canvas size, build. Taken one frame after the canvas settles and the ratsnest is in; not taken if the document was modified, the view left the board or the camera moved; the key is computed again before the write. Shown while the open runs, then over the canvas until the board has drawn whole (jetson's first draw is progressive: without the cover, three empty frames).

PC, `d7c01b1a4`, `perf` build, headless `--realtime`, ms after process start:

| Board | picture shown (3 runs) | first full frame, same runs | first full frame, no cache |
| --- | --- | --- | --- |
| jetson | 210, 246, 213 | 876, 1050, 865 | 1053 |
| pic_programmer | 106, 168, 108 | 602, 697, 603 | 640 |

The 1 ms target is not met. Key on jetson: 130 to 150 ms after `open_on` (board read 25 to 40, side files, sheet and font scan 85 to 110, hash 11 to 20); entry read and check 14 to 27 ms; then the next frame. The window itself is first drawn at 120 to 180 ms (700 in some runs). Frames: canvas pixels equal from the first captured frame to the last (snapshots `~/kelvin-build/tmp-pf-open/snaps/` on the Mac).

Later: the font scan and side files could run beside the board hash, about 80 ms on jetson.

### c-open's follow-ups N1 to N5 (`e8b1a4074`)

N1: a `<kind>` path that exists and is not a folder is refused before anything is created. N2: Kelvin's own folder is claimed again after a lost marker or a stray file; a named `KELVIN_CACHE_DIR` that is not empty and has no marker says once on stderr that the cache is off. N3: the sweep removes old empty `tmp-*` files. N4: the design doc states the bounds check per fill. N5: `cache-compare` fails when the warm run writes an entry. Tests for N1 to N3.

Gates on `d7c01b1a4` (PC): comments clean; `cache-compare` 259 of 259 equal, cold and warm.

### Attack first

The first picture's key: anything the canvas depends on that is not in it. A capture after an edit or an autosave recovery. The cover element over the canvas (pointer input). No automated test drives capture or cover; both were judged from captured frames. The link tests of the cache are Unix only.

### Faults found while writing the capture and cover tests

1. A selection, a layer toggle or another press between install and the ratsnest could be stored in the picture: only an edit, a view switch or a camera move dropped the capture. Now any key or button press drops it (`Runtime::pressed_and_typed`, four increments in the vendored Rune, listed in `vendor/rune/KELVIN-CHANGES.md`), and so does a selection.
2. The cover over the canvas was not `inert()`. The PC run proves or refutes the effect: the pointer test runs without the fix first.
3. The first version of rule 1 wrote inside a match guard (E0596) and did not compile; fixed in `1885d8d2d`.

Tests: `shell/first_picture_tests.rs` (capture rules, press count, cover until whole and until its deadline, pan and menu through the cover) and `tests/first_picture.rs` (the real binary, headless, three opens: kept, shown without a jump, not shown for a changed board; every settings and cache variable points into its own temporary folder).

### Later: scene step 4 (a cached scene installed as the real scene)

Its stated precondition (a frozen `scene/layout.rs`) does not exist; lane pf-edit put the paged slab under Later. Five jetson runs (PC, `d7c01b1a4`): the board scene is built 18 to 109 ms before `open_on: connectivity ready`, and joined 7 to 17 ms after that mark. A cached scene saves about nothing while that holds. Not measured: what the scene's busy cores take from the branches beside it. Open again when the scene is the longest branch.

### The open path before the board join (branch `t3/pf-open-join-path` from `v02`)

Base with trace marks `9b60cc065`; change `68aebcf42`: the sheet net graph runs on `kelvin-sheet-nets` from a clone of the schematic and is joined on the sheet side of `open_on`, which runs beside the board side; the history's as-opened step moved there too. `open_on` still hands board and sheet over together: the orchestrator's rule is to hand the board over first if any of jetson, vme-wren, CM5, video or pic_programmer has the sheet side ending more than about 16 ms after the board side, holding only input that needs the sheet side.

### Candidate `1885d8d2d` (gate tiers of `231ab06c4`)

PC: the 6 capture and cover tests and the key test pass; the end-to-end test of the real binary passes; `cargo test -p kelvin-app`: library 21, plugin watcher 5, binary 1,933 passed, 5 failed, 40 ignored. Failed: two `shell::saving` backup tests ("the backup did not end", 20 s; both failed in the earlier run too), two `vcs::tests_dialogs` ("the version control job did not finish"), one `shell::attach` (Windows error 32, file in use). Not yet run alone. `comments`: 0 forbidden. `cache-compare`: 259 of 259 files equal, cold and warm.

Fault 2 (the cover) is refuted for presses: without `inert()` all 6 tests pass, the drag and the right click among them. Hover has no test.

Open: the stored pic_programmer picture of this build (debug) differs from that of `d7c01b1a4` (perf) in 1,644 bytes: 934 pixels, RGB by 1 to 4 levels, alpha equal. The renderer sources are equal in the two. Cause not established.

### The two open points of the candidate: closed

1. The 5 failures of the full run: `shell::saving::tests`, `vcs::tests_dialogs` and `shell::attach::tests::a_check_runs_beside_the_frame_and_later_calls_wait_their_turn` run alone: 11 passed, 0 failed on `1885d8d2d`, and the same on `v02` `82aa8183b`.
2. A picture of one build is never shown by another: `build_id()` is in every key (`cache/mod.rs`, `Key::builder`). Run on the PC: the `d7c01b1a4` binary shows the picture in its own cache (twice); the `1885d8d2d` binary given that cache shows nothing and writes its own entry.
3. The 934 pixels: two runs of the new binary store equal pictures; at 925 of the 934 pixels its live canvas equals its own picture and at none the old one. The two binaries draw slightly differently (RGB by 1 to 4 levels) from equal renderer sources; one is a `perf` build and one a debug build. The profile as the cause is an inference: no one commit was built in both.


### Wind-down

No new speed item. `t3/pf-open-join-path` (`68aebcf42`: sheet net graph and history step off the serial part of the open) was never compiled or measured; not to be merged. Its numbers, scene step 4 and the one triangulation stay under Later.

### c-open2's findings (verdict MERGE AFTER FIXES on `8d4845690`)

| Finding | Fix |
| --- | --- |
| B1, a picture of another window size or scale shows wrong and is never redrawn | The view draws a picture only when its pixels and points equal those of the area it covers, at the present scale (`Cx::viewport`, new in the vendored Rune, so the first view can tell), and its adapter once the first frame has named it. A picture that does not fit is replaced by the capture of that open. The viewport left the key, so there is one entry for a project and its looks. |
| I1, removing the cover asks for no redraw | `shell::after_frame` (what the compositor calls) invalidates when it drops the cover. |
| I2, a key in the install frame | `frame_drawn` records the press count at every call. A capture counts from the first loading frame of its open, or from the frame before it was armed. Camera baseline unchanged: a wheel event in the install frame has no canvas to reach, and every key is counted. |
| I3, the capture settles while a restyle runs | `settled` also needs `rebuilding` and `board_waiting` empty. |
| M1, bare file name | `std::path::absolute` on the project path. |
| M2, one poll of the lookup | The capture's closure waits for the lookup on the `kelvin-first-picture` readback thread; the sender goes when the lookup thread ends. Census line `shell/first_picture.rs wait 1` (approved). |
| M3, inputs not in the key | Fonts of the drawing sheet, the date for `${CURRENT_DATE}` and `today()`, no picture for time of day, VCS hash, `now()`, `random()`; the project's path (`${FILEPATH}`). The adapter is in the entry, not in the key: the lookup and the first view run before the compositor names it. A picture of another adapter can therefore show in the first frame and goes in the second; it is then replaced. Environment variables do not expand in board text (`pcb/text_vars.rs` resolves title block, project and board variables only). |
| M5 | The cache section of the design document says that a picture of the board is stored. |

Later, from the same review:

- M4: pictures share the 256 MiB bound with `.ktri` (5 MB for a 1440x900 window, about 33 MB at 4K, one for every changed board). A canvas above about 16.7 million pixels is over the 64 MiB entry limit and is read back at every open for nothing.
- M6: `pressed_and_typed` does not count IME commits, key repeats or native menu picks. It matters only between the start of an open and its capture.
- A font named only inside an embedded drawing sheet is not in the key: the sheet is compressed in the board file.


### Gates of the c-open2 fixes (PC; the Mac went under its disk floor)

- Attacks on the unfixed tree: all 6 unit attacks that fail by design of the finding (B1 two, I1 two, I2, I3) and the binary attacks for the scale and the bare name failed. The two window-size binary attacks already passed there (headless `--size` sets the viewport that was in the key).
- On the fix: the 5 binary attacks and the end-to-end test pass; the unit run of `first_picture`, `attack` and `theme::` is 41 passed, 1 failed, 1 ignored. The failure is the frame-touch census for `shell/pcb/tables.rs` (5 `wait`, 4 allowed), a file and budget line that this branch has as `v02` has them.
- Adapted attacks: B1's `look().viewport` attack and its rect attack became "not drawn in a window of another size"; the I1 attacks call `shell::after_frame`, which is what the compositor calls. The I2 camera baseline is unchanged (a wheel event in the install frame has no canvas to reach).
- `shell::saving`, `vcs::tests_dialogs`, `shell::attach`: 54 passed, 0 failed, 1 ignored. Engine `cache::` `richio::`: 34 passed. `comments`: 0 forbidden.
- pic_programmer, 1440x900 at scale 1, against `v02` `9cda18617`: both `--scene board --snap` runs and the settled frames of a cold and a warm open are byte-equal.
- First frame of a warm open: the first form of the fit check drew the picture one frame late (the first view had no layout and no adapter); with `Cx::viewport` it is in frame 0 (99 and 158 ms after start in two runs of the attack test's warm open). Two earlier runs on a loaded PC had no picture in frame 0; their logs were not kept.
- The `tables.rs` census failure was `v02`'s own (fixed there in `c45a8fa74`). After the later merges of `v02`: on `bf20cd4f0` the first-picture unit tests 21 passed, the three modules 54 passed and 1 ignored, the 5 binary attacks and the end-to-end test passed; on `f5730524e` `first_picture` and `theme::` 32 passed, 0 failed, 1 ignored.
- The adapted attack tests are not committed: `~/kelvin-build/critic/pf-open-2-attacks-adapted.diff` on the Mac.

The lane closes with the merge of this head.

