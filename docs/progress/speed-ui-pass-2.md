# Progress: Rune's UI pass on the UHD 770 (stream `speed-ui-pass-2`, item A15)

Branch `speed/ui-pass-2` (from `dev` `8fe145c8f`). Build directory `D:/kelvin/build/target-speed-rune` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-rune`, run output `D:/kelvin/build/run-speed-rune`. Work in `vendor/rune` and one line block in `crates/app/src/canvas/compositor.rs`.

## The tools

All in `C:/kelvin-build/tmp-speed-rune/tools/`:

- `loop.py <pan|drag|click|zoom> <n> <UHD|4070> <tag>` (A12's loop, pointed at this build directory). `APP=<exe>` picks the program. It prints the frame CPU and the `canvas:` GPU lines: `scene gpu` (board passes) and `ui+composite gpu` (Rune's UI pass with the board composite, from the canvas timer).
- `split.py <gesture> <n> <frames.jsonl>`: Rune's frame profile (build with `--features rune/frame-profile`), plus the probe columns.
- `apply_probes.py`: puts the temporary probes into the worktree (never committed). `KPROBE_DROP=ui|composite|cull|keep` switches off one part; `KPROBE_SKIP=a-b` leaves out instances `a..b` of the window's pass. CPU probes: canvas encode, `prepare`, the encode of `draw_with`, `submit`.
- `snaps.py run <tag> <exe>` and `snaps.py diff <a> <b>`: 11 snapshots of jetson at 1440x900. A12's 8 cases, and 3 new ones: `hover` (the pointer on the Schematic tab, with its tooltip), `find` (Ctrl+F, a click in the field, "R1" typed: text and caret), `dialog` (`--scene move-exact`: the Move Item dialog with a caret in Move X). `ADAPTER=UHD|4070`, `CASES=a,b` to run some.
- Programs: `D:/kelvin/build/run-speed-rune/before/kelvin-app.exe` (start commit `8fe145c8f`), `after2/kelvin-app.exe` (head `50596673c`, before a comment rewrap).

## The parts of the UI pass before any change (jetson, pan, UHD 770)

Measured on 2026-11-30 between 04:00 and 05:20 with 0 to 2 `kelvin-app` processes of other agents and 2 to 14 `cargo`/`rustc` processes. A `kelvin-app` of another agent on the same GPU changes the UHD readings by up to 2 times; the pairs below ran back to back, and the "quiet" figures had no other `kelvin-app`.

CPU, per frame (frame profile, p50 ms):

| Part | UHD 770 |
| --- | --- |
| view build | 0.89 |
| commit (view included) | 1.59 |
| layout | 0.00 |
| text shaping (glyph rasterization included) | 0.11 |
| paint list build | 0.83 |
| apply | 0.34 |
| canvas encode (board, Kelvin side) | 0.53 |
| UI `prepare` (instance, atlas and globals upload) | 0.13 |
| UI encode (`draw_with`, offscreen layers included) | 0.07 |
| `submit` (DX12) | 5.60 |

The 5.6 ms of `submit` is the board's passes: with the board composite switched off, the board draws nothing and the frame CPU fell from 9.1 to 3.8 ms. The board passes are `crates/render/src/renderer/` (A14's area). Allocation counts were 0.

GPU, UI pass (`ui+composite gpu`, p50 ms; the adapter has timestamp queries inside encoders, not inside passes, so the parts come from switches):

| Part | UHD 770 |
| --- | --- |
| whole UI pass | 9.8 to 10.6 |
| without the board composite (Rune's instances only) | 6.3 |
| board composite only (no Rune instance) | 0.44 |
| without the two full-window rectangles (window and canvas background, under the board) | 5.0 (against 9.9 back to back) |
| without every rectangle | 4.1 to 4.5 |
| without the shadows | 9.1 |
| without the glyphs | 9.2 to 9.4 |
| without the segments (grid dots) | 9.8 to 10.3 |

There is no full-window blur, and no backdrop read. The 6 layer scopes are small rotated icons (16x16) and one 45 % opacity group. The pass has 3,806 instances: 3,082 segments, 629 glyphs, 59 rectangles, 23 shadows. Their shaded area was about 5.8 Mpx for a 1.3 Mpx window: the window background (1.30 Mpx) and the canvas background (1.26 Mpx) lie under the board composite, which writes alpha 1.0 over its whole rectangle (`composite.wgsl` and `board.wgsl` return alpha 1). The side panels' shadows are clipped to the panel and lie mostly under its opaque fill.

The uber shader costs about 2 ns a pixel on the UHD 770, also for a plain rectangle. It is precompiled DXBC (`uber.fs.dxbc`); a change to it needs a new DXBC (the example that makes it is not in the vendored copy), and a changed shader can change pixels. So this item changes what is drawn, not how.

## What changed

1. **Occlusion cull** (`35ef4dbf5`, `vendor/rune/src/render/occlusion.rs`). `prepare` walks the window's pass from the last instance to the first. It keeps the largest opaque areas found so far: a rectangle with an opaque fill (inside its border, its corners, its clip and the clip's corners, with a margin of 1.5 pixels), and an effect slot that the compositor declares opaque with `Renderer::set_opaque_effects`. An earlier instance of 16,384 pixels or more that they cover is left out; one that they cover by a quarter or more draws inside a scissor on each piece that shows (at most 6 pieces). Instances in layer scopes, effects, layers and turned glyphs are never left out. Off with springs, backdrop reads and native surfaces. The canvas compositor declares the canvas slots opaque.
2. **Kept regions** (`50596673c`). With `Renderer::keep_opaque_regions(true)` (the canvas compositor sets it), the inside of each large opaque rectangle (32,768 pixels or more, at most 4) is kept in a texture of the renderer when only plain instances and whole layer scopes without images reach it after the rectangle. The rectangle and those instances draw into the kept texture inside a scissor only when one of them, the glyph atlas, the viewport, the blend flags or the LCD flag changed; after the pass, `draw_with` copies the region into the target. Pass instances that lie inside a region are left out. `Offscreen` targets get `COPY_DST`, as window surfaces have (`window/cpu_frame.rs`); a target without it gets the region's instances drawn into it directly. On jetson this keeps the left panel, the right panel and the status bar (the status bar's coordinate text changes on each frame, so it draws again).
3. `vendor/rune/KELVIN-CHANGES.md` records both.

Not built, and why:

- A UI texture composed over the board with one quad: the panels' shadows and corners blend over the board, and a premultiplied layer composed in one step rounds differently from instance-by-instance blending in an 8-bit target. Not bit-equal, so not shipped.
- Scissor to the changed area: the canvas fills the whole window, and the board changes on each frame of pan, zoom and drag, so the changed area is the whole window. Rune's own damage path (`render/damaged.rs`) also refuses frames with an effect slot.
- No layout or paint list on a frame without a state change: the frames of these gestures change state (camera, crosshair, coordinates); layout is 0.00 ms and the paint list 0.83 ms.
- The glyph atlas does not upload on each frame now (`prepare` 0.13 ms in total); nothing to gain.
- Fewer draw calls: the UI encode is 0.07 ms CPU; nothing to gain.

## Numbers

### The UI pass, before → after (loop, jetson, back to back, 2026-11-30 06:14 to 06:17, 0 to 4 `cargo`/`rustc`, 0 to 1 other `kelvin-app`)

`ui+composite gpu`, p50 / p95 ms:

| Gesture | UHD 770 before | UHD 770 after | RTX 4070 Ti before | RTX 4070 Ti after |
| --- | --- | --- | --- | --- |
| pan | 6.48 / 17.34 | 3.16 / 10.10 | 0.33 / 0.72 | 0.21 / 0.41 |
| drag of U21 | 9.76 / 12.80 | 5.20 / 10.48 | 0.92 / 1.15 | 0.64 / 2.08 |
| click | 8.60 / 9.84 | 3.52 / 5.96 | 0.38 / 0.54 | 0.22 / 0.39 |
| zoom step | 6.30 / 9.88 | 2.06 / 9.88 | 1.11 / 2.24 | 0.14 / 0.25 |

Frame CPU p50, before → after: UHD pan 8.82 → 8.92, drag 11.44 → 11.82, click 1.58 → 1.70, zoom 1.34 → 1.64; RTX pan 6.35 → 6.87, drag 10.58 → 10.82, click 0.89 → 1.18, zoom 1.31 → 1.29. The cull and the region check add about 0.1 to 0.3 ms of CPU; the frame CPU is mostly the view, commit and paint (about 3.3 ms) and the DX12 `submit` of the board passes. Full lines: `D:/kelvin/build/run-speed-rune/loops-final.txt`.

The same pairs in quiet runs (no other `kelvin-app`), probe build, switch against switch in one program, p50 ms on the UHD 770: cull off 10.6 to 11.8, cull on 4.6 to 5.3 (pan); cull off 13.0, cull on 7.6 (drag); cull off 9.2 to 9.6, cull on 4.7 to 5.0 (click). Kept regions off against on, cull on: pan 5.21 to 5.24 against 4.27 to 4.28, drag 6.79 to 6.86 against 5.25 to 5.27.

What is left of a pan frame's UI pass on the UHD 770 (quiet, after the cull, before the kept regions), from `KPROBE_SKIP`: grid dots 0.75 ms, top bar 0.8 ms, left panel 1.0 ms, right panel 1.0 ms, toolbar and status bar 0.2 ms, board composite 0.65 ms, empty pass 0.26 ms. The kept regions took the two panels' insides out.

### `bench-app`

One whole run at `50596673c` (2026-11-30 06:30 to 06:42, 0 `cargo`/`rustc` processes at the start, no other `kelvin-app` seen in the loops just before). The tables are kept in `D:/kelvin/build/run-speed-rune/scoreboard-app-after.md` and `.json`; `docs/speed/scoreboard-app.*` is not changed on this branch. "Before" is A3e's run 6 (`C:/kelvin-build/tmp-speed-gpu/scoreboard-app-run6.md`, `92a0b053f`, 7 `cargo`/`rustc` processes at the start), the last whole run before this item.

Jetson, canvas GPU (whole run), p50 / p95 / max ms, and its `ui+composite` part p50:

| Gesture | UHD 770 before | UHD 770 after | UI part before → after | RTX before | RTX after | UI part before → after |
| --- | --- | --- | --- | --- | --- | --- |
| pan | 18.6 / 23.9 / 46.3 | 13.2 / 24.7 / 46.5 | 9.85 → 3.34 | 1.5 / 4.6 / 36.7 | 1.2 / 2.4 / 13.7 | 0.24 → 0.10 |
| zoom step | 6.3 / 9.9 / 23.0 | 2.0 / 9.9 / 28.6 | 6.32 → 2.05 | 0.8 / 1.6 / 32.2 | 0.2 / 3.2 / 18.7 | 0.81 → 0.21 |
| zoom to fit | 7.6 / 17.8 / 26.5 | 4.3 / 19.6 / 40.8 | 7.57 → 4.27 | 0.3 / 12.3 / 25.8 | 0.2 / 10.2 / 16.4 | 0.32 → 0.16 |
| click (selection) | 10.6 / 13.3 / 25.6 | 4.2 / 6.0 / 38.4 | 10.58 → 4.21 | 1.2 / 2.3 / 17.1 | 0.6 / 1.6 / 7.1 | 1.21 → 0.61 |
| drag of one footprint | 19.7 / 27.7 / 33.6 | 8.9 / 16.3 / 22.1 | 16.63 → 5.31 | 7.7 / 11.8 / 15.3 | 7.1 / 12.9 / 17.1 | 1.39 → 0.84 |
| window resize | 6.8 / 15.9 / 44.0 | 3.1 / 9.0 / 44.1 | 6.79 → 3.13 | 0.3 / 9.7 / 22.3 | 5.7 / 8.3 / 13.2 | 0.35 → 0.23 |

Frame CPU p50 / p95 / max ms, before → after: UHD pan 8.5 / 11.2 / 53.3 → 8.0 / 10.4 / 53.3; zoom step 1.6 / 2.8 / 57.6 → 1.7 / 3.0 / 71.2; zoom to fit 3.5 / 4.1 / 5.1 → 4.8 / 8.7 / 32.9; click 2.0 / 5.5 / 12.5 → 2.1 / 5.8 / 11.1; drag 14.1 / 22.8 / 128.2 → 12.0 / 18.2 / 114.0; resize 3.6 / 4.5 / 21.2 → 3.3 / 4.1 / 18.1. RTX pan 6.6 / 8.8 / 13.0 → 5.6 / 7.7 / 13.7; zoom step 1.5 / 2.7 / 36.9 → 1.0 / 2.2 / 24.4; zoom to fit 4.9 / 5.9 / 7.0 → 5.0 / 5.7 / 6.3; click 1.8 / 5.5 / 12.6 → 1.9 / 5.9 / 12.6; drag 13.5 / 22.3 / 132.9 → 11.4 / 17.3 / 116.7; resize 4.5 / 5.7 / 7.5 → 4.5 / 5.7 / 14.2.

The UHD drag row's p50 is now under the bar of 16.7 ms (19.7 → 8.9), and the UHD click row's p50 and p95 too. The RTX resize row's scene part rose from 0.00 to 5.45 ms p50: that part is the board passes (`crates/render`), which this item does not touch; the two runs are on different `dev` heads, so it must be measured again against a `bench-app` run of the start commit. The UHD zoom to fit frame CPU rose from 3.5 to 4.8 ms p50; the loops of the same program pair show no rise of that size in the other gestures, and this item adds about 0.1 to 0.3 ms of CPU per frame. Memory at rest, jetson: RTX 1,482 to 1,486 MB, UHD 2,086 to 2,098 MB (the kept texture is 5.2 MB at 1440x900).

## Proof

- **Snapshots, before against after** (`snaps.py`, 11 cases, jetson, 1440x900): RTX 4070 Ti, 0 different pixels in all 11. UHD 770, 0 in 10; `drag` 140. The `drag` case is not repeatable: two runs of the before program differ by 3,836 pixels in the same area (the moving footprint near x 700, y 400), and two runs of one program with the cull off differed by 216. `edit-click` also has two states from run to run (3,397 pixels, the tone of one footprint, with the cull on or off); it gave 0 in the final pair. Files: `D:/kelvin/build/run-speed-rune/snaps/b-UHD`, `a2-UHD`, `b-4070`, `a2-4070`.
- **Switch against switch** in one probe program (cull and kept regions off against on, UHD 770): 0 different pixels in the 9 repeatable cases.
- **Snapshots judged by eye** (`a2-UHD`): `find.png` (the find bar with "R1" and the caret, the board, both panels), `dialog.png` (Move Item over the panels, caret in Move X), `hover.png` (the Schematic tab hovered, its tooltip "Show the schematic Ctrl 2" below it), `menu.png` (the toolbar menu with the Place submenu open over the canvas), and the two states of `edit-click` (crop around the changed footprint). The panels, their shadows and corners, the status bar and the toolbar are whole, with no seam at the kept regions' edges.
- **Tests** at `50596673c`: `cargo test --profile perf -p kelvin-app --no-fail-fast`: 1,524 passed, 1 failed, 24 ignored. The failure is `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, which also failed before this item (its folder `C:/kelvin-build/tmp-shell` does not exist). `cargo check --profile perf --workspace --all-targets`: passes. `xtask comments`: 0 forbidden. Rune's own tests do not build in the vendored copy (no dev dependencies), so the cull and the kept regions have no unit test; the switch-against-switch pixel runs and the snapshots are their proof.

## Still over the bar, and why

- **UI pass on the UHD 770 over 3 ms:** pan 3.2, click 3.5, drag 5.2 ms p50. What is left is spread over the grid dots (0.75 ms, 3,082 small quads), the floating top bar and toolbar with their shadows over the board (about 1 ms), the board composite (0.65 ms) and the empty pass (0.26 ms). Each of them changes or blends over the board on each frame of these gestures, so neither the cull nor a kept region removes it. The cost per pixel is the precompiled uber shader's (about 2 ns a pixel); a cheaper shader for plain rectangles and shadows is the next step, with a new DXBC and a pixel proof. In a drag, the right panel (properties) changes with the moving footprint and draws again on each frame.
- **Frame CPU on the UHD 770:** `submit` takes 5.6 ms of a pan frame, for the board passes (A14's area), not the UI.
- **Allocations:** the region check copies the instances that reach each region (about 600 on jetson, 77 KB) and allocates their lists on each frame; before this item a frame allocated nothing. A list reused from frame to frame would remove it.
