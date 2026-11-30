# Progress: Rune's UI pass, third part (stream `speed-ui-pass-3`, item A18)

Branch `speed/ui-pass-3` from `dev` `2bfffb086`. Build directory `D:/kelvin/build/target-speed-rune` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-rune`, run output `D:/kelvin/build/run-speed-rune`. All code changes are in `vendor/rune` (recorded in `vendor/rune/KELVIN-CHANGES.md`). No change in `crates/`.

## Commits

| Commit | Change |
| --- | --- |
| `e2e568cdf` | Kept regions redraw only the changed pixels; the region check copies and allocates nothing; layer composites draw inside their content; the cull uses both bands of a rounded rectangle. |
| `caeb9b882` | Unchanged shadows of the window's pass are drawn from their kept 32-bit float colours. |
| `c97c1e4d0` | Plain rectangles join the shadows. |
| `745c8fce9` | Segments (the grid) join; kept instances are found by their bytes; a large layout waits for 8 still frames; fills over zero quads, copies in blocks. |
| `0b45ecc9c` | This progress file and the Rune change list. |
| `443286c6a` | The kept texture is used only on an integrated adapter. A discrete adapter draws those instances with the uber shader again. |

Decision for `443286c6a`: on the RTX 4070 Ti, the kept texture made the drag slower than the start commit (see the RTX drag rows below). The UHD 770 gains on every gesture. Rune reads the adapter type once, from `wgpu::Device::adapter_info()`, when it builds the renderer.

## The items of the brief, and the decisions

1. **Properties panel during a drag.** Measured first: during the `bench-drag` loop the right panel's kept region had no damage on any frame (probe `KPROBE_REGIONS`, 240 frames), so the panel is not what costs in a drag. KiCad agrees: the move tool posts `EVENTS::SelectedItemsMoved` on each motion (`pcbnew/tools/edit_tool_move_fct.cpp:1213`), and `PROPERTIES_TOOL` does not listen to that event (`common/tool/properties_tool.cpp:41-46`); it posts `SelectedItemsModified` only when the drag starts (line 1353). The cost was the drag overlay: a layer scope of the whole canvas (1440x872) holding 66 small triangles, composited over 1.26 Mpx each frame. Decision: no change to the panel or the move tool. The layer composite draws inside a scissor on its members' edges (`content` in the layer plan); a zero texel leaves the target as it is. The status bar's kept region now redraws only its changed coordinate text (about 100x12 pixels, not 1436x24).
2. **Shadows of the bars over the board.** Kept as 32-bit float colours (`render/replay.rs`). Proof of equality: the frame pass's blend is `src + dst * (1 - src.a)` (premultiplied source-over); the fill draws the instance with the same uber modules, the same instance bytes, the same globals and projection, into a target of the window's size, so every pixel is shaded at the same coordinates; `Rgba32Float` stores the shader's 32-bit output exactly and `textureLoad` returns it exactly, so the blend unit gets the same `src` and the same `dst`. A pixel of the replay quad outside the uber quad holds zero, and a zero source leaves the target as it is. The only assumption is that the driver computes the same 32-bit output for the same DXBC whatever the target format; the snapshots below show it on both adapters.
3. **Grid dots.** 3,082 segment instances of about 28 pixels each: the cost (about 0.5 ms, measured with `KPROBE_SKIP=3-3085`: pan UI pass 3.6 against 3.1 ms) is per instance, not per pixel. A tiled pattern in a shader cannot give equal pixels: each dot's position is rounded from `f64` to `f32` on its own (`grid_view.rs`), not on a regular `f32` lattice. Done instead: when the grid does not change (click, drag), its dots are drawn from kept colours, in one instanced draw of a small shader. During a pan or a zoom step the grid moves on each frame and draws as before.
4. **A cheaper shader for plain rectangles and shadows.** FXC is on this machine (`C:/Program Files (x86)/Windows Kits/10/bin/10.0.26100.0/x64/fxc.exe`), and wgpu compiles WGSL with it offline. A second pipeline that computes rectangles and shadows again cannot be shown bit-equal: different compiled code can round differently. Done instead: the replay pipeline (`render/replay.rs`, WGSL compiled by wgpu at run time, no precompiled DXBC) returns the kept values and computes nothing.
5. **Allocations.** See the table below: Rune's `prepare` allocated 31 to 32 times a frame at the start commit and allocates 0 now (p50) on pan, drag and click.
6. **The empty pass and the board composite.** The board composite is not a copy: `crates/render/src/shaders/composite.wgsl` blends the board's layers with their tones in that pass, and it is the board renderer's (out of scope). The UI and the composite already share one pass (`draw_with` calls the canvas hook inside the frame pass); the kept regions and the fills are other passes only on frames with a change. Nothing to join.

## Tools

As in `docs/progress/speed-ui-pass-2.md`, in `C:/kelvin-build/tmp-speed-rune/tools/`: `loop.py`, `split.py`, `snaps.py`, and `mem.py` (the working set at rest, start against final). Programs under `D:/kelvin/build/run-speed-rune/`: `start/` (start commit), `final/` (`745c8fce9`), `gated/` (`443286c6a`), `probe-atlas/` (prints each kept atlas), `s7/` and `p7/`..`p11/` (probe builds with `--features rune/frame-profile` and a counting allocator; `s7` is the start renderer with the same probes). The probe patches are in `D:/kelvin/build/run-speed-rune/probe-files/` (never committed).

## UI pass, start against final, back to back

Method: `loop.py` on jetson, 1440x900, scale 1, 120 fps, with these counts: pan 6, drag 240 (`bench-drag` scene), click 10, and zoom 12. Programs: `start/` (`2bfffb086`) and `final/` (`745c8fce9`), with plain builds and no probes. Each pair of runs is back to back, and the number in brackets is the count of `cargo`/`rustc` processes beside the run. "UI GPU" is the `ui+composite gpu` p50 of the app's canvas line. It includes the board composite of about 0.65 ms, which belongs to the board renderer. "Frame CPU" is the frame cost in the gesture windows, as p50 / p95.

| Adapter | Gesture | UI GPU p50, start → final (ms) | UI GPU p95, start → final (ms) | Frame CPU p50 / p95, start → final (ms) | Processes |
| --- | --- | --- | --- | --- | --- |
| UHD 770 | pan | 4.26 → 1.67 | 9.94 → 6.13 | 9.49 / 39.70 → 7.67 / 10.74 | 4, 4 |
| UHD 770 | drag | 5.32 → 1.87 | 10.52 → 2.39 | 10.48 / 17.57 → 11.79 / 17.70 | 3, 3 |
| UHD 770 | click | 4.24 → 1.69 | 11.63 → 7.11 | 2.40 / 13.81 → 3.35 / 19.37 | 7, 5 |
| UHD 770 | zoom step | 3.17 → 1.52 | 10.88 → 6.22 | 1.88 / 7.59 → 2.43 / 4.70 | 3, 5 |
| RTX 4070 Ti | pan | 0.129 → 0.123 | 1.16 → 1.20 | 6.24 / 7.96 → 6.61 / 8.75 | 5, 5 |
| RTX 4070 Ti | drag | 0.83 → 1.27 | 4.44 → 3.63 | 11.77 / 17.53 → 12.95 / 19.99 | 6, 7 |
| RTX 4070 Ti | click | 0.59 → 0.46 | 1.36 → 1.64 | 1.84 / 4.86 → 2.59 / 9.57 | 7, 7 |
| RTX 4070 Ti | zoom step | 0.317 → 0.310 | 0.87 → 1.66 | 1.61 / 2.52 → 1.94 / 3.68 | 7, 7 |

I repeated the RTX drag with final and start alternating (5 to 8 processes beside it). Final gave 1.276 and 1.255 ms UI GPU p50, and start gave 0.640 and 0.974 ms. The replay made the RTX drag slower, so `443286c6a` turns it off on a discrete adapter.

### RTX 4070 Ti with the gate (`443286c6a`, program `gated/`), back to back

| Gesture | UI GPU p50, start → gated (ms) | UI GPU p95, start → gated (ms) | Frame CPU p50 / p95, start → gated (ms) | Processes |
| --- | --- | --- | --- | --- |
| pan | 0.121 → 0.117 | 0.75 → 0.54 | 6.52 / 8.05 → 6.46 / 8.32 | 4, 4 |
| drag | 0.677 → 0.569, 0.401 | 2.10 → 1.58, 0.63 | 11.64 / 18.47 → 12.45 / 18.60, 10.15 / 16.21 | 2, 2, 2 |
| click | 0.246 → 0.211, 0.169 | 0.79 → 0.61, 0.48 | 1.60 / 4.77 → 1.45 / 4.51, 1.49 / 4.93 | 2, 2, 2 |
| zoom step | 0.120 → 0.150 | 0.72 → 0.80 | 1.27 / 2.32 → 1.51 / 2.37 | 4, 2 |

On the UHD 770 the gated program takes the same path as `745c8fce9`. The drag UI GPU p50 is 1.90 ms (gated) against 1.87 ms (final), back to back, with 2 processes beside each run.

The parts of the UHD UI pass, from the probe builds (`frame-profile`), back to back, with 2 to 7 processes beside each run:

| Gesture | Start (ms) | After `e2e568cdf` (p7) | After `745c8fce9` (p10/p11) |
| --- | --- | --- | --- |
| pan | 4.28 | 2.12–2.20 | about 2.1 |
| drag | 5.40 | 2.36 | 1.89–1.93 |
| click | 4.24 | 2.18 | 1.67–1.74 |
| zoom step | 2.09 | 1.43–1.8 | 1.18–1.53 |

Where the time went:
- Drag: a layer scope of the whole canvas (1440x872) held 66 triangles and composited over 1.26 Mpx on each frame. The layer scissor removed it.
- Click and the status bar: the kept regions redrew the whole region. Now they redraw only the changed pixels.
- The grid: about 0.5 ms (`KPROBE_SKIP=3-3085`). It comes from the replay on click and drag only.

## Allocations per frame

I counted with a counting global allocator in the probe builds (`s7` is the start renderer with the same probes, and `p7` is after `e2e568cdf`). The figures are p50 per frame in the gesture windows.

| Part | Start (s7) | Final (p7..p11) |
| --- | --- | --- |
| Rune `prepare` (pan, drag, click) | 31–32 | 0 |
| Draw part (wgpu recording and Kelvin's composite) | about 56–66 | about 56–66 |
| Whole frame, pan | 6.8k | unchanged |
| Whole frame, drag | 22k | unchanged |
| Whole frame, click | 268–299 | unchanged |

Most allocations of the whole frame come from the app's view build in `crates/app`, which is out of scope. The draw part is wgpu's command recording. A15's progress file says "0 allocations"; that counter had no allocator installed, so it always read 0. This is a surprise, and the evidence is the `s7` run.

## bench-app (`745c8fce9`, before the gate)

I ran `bench-app` once, on `745c8fce9`. The gate came after that run, so the RTX rows below are from before the gate. The loop table above has the gated numbers.

Run 09:36–09:48 on 2026-11-30, with 6 `cargo`/`rustc` processes at the start. The copies are `D:/kelvin/build/run-speed-rune/scoreboard-app-final.md` and `.json`. `docs/speed/scoreboard-app.*` on this branch is not changed.

| Gesture | UHD canvas GPU p50 / p95 / max (ms) | UHD UI part p50 (ms) | UHD frame CPU p50 / p95 / max (ms) | RTX UI part p50 (ms) |
| --- | --- | --- | --- | --- |
| pan | 10.5 / 18.7 / 46.5 | 1.41 | 8.6 / 10.4 / 104.1 | 0.14 |
| zoom step | 1.1 / 13.0 / 34.8 | 1.07 | 2.0 / 3.6 / 92.1 | 0.13 |
| zoom to fit | 1.5 / 17.2 / 33.2 | 1.53 | 3.8 / 4.4 / 4.9 | 0.10 |
| click | 1.7 / 4.0 / 40.0 | 1.71 | 2.9 / 10.7 / 51.3 | 0.43 |
| drag | 5.7 / 7.9 / 14.3 | 1.89 | 13.6 / 21.1 / 114.6 | 0.64 |
| resize | 2.3 / 12.1 / 51.1 | 2.32 | 3.9 / 4.7 / 103.8 | 0.24 |

The stale `xtask.exe` of A15 wrote this scoreboard into A15's worktree (`C:/Users/mukes/.t3/worktrees/kicadrust/t3-1c8f60a2-3b95d215e042b0ce/docs/speed/`), not into mine. I copied the result out and restored both files there with `git checkout --`. This is a surprise: `bench-app` writes to the worktree of the `xtask` binary that runs.

### Memory at rest, start against final

The method is the one of `bench-app`: launch with `--realtime --fps 30 --frames 3600`, wait for "kelvin: first full frame", rest, and read the working set (`tools/mem.py`, back to back, 2 to 4 processes beside it).

| Adapter | Rest | Start (MB) | Final (MB) |
| --- | --- | --- | --- |
| UHD 770 | 1.5 s | 2,084, 2,086, 2,084 | 2,314, 2,312, 2,317 |
| UHD 770 | 8 s | 1,921, 1,923 | 2,102, 2,096 |
| RTX 4070 Ti | 1.5 s | 1,490, 1,487 | 1,492, 1,490 |

**The replay costs 180 to 230 MB on the UHD 770.** On that adapter the GPU memory is system memory, so it counts in the working set. The loaded modules are the same 62 in both programs. A probe build printed each kept atlas on jetson. Two layouts during the startup frames were 1440x1911 (5 instances) and 1440x1820 (202 instances). The settled layout was 1440x4963 (2,362 instances, 119 blocks, 49 fills), which is 114 MB in `Rgba32Float`. The fill scratch is 20.7 MB while a fill is pending. The large atlas has two causes. First, a panel's shadow is kept over its whole reach, and the panel covers most of that area. Second, the shelf packer places the blocks in slot order.

## Proof

The final program is `gated/` (`443286c6a`). I repeated the whole proof on it:

- Snapshots, A15's 11 cases, start against gated:
  - RTX 4070 Ti: 0 different pixels in each of the 11 cases.
  - UHD 770: 0 different pixels in 10 cases. `drag` differs from start in 247 pixels (bounding box 681..764, 396..511). It differs from `745c8fce9` in 233 pixels (709..812, 396..511). Both boxes are inside the area of the moving footprint, where the repeat runs below also differ.
- `cargo test --profile perf -p kelvin-app --no-fail-fast`: 1,525 passed, 1 failed, 24 ignored (213.95 s). The failure is the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`.
- `cargo check --profile perf --workspace --all-targets`: passes (44.81 s).

