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
- Dashed strokes (`stroke`), hatched fills (`shape_hatching`), text boxes and tables are built since 2026-11-20 (fixture `xtask/fixtures/render3d/items`, in the Models gate). Counterbore, countersink, backdrill and tertiary drill holes of vias and pads and capped vias are built (`viewer/post_machining.rs`) and drawn (`render/model3d/post_machining.rs`: plugs, via barrels, copper cut by polygon) since 2026-11-20; fixtures `backdrill` (corpus file `qa/data/pcbnew/issue25021/backdrill.kicad_pcb`) and `machining`. Open: `kicad-cli pcb render` uses the ray tracer (`raytrace_*` settings in `pcbnew_jobs_handler.cpp`), Kelvin the OpenGL scene, so pictures differ where the ray tracer reads the cutout containers (a pad's counterbore cut, a capped via's cap) and the same cause is the likely reason for the next difference, not measured: with the same board, `kicad-cli` draws items of Dwgs.User gray and Kelvin black, and `kicad-cli` leaves a Dwgs.User table out that Kelvin draws; the gate colour difference of the fixtures `idf` and `items` (17 to 43) is one board-body colour difference that predates this slice.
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

## Slice 2: footprint 3D models, grid, boxes, material modes, navigator

### Gate

`cargo xtask render3d-compare-models` (five demo boards with project VRML models, one process per board, `D:/kelvin/oracle/3d-render-models/`): 30 pictures, 30 within 2 % coverage, largest colour difference 132.9, 0 failed. Library models dropped: 393, 0 of them without a STEP file in the partial KiCad install. Per board: ecc83-pp_v2 6/6 (132.2), ecc83-pp 6/6 (132.9), kit-dev-coldfire-xilinx_5213 6/6 (62.3), pic_programmer 6/6 (40.4), video 6/6 (48.0). The colour differences are the renderer's: kicad-cli draws with the ray tracer (slice 3), Kelvin with the OpenGL renderer.

Unit tests: `pcb::model3d::tests::get_model_keeps_the_used_vertices_in_first_use_order_and_appearances_after_the_default_material` (S3D::GetModel, SGSHAPE::Prepare); `pcb::model3d::tests::is_footprint_shown_hides_each_model_type_by_its_setting` (the filters T, S, V, P, D).

### Done

- `S3D::GetModel` with `formatMaterial`, `SCENEGRAPH::Prepare`, `SGSHAPE::Prepare` and `GetMatIndex` (`crates/engine/src/pcb/model3d/s3d_model.rs`).
- `S3D_CACHE` as `ModelCache` (`cache.rs`): resolves the model path, reloads a file when its time changes, swaps the parents as the cache file does.
- `MODEL_3D` (`crates/render/src/model3d/model_3d.rs`): meshes grouped by material, the CAD colours, the mesh and model boxes (`MakeBbox`).
- `RENDER_3D_OPENGL` model passes: opaque models after the layers, transparent models after the masks, sorted as KiCad sorts them; `get3dModelsFromFootprint` with the model offset, rotation, scale and opacity.
- The 3D grid (`generate3dGrid`) for 1, 2.5, 5 and 10 mm, and the model bounding boxes, as screen-space line quads.
- The navigator (`SPHERES_GIZMO`, `spheres_gizmo.rs`): the six spheres of gluSphere, the billboard rings, the X, Y and Z labels and the axes in a corner viewport; a click on a sphere turns the camera to that view (`EDA_3D_CANVAS::OnLeftUp`).
- The app: the 3D view loads the models at the stage "Loading 3D models..."; the viewer keeps its settings across builds; the actions noGrid, show1mmGrid..show10mmGrid, materialNormal, materialDiffuse, materialCAD, attributesTHT (T), attributesSMD (S), attributesOther (V), attribute_not_in_posfile (P), attribute_dnp (D), showBoundingBoxes and showNavigator, with KiCad's check marks; the menu bar of EDA_3D_VIEWER_FRAME in the command search (`/`).
- File > Export > IDFv3 and Hyperlynx in the board view: they run board.export_idf and board.export_hyperlynx with the first values of KiCad's dialogs and write the files next to the board.

### Decisions

