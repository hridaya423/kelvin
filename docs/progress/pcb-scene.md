# pcb-scene stream

Branch `t3/pcb-scene-builder`. Turns a loaded `Board` into a `kelvin_render::Scene` as KiCad 10.0.8's board editor draws it.

Build with `CARGO_TARGET_DIR=D:/kelvin/target-pcb-scene` and `-j 4`, packages `-p kelvin-engine -p kelvin-render -p xtask`.

## Done

- Painter port of `pcbnew/pcb_painter.cpp` in `crates/render/src/pcb/paint/`:
  - tracks, arcs, and vias, with net names, clearance, hole walls, backdrill and post-machining indicators, and blind-via hole pies
  - pads, with effective shapes, margins, custom primitives, hole walls, clearance, net names, and numbers
  - shapes (with dashes and hatch), text, text boxes, tables, zones (fill, outline, and hatch), all five dimension kinds, targets, points, the footprint anchor, and the board outline area
- Colours and layers: the KiCad default and classic palettes, the Kelvin palette, the view-layer rendering order, visibility, high contrast, and flip.
- `BoardScene` builder in `crates/render/src/pcb/mod.rs`, with incremental updates per item, zoom, visibility, active layer, and palette.
- `pcb_snap` example: headless PNGs of a board.
- `cargo xtask pcb-scene-compare [filter]`: the gate against `kicad-cli pcb export svg`.

## Gate: pcb-scene-compare

How it works:

1. Copy the board and its `.kicad_pro` to `D:/kelvin/oracle/pcb-scene/<board>/`.
2. Run `kicad-cli pcb export svg --mode-multi --black-and-white --exclude-drawing-sheet --page-size-mode 1 --drill-shape-opt 0` once per board for all seven layers. The SVG files are kept in `svg/` and reused.
3. Run `pcb_snap --plot --mono --pitch 25 --margin 8 --layers L`. Copper layers add `--holes`. The pitch is 25 µm, raised so that the long side is at most 4000 px. `pcb_snap` prints the exact view box.
4. Rewrite the SVG root element to that view box at that pixel size. Screenshot it with headless Edge, with a profile in `%TMP%/edge-pcb-scene` that is deleted after the run. The page and the screenshot are kept; when the page is unchanged, the next run reuses the screenshot.
5. Threshold both images at 128. Report the IoU of inked pixels, and the largest 4-connected region of differing pixels. Only pixels whose four neighbours also differ count, so 1-pixel boundary slivers from anti-aliasing are not counted as a region.
6. A layer passes at IoU >= 0.97 and a largest region <= 0.5 mm². A diff PNG is written next to the SVG: red is ours only, blue is KiCad only.

`--plot` turns off what a plot does not draw: KiCad's `IsPrinting` (`DisplayOptions.printing`), net names, pad numbers, pad clearance, and the editor-only elements (anchor, locked shadow, net-name layers, board outline area, ratsnest, drawing sheet, points, hole walls).

Layers: F.Cu, B.Cu, F.Mask, F.SilkS, B.SilkS, F.Fab, Edge.Cuts.

Boards: the 18 demos, plus these QA boards:

| Board | Covers |
| --- | --- |
| api_kitchen_sink | all dimension kinds, table, text box, barcode, knockout text, teardrops, points, reference image |
| custom_pads | custom pad primitives |
| padstacks | blind and micro vias, padstacks |
| issue18142 | blind and micro vias |
| issue22536 | target, micro vias |
| issue11814 | hatched zones, teardrops |
| issue5093 | custom pads, hatched zones |
| issue12831 | orthogonal dimensions |
| issue6945 | leader dimension |
| issue24312 | radial dimension |
| issue24525 | table, barcode |
| ipc2581/textbox-border | text box border |

Run one board per process: `cargo xtask pcb-scene-compare <board>` (exact board name). `D:/kelvin/tmp/pcb-scene-gate.sh` runs all 30 boards this way, writes each log to `D:/kelvin/oracle/pcb-scene-logs/<board>.log`, and rewrites the results below after each board.

## Public API for app-wire

Module `kelvin_render::pcb`. `crates/render/examples/pcb_snap.rs` is a complete caller.

### Build a scene for a board

```rust
let inputs = Inputs::default();                       // or from connectivity, see below
let view = ViewOptions::default();                    // Kelvin palette, all layers, F.Cu active
let camera = Camera::fit(lo, hi, (w, h), margin_px);  // kelvin_render::Camera
let mut bs = BoardScene::build(&board, &inputs, view, camera.pixels_per_nm);
```

- `board: &kelvin_engine::pcb::board::Board`, as the parser returns it.
- `inputs: &Inputs` holds what KiCad computes outside the painter. All three fields may stay empty:
  - `unconnected: HashSet<(Kiid, PcbLayerId)>`: pad and via copper that `IsConnectedOnLayer` removes (unconnected-layer removal).
  - `clearance: HashMap<(Kiid, PcbLayerId), i32>`: `GetOwnClearance` per item and copper layer, for the clearance outlines.
  - `net_names: HashMap<i32, String>`: `GetDisplayNetname` by net code.
