# Brief: the speed phase

This brief is for the orchestrator session that starts after correctness is 100 %. That session reads only the repository. The user's words of 2026-11-23: "after correctness is 100% autonomously it should be working on MAXXING speed. but smartly. like the fable orchestrator finds gains and tells sonnet agents to implement them innit? like it should feel insane." and "use more GPU stuff, etc and be literally obliterating everything." After the speed phase the user directs the deep polish.

Read `AGENTS.md` and `docs/handoff.md` first. The safety rules stay: the user's files, the session boundary (rule 31), the network rule, the disk floor of drive C, every child agent on `claude-sonnet-5-5`, at most fifteen child agents.

## The rulings (the relay, 2026-11-23 19:42)

1. **A speed change does not change a result.** No file that Kelvin writes, and no number or order in an output, differs after it. The full gates on the whole corpus prove it for each change: `cargo xtask roundtrip`, each `cargo xtask oracle <kind>` that the change can reach, and the test suite.
2. **Measure first.** The scoreboard is one table: Kelvin's optimized build against KiCad 10.0.8, on the same corpus boards and the same jobs. Each note to the relay gives the five worst ratios. The benchmark set is in the next section.
3. **The orchestrator finds, the lanes build.** The orchestrator profiles and writes a ranked list of items (the expected gain, the files, the proof). A lane builds one item. An item merges when the benchmark shows the gain and the gates give identical results.
4. **Where to look, in this order.** (a) More cores, with a fixed order of results. (b) Caches and incremental updates. (c) Data layout and allocation. (d) The renderer and the scene build on the GPU: culling, level of detail, instancing, compute. (e) GPU compute for engine work only where the integer result is exact. (f) The split of the engine crate, early: it is 490,000 lines in one crate, and it sets the time of every edit loop.
5. The targets: the relay gives them to the new session (its message of 19:47 replaced this point).
6. **A new dependency** follows the code rule of `AGENTS.md`: only when the standard library and the present dependencies cannot do the job in a few lines, and GPL-3-compatible. `rayon` is not a dependency today.

## The first work: the five speed rows