- The cache reloads a model when its file time changes. KiCad also compares the file hash; for a model file the result is the same.
- No STEP substitution for a missing WRL file: KiCad substitutes only without a GUI, and there is no STEP loader yet (lane 3d-model). Embedded `kicad-embed://` models are STEP files in the corpus (vme-wren, RoyalBlue54L-Feather, issue25670) and are not loaded.
- The 3D view has no selection, so a selected footprint's model has no selection colour.
- All four grids are built with the scene; the grid action picks one at draw time.
- Lines are screen-space quads: wgpu has no wide lines.
- A model vertex stores the colour of the active material mode only; a material change rebuilds the scene (`NewDisplay( true )`).
- The world normal matrix of a model is the inverse transpose of its 3x3 matrix.
- The bounding boxes and the navigator get `NewDisplay( true )` in KiCad. The build holds the box lines already, so the next frame shows the change.
- A model-type toggle refreshes only (`Load3dModelsIfNeeded`), and rebuilds when the build loaded no model.
- A build that arrives takes the viewer's present settings, so that a grid, box, navigator or model-type toggle made while the build ran stays. The first snapshots showed the fault: five scenes gave the same picture.
- The navigator keeps the white colour of the last sphere clicked until the next click, as KiCad does (`resetSelectedGizmoSphere` resets the selection, not the colours).
- The axes of the navigator are lit with the normal that GL holds after gluSphere: the second normal of the last quad strip at the first slice.
- The navigator clears the depth with a quad at the far plane in its viewport: nothing draws after it, so the result equals `glClear( GL_DEPTH_BUFFER_BIT )`.
- `kelvin pcb render` draws no navigator, because kicad-cli's ray tracer draws none.
- The exports write next to the board without a file dialog: KiCad's dialogs open on the board's name and the first values. The queries take every setting; the palette form does not run queries yet (lane shell).
- "Reset to Default Settings" of the Preferences menu is not in the menu bar: it has no KiCad action.

Snapshots judged, in `D:/kelvin/snaps/3d-viewer/` (script `D:/kelvin/views/3d-snaps-2.sh`): `models-pic-3d`, `models-pic-3d-turned`, `models-pic-3d-grid` (10 mm), `models-pic-3d-bboxes`, `models-pic-3d-cad`, `models-pic-3d-diffuse`, `models-pic-3d-no-tht`, `models-pic-3d-no-navigator`, `models-pic-3d-menu` (5 mm grid behind the board, the 5 mm item checked in the search), `models-pic-navigator-click` (a click on +X gives the Right view), `models-ecc83-3d-turned`, `models-ecc83-3d-front`, `export-idf`, `export-hyperlynx`. The model-type filters S, V, P and D have no snapshot: every project model of the corpus is through-hole, and KiCad 10's library models are STEP files only, which load once lane 3d-model has the STEP loader. The unit test covers them.

## Slice 2, part 2: IDF component outlines (`.idf`)

### Gate

`cargo xtask render3d-compare-models idf`: the fixture board `xtask/fixtures/render3d/idf/idf.kicad_pcb` with six outlines cut from KiCad's `utils/idftools/idf_examples` (THOU and MM, a polygon with properties, a rectangle, a chamfered square as `.MECHANICAL`, a full circle, arcs of both signs on a loop with the index 1) and one outline placed twice, once turned by 30 degrees. 6 pictures, 6 within 2 % coverage (0.00 % each), largest colour difference 42.6, 0 failed. Judged by eye: `compare-top.png` and `compare-front.png` in `D:/kelvin/oracle/3d-render-models/idf/`. Shapes, heights, placement and the palette order match kicad-cli. The orange of `plcc_20` shows as yellow in Kelvin's picture and stays orange in kicad-cli's. Kelvin follows KiCad's OpenGL renderer, not the ray tracer: `MODEL_3D::Draw` in the normal material mode calls `OglSetMaterial` (`common_ogl/ogl_utils.cpp`) with the model's specular colour and a shininess of 128 x 0.3, `GL_COLOR_MATERIAL` takes the ambient and diffuse colours from the vertex colour, and `init_lights` (`render_3d_opengl.cpp`) sets three lights; `model3d.wgsl` has the same three. For the top face seen from the top, KiCad's OpenGL formula gives green = ambient 3 x 0.084 x 0.44 + diffuse (0.3 + 0.7 x 0.996) x 0.44 + specular (0.5 + 0.7 x 0.958) x 0.44 = 1.07, clamped to 1; red is clamped to 1 and blue is 0: yellow, as Kelvin's pixel (255, 255, 0). kicad-cli draws with the ray tracer, which keeps (254, 156, 0). The ray tracer's model materials are an item of the ray tracer slice (slice 3).

