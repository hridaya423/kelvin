# v0.2 lane studio3d: Studio PBR 3D (spec 3.1)

Branch `lane/studio3d`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/studio3d`.

## How the board reaches the GPU today (classic path)

1. `crates/app/src/viewer3d/mod.rs` `build()` runs on the thread `kelvin-3d-view`: `loaded_board` fills zones and
   connectivity, `BoardAdapter::new` + `init_settings` (engine, `pcb/model3d/viewer/board_adapter.rs`) compute the
   board outline (`board_poly`), the z of every layer (`layer_zcoord_top/bottom`), the colours (mask, silk, copper from
   the stackup finish, body) and `adapter.layers` (`layer_items.rs`): per layer a list of 2D objects (`Object2d`:
   triangles, `Polygon4pt`, round segments, filled circles, rings) in 3D units (board normalised to `RANGE_SCALE_3D`,
   y flipped), the layer polygons, and the hole polygons.
2. `create_scene::reload` (port of `create_scene.cpp`) turns that into `RenderList`s: per layer top and bottom
   triangles, round segment ends drawn as textured triangles (a circle texture with an alpha test), and the walls
   (`middle_contours_quads`). The board body is `board_with_holes` (z 0..1, scaled by the thickness at draw time);
   `pad_holes`/`microvia_holes` are the plated barrels, `via_*_cover` the tented via caps.
3. `create_scene::load_3d_models` loads each model once (`ModelCache`, STEP/VRML) into `Model3d`: vertices
   (position, `i8` normal, `u8` colour already resolved from the material) grouped by material.
4. `SceneLists::new` (render_3d_opengl.rs) flattens every list into one vertex array with ranges.
5. Per frame `redraw` (port of `render_3d_opengl.cpp`) records draw commands: copper and silk with the stencil
   "culled" trick that subtracts holes and mask openings, the mask as the board shape minus the mask openings, the
   models per footprint with a matrix built from the footprint position, rotation, flip and the model
   offset/rotation/scale. `Renderer3d` (gpu.rs) replays them with `model3d.wgsl`: Gouraud lighting with KiCad's
   three lights, 4x MSAA, RGBA8 target composited into the window by `Canvas3d` (canvas.rs).

## Studio design (this lane)

- New module `crates/render/src/model3d/pbr/`; the classic files are not touched.
- The studio scene is built on the same build thread from the same `BoardAdapter` and `OpenglScene`, so geometry is
  exactly what the classic view shows.
- Surface bake: the `Object2d` lists of F.Cu/B.Cu, F.Mask/B.Mask, F.SilkS/B.SilkS are rasterised on the GPU into a
  2-layer RGBA8 array (R copper, G mask opening, B silk), analytic anti-aliased capsules/circles/rings and 4x MSAA
  triangles, in tiles of 2048 px, then mip-mapped. The shader derives the materials and a relief normal from it.
- Shading: Cook-Torrance GGX (Karis split-sum IBL), clearcoat lobe on the mask (Filament), procedural softbox
  environment pre-filtered once per preset, a key light with a baked soft shadow map, SSAO, a baked soft ground
  contact shadow, ACES fitted tonemap, dithered 8-bit output.

## The user's task (design bar step 2)

A hardware engineer opens the 3D view tens of times a day to check placement and fit, and a few times per project to
make a picture for a review, a datasheet, a README or a launch post. The shortest path: the 3D view opens in Studio
(nothing to choose); Classic is one click on the look bar at the bottom right of the stage; a lighting preset is one
click on its swatch; a picture is one click on the camera (a turntable on the next button), written next to the
board with a toast that names the file. All of these are palette commands too (keyboard path).

## Decisions

- Studio honours the 3D view's layer visibility each frame (copper, mask, silk per side), as the classic redraw does.
  With the mask hidden (the app's default preset "Follow plot settings" hides it on pic_programmer) Studio shows an
  unmasked board in the board body colour. The default preset is the appearance lane's choice, not this lane's.
- In the app Studio renders with a transparent backdrop over a stage filled with the preset's backdrop colour, so the
  picture has no seam at the edge of the Appearance panel; captures and `kelvin pcb render --studio` keep the full
  backdrop gradient and vignette (or a transparent background with `--background transparent` / the capture command).
- The 3D tool strip must equal KiCad's toolbar (test `the_tool_strip_of_the_3d_viewer_is_the_toolbar_of_kicad`), so
  the look switch is a separate bar on the stage, not part of the strip.
- The look and the lighting persist in Kelvin's `kelvin.json` (key `viewer3d`), never in KiCad's settings files.
- Captures keep the view's shape, scaled to fit 3840x2160 (stills) or 1920x1080 (turntable, 120 frames, 30 fps MP4
  through ffmpeg when it is on the PATH). A capture asked for during a 3D build waits for the build.
- Grid and bounding boxes stay Classic-only (they are CAD aids, not part of a product shot); the navigator is drawn
  over Studio by the classic renderer.
- Board faces are drawn as one quad per side, cut in the fragment shader by a fourth baked channel (board outline,
  holes and tented via caps) with a coverage sample mask; the walls stay geometry. The triangulated faces made
  sliver triangles that cost a tile GPU 15 ms per frame on jetson. Shadow maps still use the exact triangulation.

## Done

Commits 3ca2ecb35..HEAD on `lane/studio3d`.

- Render crate `crates/render/src/model3d/pbr/`: bake, environment, presets, renderer, instances, canvas (Studio plus
  the classic navigator), headless output. Shaders `studio*.wgsl`.
- CLI: `kelvin pcb render --studio [porcelain|dark|warm]` with `--turntable N`, `--bench N`, `--background
  transparent`, up to 7680x4320.
- App: Studio default, look bar (Studio | Classic, three lighting swatches, still and turntable capture), palette
  commands `kelvin.3DViewer.*`, export image and clipboard use the Studio picture when Studio shows, scenes
  `3d-turned` (Studio), `3d-classic`, `3d-dark-lab`, `3d-warm-desk`, `3d-capture`.
- Model materials from the colour: grey and gold metal, black epoxy, ceramic, white plastic, LED lenses glossy
  epoxy (model file name starts with LED). Model normals come from the VRML/STEP loader; close-ups show no faceting
  on resistors, TO-92, capacitors (`snaps/pic-parts.png`).

## Numbers (MacBook M4 Pro, debug build)

- Bake: pic_programmer 6144x3809 px, 25871 shapes, 64 to 157 ms; jetson 6144x3419 px, 235034 shapes, 59 to 102 ms.
  Studio scene build 8 to 15 ms (pic), 34 to 66 ms (jetson).
- Frame time, `kelvin pcb render --studio --bench 240` at 2880x1800 (frames submitted back to back, GPU-complete),
  final build: jetson hero porcelain 4.9 ms (205 fps), jetson close-up zoom 3 dark 14.5 ms (69 fps), jetson
  `-60,0,120` zoom 1.5 warm 8.3 ms (121 fps); pic_programmer hero 6.5 ms (154 fps).
  Before the face quads: jetson hero 11.7 ms, close-up 26.8 ms (37 fps).
  A frame timed alone with a sync after each frame reads 30 to 40 ms: the GPU clocks down between synced frames,
  so that number is not the frame time.
- App `--trace` on jetson (3d-turned, 2880x1800): rune frame cpu p50 8.6 ms, p95 21.8 ms; 3D build 11.5 s
  (classic and studio scene together), max RSS 2.38 GB.

## Snapshots judged (`~/kelvin-build/tmp-studio3d/`)

- App: `snaps/app-studio.png` (pic, unmasked by the preset), `snaps/app-jetson.png`, `snaps/app-3d-classic.png`
  (equal to `snaps/app-before.png`), `snaps/app-3d-dark-lab.png`, `snaps/app-3d-warm-desk.png`,
  `snaps/app-3d-capture.png`, the capture `app/pic_programmer/pic_programmer-studio.png` (3840x2160 RGBA).
- CLI heroes in each preset: `shots/{video,stickhub,pic,jetson}-{porcelain,dark,warm}-hero.png`; top, bottom and
  close-up: `shots/{video,stickhub}-{top,bottom,close}.png`; `snaps/pic-parts.png`, `tt/close-s.png` (jetson
  close-up), `tt/far-s.png`; sheets `shots/sheet-*.png`.
- Faults found and fixed: copper under mask invisible; bottom side dark; ENIG pale cream; mask drawn while hidden;
  bare FR-4 too pale (now the board body colour); seam at the panel edge; warm desk murky; LED lenses matte;
  top-down views washed out by the overhead softbox reflection (boxes angled); capture framing shifted by a 16:9
  frame.

## Verification

- Classic path: the diff against v02 touches `pcb_render.rs` (two functions made `pub(crate)`), `canvas.rs` (one added
  method), `model3d/mod.rs` (`pub mod pbr`), `main.rs` (dispatch only when `--studio` is given). No classic draw
  code changed. The oracle gate `xtask render3d-compare` cannot run on this Mac: `~/kelvin-build/kicad-install/bin/
  kicad-cli` is an empty file (0 bytes), so every picture fails with "Permission denied". The orchestrator should
  run the 3D gates on a machine with kicad-cli.
- Tests: `kelvin-render` pbr 4 pass; `kelvin-app` studio 2 pass, viewer3d 29, toolbar 27, palette 56, gerbview 22,
  menu_reach 4 pass. The full app suite has failures that are macOS key names (`⌥+1` vs `Alt+1`, `Cmd+S`) and
  unrelated areas (checks, attach, datasheet); none name a 3D action.
- `xtask comments`: 0 forbidden.

- pcb2blender comparison (`ref/had-s.png`, `ref/ext-s.png`, from the Hackaday article and the Blender extension
  page): those renders show a mask band on the cut board edge over a tan FR-4 core, which Studio now draws
  (`shots/pic-edge.png`, `shots/sheet-edge.png`). They also have depth of field and solder fillets, which Studio
  does not.
- design-slop audit of the look bar (`snaps/app-studio-bar.png`, `snaps/app-3d-dark-lab-bar.png`): one quality
  defect, the turntable glyph read as a swirl; it is a video-camera glyph now. No Floor or Reflex findings.
- Turntable: CLI `--turntable 30` on jetson wrote 30 PNG frames and `tt/jetson.mp4` through ffmpeg. The app's
  turntable button runs the same code path; it was not run end to end in the app.

## Remaining

- The 3D oracle gates (`xtask render3d-compare*`) need a real `kicad-cli`; the one on this Mac is a 0-byte file.
  Run them on the PC. On macOS the xtask oracles write to a hard-coded `D:/kelvin/oracle/...`, which becomes a
  folder named `D:` inside the worktree (`xtask/src/plot.rs:7`, `variants.rs:13`, the 3D render gate); I removed the
  one my run made. The classic path is unchanged by construction (see Verification).
- The app's frame time was measured headless (`--bench` GPU time, rune `--trace` CPU time); a windowed run at
  2880x1800 needs the user's desktop session.
- Depth of field and solder fillets (pcb2blender has both) are not in the spec; not done.
- The app's default 3D preset "Follow plot settings" hides the mask on boards whose plot settings omit it, so Studio
  shows those boards unmasked by default; that preset is the appearance lane's decision.
- Full app test suite on macOS has failures from macOS key names and other areas; none touch the 3D view.
