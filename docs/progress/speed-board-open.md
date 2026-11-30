# Progress: board open (stream `speed-board-open`, item A25)

Branch `speed/board-open` from `dev` `d5c08f96c`. Build directory `D:/kelvin/build/target-speed-rune` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-rune` (tools in `tools6/`, patches in `a25/`), run output `D:/kelvin/build/run-speed-rune`. Start binaries: `D:/kelvin/build/run-speed-rune/b0` (`kelvin-app.exe`, `pcb_bench.exe`, `pcb_snap.exe` of `d5c08f96c`).

## Tools

- `tools6/trace.py <app> <4070|UHD> [board] [app args]`: copies the board from `C:/kelvin-build/bench/boards` to `D:/kelvin/build/run-speed-rune/work6/openboard`, runs the app with `KTRACE=1` and prints each trace mark in milliseconds after the process start, with its thread. With app arguments (for example `--realtime --fps 120 --frames 720`) it also prints the worst gaps between two frames of the UI thread. Without them it runs `--snap --first-pixels` (A23's measure).
- The trace marks are not committed: `a25/with-traces.patch` is the whole diff with the marks at the time of the timeline below (a `ktrace` module in the engine prints `ktrace <unix ms> <thread> <label>` when `KTRACE` is set).
- `tools6/open1.py`, `tools6/start.py` (A23's, output folders renamed to `*6`).

## Two measures of the open

1. **`--snap --first-pixels`** (A23's 4,129 / 4,729 ms). With a project argument and `--snap`, `init` opens the project at once on the UI thread (`at_once`), before the GPU exists; the first frame then makes the board renderer and uploads. This path has no window and no live frames.
2. **`--realtime`** (this item): a realtime headless run stands in for a window (rune's own words). The project opens on the `kelvin-open` thread from `setup`, as in a window. Before this item, `take_opened` and `take_connected` waited with a blocking `recv` in every headless run, also a realtime one, so the UI thread froze while the open ran and no realtime run could show the window's frames. Decision: a `--realtime` run now polls with `try_recv` as a window does (`State::loads_wait`); a run without `--realtime` still waits, so every snapshot and test stays deterministic.

## Timeline before (start code `d5c08f96c` with the trace marks, jetson, RTX 4070 Ti)

### `--realtime --fps 120` (the window path; milliseconds after the process start; 4 `cargo`/`rustc` beside)

| Step | Start | End | Thread | Waits for |
| --- | ---: | ---: | --- | --- |
| open action (`setup` → `open::spawn`) | 23 | | main | |
| first frame of the window (empty, "Opening") | | 460 | main | rune start |
| project file read | 23 | 25 | kelvin-open | |
| board file read, parse | 25 | 218 | rayon | project file |
| schematic load | 25 | 123 | rayon | project file |
| zone triangulation (`cache_zone_triangulations`) | 218 | 461 | rayon | parse |
| library tables, `Design::new` (engine connectivity build), settings | 461 | 544 | kelvin-open | triangulation |
| board lookups: item map, snap index, courtyard | 546 | 1,116 | kelvin-board-lookups | engine open |
| app connectivity (a second build of the same data) | 547 | 681 | kelvin-connectivity | engine open |
| sheets (`Sheets::new`) and document (`Document::from_engine`) | 544 | 799 | kelvin-open | engine open |
| first sheet scene | 799 | 813 | kelvin-open | sheets |
| board scene build (`BoardScene::build`) | 815 | 1,479 | kelvin-open + rayon | sheets, document |
| hit index | 1,479 | 1,573 | kelvin-open | scene |
| pick data (`Carried::fresh`: boxes, pick map, nets) | 1,573 | 1,904 | kelvin-open | hit index |
| install (`State::install`) | 1,912 | 1,951 | main | open thread |
| connectivity applied (`take_connected`: marks, ratsnest, net colours) | 1,951 | 2,044 | main | install |
| board renderer (`Renderer::new`: about 40 pipelines, FXC) | 2,061 | 2,841 | main | first frame with the board canvas shown |
| board upload (`Renderer::sync`) | 2,841 | 3,162 | main | renderer |
| composite pipeline | 3,170 | 3,380 | main | upload |
| **first full frame** | | **3,380** | main | |
| pick geometry fill | 1,904 | 4,629 | kelvin-pick-fill | pick data |

Worst frame of the UI thread: **1,476 ms** (the install frame: install, connectivity, renderer, upload, composite pipeline), then 306 ms.

Steps that ran one after the other without depending on each other: the zone triangulation and everything of the scene; the sheets and document and the board scene; the pick data and the scene build; the board renderer (it needs only the device) and the whole open; the app's connectivity build and the engine's (the same data, built twice).

### `--snap --first-pixels` (A23's measure, same code)

Open in `init` 15 → 1,414 ms (engine 15–454, sheets and document 454–619, scene build 637–1,155, hit index 1,155–1,239, pick data 1,239–1,414); the first frame: connectivity applied 1,437–1,502, `Renderer::new` 1,538–3,912 (**2,373 ms**, serial pipeline compiles), upload 3,912–4,020, composite pipeline and UI 4,020–4,138. First full frame 4,138 ms.

## Cuts (in order)

1. **Pipelines in parallel** (`crates/render/src/renderer/mod.rs`, `Renderer::with_limit`): the 14 pipeline groups compile on scoped threads; wgpu's DX12 backend does not hold its shader-cache lock during the FXC compile, so they run side by side. `Renderer::new` 2,085–2,250 → 500–813 ms (snap path, interleaved, 2 runs each).
2. **The board renderer off the UI thread, made at once** (`canvas::GpuParts`, `canvas::Prepared`): the compositor puts its device, queue and target format on each canvas; the open thread gets them over a channel (`Opening::Loading::gpu`), a helper thread makes the board and sheet renderers (with the composite and board pipelines of the target format: `Renderer::prepare_targets`) while the engine opens, and the open thread uploads the finished scenes into them. `install` hands them to the compositor, which adopts a prepared renderer when its device key matches. A headless run that waits sends the device or drops the sender before it blocks, so the open thread never waits for a frame that cannot come.
3. **The open on threads** (`open::open_on`): the board scene starts right after `Engine::open` on its own thread; sheets, document and the first sheet scene run beside it; the pick data (`Carried::fresh`) runs beside the scene build (`Pcb::rebuilt`); the layer rows come from `model::layer_rows` without the whole document.
4. **One connectivity build, applied on the open thread**: the engine has built the connectivity in `Engine::open` already; the open thread takes the inputs and unconnected edges from it (`Connected::from_connectivity`) and applies them to the board scene before the upload, with the ratsnest rules of `Look`. The app's second build no longer runs at open (it still runs for a reload or rebuild).

## Decisions

- `Engine::open` is not changed. Tried: an open that left the zone triangulation to the connectivity build. No gain: `Design::new` builds the engine's connectivity, so the triangulation only moved from beside the schematic load into that build (`Design::new` 85 → 341 ms). Reverted.
- Painting the board beside the engine's triangulation and connectivity (the largest step left) needs the layer visibility and the board drawing sheet before `Engine::open` returns: the painter uses the visibility, and the drawing sheet is resolved after `Design::new`. Not done in this item (see "Still long").
- The `vcs_refresh` of `install` (40 ms) runs inline only in headless runs (`vcs_spawn`); a window runs it on a thread. Not a window cost.

## Commits

| Commit | Change | Touches A24's files |
| --- | --- | --- |
| `29a44d49e` | Board renderer: the 14 pipeline groups compile on parallel threads; `Renderer::prepare_targets` makes the composite and board pipelines of a format. | yes: `crates/render/src/renderer/mod.rs` (`Renderer::with_limit`; a new method; the in-place draw budget is not touched) |
| `08903a9eb` | The pick data (`Carried::fresh`) is made beside the scene build in `Pcb::rebuilt`; `Connected::from_connectivity`. | yes: `crates/app/src/shell/pcb.rs` (`Pcb::rebuilt`, shared with the rebuild path; `carry`, `repaint`, `hand_over` are not touched) |
| `cf340eeb7` | The open on threads: renderers made and uploaded off the UI thread (`canvas::GpuParts`, `canvas::Prepared`; the compositor adopts them), the board scene beside the sheets and document, one connectivity build applied on the open thread, `--realtime` runs poll the open as a window does. | yes: `crates/app/src/shell/mod.rs` (`install`, `take_opened`, `take_connected`, `look`, `init`, the `State` field `loads_wait`); also `canvas/mod.rs`, `canvas/compositor.rs`, `shell/open.rs`, `shell/model.rs` |

## Timeline after (final code with the app-only trace overlay `a25/app-traces.patch`, jetson, `--realtime --fps 120`, 3 `cargo`/`rustc` beside)

| Step | RTX 4070 Ti (ms) | UHD 770 (ms) | Thread |
| --- | --- | --- | --- |
| open action | 22 | 19 | kelvin-open |
| first frame of the window (device ready) | 435 | 157 | main |
| board and sheet renderers (pipelines; composite and board pipelines) | 444 → 1,260 | 174 → 800 | kelvin-open-gpu, 14 threads |
| `Engine::open` (parse, schematic, triangulation, engine connectivity) | 22 → 615 | 19 → 476 | kelvin-open + rayon |
| board scene build, with the pick data beside it | 620 → 1,400 | 481 → 1,096 | board thread + rayon |
| sheets, document, first sheet scene (beside the board) | 615 → 1,005 | 476 → 792 | kelvin-open |
| sheet upload | → 1,287 | → 829 | kelvin-open |
| hit index | 1,400 → 1,495 | 1,096 → 1,186 | board thread |
| connectivity applied (from the engine's build) | 1,495 → 1,580 | 1,186 → 1,262 | board thread |
| board upload (`Renderer::sync` into the prepared renderer) | 1,580 → 1,742 | 1,262 → 1,403 | board thread |
| install | 1,747 → 1,793 | 1,407 → 1,447 | main |
| **first full frame** | **1,816** | **1,485** | main |
| board lookups (item map, snap index, courtyard) | before the picture | before the picture | kelvin-board-lookups |
| pick geometry fill (lazy per item) | 1,495 → 3,520 | 1,187 → 3,094 | kelvin-pick-fill |

Ready for input: at the first full frame. The hit index, the item map, the snap index and the courtyard data exist before it. The pick geometry is lazy per item (`PickGeometry::cold`/`warm`): a click during its fill computes the items under the cursor.

## Results, start `d5c08f96c` → final `cf340eeb7`

Open to the first full frame, `--realtime` (the window path; milliseconds after the process start; the open action is at 19–23 ms). Medians of 3 interleaved runs. In a realtime run the start program waits for the open with a blocking `recv`; its time to the picture equals the window's (the same open, then the same install frame).

| Case | RTX start | RTX final | UHD start | UHD final | `cargo`/`rustc` beside |
| --- | ---: | ---: | ---: | ---: | --- |
| jetson board | 4,489 | 1,611 | 4,644 | 1,567 | 2 to 9 |
| vme-wren | 5,015 | 2,484 | 5,417 | 2,598 | 2 to 9 |
| video | 2,521 | 850 | 3,051 | 860 | 2 to 8 |
| pic_programmer | 2,173 | 891 | 2,544 | 818 | 0 to 11 |
| jetson schematic (the project without its board file) | 2,728 | 834 | 3,446 | 1,227 | 6 to 11 |

A23's measure (`--snap --first-pixels`; the open runs in `init` before the GPU exists), jetson, medians of 3, 7 to 9 `cargo`/`rustc` beside: RTX 5,943 → 2,793 ms, UHD 6,612 → 3,272 ms. A23 measured 4,129 / 4,729 ms for the start code on a quieter machine.

Under heavy load (12 to 29 `cargo`/`rustc` beside, `openrt-big-f1.log`), final code: RTX jetson 2,413 and 2,352 ms, vme-wren 3,658 and 3,722 ms; UHD jetson 3,499 and 3,858 ms, vme-wren 5,860 and 4,619 ms.

Ready for input: the final code is ready at the first full frame. The start code was ready at its first full frame too, but its UI thread froze for the whole install frame.

Worst UI-thread frame from the open action to rest (frame CPU from the `--trace` of a `--realtime` run):

| Case | Start | Final |
| --- | --- | --- |
| jetson, RTX | 1,476 ms (install, connectivity, `Renderer::new`, upload and composite pipeline in one frame); 2,700 ms in the snap path | 79 to 92 ms (the install frame); every other frame under 11 ms |
| jetson, UHD | about 2,700 ms (the same frame) | 78 ms at 3 `cargo`/`rustc` beside; 334 to 484 ms at 15 to 20 beside |
| vme-wren | the same frame, longer | RTX 102 to 105 ms; UHD 417 to 443 ms at 28 to 29 beside |
| video, pic_programmer, jetson schematic | 1.4 to 7.4 s (blocking realtime) | RTX 41 to 58 ms; UHD 70 to 142 ms |

The install frame still holds about 40 ms of `vcs_refresh` (inline only in headless runs; a window runs it on a thread), the first layout of the new panels and the first draw of the board. The target of no frame over 8.33 / 16.7 ms is not met for that one frame.

Memory at rest (`mem.py`, jetson, 8 s after the first full frame, 2 runs each): RTX 1,215, 1,204 → 1,220, 1,205 MB (5 `cargo`/`rustc` beside); UHD 1,680, 1,681 → 1,678, 1,677 MB (1 beside). No change.

## Proof (final `cf340eeb7` against the start `d5c08f96c`)

- Scene digests (`pcb_bench --digest --builds 2`; pic_programmer, complex_hierarchy, video, kit-dev-coldfire-xilinx_5213, jetson, vme-wren), both adapters: 12 of 12 equal. Files: `D:/kelvin/build/run-speed-rune/digest6`.
- `px` (`tools6/pxallb.sh`, 60 `pcb_snap` pictures): 0 different pixels in each of the 60. One run of the final `pcb_snap` (UHD, dim, pic_programmer) failed while my app test build ran beside it; the same case then ran 8 times with exit 0 and 0 different pixels. Log: `D:/kelvin/build/run-speed-rune/px6.txt`.
- App snapshots (`tools6/snaps.py`, A22's 14 cases, jetson 1440x900): RTX 0 different pixels in each of the 14. UHD 0 in 12; `drag` 32 pixels (A23: this case does not repeat on the UHD); `find` 20,035 pixels in the first round, where the first run of the start program differed from its own second and third runs; in the second and third rounds start and final have 0 different pixels. Files: `D:/kelvin/build/run-speed-rune/snaps6`.
- Early input (`tools6/early.py`): the same click on the board, hover and Cmd+F at 0.5 s (during the open: the window is live, shows "Opening", and Cmd+F opens the command palette), at 2.0 s (just after the first full frame) and at 6.0 s (at rest), `--realtime`, final picture 3 s after the events: 0 different pixels between the three, on both adapters. Files: `D:/kelvin/build/run-speed-rune/early6`.
- `cargo test --profile perf -p kelvin-app --no-fail-fast`: 1,526 passed, 1 failed (the known `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 24 ignored.
- `cargo test --profile perf -p kelvin-render`: 80 passed.
- `cargo test --profile perf -p kelvin-engine --lib core::`: 804 passed, 2 ignored. The branch does not change `crates/engine`.
- `cargo check --profile perf --workspace --all-targets`: passes.
- `cargo run --profile perf --bin xtask -- comments`: 0 forbidden.

