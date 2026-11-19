# Scope 3d-viewer

Brief: `docs/briefs/ui.md`, section `3d-viewer`, and `docs/briefs/lane-views.md`. Lane `views`, branch `t3/views-lane-implementation`, build directory `C:/kelvin-build/target-views`. Oracle pictures under `D:/kelvin/oracle/3d-render/`.

## Slice 1: board layer solids, track ball camera, `kelvin pcb render`

State: the renderer, the camera and the `pcb render` job are done and gated. The app viewer (`crates/app/src/viewer3d/`, the KiCad keys and mouse) is in work.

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

Judged by eye (contact sheets of the top, bottom, front and left views of all ten boards; zooms of StickHub and sonde xilinx): the outline, holes, pads, tracks, zones, silkscreen, mask openings, paste and text agree on every board. The differences are the renderers':

- Colours: the OpenGL lights saturate flat copper and paste (copper (255, 255, 70) against the ray tracer's (245, 215, 35)); the board body and the side faces are lighter in OpenGL.
- Off-board items on user layers: the OpenGL renderer clips only the physical layers to the board outline; the ray tracer clips every layer. The dimensions outside the board of interf_u (99.06 mm) and sonde xilinx (80.40 mm) show in Kelvin only.
- Items on `Cmts.User` and `Dwgs.User`: the colour theme has no 3D colour for these layers, so the colour is "unspecified" (0, 0, 0, 0). KiCad's OpenGL renderer takes the alpha from the material, so the text is opaque black, as in Kelvin. The ray tracer's fixed specular makes it grey.
- Side views: the copper thickness band is 0.6 pixels high; MSAA and the ray tracer's anti-aliasing quantise it differently. The coverage test tolerates one pixel for this reason.

Frame time on `jetson-agx-thor-baseboard`: `cargo xtask render3d-bench` (release build): not measured yet.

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
- The keys of the viewer work without animation: KiCad animates camera moves unless animation is off (`request_start_moving_camera` then calls `Interpolate( 1.0f )`); the design bar removes animation from keyboard actions.

### Remains in slice 1

- The app viewer: a `3D` view of the open board in the shell, the KiCad keymap of `eda_3d_actions.cpp` (views, rotations, moves, flip, home, projection, zoom), mouse rotate, pan and zoom about the cursor, a background build with progress and cancel, and `--snap` scenes.
- The frame time on jetson-agx-thor-baseboard (release build).

### Later slices

- Slice 2: component models (VRML, X3D, STEP once 3d-model has it) with the cache, appearance presets and the appearance manager, render settings, the grid, the navigator, bounding boxes, the material modes, the model attribute filters (T, S, V, P, D).
- Slice 3: the GPU path tracer for the ray-traced mode, which removes the renderer differences of the gate.