The proof on `745c8fce9`, before the gate:

- Snapshots, A15's 11 cases, start against final:
  - RTX 4070 Ti: 0 different pixels in each of the 11 cases.
  - UHD 770: 0 different pixels in 10 cases. `drag` has 222.
  - The UHD `drag` case is not repeatable. Start against a second start run differs in 84 pixels. Final against a second final run differs in 3,994 pixels. All of these pixels are in the area of the moving footprint (681..819, 394..520).
- `cargo test --profile perf -p kelvin-app --no-fail-fast`: 1,524 passed, 2 failed, 24 ignored. The first failure is the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`. The second is `simulator_tests::the_plot_fills_while_the_run_goes…`, a timing test that passed twice alone (12.56 s and 11.36 s).
- `cargo check --profile perf --workspace --all-targets`: passes (2 min 26 s).

## Judged snapshots

I looked at these final UHD snapshots (`D:/kelvin/build/run-speed-rune/snaps/f-UHD/`, crops in `snaps/judge/`):

- `drag.png`, the full window.
- `judge/drag-topleft.png`. It shows the top bar with its shadow over the grid, the top-left corner of the left panel, and the left end of the toolbar with its shadow over the board. These shadows come from the kept atlas. The shadow edges below the top bar and the toolbar are smooth and continuous. There is no seam at a block edge, and the grid dots under them are whole.
- `judge/drag-bottomright.png`. It shows the lower corners of the properties panel, the Checks box, and the status bar. The status bar is a kept region, and its changed part (the coordinate text) is redrawn. The rounded corners and the shadows of the panel and the Checks box are whole, and the status bar has no stale text.
- `judge/click-end-topright.png`. It shows the toolbar, the search field, and the top of the properties panel after a click.
- `menu.png`. It shows the open menu and its Place submenu over the board, with their shadows, and the left panel and the Checks box beside them.

None of them has a seam, a stale pixel, or a missing grid dot.

## Still over the target

| Part | Measured | Cause |
| --- | --- | --- |
| UHD pan, UI pass | 1.67 ms (loop) and 1.41 ms (bench) with the board composite | The board composite takes about 0.65 ms; it belongs to the board renderer, and it is out of scope. The grid moves on each frame, so its 3,082 dots draw through the uber shader (about 0.5 ms). |
| UHD drag, UI pass | 1.87–1.89 ms | It is under 2 ms. The rest is the board composite and the drag overlay. |
| UHD, a frame that lays out the kept atlas | single frames with up to 20–26 ms of UI GPU | The fill draws each run into the scratch target and copies it. The cause of the peak is not proven. |
| RTX drag, UI pass | 0.40–0.57 ms with the gate (1.26–1.28 ms without it) | The drag redraws the board's drag layer and the composite on each frame. The RTX target is 0.5 ms. |
| UHD click, zoom, drag: frame CPU p50 | +0.4 to +1.3 ms in the first table | `find_replay` compares and hashes the candidates on each frame. The run-to-run spread with 3 to 7 compilers beside it is of the same size, so this is not proven. With the gate, the RTX frame CPU is equal to the start commit. |
| UHD memory at rest | +180 to +230 MB | The kept atlas (see above). The RTX does not use the atlas since `443286c6a`, and its working set was equal before the gate too. |

Proposed next steps. I did not do them within the time limit, because each change needs the whole proof again:
1. Keep only the visible pieces of a shadow in the atlas: the cull already knows the hidden pieces. Pack the blocks by height. Both make the atlas smaller.
2. If this is not done and the memory matters more than about 0.45 ms on the UHD 770, revert `caeb9b882`, `c97c1e4d0`, `745c8fce9` and `443286c6a`. `e2e568cdf` alone gives most of the UHD gain (the p7 column) and has no memory cost.
