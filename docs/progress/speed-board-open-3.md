# Progress: board open, third stage (stream `speed-board-open-3`, item A34)

Branch `speed/board-open-3` from `dev` `e19ec16fc`. Build directory `C:/kelvin-build/target-speed-open` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-open` (tools in `t8/`, copied from A29's `t7/` with the paths changed), run output `D:/kelvin/build/run-speed-open`. Start binary with trace marks: `D:/kelvin/build/run-speed-open/s0t`.

## Tools

- `t8/traces-b1.patch`: A29's trace marks rebased on `e19ec16fc`, plus engine marks (`kelvin_engine::ktrace`, unix milliseconds) for the board read, the parse, the triangulation and `Design::new`, and marks around the headless `vcs_refresh`. Not committed.
- `t8/tl.sh <app> <4070|UHD> <board> <out>`: one traced `--realtime --fps 120` run (A29's `trace.py`), prints the timeline and the compiler count.
- `t8/cb.sh`, `t8/wait.sh`: a detached cargo command with a log and an exit file (A29's).

## Timeline at the start (`e19ec16fc` + trace marks, milliseconds after the process start)

| Step | jetson RTX | jetson UHD | vme-wren RTX | vme-wren UHD |
| --- | ---: | ---: | ---: | ---: |
| compilers beside | 0 | 2 | 2 | 2 |
| board parsed | 210 | 240 | 557 | 340 |
| zone triangulation (engine) ends | 420 | 532 | 1,319 | 1,187 |
| `Design::new` (engine connectivity) | 421 → 521 | 534 → 688 | 1,322 → 1,486 | 1,190 → 1,322 |
| board scene build (with pick data beside) | 527 → 1,483 | 694 → 1,542 | 1,488 → 2,848 | 1,325 → 2,596 |
| sheets, document, first sheet scene | → 872 | → 1,070 | → 2,254 | → 1,992 |
| hit index | → 1,652 | → 1,634 | → 2,926 | → 2,670 |
| connectivity marks (`connect`) | → 1,739 | → 1,715 | → 3,203 | → 2,924 |
| board upload | → 1,888 | → 1,903 | → 3,355 | → 3,101 |
| install (of it `vcs_refresh`, headless only) | 1,897 → 1,951 (46) | 1,921 → 2,356 (426) | 3,359 → 3,408 (32) | 3,106 → 3,148 (27) |
| **first full frame** | **1,972** | **2,392** | **3,435** | **3,193** |
| Rune `gpu init` | 402 | 165 | 460 | 134 |

Where vme-wren's 3.4 s go: the engine's zone triangulation alone takes 760 to 850 ms (jetson: 210 to 290 ms), and the board scene waited for it and for `Design::new`; the scene build itself then took 1,270 to 1,360 ms; `connect` took 250 to 280 ms (jetson 80 to 90 ms).

## Cuts

1. **The board scene starts right after the parse** (`Engine::open_with`). The engine calls a hook after the parse, the legacy view, the embedded drawing sheets and `resolve_drawing_sheets`, before the zone triangulation and the connectivity build. The hook gets the board as a shared `Arc`, its file and the project; the app computes the view from them (`listing::board_layers`, `board_page_sheet`; the same values that `layer_rows(&engine)` and `board_page_source(&engine)` give after the open, since nothing after the hook changes the project's local settings, the board layers or the drawing sheet paths) and starts `Pcb::new` on a thread.
   - What `Design::new` changes on the board: only item net codes, through `write_item_net` in `propagate_connections` (an item whose net differs from its cluster's origin net). Nothing else in `build_connectivity` takes the board mutably; the zone triangulation cache is behind a `Mutex` and the painter does not read it (it uses `earcut`); the painter takes connectivity only through `Inputs`, which the app applies after the scene build (`Pcb::connect`), as before.
   - So the connectivity build runs on a read-only view (`ReadOnly`) when the board is shared. If it would write a net, its result is dropped and the build runs again on a copy (`Arc::make_mut`), exactly as before; the engine holds its own clone of the board while it builds, so a write always makes a copy, and the app sees a different `Arc` and paints the scene again from the final board (the old path). `Engine::open` without a hook keeps the old path (`Arc::get_mut` succeeds, one mutable build).
2. **`Sheets::new` beside the triangulation and the connectivity build.** The hook runs on a scoped thread of the engine, with the schematic and the project; `Sheets::new` needs only those (it took 340 ms on jetson and 790 ms on vme-wren, after `Design::new`).
3. **The connectivity inputs beside the scene** (`Connected::from_connectivity` on a thread while the board thread waits for the scene).

## Results

(in progress)
