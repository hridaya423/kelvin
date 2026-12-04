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

- Studio honours the 3D view's layer visibility each frame (copper, mask, silk per side), as the classic redraw does,
  with one product rule (decided 2026-12-04, critic finding 8): under the preset "Follow plot settings" Studio shows
  the board as made, with mask and silk on both sides, whatever the plot settings say. The app builds a second
  `BoardAdapter` with those four layers on, in parallel with the main one, and Studio takes mask and silk from it
  (`viewer3d/mod.rs` `as_made_settings`, `pbr/renderer.rs` `place_key`). Classic keeps KiCad's behaviour. Every other
  preset and every layer the user hides by hand is honoured by Studio too.
- The look bar's three swatches and the stage fill take their colours from the render presets, not from theme
  tokens: they are content (the picture's own backdrop), like the layer swatches of the Appearance panel. Spacing,
  strokes, press scale and disabled opacity come from `theme` tokens.
- Leaving Studio frees its render targets; the bake stays, so switching back is instant.
- In the app Studio renders with a transparent backdrop over a stage filled with the preset's backdrop colour, so the
  picture has no seam at the edge of the Appearance panel; captures and `kelvin pcb render --studio` keep the full
  backdrop gradient and vignette (or a transparent background with `--background transparent` / the capture command).
- The 3D tool strip must equal KiCad's toolbar (test `the_tool_strip_of_the_3d_viewer_is_the_toolbar_of_kicad`), so
  the look switch is a separate bar on the stage, not part of the strip.
- The look and the lighting persist in Kelvin's `kelvin.json` (key `viewer3d`), never in KiCad's settings files.
- Captures keep the view's shape, scaled to fit 3840x2160 (stills) or 1920x1080 (turntable, 120 frames, 30 fps MP4
  through ffmpeg when it is on the PATH). A capture asked for during a 3D build waits for the build.
- Grid and bounding boxes stay Classic-only (they are CAD aids, not part of a product shot); the navigator is drawn
  over Studio by the classic renderer's navigator code alone (`render_3d_opengl::redraw_navigator`), not by a full
  classic redraw.
- No analytic key-light specular. The key light already reflects as a softbox of the environment; the GGX and
  clearcoat key lobes counted it twice and washed out the mask in close-ups (renders `fix/after` with the lobe at 1.0
  versus without). The dead code is deleted.
- Board faces are drawn as one quad per side, cut in the fragment shader by a fourth baked channel (board outline,
  holes and tented via caps) with a coverage sample mask; the walls stay geometry. The triangulated faces made
  sliver triangles that cost a tile GPU 15 ms per frame on jetson. Shadow maps still use the exact triangulation.

## Critic round 1 (2026-12-04, report `~/kelvin-build/critic/studio3d.md`)

