# Progress: the app side of the scoreboard (stream `speed-bench-app`)

Branch `speed/bench-app`, worktree `orch-work`. Build directory `C:/kelvin-build/target-bench-app`, scratch `C:/kelvin-build/tmp-bench-app`.

## The command

```
cargo build --profile perf -p kelvin-app --bin kelvin-app -p kelvin-render --example pcb_bench --example sch_snap && cargo xtask bench-app
```

Set `CARGO_TARGET_DIR`, `TMP` and `TEMP` first (lane rule 6). The command reads the three `perf` programs from `$CARGO_TARGET_DIR/perf`. It refuses to run when one is missing and prints the build line. It does not build them itself, because a cold `perf` build takes about 10 minutes. `--quick` runs on `pic_programmer` with the RTX card and one run of each measurement, and writes to the scratch folder, not to `docs/speed`. A whole run takes about 18 minutes.

Output: `docs/speed/scoreboard-app.md` and `docs/speed/scoreboard-app.json`.

## What is done

- `xtask/src/bench_app.rs`: the command. It copies the three demo boards to `C:/kelvin-build/bench/boards` only when a folder is absent. It copies through a `.partial-<pid>` folder and a rename, because the other scoreboard agent uses the same folder. Each run works on a copy in the scratch folder, because the app writes files next to a design. Child processes get `WGPU_ADAPTER_NAME` (`4070` or `UHD`) and `RUNE_GPU_LOG=1`, and `KICAD_CONFIG_HOME` and `KICAD_CACHE_HOME` are removed (rule of `AGENTS.md`).
- App start and board open: `kelvin-app [project] --size 1440x900 --scale 1 --snap <png> --first-pixels`, 5 runs on each adapter. The time is the wall time from the spawn of the process to rune's `rune-first-pixels` line (the first frame is drawn and read back offscreen). The split of the board open comes from the app's own lines: `opened: engine, first sheet scene, board scene`, `connectivity`, `first full frame ..., board upload`, and the first-pixels JSON (`frame_cpu_ms`, `readback_ms`, `gpu_init_ms`).
- New app output: `kelvin: first frame N ms after start` (the first frame of any kind, also with no board, in `ShellCompositor`), and `board upload` on the `first full frame` line (the time of `Renderer::sync` of the board canvas, `canvas::Timing::upload_cpu_ms`).
- Scene build alone: the `pcb_bench` example (it now also prints the file read and parse time, the connectivity time, and wgpu's adapter list), 3 runs with 2 builds each. Schematic scene build: `sch_snap --time` on each sheet of the jetson root schematic, 3 runs.
- Gesture frame times on jetson, on both adapters: scripts that the command writes, at 120 frames per second and 1440x900. Pan (6 middle-button drags), zoom step (12 wheel steps), zoom to fit (5 cycles of 3 steps and Shift+1), click (15 clicks 0.7 s apart), drag of one footprint, window resize (6 resizes). Each gesture gives at least 243 frames in its windows. The windows and the trace reader are those of `xtask/src/frame_times.rs` (now `pub(crate)`, with the new `Action::Drag`). The frame time is the CPU time of the headless frame from the trace. A second row gives the canvas GPU timer over the whole run, from the app's `canvas:` summary lines.
- Drag of one footprint: the new scene `bench-drag` selects the footprint with the most pads and starts the move tool (`tools::bench_drag_scene`). The script moves the pointer on a circle, one event per frame, for 300 frames. Checked by eye on `pic_programmer`: P3 follows the pointer, and the live courtyard check marks it red.
- Memory at rest: `--realtime --fps 30 --frames 3600`, the working set of the process (from `tasklist`) 1.5 s after the `first full frame` line. The command then stops its own child process through its handle.
- `interactive_bench_first_presented_frame_on_both_adapters` (`crates/app/src/interactive_bench.rs`, `#[ignore]`): opens real windows of the `perf` app, with no board and with jetson, 3 times on each adapter. It prints the app's `first frame` and `first full frame` times and the wall time from the spawn.

## Findings of the first runs

- Clicks 0.25 s apart are double clicks: rune's double-click interval is 0.5 s (`vendor/rune/src/runtime.rs:1160`). In the first run, single click frames took 5.6 to 24.9 s on jetson. The fixture `xtask/fixtures/frame-times/click.json` of `cargo xtask frame-times` puts clicks 0.4 s apart, so it measures double clicks too. The new script puts them 0.7 s apart.
- The first run read no working set on the RTX card for jetson and vme-wren: the realtime run ended before the rest time, because the board load took longer than the run. Fixed with a long run and a stop after the sample.

## Results of the committed run (2026-11-29, measured from `e91b4687f`, 1 `cargo`/`rustc` process at the start)

`docs/speed/scoreboard-app.md` holds the full table. Over the bar:

- Click on jetson: frame CPU max 22,937 ms (RTX) and 24,511 ms (UHD 770). The slow frames come about 83 ms after a click (its release), with the clicks 0.7 s apart, on both adapters. 5 of the 15 clicks took 2.8 to 24.5 s. The p95 is 9.5 ms on the RTX card.
- Every gesture on the UHD 770: the canvas GPU time is 72 to 77 ms at p50 (scene pass about 49 ms, UI and composite 23 to 28 ms). That is about 13 frames per second.
- On the RTX card: pan frame CPU p50 7.3 ms, p95 10.0 ms; drag of one footprint p50 8.5 ms, p95 12.7 ms; the max of zoom step, zoom to fit and resize is 8.6 to 9.4 ms. The GPU max of each run (52 to 60 ms) comes from the frames of the board load.
- On the UHD 770: zoom to fit frame CPU p95 20.8 ms, max 54.3 ms.

Open jetson to first frame: 6,073 ms (RTX), 7,665 ms (UHD 770). The split on the RTX card: engine open 2,120 ms (the board parse alone is 553 ms in `pcb_bench`), board scene build 2,495 ms, first frame CPU 732 ms, GPU init 289 ms, GPU upload 128 ms, schematic scene 37 ms. Connectivity (991 ms) runs on its own thread beside the scene build. vme-wren is slower than jetson: 11,901 ms (scene build 5,470 ms, connectivity 4,204 ms).

## Not measured, and why

- The first presented frame in a real window and the present mode need the desktop session. The agent runs in session 0. The ignored test above prints them. The present mode is `AutoVsync` unless `RUNE_PRESENT_MODE` is set (`vendor/rune/src/window.rs:735`).
- The GPU time of each frame in the window of a gesture: the canvas timer reads back late and its summary covers the whole run. The GPU rows are over the whole run, including the frames of the board load.
- KiCad's frame times: they need the KiCad GUI on the desktop (the brief, "Measurements that need the desktop").