Unit test: `pcb::model3d::tests::idf_outlines_load_as_extrusions_with_the_palette_in_load_order` (extents in mm, a negative height, the palette order, `.Idf` and a library file give no model).

The VRML export loads through the new `PluginManager`; `model3d-compare` stays byte-identical: vrml 10 of 10, vrml-inline 10 of 10, vrml-models 5 of 5, vrml-models-inline 5 of 5, vrml-models-relative 5 of 5, vrml-nodes 1 of 1. After the gates, `git -C D:/kelvin/ref/kicad status --short --ignored` prints nothing.

### Done

- `crates/engine/src/pcb/model3d/idf_outlines.rs`: `IDF3_BOARD::GetComponentOutline` for one file, `IDF3_COMP_OUTLINE::readData` and `readProperties`, `BOARD_OUTLINE::readOutlines` for a component outline, `FetchIDFLine` and `GetIDFString`.
- `crates/engine/src/pcb/model3d/idf.rs`: the `.idf` path of `s3d_plugin_idf.cpp` (`loadIDFOutline`, `addOutline`, `getOutlineModel`, `addSegment`, `vrmlToSG`, `getColor`).
- `VRML_LAYER::AppendArc`; `AppendCircle` is public.
- `PluginManager` (`S3D_PLUGIN_MANAGER::Load3DModel`) replaces `load_3d_model`: the model cache and the VRML export each own one.

### Decisions

- KiCad's IDF plugin keeps the palette index of the next outline in a static counter (1 to 6, magenta, red, orange, yellow, blue, violet). Kelvin keeps it in the `PluginManager` of the model cache, so a kicad-cli run and a Kelvin run give the same colours. In KiCad's GUI the counter runs on across boards for the life of the process; Kelvin's starts again with each new cache.
- The extension is matched without case, as the plugin manager does on Windows; the IDF plugin's `Load` then takes only `idf` and `IDF`, so `x.Idf` gives no model, as in KiCad.
- A field is read as `std::istream >>` reads it: the longest number at its start. KiCad reads the fields through one string stream, so the fraction of a loop index such as `1.5` would prefix the X value; no file has one, and Kelvin reads each field alone.
- The `.idf` models now also reach the inline VRML export (`exporter_vrml`), as in KiCad, where `S3D_CACHE::Load` loads every format. Open: the linked VRML export (`--models-dir`) writes a non-VRML model with `S3D::WriteVRML`; the port copies only `.wrl` and `.wrz` files.
- Open: the `.emn` path of the plugin (`loadIDFBoard`: an IDF board file as a model), which needs `IDF3_BOARD::ReadFile` with the `.emp` library reader of `idf_parser.cpp` (about 4,400 lines). No corpus board uses it.

## Slice 2, part 3: layer presets and the appearance manager

### Gate

