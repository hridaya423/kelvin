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

## Done

(see below as work lands)

## Remaining

- everything above