These rows left the correctness target on 2026-11-23 19:50 (the relay's ruling). They are `partial` in the ledger with their measured numbers (lane shell wrote them; stream `app-wire` and `app-tools` in `docs/parity`):

- `Select item(s): click frame time`
- `Board painter: scene build time` (`BoardScene::build` took 2.5 to 3.2 s on `jetson-agx-thor-baseboard`)
- `Rendering: GPU culling for the UHD 770`
- `Rendering: per-layer primitive limit` (the limit with its overflow report exists since `ece6b5191`)
- `Rendering: level of detail for the whole-board view`
- and the measured part of `Window resize: frame time`, of the present mode and of the adapter choice.

`python C:/kelvin-build/next-rows.py shell` lists them. Two rows of lane checks are speed work too: `DRC engine: Interactive courtyard clearance (live during move)` (the query is not cached over the moves: about 0.5 s a move on a board of 1,100 to 1,500 footprints in the debug build) and `DRC engine: cache the courtyard conflicts over the moves of the move tool` (not measured in an optimized build).

## The benchmark set

The relay's list: file open; zone refill; DRC; ERC; connectivity; each `kicad-cli` export; app start; scene build; the frame time of pan, zoom, click and drag on both GPUs (RTX 4070 Ti and the UHD 770); memory at rest.

What exists:

- `cargo xtask frame-times` (`xtask/src/frame_times.rs`): frame times of the board canvas for zoom step, pan, zoom to fit, window resize and click.
- The example `pcb_bench` of the render crate and the GPU timing API (commit `ece6b5191`, lane shell).
- Every `cargo xtask oracle <kind>` gate runs the same job in Kelvin and in `kicad-cli` on the corpus. None records the two times yet. The cheapest scoreboard: make the gate programs write the wall time of each side per file (the `kicad-cli` call is in one place, `xtask/src/kicad_cli.rs`), and sum per job kind.

What does not exist: a benchmark of file open, zone refill, DRC, ERC and connectivity as one command; app start time; memory at rest; any measurement of the KiCad GUI (KiCad's frame time needs the desktop session: the relay runs such a test, an agent does not).

## What is measured

- **Frame times** (2026-11-21, `dev` `343771dd`, release build, `jetson-agx-thor-baseboard`, RTX 4070 Ti, 8 runs each, while 5 to 24 compiler processes of the lanes ran; logs `C:/kelvin-build/gates/r79-frame-times.log` and `r79-frame-times-2.log`): zoom step p50 3.3 to 4.6 ms, p95 4.4 to 7.1 ms (before the zoom cure: 190 to 1,500 ms a step); pan p50 3.5 to 4.5 ms, p95 4.3 to 9.1 ms; zoom to fit p50 4.2 to 5.3 ms, p95 4.9 to 6.7 ms; window resize p50 12.0 to 20.0 ms, p95 15.7 to 25.6 ms, maximum 56 ms; click p50 3.3 to 5.2 ms, p95 over 8.33 ms in some runs. The bar of the rows is one frame at 120 Hz: 8.33 ms. Resize, click and the p95 of pan are over it. Nothing is measured on the UHD 770.
- **Scene build:** `BoardScene::build` 2.5 to 3.2 s on `jetson-agx-thor-baseboard`. The geometry does not depend on the zoom since the cure (`Scene::insert_lod`, `coverage.wgsl`): a zoom step changes only the camera.
- **Clipper2 port** (`engine::geom::clipper`): offsets run at about half the speed of the C++ library on random input. The oracle `tools/clipper-oracle` ran 59,560 cases with 0 mismatches; use it as the proof for each change there.
- **The linker** (2026-11-23 19:26, incremental debug build, one-line engine change): `cargo te` with `link.exe` 59.0 s and 45.8 s, with `rust-lld.exe` 45.7 s and 43.3 s; `cargo build --bin kelvin-app` with `link.exe` 40.7 s and 48.1 s, with `rust-lld.exe` 42.3 s and 55.6 s. A change of the linker forces a full rebuild (156 crates and 166 s for the engine tests; 233 to 337 crates and 4 to 7 minutes for the app). No gain: `.cargo/config.toml` is unchanged.
- **The edit loop:** an engine edit reaches a test result in 35 to 52 s in the debug profile on drive C (55 s on drive D; 15 minutes in the release profile). The cause is the size of the engine crate, not the linker. The engine has 490,000 lines, the app 162,000.
- **The machine:** drive D is a hard disk and was the bottleneck on 2026-11-23 (queue length 5.7 against 0.2 on drive C); the corpus and the oracle output are on it (`D:/kelvin/ref`, `D:/kelvin/oracle`). Put the benchmark boards on drive C for the measurement, or the disk hides the result. Memory is the tight resource for parallel builds.

## One thread in Kelvin, many in KiCad

KiCad uses its thread pool (`GetKiCadThreadPool`, `common/thread_pool.cpp`) in these files of 10.0.8: `pcbnew/zone_filler.cpp`, `pcbnew/zone_utils.cpp`, `pcbnew/board.cpp`, `pcbnew/files.cpp`, `pcbnew/tracks_cleaner.cpp`, `pcbnew/footprint_info_impl.cpp`, `pcbnew/footprint_library_adapter.cpp`, `pcbnew/connectivity/connectivity_algo.cpp`, `connectivity_data.cpp`, `topo_match.cpp`, `pcbnew/drc/drc_engine.cpp`, `drc_cache_generator.cpp`, `drc_creepage_utils.cpp` and the DRC test providers `connection_width`, `copper_clearance`, `disallow`, `misc`, `sliver_checker`, `solder_mask`, `track_angle`, `track_segment_length`, `zone_connections`, `eeschema/connection_graph.cpp`, `eeschema/sch_base_frame.cpp`, and the ray tracer (`render_3d_raytrace_base.cpp`).

Kelvin's engine starts threads in two places only (a search of 2026-11-23): `crates/engine/src/pcb/connectivity/algo.rs` (the zone layers of the connectivity build, at most 8 threads) and `crates/engine/src/library/manager.rs` (library loading). The render crate has `crates/render/src/parallel.rs` and the ray tracer. So the zone filler, every DRC test provider, the DRC cache generator, the ERC connection graph, the triangulation caches at board load and the track cleaner run on one thread in Kelvin and on all cores in KiCad. This is the first place to look (ruling 4 a). KiCad's results there do not depend on the thread count where it sorts after the join; keep KiCad's order of results exactly, and prove it with the gate of the row.

## The build profile for measurements

`Cargo.toml` has the profile `perf` (inherits `release`, `opt-level = 3`, no LTO, no debug info, no incremental compilation). Measure with it: `cargo build --profile perf`, in a build directory of its own (`C:/kelvin-build/target-perf`), one such build at a time. Do not measure the debug profile: its numbers do not order the items correctly. Before a measurement, no lane build runs, or the note says how many compiler processes ran. A cold `perf` build of the workspace takes about 15 to 20 minutes on this machine and about 10 GB; the floor of drive C applies.

What the phase needs before it can start: the `perf` build directory on drive C (about 10 GB over the floor), the benchmark boards copied to drive C, the two times in the gate programs, and a quiet machine for each measurement.
