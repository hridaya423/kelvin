# Progress: Rune's kept texture, memory and peak frames (stream `speed-ui-pass-4`, item A22)

Branch `speed/ui-pass-4` from `dev` `f37965239`. Build directory `D:/kelvin/build/target-speed-rune` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-rune`, run output `D:/kelvin/build/run-speed-rune`. All code changes are in `vendor/rune` (recorded in `vendor/rune/KELVIN-CHANGES.md`). No change in `crates/`.

## Commits

| Commit | Change |
| --- | --- |
| `6c96f5d2a` | The kept texture holds only the parts that the pass draws (the cull's shown pieces), cut in strips of 32 rows and packed by height. The held instances have their own buffer, so a layout fills over several frames. One pack draw moves a run's strips into the texture. The texture is freed when no frame draws from it. |
| `9ce44de9e`, `6003afbd7` | The inside of a plain opaque rectangle without a border is drawn from its `fill`, not from a texel. |
| `d1d949bde` | Incremental layouts (appends), found by bytes anywhere in the list; parts covered by a later opaque rectangle are not kept; layouts wait for 2 unchanged frames; 128k pixels a frame. |
| `b1d2f2dc0` | A cut instance keeps its part inside a kept region whose runs draw it, so region redraws use the kept texture again. |
| `6bc453761` | Compaction when a quarter of the pixels or half of the slots are unused. |
| `e8e120e84` | At most 4 runs filled a frame. |

## Decisions

- **8-bit format: not used.** The kept values are the uber shader's 32-bit outputs, and the blend unit computes `src + dst * (1 - src.a)` from them. A shadow's colour comes from an `erf`-based Gaussian in `f32` (for example `fill * shadow(...)` with `fill.a` 0.42), so its values are not multiples of 1/255. A rounded source changes `src.a`, and with it the weight of `dst`: the blend result can round to another byte. The float format stays for every texel. The large constant areas need no texel at all (next point).
- **Constant insides.** Inside the opaque band of a plain rectangle (`KIND_RECT`, no border, `fill.a == 1`, no fade, no band window), `shader.wgsl` computes `col = fill * clamp(0.5 - d / (soft * 2), 0, 1)` with the clamp at exactly 1, and `source = col * clip_alpha(...)` with every clip ramp at exactly 1 (the cull's `opaque_fill` relies on the same band giving alpha exactly 1). So the source is `fill` bit for bit. The replay quad returns `fill` from a flat vertex attribute. Only rectangles without a border are used: `border_over` was not read far enough to prove the same for a bordered one.
- **Covered parts.** A kept part does not include the opaque fill (`opaque_bands`) of a plain opaque rectangle later in the window's pass, outside layer scopes. That rectangle overwrites every pixel of its fill whatever lies under it; kept regions draw the same instances in the same order. The cull has thresholds (16k pixels, 16 occluders); this subtraction does not, so the toolbar's own fill now leaves its shadow.
- **Region parts.** The cull removes kept regions from a cut instance's pieces, but a region that draws again draws the instances of its runs inside it. A cut instance keeps its part inside each region whose runs hold it. Without it, the menu case drew a region again with the uber shader on each frame (kept part 1.4 ms, UI p50 4.8 against 3.9 ms).
- **No time-based free at rest.** A frame count frees nothing in an app that draws no frames at rest. The texture is freed when no frame draws from it for 8 frames, and compacted when a quarter of its pixels or half of its slots are unused for 8 frames. The scratch target (window size, 20.7 MB) lives only while runs wait to fill.
- **Fill limits.** One run is two render passes over float targets. A frame fills at most 4 runs and 128k pixels: a frame that filled 25 small runs took 9 ms of GPU on the UHD 770 (`a7p` zoom, t = 2,691 ms).
- **The `edit-click` snapshot case.** My programs give the second of its two known states (3,397 pixels, the tone of a group of pads and a mounting hole inside the canvas). A15's programs gave the same image exactly (0 different pixels against `snaps/uhd-off`, `uhd-off2`, `uhd-on2`, `k-on`), before any kept texture existed. The state is a race in the app; which side wins depends on frame timing. The final program gave state one (0 pixels) in both UHD runs.

## Tools

In `C:/kelvin-build/tmp-speed-rune/tools4/` (copies of A18's tools, with changes):

- `loop.py <gesture> <n> <UHD|4070> <tag>` with `APP=<exe>`. New gestures: `resize` (as `bench-app`: 300x150 pixels, 0.5 s), `panel` (Ctrl+F, Escape, repeated), `menu` (a click on the toolbar's "…" button at `MENUX=937`, `MENUY=76`, then Escape). With a probe program it prints the UI GPU time of **every** frame in the gesture windows (p50, p95, maximum, the 4 worst frames with their parts), the same after 1.5 s (the first second is the app's start), the allocations of Rune's `prepare`, and the kept texture's state.
- `run_pairs.sh <UHD|4070> <prog>...` runs the gestures for each program back to back (`GESTS="drag:240 pan:6"` picks some).
- `apply_probe4.py <worktree>`: the probes (never committed). A ring of 24 timestamp query sets in `compositor.rs` measures every frame: board, fill, layer encodes, frame pass, kept regions. A counting global allocator (`--features rune/frame-profile`). It checks the counter on frame 3 with one known 64-byte `Vec` allocation (`kprobe alloccheck`). `kprobe_replay` prints the texture's size, strips, runs, and the 4 largest held instances.
- `mem.py <adapter> <rounds>` with `APPS=name=exe,...` and `REST=<s>`; `snaps.py run|diff` with 3 new cases: `resize` (shrink by 240x120 and back), `panel` (Ctrl+F, Escape, twice), `hover-out` (the pointer on the Schematic tab and away, twice).
- Programs under `D:/kelvin/build/run-speed-rune/`: `s22/` (start, plain), `s22p/` (start, probes), `a8/` (final `e8e120e84`, plain), `a8p/` (final, probes); `a1`..`a7(p)` are the steps.

## Memory at rest, start → final (jetson, 1440x900, `mem.py`, back to back)

| Adapter | Rest | Start (MB) | Final (MB) | `cargo`/`rustc` beside |
| --- | --- | --- | --- | --- |
| UHD 770 | 1.5 s | 2,301, 2,314 | 2,091, 2,093 | 1 |
| UHD 770 | 8 s | 2,086, 2,079 | 1,907, 1,908 | 2 |
| RTX 4070 Ti | 1.5 s | 1,481, 1,479 | 1,474, 1,478 | 1 |
| RTX 4070 Ti | 8 s | 1,300 | 1,303 | 1 |

UHD 770: −210 to −220 MB at 1.5 s, −172 to −179 MB at 8 s. A18 measured 1,921 and 1,923 MB at 8 s before the kept texture existed; the final program is 13 to 16 MB under that. The RTX 4070 Ti does not use the kept texture (A18's gate) and is unchanged.

### The kept textures (UHD 770, jetson, from `kprobe_replay` at the end of each loop)

| Texture | Start | Final |
| --- | --- | --- |
| Kept instances, `Rgba32Float` | 1440x5047 = 116.3 MB (pan), 1440x6581 = 151.6 MB (drag), 1440x8161 = 188.0 MB (click) | 1440x488 = 11.2 MB (pan, zoom, at rest), 1440x652 = 15.0 MB (drag), 1440x882 = 20.3 MB (click, with the selection card) |
| Kept regions, the target's 8-bit format, window size | 1440x900 = 5.2 MB | unchanged, 5.2 MB |
| Fill scratch, `Rgba32Float`, window size | 20.7 MB while a layout fills (one frame) | 20.7 MB while runs wait to fill (a few frames), then freed |

Total at rest: 11.2 + 5.2 = **16.4 MB** (target: under 25 MB). The largest seen: 20.3 + 5.2 = **25.5 MB**, at the end of the click loop. Its cause: the selection card has three stacked shadows with a blur of 16 (about 56k pixels each), all in use.

## UI pass per gesture, UHD 770 (every frame, in the gesture windows after 1.5 s), start → final

Quiet pair, 2026-11-30 12:15 to 12:19, start `s22p` against `a6p` (`b1d2f2dc0`, before the last two commits), 4 to 21 `cargo`/`rustc` beside, p50 / p95 / maximum ms:

| Gesture | Start | `b1d2f2dc0` |
| --- | --- | --- |
| pan | 2.11 / 2.16 / 26.58 | 2.08 / 2.14 / 3.46 |
| drag | 1.95 / 2.45 / 2.47 | 1.93 / 2.48 / 2.50 |
| click | 1.72 / 23.76 / 29.62 | 1.67 / 3.60 / 4.55 |
| zoom step | 1.62 / 2.93 / 26.31 | 1.57 / 1.77 / 3.08 |
| window resize | 3.97 / 4.51 / 26.22 | 3.70 / 4.10 / 4.16 |
| panel (find bar) | 1.73 / 1.76 / 1.79 | 1.69 / 1.73 / 1.76 |
| menu open | 3.93 / 4.02 / 28.22 | 3.93 / 4.44 / 4.58 |

Final pair, 12:59 to 13:04, `s22p` against `a8p` (`e8e120e84`), 3 to 6 `cargo`/`rustc` beside. Both programs show GPU time from other processes in this run (the start's drag p95 rose from 2.45 to 6.32):

| Gesture | Start | Final |
| --- | --- | --- |
| pan | 1.61 / 4.82 / 34.62 | 2.09 / 4.94 / 8.21 |
| drag | 2.28 / 6.32 / 10.51 | 1.97 / 3.91 / 6.04 |
| click | 1.71 / 26.55 / 33.87 | 2.32 / 6.42 / 7.21 |
| zoom step | 1.67 / 6.31 / 31.82 | 1.64 / 4.64 / 9.12 |
| window resize | 4.09 / 8.21 / 30.14 | 3.71 / 7.62 / 8.34 |
| panel (find bar) | 1.76 / 5.70 / 5.90 | 1.72 / 5.66 / 5.86 |
| menu open | 3.71 / 7.92 / 33.33 | 3.99 / 8.46 / 9.22 |

The full lines are in `D:/kelvin/build/run-speed-rune/pairs-UHD-3.txt` (quiet) and `pairs-UHD-a8.txt` (final); also `pairs-UHD-final.txt` and `pairs-UHD-final2.txt` (`a7p`, noisy too).

**The cause of the start's peaks** (item 2): the frame that lays out the kept texture fills every instance in it. The probe splits the UI GPU time: start pan t = 3,867 ms, UI 26.8 ms of which fill 25.1 ms; click t = 6,967 ms, 29.4 ms of which fill 27.7 ms. It happens after each pan stroke, zoom step, and click, when the grid or the selection becomes steady again (more than 512 instances wait 8 still frames, then fill in one frame). The final program appends only the new instances and fills at most 128k pixels and 4 runs a frame.

**The first second.** Both programs have frames of 18 to 36 ms in the first second of each loop (app start, before any gesture). In the final program they are a layer-encode frame (13.8 ms at t = 758 ms) and frame passes of 8 to 14 ms while the kept set is still small.

**The final pair's maxima over 6 ms** have their time in a part that changes from frame to frame (frame pass 10.6, layer encodes 7.7 or 9.1, kept regions 7.8 or 9.0 ms; no fill on most of them). In the quiet pair, the same code paths stayed under 4.6 ms. I read them as GPU time taken by other processes, but this is not proven: the tool cannot see another process's GPU work.

## RTX 4070 Ti, drag (item 3)

On a discrete adapter the kept texture is off (A18's gate), so start and final take the same path. Final pair, 13:04 to 13:06, 3 `cargo`/`rustc` beside, UI per frame after 1.5 s, p50 / p95 / max: start 0.787 / 2.065 / 4.621 and 0.791 / 1.941 / 3.175 ms, final 0.798 / 2.101 / 4.470 and 0.787 / 2.106 / 4.260 ms.

The parts of the final program's drag frames (133 frames, t 1.5 to 2.6 s), p10 / p50 / p90 / max ms:

| Part | p10 | p50 | p90 | max |
| --- | --- | --- | --- | --- |
| frame pass | 0.374 | 0.385 | 0.413 | 0.607 |
| layer encodes | 0.275 | 0.345 | 0.385 | 2.695 |
| kept regions | 0.049 | 0.051 | 0.067 | 2.403 |
| whole UI | 0.716 | 0.785 | 0.975 | 4.260 |

The part that varies is the layer encode: it correlates with the whole UI time at 0.84 (the frame pass at 0.09). The layer is the drag overlay (a layer of the whole canvas around the moving footprint's triangles, `render/layers.rs`); its encode redraws it on each frame. The frame pass is steady at 0.37 to 0.41 ms. Not fixed in this item.

## Allocations (item 4)

- **The counter is sound.** In the probe programs `procwatch::alloc::Counting` is the global allocator (`#[global_allocator]` in `vendor/rune/src/lib.rs`, probe only). On frame 3 the probe counts one `Vec::<u8>::with_capacity(64)` through `std::hint::black_box`: the counter reads 1 (`kprobe alloccheck 1` in every probe run).
- **Rune's `prepare`, final program, per frame in the gesture windows** (p50 / p95 / max): pan 0 / 54 / 248, drag 0 / 0 / 105, click 0 / 113 / 140, zoom 0 / 54 / 275, resize 1 / 54 / 249, panel 0 / 0 / 247, menu 0 / 54 / 538. Start: pan 0 / 54 / 332, drag 0 / 0 / 104, click 0 / 82 / 147, zoom 0 / 54 / 247, resize 1 / 54 / 249, panel 0 / 0 / 247, menu 0 / 54 / 538. A frame without a change allocates 0 (p50). The other frames allocate in a layout or append (the new held lists, the quad list, the overlap map) and in code that I did not change (kept regions, the glyph atlas). Resize p50 is 1 in both programs: each resize frame has a new viewport.