Scratch: `~/kelvin-build/tmp-studio3d/fix/` (`before/` = the lane head before the round, binary `kelvin-before`;
`after/` = this round; `cmp/` = side-by-side pairs, before left; `set.sh before|after [views]` re-renders the set;
`r.sh` sets the environment, `ANT3DMDL` points at `ant3d/`, 45 stand-in model files from KiCad's stock library for
971 of jetson's 1007 model instances).

| Finding | Outcome | Evidence |
| --- | --- | --- |
| Transparent PNG premultiplied | Fixed: the composite writes straight alpha with `Backdrop::Clear`. | top edge pixel of `video-transparent` at x=700: before (11,11,11,a84), after (36,35,36,a84), opaque neighbour (41,40,40) |
| Tonemap after resolve | Fixed: samples are compressed `c/(1+max)` before the MSAA resolve and expanded after it, then ACES. | `cmp-glare.png` |
| Cut edge = body x 1.5 | Fixed: a light FR-4 core (`cut_core`, luminance 0.4) with the mask band. | `cmp-white.png`, `cmp/flip.png` (bottom row), `cmp/video-bottom.png` |
| Mask albedo > 1 | Fixed: albedo over laminate and over copper capped at 0.9. | `cmp-whiteclose.png`, `cmp/white-crop.png` (copper shows as cream shapes under white mask) |
| Key specular dead | Deleted (decided by renders, see Decisions). | `cmp/video-close.png`, `cmp/xwarm.png` |
| Relief sawtooth, via halo | Fixed: blurred height (sigma max(1.2 texel, 0.04 mm)) to a baked half-res slope map with mips, B-spline sampling when magnified. | `cmp/xclose-crop.png`, `cmp-teeth.png` |
| Lighting flips under the board | Fixed: the rig (key, shadow map, environment) is chosen by fragment height, not by camera side. | crystal wall at -89.5/-90.5 deg: before (162,129,84)/(128,98,59), after (162,129,84)/(150,119,76) |
| Glare washes silk (dark lab) | Fixed: dark-lab rim strips lowered, mask clearcoat roughness 0.14 (porcelain and warm 0.16). | `cmp/dark.png` |
| One device, no rebake per capture | Fixed: captures and export run on the view's device and reuse its bake (`Studio::share`). | code |
| `--studio` optional value | Fixed (`take_preset`, test `studio_takes_an_optional_preset`). | test |
| Look bar spacing literals | Fixed: `space`, `stroke`, `motion` tokens. | code |
| Silent capture failures | Fixed: a toast for each failure (no board file, GPU, write, ffmpeg). | code |
| ffmpeg console window, kelvin.json overwrite, per-frame allocations, NaN normal | Fixed: `CREATE_NO_WINDOW`; a parse error leaves the file alone (test `a_broken_settings_file_is_not_overwritten`); persistent uniform buffers and cached bind groups; `safe_normal`. | code, test |
| Default view unmasked | Fixed by the as-made rule (Decisions). | `fix/app/pic-studio-after2.png` |
| Jetson without models, app p95 | Re-measured with 971 of 1007 model instances; cause of the CPU time found and removed: the navigator ran a full classic redraw (every model) each frame. See Numbers. | `fix/sample-studio.txt` |

Observed, not changed: in the app's default near top-down view the overhead softbox reflects in the mask and the
green reads sage (`fix/app/pic-studio-after2.png`). The CLI hero angle does not show it.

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

## Numbers, critic round 1 (MacBook M4 Pro, 2026-12-04)

Jetson with `ANT3DMDL` set to `~/kelvin-build/tmp-studio3d/fix/ant3d`: 45 links to files of KiCad's stock 3D library
(`/Applications/KiCad/KiCad.app/Contents/SharedSupport/3dmodels`) under the names the board asks for, the stock
model where the name matches and a stand-in of the same package otherwise. 971 of the 1007 `${ANT3DMDL}` model instances resolve;
the 36 left are parts with no stock file or a wrong-sized stand-in, so left out on purpose: the Jetson module, M.2
sockets and modules, SFP28 cage and connector, standoffs 9774*, PowerPAK 1212, DHVQFN-14, oscillators, a coin cell. `-D ANT3DMDL=...` does not reach
the model resolver; the environment variable does.

- GPU, `kelvin pcb render --studio --bench 240 -w 2880 -h 1800` (debug build, GPU-complete): hero porcelain
  5.68 ms (176 fps), close-up zoom 3 dark 10.97 ms (91 fps; the critic measured 15.79 ms with 12 model types),
  `-60,0,120` zoom 1.5 warm 8.82 ms (113 fps). Bake 61 to 82 ms, studio scene 47 to 127 ms.
- App CPU, `--scene 3d-turned --size 1440x900 --scale 2 --script fix/orbit.json --fps 60 --trace`, 373 frames:
  release build: Studio p50 1.57 ms, p95 2.10 ms; Classic p50 4.67 ms, p95 7.23 ms. 3D build 3.9 s.
  Debug build, Studio: before the navigator fix p50 9.16 ms, p95 25.56 ms; after p50 5.60 ms, p95 22.44 ms (the
  debug p95 is unoptimised wgpu and rune code, and the orbit runs while pick geometry builds on another thread for
  29 s). Debug Classic: p50 32.4 ms, p95 72.6 ms.
  The cause (`sample`, `fix/sample-studio.txt`): 159 of 182 samples of the 3D view's render were the classic
  `redraw` under the Studio navigator walking every model; `redraw_navigator` builds only the navigator.

## Numbers before critic round 1 (MacBook M4 Pro, debug build)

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

- On macOS the xtask oracles write to a hard-coded `D:/kelvin/oracle/...`, which becomes a
  folder named `D:` inside the worktree (`xtask/src/plot.rs:7`, `variants.rs:13`, the 3D render gate); I removed the
  one my run made. The classic path is unchanged by construction (see Verification).
- The app's frame time was measured headless (`--bench` GPU time, rune `--trace` CPU time); a windowed run at
  2880x1800 needs the user's desktop session.
- Depth of field and solder fillets (pcb2blender has both) are not in the spec; not done.
- The app's default 3D preset "Follow plot settings" hides the mask on boards whose plot settings omit it, so Studio
  shows those boards unmasked by default; that preset is the appearance lane's decision.
- Full app test suite on macOS has failures from macOS key names and other areas; none touch the 3D view.