## Still long, and why

| Step | Time (RTX, light load) | Cause |
| --- | --- | --- |
| `Engine::open` | 460 to 615 ms | Parse (about 160 ms on all cores), then the zone triangulation (about 210 ms, bound by the largest zone) and the engine's connectivity build in `Design::new` (about 85 ms). The picture needs neither, but painting beside them needs the layer visibility and the resolved board drawing sheet, which `Engine::open` sets after `Design::new`. Next cut: an engine open that resolves those first and paints beside the triangulation and the connectivity build. |
| board scene build | 615 to 780 ms in the app (500 to 575 ms alone in `pcb_bench`) | Bound by the earcut of the largest zone polygon; in the app it shares the cores with the FXC compiles (14 threads, until 800 to 1,260 ms), the sheets and document, the board lookups and the pick data. |
| hit index, connectivity marks, board upload | 95, 85 and 140 to 160 ms | Serial on the board thread: each needs the scene mutably. The upload copies about 230 MB into new buffers. |
| first full frame on small boards | 820 to 890 ms | The renderers: the pipelines take 600 to 800 ms after the device exists (157 ms on the UHD, 435 ms on the RTX); the board waits for them. |
| install frame | 41 to 92 ms | 40 ms of headless-only `vcs_refresh`, the first layout of the new panels and the first draw of the board. |
| pick geometry fill | about 2 s after the scene | Not on the path of the picture or of a click (lazy per item). |

The 1,000 ms target on the RTX is not met for jetson (1,611 ms median, 1,816 ms in the traced run): `Engine::open` and the scene build stay serial, and together they take 1.1 to 1.4 s. The UHD target of 1,500 ms is not met in the median (1,567 ms); one traced run took 1,485 ms. The UHD result sits at the limit.