- `pixels_per_nm`: the zoom. It selects KiCad's level of detail (`ViewGetLOD`): which labels, pad numbers, and small items are drawn. `Camera::fit(lo, hi, size, margin)` gives a first value; `bs.bounds()` gives the extent of what was drawn.

The output is `bs.scene: kelvin_render::Scene`. Draw it with `Renderer::sync(device, queue, &mut bs.scene)` and then `render_layers` and `composite`, or headless with `render_png(&bs.scene, &camera, size)`. `Renderer::sync` uploads only the ranges that changed since the last call.

### Inputs of the view: `ViewOptions`

| Field | What it sets | Call that changes it | Cost |
| --- | --- | --- | --- |
| `visibility.layers: Lset` | visible board layers | `set_visibility(&board, &inputs, v)` | repaints the items whose LOD reads visibility (pads, vias, footprint text), then restyles |
| `visibility.hidden_elements: HashSet<i32>` | hidden GAL layers (`LAYER_*`, for example `LAYER_PADS`, `LAYER_ZONES`) | `set_visibility` | as above |
| `active_layer: i32`, `high_contrast: HighContrastMode` | active layer and Normal, Dimmed, or Hidden inactive layers | `set_active_layer(&board, &inputs, layer, mode)` | in Normal mode: restyle and reorder only; with Dimmed or Hidden: also repaints the items that read the active layer |
| `palette: Palette` | `Kelvin`, `KiCad`, `KiCadClassic` | `set_palette(p)` | restyle only, no repaint |
| `display: DisplayOptions` | net names, clearance outlines, sketch (outline) modes for pads, tracks, vias, graphics, and text, pad numbers, zone display mode, printing | `set_view(&board, &inputs, view)` | full rebuild |
| `flipped: bool` | board viewed from the back | `set_view` | full rebuild |
| zoom | `pixels_per_nm` | `set_zoom(&board, &inputs, ppnm)` | repaints only the items whose LOD threshold lies between the old and the new zoom |

Layer order: KiCad's rendering order for the active layer (`pcb_draw_panel_gal.cpp`), applied by every restyle. Colours: one scene layer per (KiCad view layer, paint class); `bs.layers()` lists `(view_layer, paint, LayerId)`, and `bs.settings()` holds the `RenderSettings` (colours by view layer).

### From an item to its primitives

- `ItemId` names a board item by its index in the `Board`: `Track(i)`, `Drawing(i)`, `Zone(i)`, `Point(i)`, `Footprint(f)`, `FpPad(f, i)`, `FpDrawing(f, i)`, `FpField(f, i)`, `FpZone(f, i)`, `FpPoint(f, i)`, `BoardOutline`. `board_items(&board)` lists them all.
- `bs.handles(item) -> &[Handle]`: the scene primitives of one item.
- `bs.update_item(&board, &inputs, item)`: after an edit, removes the item's primitives and paints it again. The cost is one item's painter run plus the GPU upload of its slots. Indices shift when items are added or removed: after such an edit, call `update_item` for the changed indices or rebuild.

### Selection and highlight

