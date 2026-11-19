# Scope 3d-viewer

Brief: `docs/briefs/ui.md`, section `3d-viewer`, and `docs/briefs/lane-views.md`. Lane `views`, branch `t3/views-lane-implementation`, build directory `C:/kelvin-build/target-views`. Oracle pictures under `D:/kelvin/oracle/3d-render/`.

## Slice 1: board layer solids, track ball camera, `kelvin pcb render`

State: done. The renderer, the camera, the `pcb render` job and the 3D view of the app are done, gated and judged.

### Gate

`cargo xtask render3d-compare [board filter]`: the ten boards of `model3d-compare`, copied without their `(model ...)` blocks to `D:/kelvin/oracle/3d-render/<board>/`, each drawn from its six sides by `kicad-cli pcb render` and by Kelvin with the same command line (defaults: 1600 x 900 window, transparent background, quality basic, preset `follow_plot_settings`). kicad-cli runs once per picture (0.6 to 1.2 s each); its PNG stays as `kicad-<side>.png`. Kelvin (debug build) needs 1 to 9 s per picture.

Measures per picture:

- Coverage: the pixels with an alpha of 128 or more in one picture and none such in their 3 x 3 neighbourhood in the other, as a share of the pixels that either picture covers. Tolerance: 2 %.
- Colour: the mean absolute difference of the alpha-premultiplied RGBA channels (0 to 255) over the pixels that either picture covers. No tolerance: kicad-cli always draws with the ray tracer, Kelvin with the OpenGL renderer (slice 3 ports the ray tracer). The report gives the largest value, the tolerance that the two renderers reach.
- `compare-<side>.png` puts Kelvin's picture above kicad-cli's on grey, for the judgement by eye. Contact sheets: `D:/kelvin/views3d/judge/sheet-<side>.png`.

Result (run 1 of 2026-11-18, before the dimension port): 60 pictures, 48 within 2 % coverage, largest colour difference 31.3; interf_u and sonde xilinx failed (dimensions not ported). After the dimension port: interf_u 6 of 6 (coverage at most 0.37 %, colour at most 25.9), sonde xilinx 6 of 6 (coverage at most 1.38 %, colour at most 28.7). Run 2 (2026-11-19, all boards, after the dimension port): 60 pictures, 60 within 2 % coverage, 0 failed, largest colour difference 31.3.

| Board | Largest coverage difference | Largest colour difference, top and bottom | Largest colour difference, sides |
| --- | --- | --- | --- |
| ecc83-pp_v2 | 1.13 % | 15.3 | 26.1 |
| ecc83-pp | 0.00 % | 5.8 | 25.0 |
| microwave | 0.00 % | 9.8 | 21.4 |
| pic_programmer | 0.00 % | 10.7 | 26.0 |
| interf_u | 0.37 % | 6.7 | 25.9 |
| complex_hierarchy | 0.00 % | 6.3 | 25.6 |
| StickHub | 1.05 % | 12.5 | 30.0 |
| sonde xilinx | 1.38 % | 7.6 | 28.7 |
| RoyalBlue54L-NFC-Antenna | 0.05 % | 3.9 | 22.1 |
| multichannel_mixer | 0.01 % | 7.4 | 31.3 |

The output is in `D:/kelvin/views3d/gate-run2.txt`.