`cargo xtask render3d-compare-presets` (three boards without models, `xtask/fixtures/render3d/presets/3d_viewer.json` as the user's `3d_viewer.json` of a private `KICAD_CONFIG_HOME`, `D:/kelvin/oracle/3d-render-presets/`): 18 pictures (the presets `Blue mask`, `Bare copper` and `legacy colors`, from the top and from the bottom), 18 within 2 % coverage (at most 0.36 %), largest colour difference 25.6, 0 failed. Per board: pic_programmer 25.4, microwave 25.6, StickHub 22.2. The colour difference is the renderer's (OpenGL against the ray tracer), as in the other gates. Judged by eye: `compare-Blue-mask-top.png` of pic_programmer: the preset's mask, silkscreen and copper colours show in both pictures. After the gate, `git -C D:/kelvin/ref/kicad status --short --ignored` prints nothing.

Unit test: `settings::tests::layer_presets_read_and_write_as_param_layer_preset_3d` (the JSON of `PARAM_LAYER_PRESET_3D`: unknown layer names and entries without a name dropped, the default colours of `LAYER_PRESET_3D( name )`, the written order, an empty list keeps the presets). App unit tests `viewer3d::appearance::tests` (the cases of `OnLayerVisibilityChanged`).

### Done

- `eda_3d_viewer_settings.rs`: `LAYER_PRESET_3D`, `PARAM_LAYER_PRESET_3D` (`LayerPresets3d`), `FindPreset`.
- `board_adapter.rs`: `GetDefaultColors`, `GetDefaultVisibleLayers`, `GetLayerColors` with the current preset, `SetLayerColors` (the colours go into the adapter's theme `color_settings`), the preset branch of `GetVisibleLayers`, the plot-settings flags of the footprint texts.
- `kelvin pcb render`: the user's `3d_viewer.json` (`m_Render`, `m_Camera`, `m_LayerPresets`) and theme, `--preset NAME` with the preset's layers and colours, `legacy colors` without the stackup colours. Kelvin reads these files and never writes them from the job.
- The appearance manager of the 3D view (`crates/app/src/viewer3d/appearance.rs`, a port of `appearance_controls_3D.cpp`): a panel left of the canvas with the layer rows of `s_layerSettings` (a colour swatch, an eye, the board's layer name; user layers only when the board enables them), the model rows, the footprint text rows, the navigator and the two background colours; `Use board stackup colors` and `Use PCB editor copper colors`; the presets. `OnLayerVisibilityChanged` (footprint text drags references and values, the model layers refresh fast, a layer edit ends a follow preset and finds the preset that now equals the layers and colours), `onColorSwatchChanged` (the three copper ids share one colour; the picker is the shell's colour dialog, `Host::Viewer3d`), `doApplyLayerPreset`, `syncLayerPresetSelection`, `LoadSettings` (the legacy flag becomes the preset `legacy colors` and `FOLLOW_PLOT_SETTINGS`), `ToggleAppearanceManager` (`3DViewer.Control.showLayersManager`, with its check mark).
- The settings are read from the user's `3d_viewer.json` when the 3D view first shows, and `Save preset` and the delete button write the file.

### Decisions

- Placement (design bar section 2): the presets are a list in the panel, not a choice box with `Save preset...` and `Delete preset...` entries and dialogs. A row applies a preset. `Save preset` is a name field and a button that names the consequence (`Save NAME`, `Overwrite NAME`); a deleted preset needs no confirmation, as in KiCad, whose delete dialog is a list pick. Each row has a delete button.
- A press on a swatch opens the picker (KiCad: double click or middle click; the middle click works too). A read-only swatch (stackup colours on) shows the note of KiCad's info bar as a toast.
- The canvas sits to the right of the panel, so that the panel never covers the picture or the navigator (the AUI pane of the frame does the same).
- `SetLayerColors` keeps the colours in memory, in the viewer's `color_settings`. KiCad also saves the `3d_viewer` colours into its colour theme file; Kelvin has no theme editor for them yet.
- The viewer starts from the built-in theme `default` for the user layers' colours (KiCad: `GetColorSettings( DEFAULT_THEME )`, the user's theme).
- Open: the Viewports list (`m_Viewports3D` of the project file, Alt+Tab) and the preset switcher key (Ctrl+Tab); the panel width is fixed.

Snapshots judged (`D:/kelvin/snaps/3d-viewer/`, script `D:/kelvin/views/3d-snaps-3.sh`, input scripts `D:/kelvin/views3d/scripts/appearance-*.json`): `appearance-3d-appearance` (the panel and the navigator beside it), `appearance-3d-appearance-presets` (the list open: Follow PCB editor, Follow plot settings checked, legacy colors with its delete button, the name field), `appearance-3d-appearance-collapsed` (the pill), `appearance-picker` (a press on the top copper swatch), `appearance-stackup` (stackup colours on: the board body takes the stackup colour, a press on a read-only swatch shows the toast), `appearance-hide-mask` (F.Mask shown: the preset becomes "Custom"). The first run showed the panel over the navigator; the canvas inset fixed it.

### Parity rows of the scope (59)

Done in slice 1 (24): `common.Control.show3DViewer`; in `05-actions-apps.md` the internal `3DViewer.Control`, Set Pivot, the six rotations, the four moves, Home View, Flip Board, Toggle Orthographic Projection and the six views. In part: `kicad-cli pcb render` and "3D render to PNG or JPEG" (the OpenGL picture; the ray tracer is slice 3); the programs "OpenGL renderer" (without models), "Board 3D geometry builder", "Camera" (without the space mouse) and "3D viewer settings" (the defaults).

Done in slice 2 (15), all in `05-actions-apps.md`: the 3D grids (5 actions), the material modes (3), the model attribute filters T, S, V, P, D (5), the bounding boxes and the navigator. In part: the programs "OpenGL renderer" (open: the selection and hover highlight), "3D model cache and loaders" (open: STEP, IGES and `.idf`) and "3D model scene graph" (open: the substitution of a STEP file); `kicad-cli pcb render` and "3D render to PNG or JPEG" now draw the footprint models; the panel `panel_3D_opengl_options` (the box option only).

Open, with the slice that takes them:

- Slice 2, not reached: the appearance manager and its presets, the display option panel and the rest of the OpenGL option panel, Select 3D Model, Preview 3D model, the model viewer of the footprint dialog, Export Image and Copy 3D image to clipboard.
- Slice 3: Use raytracing, the ray-tracing renderer and its option panel.
- Space mouse and NavLib input: no device on this machine; with slice 2.

### Later slices

- Slice 2: component models (VRML, X3D, STEP once 3d-model has it) with the cache, appearance presets and the appearance manager, render settings, the grid, the navigator, bounding boxes, the material modes, the model attribute filters (T, S, V, P, D).
- Slice 3: decision of 2026-11-20 (lane `views`): a CPU port of KiCad's ray tracer, not a GPU path tracer. KiCad's tracer is a Whitted tracer with fixed lights, Blinn-Phong materials, Perlin-noise copper and a BVH; a path tracer would not equal kicad-cli, so the gate difference would stay. The port is about 14,500 lines of C++ (`raytracing/` 7,100 with `create_scene.cpp` 2,255 and `render_3d_raytrace_base.cpp` 1,786; `accelerators/` 2,030 with `bvh_pbrt.cpp` 1,254; `shapes3D/` 2,900; `shapes2D/` 2,100). Sub-slices, each tested and tagged:
  1. (started 2026-11-20: `crates/render/src/model3d/raytracing/ray.rs` with `Ray`, `Ray2d`, `intersect_segment`, 3 unit tests; `bbox_3d.rs` (`BoundingBox3d`: the slope test is derived from the signs of the direction instead of 26 written branches; a test compares it with the slab test on 1,000+ rays, no disagreement), `fastmath.rs`, `hit_info.rs`, `material.rs` (`Material` with Blinn-Phong `shade`, the `MaterialGenerator` normal generators; 2 tests), `perlin_noise.rs` (`PerlinNoise`, the seeded permutation follows libstdc++ `minstd_rand0` and `shuffle`, the standard library of kicad-cli's MinGW build; unverified against the oracle, a wrong permutation would only change the copper noise; 2 tests); `object_3d.rs` (`Object3d`, `Shape3d`) with `shapes_3d/{dummy_block,plane,triangle,cylinder,round_segment}.rs` (9 tests; a ray parallel to z misses a round segment, as in KiCad: its top plane test exits early); `bbox_2d.rs`, `shapes_2d.rs` (filled circle, ring, round segment, 4-point polygon and triangle: ray, point and box tests, with normals; `RaySeg2d` of the engine gained `inv_dir`; 6 tests); `container_2d.rs` (`Container2d`, `BvhContainer2d`, `LayerItem2d` CSG; the BVH sorts by x on every axis as KiCad does), `shapes_3d/layer_item.rs` (`LayerItem`, `Item2d`; `container_3d.rs`, `bvh_pbrt.rs` (the split method MIDDLE only, the one `Reload` uses; a test compares the nearest hit with the list on 144 rays); 33 render tests in all under `raytracing`). Sub-slices 1 and 2 are done. Not ported on purpose: `frustum`, `raypacket`, `mortoncodes` and the packet traversal (the packet path of KiCad's preview mode; `pcb render` traces single rays), the BVH split methods SAH, EQUALCOUNTS and HLBVH. Next: sub-slice 3, `material` colours and lights (`light.h`), `create_scene` and the render loop) Maths and 2D objects: `ray`, `hitinfo`, `frustum`, `mortoncodes`, `PerlinNoise`, `shapes2D` (the 2D layer shapes already in `viewer/object_2d.rs` get the `Intersect` and `IntersectsBBox` tests) and `container_2d`. Gate: unit tests that compare against the C++ on fixed rays (kicad-cli has no hook, so the numbers come from hand-checked cases).
  2. `shapes3D` (`bbox_3d`, `bbox_3d_ray`, `triangle_3d`, `layer_item_3d`, `round_segment_3d`, `cylinder_3d`, `plane_3d`) and `container_3d` with `bvh_pbrt`.
  3. `material` (Blinn-Phong, `MATERIAL_MODE`), `light`, `create_scene` (board layers, vias, pads, models with `BLINN_PHONG_MATERIAL`, floor), the `render_3d_raytrace_base` loop (blocks of 8 x 8, anti-aliasing, shadows, reflection, refraction, post-process shade), picture written by `pcb render`.
  4. Gate: `render3d-compare` and `render3d-compare-models` with a colour tolerance, then a tight tolerance; selection and hover highlight (`IntersectBoardItem`), pivot ray slopes, the option panel and the Use raytracing switch of the app.
- Slice 3: the model materials of the ray tracer (`RENDER_3D_RAYTRACE_BASE::load3DModels` in `raytracing/create_scene.cpp`, `BLINN_PHONG_MATERIAL`): the IDF fixture's orange `plcc_20` must stay orange, as kicad-cli draws it.
  2. (2026-11-20, sub-slice 3, code written, NOT built: the disk order of 20:22 forbids builds) `polygon_2d.rs` is ported after all (the scene builder calls `convert_polygon_to_blocks`; tests pass); `color_space.rs`, `light.rs`, `scene_materials.rs`, `scene.rs` (board body, layers, mask, holes, vias, pads, 3D models, floor, lights), `post_shader.rs` (SSAO), `render.rs` (shade_hit with shadows, reflections, refractions; 8x8 blocks as 64 single-ray traversals; anti-aliasing with `intersect_from_node`; post-process; thread-parallel blocks with one seeded generator per block), and `pcb render` calls it (`crates/cli/src/cli/pcb_render.rs`: `trace_picture`; the output is flipped to top-down). Known gaps: backfill post-machining, counterbore and countersink plating, TRUNCATED_CONE (`frustum_3d.cpp`), nested CSG is flattened, zoom range. The final colour uses the file's static clamped sRGB function (gamma 1/2.4): KiCad's `renderFinalColor` assigns the result of the static function, so glm's template (gamma 0.41666) is not selected. Next: compile, fix, `cargo to raytracing`, run the render gate with a tolerance, tag.
  3. (2026-11-20 21:45, ray tracer gate) `pcb render` draws with the ray tracer port: `cargo xtask render3d-compare-models` 54 pictures (9 boards), 54 within 2 % coverage (coverage differs 0.00 % on every picture), largest colour difference 3.4 (kit-dev-coldfire back; 3.3 front, 1.8 and 1.7 right and left; the other eight boards 1.2 or less; before: 132.9 with the OpenGL renderer). Stated tolerance: coverage within 2 % and colour difference at most 5. `cargo xtask cli-jobs-compare "pcb render"`: 13 of 13 equal. kicad-cli has no renderer choice by quality: `JobExportRender` always builds `RENDER_3D_RAYTRACE_RAM`, the quality only sets the ray-tracing flags, so Kelvin has no OpenGL path in `pcb render` (`frame_times` keeps the OpenGL renderer for the bench of the xtask). The job path no longer sets `render_opengl_copper_thickness` (it made "Simplifying 2 copper layers" for "Simplify holes contours"). A degenerate ray segment (a vertical ray in an orthographic top view) hits no circle: with the NaN direction of KiCad's `RAYSEG2D` the C++ would hit the bounding box of every diagonal track, and kicad-cli's picture shows none (`ray_seg_intersect_circle`; deviation recorded, test `a_zero_length_ray_segment_hits_no_round_segment`). Open rows of the ray tracer (port after the core, each with its KiCad source):
     - ported 2026-11-20 22:10 (gate: 54 pictures, 54 within 2 % coverage, largest colour difference 0.9; machining 1.2 to 0.8, kit-dev-coldfire 3.4 to 0.3): `backfillPostMachine` (create_scene.cpp 1200-1570: via backdrill plug from the secondary drill, post-machining plugs for vias and round-hole pads), `addCounterborePlating` and `addCountersinkPlating` (1076-1197), `TruncatedCone` (shapes3D/frustum_3d.cpp, `shapes_3d/frustum.rs`, test `a_ray_through_the_side_of_a_cone_hits_it_and_one_above_it_misses`), nested CSG (`LayerItem2d.object_a` is an `Item2d`; shapes2D/layer_item_2d.cpp), zoom range (`set_zoom_range`, create_scene.cpp 1026-1060). The gate numbers per board: ecc83-pp 0.9, ecc83-pp_v2 0.8, video 0.8, backdrill 0.8, machining 0.8, pic_programmer 0.6, kit-dev-coldfire 0.3, items 0.3, idf 0.1.
     - selection and hover: `IntersectBoardItem` (render_3d_raytrace_base.cpp), the OpenGL selection row of the ledger. Open since 2026-11-20 22:40: the scene tags only the model triangles (footprint index). KiCad tags every 2D object with its board item (`OBJECT_2D::GetBoardItem`, `LAYER_ITEM_2D` takes that of object A, create_scene.cpp 384 and 867); the layer builders of `viewer/layer_items.rs` and `brd_items.rs` push untagged `Object2d` values (96 call sites), so the pad, track, via and zone hits need a tag per object first.
  4. (2026-11-20 22:40, the ray tracer in the app) `Use raytracing` (`3DViewer.Control.toggleRaytacing`, `Action::V3dToggleRaytracing`, checked in the menu state) switches `render_engine`; the 3D build adds a `RaytraceScene` when the engine is the ray tracer (`Built.raytrace`); `viewer3d/raytrace.rs` traces on a thread (all cores but one): a preview at a quarter of the window size shows first, the full picture follows when the camera stands still; a changed camera, window size or scene cancels the running job (`render_picture` takes a cancel flag); the picture goes through `Canvas3d::show_picture` into the window texture, the margin of the 8 x 8 block quantisation repeats the edge pixel (KiCad clears it with the background colour). The viewer opens in OpenGL as KiCad does (`load_settings` sets the engine to 0). The OpenGL pictures draw until the first preview exists. No navigator in the ray-traced view, as in KiCad. A headless run (`--snap`) waits for the full picture. Snapshots judged: `D:/kelvin/snaps/3d-raytrace/rt-3d-raytraced-top.png` (pic_programmer from the top: board, copper, silkscreen, models with soft shadows, no seam at the picture margin) and `rt-3d-raytraced.png` (turned view). Test `a_traced_picture_keeps_its_place_and_its_edge_fills_the_margin`.
  5. (2026-11-20 22:40, gate numbers on the merged tree `252b7f0c`, debug profile) `cargo xtask render3d-compare-models`, one process per board, kicad-cli times measured again with the cached pictures removed: 54 pictures, 54 within 2 % coverage (0.00 % each), largest colour difference 0.9. Render time of six pictures (kicad-cli against Kelvin debug, models loading included): ecc83-pp_v2 8.4 s / 29.4 s, ecc83-pp 6.7 / 33.7, video 17.3 / 121.9, backdrill 5.8 / 4.3, machining 23.8 / 5.2, pic_programmer 6.8 / 16.4, kit-dev-coldfire 27.2 / 103.5, items 24.1 / 8.8, idf 5.4 / 5.5. Kelvin runs unoptimised (rule: no release builds), so the figures show the order of magnitude, not the release speed. `cargo xtask cli-jobs-compare "pcb render"`: 13 of 13 equal.
  6. (2026-11-20 23:00, selection, hover, highlight) The ray tracer scene tags every 2D object with a `BoardItemRef` (`crates/engine/src/pcb/model3d/viewer/board_item_ref.rs`: footprint, field, pad, track or via, zone, other) through run starts per container (`ItemRuns`), and model triangles with their footprint. `intersect_board_item` is `IntersectBoardItem`. The app builds the ray tracer scene for both engines. In the OpenGL view the pointer move shows `Pad 1  Net GND  Net class Default` (or the footprint, track, via or zone text) in the status bar, a click that is not a drag and not on the navigator selects the footprint under the pointer or clears the selection, and the hovered and the selected footprint draw their models with the selection colour (`params.y = 2.0` in `vs_model`). KiCad shows the readout only in the OpenGL engine; so does Kelvin. Snapshots judged by eye: `D:/kelvin/snaps/3d-raytrace/hover-pad.png`, `hover-model.png`, `hover-rv.png`, `pick-model.png`.
  7. (2026-11-20 23:30, answer to the round 42 question: why `D:/kelvin/snaps/orchestrator/s51-3d-raytraced.png` shows no cast shadow)
     - Settings of the app's ray tracer: the viewer defaults of `EDA_3D_VIEWER_SETTINGS::LoadFromColors` (`eda_3d_viewer_settings.cpp`): `raytrace_shadows`, `reflections`, `refractions`, `post_processing`, `procedural_textures` and `anti_aliasing` are true, `backfloor` is false. `TraceSettings::from_adapter` copies them from `BoardAdapter::cfg`, as `RENDER_3D_RAYTRACE_BASE::Reload` does. The app does not switch any of them off.
     - It is not a setting and not an unported part. `kicad-cli pcb render --quality basic` turns shadows, reflections, procedural textures and post-processing off (`pcbnew_jobs_handler.cpp` 738 to 766; shadows and post-processing come back only with `--floor`); `high` turns them all on; `user` takes the viewer settings. The existing gates ran at `basic`, so the shadow, SSAO, reflection and texture code ran in no gate. I did not assume it was correct; I measured it.
     - Evidence: `kicad-cli pcb render --quality high` against Kelvin on the same boards and cameras gave mean absolute colour differences of 0.083 of 255 (high) and 0.253 of 255 (`--quality user --perspective`, the viewer's defaults). The new gate `cargo xtask render3d-compare-quality` (pictures `high-top`, `high-bottom`, `high-iso` of the nine boards of the render gates) gives 27 of 27 pictures within 2 % coverage (0.00 to 0.13 %), largest colour difference 2.2 (video, high-iso; next 1.4 kit-dev-coldfire, 0.9 ecc83-pp_v2). Kelvin's picture equals kicad-cli's, including its shadows.
     - Why the snapshot shows almost none: the default viewer lights the board with a camera light (0.2), a top and a bottom point light (0.247 each) and eight directional lights (0.168 each, elevation 67 and -67 degrees, azimuth every 90 degrees), so a component removes only part of the light at one spot. The `kicad-cli` picture of the same board and camera has the same faint shadow (compared pixel by pixel in the gate). A strong cast shadow needs the floor (`--floor`) or one strong light.
     - Fixes made on the way: `trace_picture` in `crates/cli/src/cli/pcb_render.rs` prints the progress line `Rendering: Post processing shader` as `RENDER_3D_RAYTRACE_BASE::Redraw` does when post-processing is on (it was missing); the quality gate is new. Pictures of the comparison: `C:/kelvin-build/tmp-views/hq/` (emptied at the next slice start).
     - Time: Kelvin (debug profile, models loading included) needs 25 to 206 s per `high` picture against 5 to 33 s for kicad-cli. The rule forbids the release profile; the figure is an upper bound.
  8. (2026-11-21 01:10, the option panels) The three panels are pages of Preferences under the group `3D Viewer` (`General`, `Realtime Renderer`, `Raytracing Renderer`, as `EDA_BASE_FRAME::ShowPreferences` names them): `preferences/pages.rs` rows (`File::Viewer3d`, `Row::Swatch` for the colours, `range` on `Row::Number` for the spin ranges of the panels). The dialog shows the live settings of the 3D view. OK writes only the changed paths into `3d_viewer.json` (unchanged paths keep the file's values), puts the same paths into the live settings and rebuilds the open 3D view (`State::apply_viewer3d_options`). Colours use the colour picker (`Host::Preference`); the stored alpha stays 1. Open: Anti-aliasing mode, the four `While Moving` options, Redraw while moving and Redraw speed are stored and not read by the renderer or the camera yet. The rotate-view actions now use `camera.rotation_increment` (they used a constant 10). Snapshots judged by eye: `D:/kelvin/snaps/prefs-3d/preferences-3d-general.png`, `-opengl.png`, `-raytracing.png`, `-lights.png`, `-swatch.png`. Test: `preferences_of_the_3d_viewer_reach_the_live_settings_and_clamp_the_ranges`.
  9. (2026-11-21 01:50, Export Image and Copy 3D image) `viewer3d/export.rs`: the actions `3DViewer.Control.exportImage` and `3DViewer.Control.copyToClipboard` (they stood in the menu bar without a row of the keymap). Export opens the save dialog (PNG and JPEG filters; the extension picks the format, no extension gives PNG; JPEG quality 90 as `pcb render`) and writes the view at its size; the OpenGL view renders again offscreen with `Headless3d::from_lists` (rollover and selection highlight included), the ray traced view uses its finished picture and says when it is not finished. Copy puts a PNG on the clipboard through `Tx::copy_rich`. Decision: KiCad renders again at the size of the `DIALOG_EXPORT_3D_IMAGE`; the default of that dialog is the size of the view, so Export without the dialog equals KiCad's default. Open: the dialog (size, resolution, units, aspect lock; the `export_image.*` settings exist). Judged by eye: `D:/kelvin/snaps/prefs-3d/export-test.png` (the written file, 2032 x 1544) against `export-scene.png` (the window: same framing and rotation).