## Proof (final `e8e120e84` against the start `f37965239`)

- **Snapshots**, 14 cases (A18's 11, plus `resize`, `panel`, `hover-out`), jetson 1440x900:
  - RTX 4070 Ti: 0 different pixels in each of the 14 (`a8-4070` against `s22-4070`). The start against a second start run: 0 in each of the 14.
  - UHD 770: 0 different pixels in 13 of the 14. `drag`: 138 pixels. The UHD `drag` case is not repeatable: two runs of the start program differ by 156 pixels, and two runs of the final program by 173.
  - Files: `D:/kelvin/build/run-speed-rune/snaps4/` (`s22-UHD`, `s22b-UHD`, `s22-4070`, `s22b-4070`, `a8-UHD`, `a8b-UHD`, `a8-4070`).
- `cargo test --profile perf -p kelvin-app --no-fail-fast`: 1,525 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 24 ignored.
- `cargo check --profile perf --workspace --all-targets`: passes (2 min 53 s).

### Snapshots that I judged

`a8-UHD/menu.png` (the toolbar, its shadow over the grid, the menu and the Place submenu with their shadows), `a8-UHD/click-end.png` (the search field, the properties panel with its corners and shadow), `a8-UHD/resize.png` (the lower left: the layers panel's end, the status bar, the board), `a8-UHD/panel.png` (the find bar's end and the Checks box). The crop sheet is `C:/kelvin-build/tmp-speed-rune/judge-a8.png`. The edges of the kept pieces are at the shadow bands' strips (32 rows) and at the inner edge of each constant inside. None has a seam, a step in a shadow, a stale band or a missing grid dot. In `panel.png` the find bar is still open at the end: Escape did not close it in that script. The start program's image is the same (0 different pixels), so the case shows the bar opening, not closing.

## Still over a target, with the measured cause

| Number | Measured | Cause |
| --- | --- | --- |
| Kept textures, largest seen | 25.5 MB (click loop end) | The selection card's three stacked shadows with blur 16 (about 56k pixels each), all in use. At rest: 16.4 MB. |
| UHD worst UI frame, final pair | 6.0 to 9.2 ms in 5 of 7 gestures | The time is in a part that changes from frame to frame, not in the fill; the quiet pair had every maximum under 4.6 ms. Not proven to be another process. |
| UHD, the first second of each loop | 18 to 25 ms (both programs) | App start: one layer-encode frame (13.8 ms) and frame passes of 8 to 14 ms before the kept set is complete. |
| RTX drag, UI p50 | 0.79 ms (target 0.5) | The drag overlay's layer encode (0.345 ms p50, max 2.7 ms); the frame pass is 0.385 ms. Start and final are equal on this adapter. |
| UHD menu p50 | 3.9 to 4.0 ms (start 3.7 to 3.9) | With the menu open, a kept region draws again on each frame, and the menu is a layer (about 1.4 ms of layer encodes). Same in the start program. |

## Tests

`cargo test --profile perf -p kelvin-app --no-fail-fast` on `e8e120e84`: 1,525 passed, 1 failed, 24 ignored (274.65 s). The failure is the known `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`. The same result on `6bc453761` (225.19 s).