- `bs.set_emphasis(item, Emphasis::Highlight | Emphasis::Dim | Emphasis::Normal)` sets every primitive of the item. The emphasis buffer is uploaded by range; no repaint.
- Net highlight (KiCad's `highlightNet`): set `Highlight` on the items of the net. Set `bs.scene.dim_normal = true` to dim every item with `Normal` emphasis, as KiCad dims what is not highlighted. The map from net to items comes from the board (`net` of tracks, pads, zones) or from connectivity.
- Selection: KiCad draws a selected item brightened, plus a selection shadow. The scene has `Highlight` only; the shadow is not drawn yet (see Remaining).

### Build time

Release build, `pcb_snap` on `jetson-agx-thor-baseboard` (whole board, 1600x1200, Kelvin palette, at 9aba7db): parse 0.68 s; `BoardScene::build` 2.5 to 3.2 s over three runs; 2,538,057 primitives in 99 scene layers; first GPU render 1.3 to 2.1 s. `pic_programmer`: build 45 ms, 44,702 primitives. A full build is too slow for every frame on a large board: app-wire builds once per board and then uses the incremental calls above.

## Results

<!-- gate:start -->

Boards run: 5 of 30. Layers: 29 pass, 6 fail.

| Board | Pass | Fail | Lowest IoU | Largest region (mm²) | Failing layers |
| --- | --- | --- | --- | --- | --- |
| CM5_MINIMA_3 | 6 | 1 | 0.9347 | 0.112 | B.SilkS |
| complex_hierarchy | 6 | 1 | 0.9638 | 0.000 | F.SilkS |
| ecc83-pp | 6 | 1 | 0.9652 | 0.000 | F.Fab |
| ecc83-pp_v2 | 6 | 1 | 0.9371 | 0.000 | Edge.Cuts |
| interf_u | 5 | 2 | 0.9425 | 0.000 | F.Fab, Edge.Cuts |

<details><summary>Per layer</summary>

| Board | Layer | Result | IoU | Largest region (mm²) at (x, y) mm | Inked px ours / KiCad |
| --- | --- | --- | --- | --- | --- |
| CM5_MINIMA_3 | F.Cu | pass | 0.9968 | 0.000 at (74.85, 20.05) | 3615772 / 3622366 |
| CM5_MINIMA_3 | B.Cu | pass | 0.9979 | 0.000 at (74.85, 20.05) | 3835544 / 3839334 |
| CM5_MINIMA_3 | F.Mask | pass | 0.9958 | 0.000 at (74.85, 20.05) | 798733 / 800121 |
| CM5_MINIMA_3 | F.SilkS | pass | 0.9869 | 0.112 at (100.30, 65.65) | 560274 / 565029 |
| CM5_MINIMA_3 | B.SilkS | **fail** | 0.9347 | 0.109 at (94.90, 73.55) | 169500 / 181015 |
| CM5_MINIMA_3 | F.Fab | pass | 0.9748 | 0.000 at (74.85, 20.05) | 142371 / 145615 |
| CM5_MINIMA_3 | Edge.Cuts | pass | 0.9814 | 0.000 at (74.85, 20.05) | 22146 / 22168 |
| complex_hierarchy | F.Cu | pass | 0.9960 | 0.000 at (87.70, 51.60) | 882554 / 880592 |
| complex_hierarchy | B.Cu | pass | 0.9982 | 0.000 at (87.70, 51.60) | 9716252 / 9727439 |
| complex_hierarchy | F.Mask | pass | 0.9960 | 0.000 at (87.70, 51.60) | 694543 / 692634 |
| complex_hierarchy | F.SilkS | **fail** | 0.9638 | 0.000 at (87.70, 51.60) | 482655 / 498985 |
| complex_hierarchy | B.SilkS | pass | 1.0000 | 0.000 at (87.70, 51.60) | 0 / 0 |
| complex_hierarchy | F.Fab | pass | 0.9760 | 0.000 at (87.70, 51.60) | 576774 / 588634 |
| complex_hierarchy | Edge.Cuts | pass | 0.9897 | 0.000 at (87.70, 51.60) | 116447 / 117657 |
| ecc83-pp | F.Cu | pass | 0.9970 | 0.000 at (121.08, 89.97) | 350704 / 349955 |
| ecc83-pp | B.Cu | pass | 0.9989 | 0.000 at (121.08, 89.97) | 2583985 / 2584742 |
| ecc83-pp | F.Mask | pass | 0.9970 | 0.000 at (121.08, 89.97) | 350704 / 349955 |
| ecc83-pp | F.SilkS | pass | 0.9836 | 0.000 at (121.08, 89.97) | 144028 / 145898 |
| ecc83-pp | B.SilkS | pass | 1.0000 | 0.000 at (121.08, 89.97) | 0 / 0 |
| ecc83-pp | F.Fab | **fail** | 0.9652 | 0.000 at (121.08, 89.97) | 113468 / 116835 |
| ecc83-pp | Edge.Cuts | pass | 0.9998 | 0.000 at (121.08, 89.97) | 43296 / 43303 |
| ecc83-pp_v2 | F.Cu | pass | 0.9966 | 0.000 at (119.81, 90.61) | 341202 / 340409 |
| ecc83-pp_v2 | B.Cu | pass | 0.9990 | 0.000 at (119.81, 90.61) | 2299869 / 2300059 |
| ecc83-pp_v2 | F.Mask | pass | 0.9966 | 0.000 at (119.81, 90.61) | 341202 / 340409 |
| ecc83-pp_v2 | F.SilkS | pass | 0.9857 | 0.000 at (119.81, 90.61) | 156457 / 158093 |
| ecc83-pp_v2 | B.SilkS | pass | 1.0000 | 0.000 at (119.81, 90.61) | 0 / 0 |
| ecc83-pp_v2 | F.Fab | pass | 0.9743 | 0.000 at (119.81, 90.61) | 101438 / 103352 |
| ecc83-pp_v2 | Edge.Cuts | **fail** | 0.9371 | 0.000 at (119.81, 90.61) | 28847 / 30782 |
| interf_u | F.Cu | pass | 0.9969 | 0.000 at (79.17, 34.09) | 3243403 / 3237877 |
| interf_u | B.Cu | pass | 0.9963 | 0.000 at (79.17, 34.09) | 12553732 / 12582663 |
| interf_u | F.Mask | pass | 0.9960 | 0.000 at (79.17, 34.09) | 1675660 / 1670155 |
| interf_u | F.SilkS | pass | 0.9788 | 0.000 at (79.17, 34.09) | 417275 / 425437 |
| interf_u | B.SilkS | pass | 1.0000 | 0.000 at (79.17, 34.09) | 0 / 0 |
| interf_u | F.Fab | **fail** | 0.9425 | 0.000 at (79.17, 34.09) | 296711 / 313828 |
| interf_u | Edge.Cuts | **fail** | 0.9678 | 0.000 at (79.17, 34.09) | 98079 / 101339 |

</details>

<!-- gate:end -->