Run 3 (2026-11-19, on dev-next `2cbb712b`, after lane output replaced `board_physical_bbox` in `init_settings` with
its port of `BOARD::ComputeBoundingBox` and gave `transform_shape_to_polygon` the board's maximum error): 60 pictures,
each with the same coverage and colour numbers as run 2. The first run in one process stopped after 14 pictures:
wgpu could not create the headless device (`RequestDeviceError ... OutOfMemory`, `crates/render/src/headless.rs:104`).
The rest ran board by board without a fault. Slice 1's single run of 60 pictures did not fail this way; other lanes
may hold GPU memory now. Logs: `D:/kelvin/tmp/views-render3d.log`, `D:/kelvin/tmp/views-render3d-2.log`.

Judged by eye (contact sheets of the top, bottom, front and left views of all ten boards; zooms of StickHub and sonde xilinx): the outline, holes, pads, tracks, zones, silkscreen, mask openings, paste and text agree on every board. The differences are the renderers':

- Colours: the OpenGL lights saturate flat copper and paste (copper (255, 255, 70) against the ray tracer's (245, 215, 35)); the board body and the side faces are lighter in OpenGL.
- Off-board items on user layers: the OpenGL renderer clips only the physical layers to the board outline; the ray tracer clips every layer. The dimensions outside the board of interf_u (99.06 mm) and sonde xilinx (80.40 mm) show in Kelvin only.
- Items on `Cmts.User` and `Dwgs.User`: the colour theme has no 3D colour for these layers, so the colour is "unspecified" (0, 0, 0, 0). KiCad's OpenGL renderer takes the alpha from the material, so the text is opaque black, as in Kelvin. The ray tracer's fixed specular makes it grey.
- Side views: the copper thickness band is 0.6 pixels high; MSAA and the ray tracer's anti-aliasing quantise it differently. The coverage test tolerates one pixel for this reason.

Frame time on `jetson-agx-thor-baseboard` (6,344,440 triangles), `cargo xtask render3d-bench`, release build, 120 frames of 1600 x 900 while the camera turns once about the board normal; each frame waits for the GPU:

| GPU | Load | Median | Mean | 95th percentile | Slowest (first frame) |
| --- | --- | --- | --- | --- | --- |
| NVIDIA GeForce RTX 4070 Ti (`WGPU_POWER_PREF=high`) | 27.5 s | 1.68 ms | 3.23 ms | 1.88 ms | 187 ms |
| Intel UHD Graphics 770 (the headless default, low power) | 28.7 s | 30.15 ms | 32.37 ms | 31.61 ms | 290 ms |

The plan's 120 fps (8.3 ms) holds on the discrete GPU. The load (board file to vertices) is CPU time and is the same on both; the app builds it on a thread with progress and cancel.

### App view

`crates/app/src/viewer3d/`: the `3D` segment of the view switch and `common.Control.show3DViewer` (Alt+3, which also returns to the board) show the open board in 3D. The build runs on a thread (`EDA_3D_VIEWER_FRAME::NewDisplay`: `InitSettings`, `reload`) and shows KiCad's status messages of its steps; Escape or the Cancel button leaves a first build and returns to the board. An edit of the board marks the view stale; the shown view rebuilds and keeps the old picture with "Updating the 3D view" in the status strip. A build that fails shows its typed error. The status strip shows `DisplayStatus` (dx, dy, zoom).

Keys (`eda_3d_actions.cpp`, KiCad's default keys in both presets): the six views (Z, Shift+Z, X, Shift+X, Y, Shift+Y), Flip (F), Home (Home), Set Pivot (Space), the six rotations (R, Shift+R; X and Y without keys), the four moves (arrows), orthographic projection, Reload board, and the common Zoom In, Zoom Out and Zoom to Fit. Every action is in the command search under its KiCad name.

Mouse (`OnMouseMoveCamera`, `OnMouseWheelCamera`, the button handlers): the left drag turns the track ball, the middle drag pans, a middle click sets the pivot, the wheel zooms 1.1 per notch, Shift + wheel pans up and down, Ctrl + wheel pans left and right, a trackpad pans with two fingers and zooms by pinching (macOS).

Snapshots judged (`D:/kelvin/snaps/3d-viewer/`, script `D:/kelvin/views/3d-snaps.sh`, input scripts `D:/kelvin/views3d/scripts/`): `pic-3d` (top view, the same geometry as the kicad-cli picture), `pic-3d-front`, `pic-3d-bottom`, `pic-3d-turned`, `pic-3d-ortho`, `pic-3d-zoomed` (two zoom steps and a move: zoom 1.59, dx -0.44), `pic-3d-palette` (the 3D commands with their keys), `pic-3d-building` (the build in progress with Cancel), `no-board-3d`, `kitchen-sink-3d` (a capped via: the typed error), `narrow-pic-3d-turned` (960 x 640), `stickhub-3d-turned` (mask, silkscreen, paste), `pic-3d-wheel-zoom` (five notches at a point: zoom 1.61, the text under the pointer stays within 3 pixels), `pic-3d-mouse-2.45` and `pic-3d-mouse-2.9` (drag, wheel, middle drag, Shift + wheel, R, Ctrl + wheel, then a middle click moves the clicked point to the centre). After the merge of dev-next `8ec3e9ef`: `pic-3d-flip` (F: the board from below, the text mirrored) and `pic-3d-home` (Home after two zoom steps and a move: zoom 1.00, dx 0.00, the same bytes as `pic-3d`), input scripts `flip.json` and `home.json`.

### Done

- `crates/engine/src/pcb/model3d/viewer/`: `board_adapter.rs`, `layer_items.rs`, `brd_items.rs`, `object_2d.rs` (ports of `3d-viewer/3d_canvas/board_adapter.cpp`, `create_layer_items.cpp`, `create_3Dgraphic_brd_items.cpp` and the 2D objects of `3d_rendering/raytracing/shapes2D`). The adapter owns its board and connectivity through `Arc`, so that a viewer keeps it across frames.
- Dimensions: `BoardAdapter::dimension_shapes` is a function that the render crate supplies (`kelvin_render::model3d::dimension_shapes`, from the 2D painter's port of `updateGeometry`); the engine has no dimension geometry of its own.
- `crates/render/src/model3d/`: `camera.rs` (`camera.cpp`, `track_ball.cpp`, `trackball.cpp`), `glm.rs`, `layer_triangles.rs` (`layer_triangles.cpp`), `create_scene.rs` (`opengl/create_scene.cpp`), `circle_texture.rs`, `render_3d_opengl.rs` (`Redraw` as draw commands: materials, lights, stencil culling, polygon offsets), `gpu.rs` (wgpu pipelines; vertex buffers split at `max_buffer_size`), `raytrace_buffer.rs` (the ray tracer's picture size), `mod.rs` (`Headless3d`, PNG and JPEG output), `shaders/model3d.wgsl`.
- `crates/cli/src/cli/pcb_render.rs`: `JobExportRender` with every option of `kicad-cli pcb render`; `frame_times` for the bench.
- `xtask/src/render3d.rs`: the gate and the bench.

### Decisions

- The OpenGL renderer is the slice 1 renderer, also for `pcb render`. The job keeps the ray-tracing settings without effect until slice 3.
- `pcb render` sets `opengl_copper_thickness`: the ray tracer always draws the copper with its thickness, the OpenGL renderer only with this option. KiCad's job leaves the option at its default, which the ray tracer ignores.
- `pcb render` writes the ray tracer's picture size: `RENDER_3D_RAYTRACE_BASE::initializeBlockPositions` keeps whole 8 x 8 blocks, so a 1600 x 900 window gives a 1568 x 872 picture, centred. Kelvin draws the window and crops it.
- The gate boards are copied without their `(model ...)` blocks: models are slice 2, and kicad-cli spends minutes loading them.
- Kelvin reads no user `3d_viewer.json`; the job uses the defaults of `EDA_3D_VIEWER_SETTINGS`. Presets other than `follow_pcb_editor` and `follow_plot_settings` are not parsed (slice 2).
- MSAA has 4 samples (KiCad asks GL for 8 when it can). The depth and stencil format is `Depth24PlusStencil8`.
- `item_bbox::footprint_bbox` returns `None` for a footprint without a box; the adapter takes an empty box then.
- The ray tracer's BVH for the hole test of `generate_holes` is a uniform grid (`HoleIndex`): the same answers, no BVH port before slice 3.
- Refused with a typed error (no gate board has them on a shown layer): post-machined and back-drilled holes in the via covers, capped vias in the barrels, text boxes, tables, dashed lines, hatched fills.
- The 3D view is a fourth view of the shell (`View::Board3d`), not a window: the design keeps one window. Alt+3 toggles it, so the key that opens it also leaves it.
- The view starts from the defaults of `EDA_3D_VIEWER_SETTINGS`, as the KiCad frame does on a first run: the legacy preset flag becomes `FOLLOW_PLOT_SETTINGS` without the stackup colours.
- The wheel zooms about the pointer (KiCad zooms about the centre): the camera pans by the change of scale at the pointer. The keys zoom about the centre, as in KiCad.
- Rune turns Ctrl + wheel into a pinch off macOS for an element with `on_magnify`, so the 3D view takes pinches on macOS only and Ctrl + wheel pans as in KiCad.
- Rune gives the secondary button to context menus only, so a right drag does not pan; the middle drag, the arrows and Shift or Ctrl + wheel do. The items of the KiCad right-click menu (zoom in and out) are in the command search.
- A left click that does not drag selects the footprint under the pointer in KiCad (`IntersectBoardItem` of the ray tracer); the hover readout of the net and pad uses the same test. Both come with the scene of the ray tracer (slice 3).
- The ray and box test of the pivot is a slab test: it gives the same distance as the ray slopes of `BBOX_3D::Intersect` for a ray that starts outside the box. The ray slopes come with the ray tracer.
- Cancel leaves a first build: the thread runs to its end and its result is dropped, because `InitSettings` has no point to stop at.
- A headless run waits for the build from 0.3 s on, as for the project load, so that `--at 0.1` shows the build in progress.
- The keys of the viewer work without animation: KiCad animates camera moves unless animation is off (`request_start_moving_camera` then calls `Interpolate( 1.0f )`); the design bar removes animation from keyboard actions.

### Parity rows of the scope (59)

Done in slice 1 (24): `common.Control.show3DViewer`; in `05-actions-apps.md` the internal `3DViewer.Control`, Set Pivot, the six rotations, the four moves, Home View, Flip Board, Toggle Orthographic Projection and the six views. In part: `kicad-cli pcb render` and "3D render to PNG or JPEG" (the OpenGL picture; the ray tracer is slice 3); the programs "OpenGL renderer" (without models), "Board 3D geometry builder", "Camera" (without the space mouse) and "3D viewer settings" (the defaults).

Open, with the slice that takes them:

- Slice 2: the 3D grids (5 actions), the material modes (3), the model attribute filters T, S, V, P, D (5), the bounding boxes, the navigator, the appearance manager and its presets, the model cache and loaders, the scene graph, the display and OpenGL option panels, Select 3D Model, Preview 3D model, the model viewer of the footprint dialog, Export Image and Copy 3D image to clipboard.
- Slice 3: Use raytracing, the ray-tracing renderer and its option panel.
- Space mouse and NavLib input: no device on this machine; with slice 2.

### Later slices

- Slice 2: component models (VRML, X3D, STEP once 3d-model has it) with the cache, appearance presets and the appearance manager, render settings, the grid, the navigator, bounding boxes, the material modes, the model attribute filters (T, S, V, P, D).
- Slice 3: the GPU path tracer for the ray-traced mode, which removes the renderer differences of the gate.
