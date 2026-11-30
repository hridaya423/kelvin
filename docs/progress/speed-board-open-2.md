# Progress: board open, second stage (stream `speed-board-open-2`, item A29)

Branch `speed/board-open-2` from `dev` `27bf14e26`. Build directory `C:/kelvin-build/target-speed-open` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-open` (tools in `t7/`), run output `D:/kelvin/build/run-speed-open`. Start binaries: `D:/kelvin/build/run-speed-open/b0` (`kelvin-app.exe`, `pcb_bench.exe`, `pcb_snap.exe` of `27bf14e26`); final binaries: `f1` (of `a3d4d2144`); traced builds: `b0t` (start), `c1t` (cut 1).

## Tools

A25's tools, copied to `C:/kelvin-build/tmp-speed-open/t7/` with the paths changed (`trace.py`, `openrt.py`, `early.py`, `snaps.py`, `pxallb.sh`, `px2b.sh`, `pixdiff.py`, `mem.py`).

- `traces-b0.patch`: A25's app trace marks (`a25/app-traces.patch`) and a timing line per pipeline group of `Renderer::with_limit` and `prepare_targets` (`kgroup <name> <start> -> <end>`, milliseconds after the start of the renderer). Not committed. Apply it with `git apply`, then run `ALL=1 python t7/trace.py <app> <4070|UHD> <board> --realtime --fps 120 --frames 600`.
- `cb.sh` and `wait.sh`: a cargo command as a detached process with a log (`t7/cargo.log`) and an exit file. Reason: a cold `perf` compile of the engine crate alone took longer than the 590 s limit of a foreground command, and a killed rustc starts from zero.

## What the start code spent (traced, RTX 4070 Ti, pic_programmer, 4 `cargo`/`rustc` beside)

| Step | Time |
| --- | --- |
| board renderer (`Renderer::new` and `prepare_targets`) | 570 ms after the device exists |
| of which the pipeline groups on 14 threads | 465 ms; the two prim vertex shaders take 410 to 460 ms each in FXC, every other group under 130 ms |
| of which the composite and board pipelines (after the groups, not beside them) | 98 ms |
| the sheet renderer right after it, on the same device | 10 ms (wgpu-hal's shader cache in memory hits) |

So the FXC compile was almost the whole cost of the renderer. The pipeline state objects themselves cost about 10 ms.

## Cut 1: FXC bytecode in a disk cache (`6e7756bf4`)

- `wgpu-hal` is vendored from Rune's pinned revision (`vendor/wgpu-hal`, the same files as Rune's `vendor/wgpu-hal` at `eb5ae6c9`; `Cargo.toml` patches it by path instead of by git). The only change: `src/dx12/shader_disk_cache.rs` (new) and four lines in `compile_fxc` of `src/dx12/shader_compilation.rs`.
- Before FXC runs, `compile_fxc` looks for a file in the cache folder; after a successful compile it writes one. The file name is a 128-bit hash of the key; the file holds the whole key (format tag, path, size and write time of `d3dcompiler_47.dll`, target, entry point, label, compile flags, the whole HLSL source), then the DXBC bytecode, then a checksum of both. A file whose key differs, whose checksum fails, or whose code does not start with `DXBC` is ignored, and the compile runs and writes the file again. A write goes to a `.part` file and is renamed into place.
- The folder is `<user cache>/kelvin/10.0/shaders` (beside the 3D mesh cache `kelvin/10.0/3d`; `KICAD_CACHE_HOME` moves it as it moves the other caches). `kelvin-app`'s `main` sets it (`kelvin_render::keep_compiled_shaders_in`). Tests and the render examples (`pcb_snap`, `pcb_bench`) do not set it and compile as before, except the one test below.
- Size: 26 files, 516 KB on the RTX 4070 Ti; 31 files after a UHD 770 run (5 shaders give other HLSL there).
- Why it is safe for the pictures: the cached bytes are FXC's own output for the same key, so the pipeline gets the same bytecode as after a compile. Proof: the test `headless::tests::a_picture_is_the_same_without_a_shader_cache_with_a_kept_one_and_with_a_damaged_one` (`a3d4d2144`) renders a scene with no cache, from the kept files, and after it damaged every file (truncated, one code byte flipped, the checksum flipped): the three pictures are equal, a picture from the cache leaves the files unchanged, and the repaired files equal the first ones byte for byte.

Effect (traced, warm cache): the board renderer 531 → 31 ms on the RTX 4070 Ti (pic_programmer), 501 → 27 ms on the UHD 770.

## Results, start `27bf14e26` → final `a3d4d2144`

Open to the first full frame, `openrt.py` (`--realtime --fps 120`, the window path; milliseconds after the process start), medians of 3 interleaved runs, warm shader cache. The machine was not quiet: other agents' builds ran beside every measurement (the count of `cargo`/`rustc` processes is in the table). The noise on the large boards is larger than the gain there.

| Case | RTX start | RTX final | UHD start | UHD final | `cargo`/`rustc` beside | Target RTX / UHD |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| jetson board | 3,130 | 2,444 | 1,617 | 1,462 | 4 to 6 | 1,000 / 1,500 |
| vme-wren | 3,518 | 3,674 | 3,265 | 3,376 | 4 to 6 | 1,000 / 1,500 |
| video | 953 | 467 | 1,037 | 621 | 4 to 9 | 400 / 400 |
| pic_programmer | 982 | 370 | 806 | 265 | 2 to 6 | 400 / 400 |
| jetson schematic (project without its board file) | 1,208 | 539 | 795 | 370 | 2 to 6 | 400 / 400 |

Logs: `D:/kelvin/build/run-speed-open/openrt-4070.log`, `openrt-UHD.log`. A25's numbers on a quieter machine for the same start code: jetson 1,611 / 1,567, vme-wren 2,484 / 2,598.

Met: pic_programmer on both adapters, the jetson schematic and video on the UHD 770, jetson under 1,500 ms on the UHD 770 (median 1,462; one run 1,531).
Not met: jetson and vme-wren under 1,000 ms on the RTX 4070 Ti and vme-wren under 1,500 ms on the UHD 770; video (467) and the jetson schematic (539) on the RTX 4070 Ti; no UI-thread frame over 16.7 ms during the open (the install frame is unchanged: 86 to 238 ms RTX on jetson, 70 to 180 ms UHD, at this load).

On the RTX 4070 Ti the device itself is ready only at 300 to 470 ms after the process start (Rune's `gpu init` 265 to 300 ms on a light load; 150 to 160 ms on the UHD 770), so a small board cannot reach the picture under about 350 ms there without a faster device start, which is Rune's code.

Timeline after (traced, `c1t`, jetson, RTX 4070 Ti, 4 `cargo`/`rustc` beside): open start 34, renderer 399 → 434, engine opened 554, scene build 558 → 1,412, hit index → 1,526, connectivity applied → 1,602, board upload → 1,735, install 1,745 → 1,794, first full frame 1,817. On the UHD 770: renderer 177 → 234, engine opened 483, scene build 487 → 1,069, hit index → 1,154, connected → 1,219, upload → 1,355, install → 1,401, first full frame 1,449.

## Proof (final `a3d4d2144` against the start `27bf14e26`)

- `px` (`t7/pxallb.sh`, A25's 60 `pcb_snap` pictures, both adapters): 0 different pixels in each of the 60. Log: `D:/kelvin/build/run-speed-open/px7.txt`. `pcb_snap` does not use the disk cache; this proves the vendored wgpu-hal compiles as Rune's did.
- App snapshots (`t7/snaps.py`, A22's 14 cases, jetson 1440x900; the final ran with the shader cache emptied first, so its first case compiled and wrote the cache and the other 13 loaded from it): RTX 0 different pixels in each of the 14. UHD 0 in 13; `drag` 43 pixels, where the start program differs from itself by 78 pixels on the same case (a second final run differs from the first by 52, and from a second start run by 69): the known UHD noise. Judged by eye: `f1-4070/board.png`, `f1-UHD/find.png`. Files: `D:/kelvin/build/run-speed-open/snaps7`.
- Early input (`t7/early.py`, the same click, hover and Cmd+F at 0.5 s, 2.0 s and 6.0 s, `--realtime`): 0 different pixels between the three, on both adapters. Files: `D:/kelvin/build/run-speed-open/early7`.
- Scene digests: not run. This branch does not change the scene, the painter or the engine (`git diff 27bf14e26 -- crates/render/src/scene.rs crates/render/src/pcb crates/engine` is empty); the 60 `px` pictures and the 14 snapshots cover the pictures.
- Saved files: no change in a writer.
- Tests: see the section "End proof".

## Tried and not done

- **The scene build right after the parse** (A25's cause 2). `Design::new` calls `build_connectivity(&mut board)`, so the board that the scene paints today is the board after the connectivity build. A scene painted from the board right after the parse can differ, and the identical-result rule forbids it unless that is proven for every field the painter reads. Also, the scene needs the layer visibility (project local settings after `set_legacy_view`) and the board drawing sheet (after `sync_embedded_sheets` and `resolve_drawing_sheets`), which `Engine::open` sets after the join, in A26's file. Not done in this item; the expected gain is about 330 ms on jetson.
- **Sharing the zone triangulation between the engine and the scene.** They are two different algorithms: the engine's port of KiCad's triangulation (`cache_zone_triangulations`, used by the connectivity build) and `earcut` in the scene encoder (`encode.rs`). Sharing would change the scene's triangles and so the pixels. Not done.
- **The hit index after the first frame.** `Scene::index` is already lazy (`OnceLock`); `Pcb::rebuilt` forces it (`build_hit_index`, 85 to 114 ms) before the connectivity marks. `HitIndex::query` returns a sorted, deduplicated set and `hits` filters by exact geometry, so a later build gives the same hits. Moving the build off the board thread needs the scene on two threads (a clone with its `Arc` vectors, then a transplant of the `OnceLock` into the canvas scene: `scene.rs`, A28's file). Not done for lack of time; expected gain 85 to 114 ms on jetson.
- **Only the pipelines of the first frame, the rest after it** (lit, tint, image: 23 of 39 pipelines). With the disk cache all pipelines together take 27 to 31 ms, so it is not worth the code. It would still help the first run after a shader change (cold cache).

## What remains (next stage)

1. The scene build right after the parse (above), with a proof that the painted board fields do not change in `build_connectivity`.
2. The hit index off the path of the picture (above).
3. The board upload (133 to 140 ms on jetson, serial after the connectivity marks): write the layer buffers from several threads.
4. The install frame (70 to 240 ms): split it over frames.
5. Rune's device start on the RTX 4070 Ti (265 to 300 ms of `gpu init`), outside Kelvin's code.

## End proof

- `cargo check --profile perf --workspace --all-targets`: passes (exit 0).
- `cargo test --profile perf -p kelvin-app --bin kelvin-app --no-fail-fast`: 1,527 passed, 1 failed (the known `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 24 ignored.
- `cargo test --profile perf -p kelvin-render`: 82 passed (80 before, the new cache test, and one more test that came with `dev`).
- `cargo test --profile perf -p kelvin-engine --lib core::`: 804 passed, 2 ignored. The branch does not change `crates/engine`.
- `cargo run --profile perf --bin xtask -- comments`: 0 forbidden.
- `px` 60 of 60, snapshots 14 of 14 on the RTX 4070 Ti and 13 of 14 on the UHD 770 (`drag`: noise, above), early input 3 of 3 on both adapters.
