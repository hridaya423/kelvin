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
