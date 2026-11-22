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
3. Run `pcb_snap --plot --mono --pitch 25 --margin 8 --layers L`. Copper layers add `--holes`. The pitch is 25 µm, raised so that the long side is at most 6000 px (jetson-agx-thor-baseboard: 30 µm; microwave: 48.7 µm). `pcb_snap` prints the exact view box.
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
let connectivity = build_connectivity(&mut board);     // kelvin_engine::pcb::connectivity
let inputs = Inputs::from_connectivity(&board, &connectivity);
let view = ViewOptions::default();                    // Kelvin palette, all layers, F.Cu active
let camera = Camera::fit(lo, hi, (w, h), margin_px);  // kelvin_render::Camera
let mut bs = BoardScene::build(&board, &inputs, view, camera.pixels_per_nm);
```

- `board: &kelvin_engine::pcb::board::Board`, as the parser returns it.
- `inputs: &Inputs` holds what KiCad computes outside the painter. `Inputs::from_connectivity(&board, &kelvin_engine::pcb::connectivity::build_connectivity(&mut board))` fills `unconnected`; without it, pads and vias that remove unconnected layers keep all their copper. The fields:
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

Boards run: 30 of 30. Layers: 163 pass, 47 fail.

| Board | Pass | Fail | Lowest IoU | Largest region (mm²) | Failing layers |
| --- | --- | --- | --- | --- | --- |
| CM5_MINIMA_3 | 6 | 1 | 0.9347 | 0.112 | B.SilkS |
| complex_hierarchy | 6 | 1 | 0.9638 | 0.000 | F.SilkS |
| ecc83-pp | 6 | 1 | 0.9652 | 0.000 | F.Fab |
| ecc83-pp_v2 | 6 | 1 | 0.9371 | 0.000 | Edge.Cuts |
| interf_u | 5 | 2 | 0.9425 | 0.000 | F.Fab, Edge.Cuts |
| jetson-agx-thor-baseboard | 4 | 3 | 0.8412 | 0.003 | F.SilkS, B.SilkS, F.Fab |
| kit-dev-coldfire-xilinx_5213 | 7 | 0 | 0.9727 | 0.000 | - |
| microwave | 6 | 1 | 0.0000 | 0.001 | F.SilkS |
| multichannel_mixer | 4 | 3 | 0.9391 | 0.006 | F.SilkS, B.SilkS, F.Fab |
| multichannel_mixer-unrouted | 4 | 3 | 0.9391 | 0.006 | F.SilkS, B.SilkS, F.Fab |
| One-Air-Max | 5 | 2 | 0.9642 | 0.239 | B.SilkS, F.Fab |
| pic_programmer | 6 | 1 | 0.9665 | 0.000 | F.Fab |
| RoyalBlue54L-Feather | 3 | 4 | 0.7157 | 0.171 | F.SilkS, B.SilkS, F.Fab, Edge.Cuts |
| sonde xilinx | 5 | 2 | 0.9639 | 0.000 | F.SilkS, F.Fab |
| StickHub | 6 | 1 | 0.8942 | 0.001 | B.SilkS |
| tinytapeout-demo | 5 | 2 | 0.9545 | 0.558 | F.SilkS, F.Fab |
| video | 3 | 4 | 0.9317 | 0.000 | B.Cu, F.SilkS, B.SilkS, F.Fab |
| vme-wren | 4 | 3 | 0.9498 | 0.053 | F.SilkS, B.SilkS (pcb_snap failed), F.Fab (pcb_snap failed) |
| api_kitchen_sink | 3 | 4 | 0.1072 | 233.694 | F.Cu, F.SilkS, F.Fab, Edge.Cuts |
| custom_pads | 6 | 1 | 0.8692 | 0.000 | F.SilkS |
| padstacks | 6 | 1 | 0.9501 | 0.050 | F.SilkS |
| issue18142 | 7 | 0 | 0.9728 | 0.000 | - |
| issue22536 | 7 | 0 | 0.9778 | 0.000 | - |
| issue11814 | 6 | 1 | 0.9255 | 0.001 | F.SilkS |
| issue5093 | 6 | 1 | 0.9235 | 0.000 | Edge.Cuts |
| issue12831 | 5 | 2 | 0.9528 | 0.000 | F.SilkS, F.Fab |
| issue6945 | 7 | 0 | 0.9737 | 0.000 | - |
| issue24312 | 7 | 0 | 0.9758 | 0.000 | - |
| issue24525 | 6 | 1 | 0.2688 | 15.825 | Edge.Cuts |
| textbox-border | 6 | 1 | 0.7461 | 0.003 | F.SilkS |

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
| jetson-agx-thor-baseboard | F.Cu | pass | 0.9940 | 0.000 at (59.69, 53.47) | 6568649 / 6568902 |
| jetson-agx-thor-baseboard | B.Cu | pass | 0.9919 | 0.000 at (59.69, 53.47) | 4534103 / 4532457 |
| jetson-agx-thor-baseboard | F.Mask | pass | 0.9918 | 0.000 at (59.69, 53.47) | 2293814 / 2294339 |
| jetson-agx-thor-baseboard | F.SilkS | **fail** | 0.8614 | 0.003 at (209.93, 80.47) | 857409 / 885859 |
| jetson-agx-thor-baseboard | B.SilkS | **fail** | 0.8412 | 0.003 at (200.33, 67.09) | 689884 / 715155 |
| jetson-agx-thor-baseboard | F.Fab | **fail** | 0.8689 | 0.003 at (161.39, 63.82) | 5005008 / 5146927 |
| jetson-agx-thor-baseboard | Edge.Cuts | pass | 1.0000 | 0.000 at (59.69, 53.47) | 68662 / 68663 |
| kit-dev-coldfire-xilinx_5213 | F.Cu | pass | 0.9933 | 0.000 at (70.91, 55.67) | 3586218 / 3593485 |
| kit-dev-coldfire-xilinx_5213 | B.Cu | pass | 0.9980 | 0.000 at (70.91, 55.67) | 17000542 / 17017305 |
| kit-dev-coldfire-xilinx_5213 | F.Mask | pass | 0.9941 | 0.000 at (70.91, 55.67) | 2038326 / 2037541 |
| kit-dev-coldfire-xilinx_5213 | F.SilkS | pass | 0.9766 | 0.000 at (70.91, 55.67) | 785178 / 801308 |
| kit-dev-coldfire-xilinx_5213 | B.SilkS | pass | 0.9734 | 0.000 at (70.91, 55.67) | 31785 / 32537 |
| kit-dev-coldfire-xilinx_5213 | F.Fab | pass | 0.9727 | 0.000 at (70.91, 55.67) | 859972 / 881096 |
| kit-dev-coldfire-xilinx_5213 | Edge.Cuts | pass | 0.9779 | 0.000 at (70.91, 55.67) | 265518 / 271508 |
| microwave | F.Cu | pass | 0.9972 | 0.000 at (59.30, 80.89) | 535556 / 535853 |
| microwave | B.Cu | pass | 1.0000 | 0.000 at (59.30, 80.89) | 0 / 0 |
| microwave | F.Mask | pass | 1.0000 | 0.000 at (59.30, 80.89) | 0 / 0 |
| microwave | F.SilkS | **fail** | 0.0000 | 0.001 at (203.11, 117.26) | 0 / 54 |
| microwave | B.SilkS | pass | 1.0000 | 0.000 at (59.30, 80.89) | 0 / 0 |
| microwave | F.Fab | pass | 1.0000 | 0.000 at (59.30, 80.89) | 0 / 0 |
| microwave | Edge.Cuts | pass | 1.0000 | 0.000 at (59.30, 80.89) | 101732 / 101733 |
| multichannel_mixer | F.Cu | pass | 0.9994 | 0.000 at (89.26, 43.46) | 18040129 / 18046037 |
| multichannel_mixer | B.Cu | pass | 0.9982 | 0.000 at (89.26, 43.46) | 14950187 / 14969057 |
| multichannel_mixer | F.Mask | pass | 0.9954 | 0.000 at (89.26, 43.46) | 1244853 / 1246485 |
| multichannel_mixer | F.SilkS | **fail** | 0.9469 | 0.006 at (185.33, 140.08) | 416459 / 422546 |
| multichannel_mixer | B.SilkS | **fail** | 0.9617 | 0.000 at (89.26, 43.46) | 217937 / 225623 |
| multichannel_mixer | F.Fab | **fail** | 0.9391 | 0.000 at (89.26, 43.46) | 329863 / 346939 |
| multichannel_mixer | Edge.Cuts | pass | 1.0000 | 0.000 at (89.26, 43.46) | 35360 / 35360 |
| multichannel_mixer-unrouted | F.Cu | pass | 0.9994 | 0.000 at (89.26, 43.46) | 16830120 / 16835420 |
| multichannel_mixer-unrouted | B.Cu | pass | 0.9985 | 0.000 at (89.26, 43.46) | 13897195 / 13910269 |
| multichannel_mixer-unrouted | F.Mask | pass | 0.9954 | 0.000 at (89.26, 43.46) | 1244853 / 1246485 |
| multichannel_mixer-unrouted | F.SilkS | **fail** | 0.9469 | 0.006 at (185.33, 140.08) | 416459 / 422546 |
| multichannel_mixer-unrouted | B.SilkS | **fail** | 0.9615 | 0.000 at (89.26, 43.46) | 162560 / 168302 |
| multichannel_mixer-unrouted | F.Fab | **fail** | 0.9391 | 0.000 at (89.26, 43.46) | 329863 / 346939 |
| multichannel_mixer-unrouted | Edge.Cuts | pass | 1.0000 | 0.000 at (89.26, 43.46) | 35360 / 35360 |
| One-Air-Max | F.Cu | pass | 0.9995 | 0.000 at (96.16, 50.62) | 8363232 / 8362206 |
| One-Air-Max | B.Cu | pass | 0.9983 | 0.000 at (96.16, 50.62) | 7219699 / 7225757 |
| One-Air-Max | F.Mask | pass | 0.9988 | 0.000 at (96.16, 50.62) | 569509 / 569055 |
| One-Air-Max | F.SilkS | pass | 0.9809 | 0.000 at (96.16, 50.62) | 214785 / 216160 |
| One-Air-Max | B.SilkS | **fail** | 0.9642 | 0.239 at (143.11, 82.29) | 692364 / 709018 |
| One-Air-Max | F.Fab | **fail** | 0.9687 | 0.113 at (124.81, 118.79) | 92196 / 94665 |
| One-Air-Max | Edge.Cuts | pass | 0.9972 | 0.000 at (96.16, 50.62) | 65484 / 65462 |
| pic_programmer | F.Cu | pass | 0.9950 | 0.000 at (73.45, 40.43) | 1514480 / 1513952 |
| pic_programmer | B.Cu | pass | 0.9988 | 0.000 at (73.45, 40.43) | 16897653 / 16909083 |
| pic_programmer | F.Mask | pass | 0.9955 | 0.000 at (73.45, 40.43) | 1175499 / 1173374 |
| pic_programmer | F.SilkS | pass | 0.9782 | 0.000 at (73.45, 40.43) | 593131 / 604640 |
| pic_programmer | B.SilkS | pass | 0.9855 | 0.000 at (73.45, 40.43) | 2859 / 2899 |
| pic_programmer | F.Fab | **fail** | 0.9665 | 0.000 at (73.45, 40.43) | 466129 / 480217 |
| pic_programmer | Edge.Cuts | pass | 1.0000 | 0.000 at (73.45, 40.43) | 77708 / 77710 |
| RoyalBlue54L-Feather | F.Cu | pass | 0.9964 | 0.000 at (118.90, 93.35) | 1429258 / 1431260 |
| RoyalBlue54L-Feather | B.Cu | pass | 0.9967 | 0.000 at (118.90, 93.35) | 1566258 / 1568017 |
| RoyalBlue54L-Feather | F.Mask | pass | 0.9939 | 0.000 at (118.90, 93.35) | 431252 / 431744 |
| RoyalBlue54L-Feather | F.SilkS | **fail** | 0.7991 | 0.135 at (141.30, 109.55) | 71735 / 77357 |
| RoyalBlue54L-Feather | B.SilkS | **fail** | 0.7157 | 0.171 at (137.57, 96.17) | 53567 / 58333 |
| RoyalBlue54L-Feather | F.Fab | **fail** | 0.9674 | 0.000 at (118.90, 93.35) | 211484 / 217872 |
| RoyalBlue54L-Feather | Edge.Cuts | **fail** | 0.9190 | 0.000 at (118.90, 93.35) | 25314 / 27467 |
| sonde xilinx | F.Cu | pass | 0.9916 | 0.000 at (103.10, 67.11) | 764584 / 767701 |
| sonde xilinx | B.Cu | pass | 0.9981 | 0.000 at (103.10, 67.11) | 4248384 / 4253464 |
| sonde xilinx | F.Mask | pass | 0.9940 | 0.000 at (103.10, 67.11) | 480817 / 480715 |
| sonde xilinx | F.SilkS | **fail** | 0.9639 | 0.000 at (103.10, 67.11) | 138757 / 143728 |
| sonde xilinx | B.SilkS | pass | 0.9907 | 0.000 at (103.10, 67.11) | 6404 / 6456 |
| sonde xilinx | F.Fab | **fail** | 0.9676 | 0.000 at (103.10, 67.11) | 194781 / 200946 |
| sonde xilinx | Edge.Cuts | pass | 0.9999 | 0.000 at (103.10, 67.11) | 79076 / 79084 |
| StickHub | F.Cu | pass | 0.9979 | 0.000 at (141.55, 79.80) | 691908 / 691970 |
| StickHub | B.Cu | pass | 0.9977 | 0.000 at (141.55, 79.80) | 809984 / 810246 |
| StickHub | F.Mask | pass | 0.9988 | 0.000 at (141.55, 79.80) | 225200 / 225120 |
| StickHub | F.SilkS | pass | 0.9802 | 0.000 at (141.55, 79.80) | 52600 / 53569 |
| StickHub | B.SilkS | **fail** | 0.8942 | 0.001 at (148.75, 114.05) | 101289 / 102957 |
| StickHub | F.Fab | pass | 0.9834 | 0.000 at (141.55, 79.80) | 59904 / 60584 |
| StickHub | Edge.Cuts | pass | 0.9971 | 0.000 at (141.55, 79.80) | 17950 / 17942 |
| tinytapeout-demo | F.Cu | pass | 0.9937 | 0.000 at (56.30, 53.30) | 8674733 / 8718772 |
| tinytapeout-demo | B.Cu | pass | 0.9988 | 0.000 at (56.30, 53.30) | 10025907 / 10029146 |
| tinytapeout-demo | F.Mask | pass | 0.9933 | 0.000 at (56.30, 53.30) | 1535739 / 1539022 |
| tinytapeout-demo | F.SilkS | **fail** | 0.9695 | 0.558 at (136.50, 85.88) | 1365402 / 1383353 |
| tinytapeout-demo | B.SilkS | pass | 0.9737 | 0.323 at (89.97, 84.35) | 1570455 / 1577297 |
| tinytapeout-demo | F.Fab | **fail** | 0.9545 | 0.000 at (56.30, 53.30) | 770826 / 794668 |
| tinytapeout-demo | Edge.Cuts | pass | 0.9977 | 0.000 at (56.30, 53.30) | 60198 / 60181 |
| video | F.Cu | pass | 0.9844 | 0.000 at (53.18, 56.10) | 1855915 / 1870271 |
| video | B.Cu | **fail** | 0.9663 | 0.000 at (53.18, 56.10) | 2436895 / 2505833 |
| video | F.Mask | pass | 0.9925 | 0.000 at (53.18, 56.10) | 910834 / 911666 |
| video | F.SilkS | **fail** | 0.9543 | 0.000 at (53.18, 56.10) | 439418 / 459472 |
| video | B.SilkS | **fail** | 0.9317 | 0.000 at (53.18, 56.10) | 56860 / 60229 |
| video | F.Fab | **fail** | 0.9374 | 0.000 at (53.18, 56.10) | 136762 / 144823 |
| video | Edge.Cuts | pass | 0.9776 | 0.000 at (53.18, 56.10) | 65818 / 67329 |
| vme-wren | F.Cu | pass | 0.9857 | 0.000 at (70.63, 81.96) | 5111713 / 5140686 |
| vme-wren | B.Cu | pass | 0.9870 | 0.000 at (70.63, 81.96) | 3537274 / 3540942 |
| vme-wren | F.Mask | pass | 0.9920 | 0.000 at (70.63, 81.96) | 3189346 / 3196027 |
| vme-wren | F.SilkS | **fail** | 0.9498 | 0.053 at (114.87, 90.75) | 965458 / 987567 |
| vme-wren | B.SilkS | **fail** | - | pcb_snap failed | - |
| vme-wren | F.Fab | **fail** | - | pcb_snap failed | - |
| vme-wren | Edge.Cuts | pass | 0.9993 | 0.000 at (70.63, 81.96) | 30857 / 30856 |
| api_kitchen_sink | F.Cu | **fail** | 0.3450 | 43.776 at (236.56, 120.54) | 188171 / 539122 |
| api_kitchen_sink | B.Cu | pass | 0.9986 | 0.000 at (35.35, 29.10) | 3486579 / 3489752 |
| api_kitchen_sink | F.Mask | pass | 0.9975 | 0.000 at (35.35, 29.10) | 44812 / 44749 |
| api_kitchen_sink | F.SilkS | **fail** | 0.1072 | 233.694 at (229.82, 29.14) | 64569 / 589508 |
| api_kitchen_sink | B.SilkS | pass | 1.0000 | 0.000 at (35.35, 29.10) | 0 / 0 |
| api_kitchen_sink | F.Fab | **fail** | 0.9612 | 0.000 at (35.35, 29.10) | 13146 / 13467 |
| api_kitchen_sink | Edge.Cuts | **fail** | 0.9477 | 0.000 at (35.35, 29.10) | 26568 / 26654 |
| custom_pads | F.Cu | pass | 1.0000 | 0.000 at (49.80, 49.80) | 5160 / 5160 |
| custom_pads | B.Cu | pass | 1.0000 | 0.000 at (49.80, 49.80) | 0 / 0 |
| custom_pads | F.Mask | pass | 1.0000 | 0.000 at (49.80, 49.80) | 5160 / 5160 |
| custom_pads | F.SilkS | **fail** | 0.8692 | 0.000 at (49.80, 49.80) | 3365 / 3867 |
| custom_pads | B.SilkS | pass | 1.0000 | 0.000 at (49.80, 49.80) | 0 / 0 |
| custom_pads | F.Fab | pass | 0.9732 | 0.000 at (49.80, 49.80) | 13719 / 14081 |
| custom_pads | Edge.Cuts | pass | 1.0000 | 0.000 at (49.80, 49.80) | 16000 / 16000 |
| padstacks | F.Cu | pass | 0.9963 | 0.050 at (121.95, 78.97) | 91889 / 91808 |
| padstacks | B.Cu | pass | 0.9730 | 0.050 at (121.95, 78.97) | 4584 / 4482 |
| padstacks | F.Mask | pass | 0.9973 | 0.000 at (117.80, 77.80) | 83397 / 83414 |
| padstacks | F.SilkS | **fail** | 0.9501 | 0.000 at (117.80, 77.80) | 18984 / 19898 |
| padstacks | B.SilkS | pass | 1.0000 | 0.000 at (117.80, 77.80) | 0 / 0 |
| padstacks | F.Fab | pass | 0.9765 | 0.000 at (117.80, 77.80) | 7029 / 7196 |
| padstacks | Edge.Cuts | pass | 1.0000 | 0.000 at (117.80, 77.80) | 8960 / 8960 |
| issue18142 | F.Cu | pass | 0.9728 | 0.000 at (152.67, 89.08) | 147 / 143 |
| issue18142 | B.Cu | pass | 1.0000 | 0.000 at (152.67, 89.08) | 0 / 0 |
| issue18142 | F.Mask | pass | 1.0000 | 0.000 at (152.67, 89.08) | 0 / 0 |
| issue18142 | F.SilkS | pass | 1.0000 | 0.000 at (152.67, 89.08) | 0 / 0 |
| issue18142 | B.SilkS | pass | 1.0000 | 0.000 at (152.67, 89.08) | 0 / 0 |
| issue18142 | F.Fab | pass | 1.0000 | 0.000 at (152.67, 89.08) | 0 / 0 |
| issue18142 | Edge.Cuts | pass | 1.0000 | 0.000 at (152.67, 89.08) | 0 / 0 |
| issue22536 | F.Cu | pass | 0.9804 | 0.000 at (127.80, 80.80) | 62107 / 63027 |
| issue22536 | B.Cu | pass | 0.9867 | 0.000 at (127.80, 80.80) | 53803 / 54213 |
| issue22536 | F.Mask | pass | 0.9906 | 0.000 at (127.80, 80.80) | 31072 / 31052 |
| issue22536 | F.SilkS | pass | 0.9987 | 0.000 at (127.80, 80.80) | 9516 / 9524 |
| issue22536 | B.SilkS | pass | 1.0000 | 0.000 at (127.80, 80.80) | 0 / 0 |
| issue22536 | F.Fab | pass | 0.9778 | 0.000 at (127.80, 80.80) | 9730 / 9941 |
| issue22536 | Edge.Cuts | pass | 1.0000 | 0.000 at (127.80, 80.80) | 10272 / 10272 |
| issue11814 | F.Cu | pass | 0.9937 | 0.000 at (39.80, 118.80) | 634388 / 634527 |
| issue11814 | B.Cu | pass | 0.9951 | 0.000 at (39.80, 118.80) | 864498 / 864329 |
| issue11814 | F.Mask | pass | 0.9924 | 0.000 at (39.80, 118.80) | 430833 / 431249 |
| issue11814 | F.SilkS | **fail** | 0.9255 | 0.001 at (113.40, 120.10) | 135553 / 141287 |
| issue11814 | B.SilkS | pass | 0.9784 | 0.000 at (39.80, 118.80) | 26234 / 26622 |
| issue11814 | F.Fab | pass | 0.9735 | 0.000 at (39.80, 118.80) | 269702 / 276355 |
| issue11814 | Edge.Cuts | pass | 0.9991 | 0.000 at (39.80, 118.80) | 35160 / 35179 |
| issue5093 | F.Cu | pass | 0.9970 | 0.000 at (99.80, 49.80) | 9728535 / 9742091 |
| issue5093 | B.Cu | pass | 0.9979 | 0.000 at (99.80, 49.80) | 9127082 / 9132857 |
| issue5093 | F.Mask | pass | 0.9942 | 0.000 at (99.80, 49.80) | 455844 / 455927 |
| issue5093 | F.SilkS | pass | 0.9821 | 0.000 at (99.80, 49.80) | 1246497 / 1267310 |
| issue5093 | B.SilkS | pass | 0.9839 | 0.000 at (99.80, 49.80) | 1149213 / 1165261 |
| issue5093 | F.Fab | pass | 0.9708 | 0.000 at (99.80, 49.80) | 365781 / 374152 |
| issue5093 | Edge.Cuts | **fail** | 0.9235 | 0.000 at (99.80, 49.80) | 46493 / 49721 |
| issue12831 | F.Cu | pass | 0.9977 | 0.000 at (143.06, 144.82) | 142657 / 142946 |
| issue12831 | B.Cu | pass | 1.0000 | 0.000 at (143.06, 144.82) | 0 / 0 |
| issue12831 | F.Mask | pass | 0.9898 | 0.000 at (143.06, 144.82) | 16908 / 17026 |
| issue12831 | F.SilkS | **fail** | 0.9604 | 0.000 at (143.06, 144.82) | 4059 / 4204 |
| issue12831 | B.SilkS | pass | 1.0000 | 0.000 at (143.06, 144.82) | 0 / 0 |
| issue12831 | F.Fab | **fail** | 0.9528 | 0.000 at (143.06, 144.82) | 2041 / 2142 |
| issue12831 | Edge.Cuts | pass | 0.9999 | 0.000 at (143.06, 144.82) | 10409 / 10410 |
| issue6945 | F.Cu | pass | 0.9981 | 0.000 at (162.30, 84.80) | 118666 / 118452 |
| issue6945 | B.Cu | pass | 0.9996 | 0.000 at (162.30, 84.80) | 1111866 / 1111825 |
| issue6945 | F.Mask | pass | 0.9980 | 0.000 at (162.30, 84.80) | 128404 / 128158 |
| issue6945 | F.SilkS | pass | 0.9809 | 0.000 at (162.30, 84.80) | 83027 / 84502 |
| issue6945 | B.SilkS | pass | 1.0000 | 0.000 at (162.30, 84.80) | 0 / 0 |
| issue6945 | F.Fab | pass | 0.9737 | 0.000 at (162.30, 84.80) | 45565 / 46429 |
| issue6945 | Edge.Cuts | pass | 1.0000 | 0.000 at (162.30, 84.80) | 18396 / 18396 |
| issue24312 | F.Cu | pass | 0.9983 | 0.000 at (139.80, 102.80) | 42794 / 42724 |
| issue24312 | B.Cu | pass | 0.9982 | 0.000 at (139.80, 102.80) | 42842 / 42785 |
| issue24312 | F.Mask | pass | 0.9982 | 0.000 at (139.80, 102.80) | 2276 / 2272 |
| issue24312 | F.SilkS | pass | 0.9959 | 0.000 at (139.80, 102.80) | 4655 / 4654 |
| issue24312 | B.SilkS | pass | 0.9785 | 0.000 at (139.80, 102.80) | 5175 / 5230 |
| issue24312 | F.Fab | pass | 0.9973 | 0.000 at (139.80, 102.80) | 4755 / 4762 |
| issue24312 | Edge.Cuts | pass | 0.9758 | 0.000 at (139.80, 102.80) | 4216 / 4199 |
| issue24525 | F.Cu | pass | 1.0000 | 0.000 at (99.80, 70.30) | 0 / 0 |
| issue24525 | B.Cu | pass | 1.0000 | 0.000 at (99.80, 70.30) | 0 / 0 |
| issue24525 | F.Mask | pass | 1.0000 | 0.000 at (99.80, 70.30) | 0 / 0 |
| issue24525 | F.SilkS | pass | 1.0000 | 0.000 at (99.80, 70.30) | 0 / 0 |
| issue24525 | B.SilkS | pass | 1.0000 | 0.000 at (99.80, 70.30) | 0 / 0 |
| issue24525 | F.Fab | pass | 1.0000 | 0.000 at (99.80, 70.30) | 0 / 0 |
| issue24525 | Edge.Cuts | **fail** | 0.2688 | 15.825 at (123.12, 97.07) | 89253 / 312484 |
| textbox-border | F.Cu | pass | 1.0000 | 0.000 at (99.80, 99.80) | 0 / 0 |
| textbox-border | B.Cu | pass | 1.0000 | 0.000 at (99.80, 99.80) | 0 / 0 |
| textbox-border | F.Mask | pass | 1.0000 | 0.000 at (99.80, 99.80) | 0 / 0 |
| textbox-border | F.SilkS | **fail** | 0.7461 | 0.003 at (110.72, 110.42) | 10327 / 13541 |
| textbox-border | B.SilkS | pass | 1.0000 | 0.000 at (99.80, 99.80) | 0 / 0 |
| textbox-border | F.Fab | pass | 1.0000 | 0.000 at (99.80, 99.80) | 0 / 0 |
| textbox-border | Edge.Cuts | pass | 0.9998 | 0.000 at (99.80, 99.80) | 22396 / 22400 |

</details>

<!-- gate:end -->


## Gate totals

At 5bec24b (dev merged, `Inputs::from_connectivity` in `pcb_snap`), 30 boards x 7 layers: **163 pass, 47 fail**. Copper and mask: 88 of 90 pass (`video` B.Cu: cause 1; `api_kitchen_sink` F.Cu: cause 6). By cause:

| Cause | Layers | Which |
| --- | --- | --- |
| 1 and 4: Skia's quarter-pixel vertical coverage in the KiCad raster (IoU only; match >= 0.99, region <= 0.24 mm²) | 40 | the silkscreen, fab, and edge-cuts layers in the table above, and `video` B.Cu |
| 2: KiCad SVG circle bug | 1 | `tinytapeout-demo` F.SilkS (region 0.558 mm²); also the 0.109 mm² region of `CM5_MINIMA_3` B.SilkS |
| 3: features below the pixel pitch | 1 | `microwave` F.SilkS |
| 5: KiCad re-renders outline text with a substitute font | 2 | `RoyalBlue54L-Feather` F.SilkS, B.SilkS |
| 6: barcodes not drawn | 3 | `api_kitchen_sink` F.Cu, F.SilkS; `issue24525` Edge.Cuts |

`padstacks` B.Cu (cause 7) passes since 5bec24b. The first run of `issue24525` F.Mask failed on an Edge screenshot; the second run passed.

## Causes of failing layers

Every failing layer so far is a thin-line layer (silkscreen, fab, edge cuts). On each of them the tolerant match (a pixel counts when the other image has ink within 1 pixel) is 0.9994 or higher, and the largest differing region is 0.112 mm² or less. The IoU is below 0.97 because KiCad's raster has more ink: 3 to 6 % more pixels.

1. **Edge rasterization, not geometry.** `ecc83-pp_v2` Edge.Cuts (IoU 0.9371): the whole difference is one pixel row along the bottom edge of the outline. KiCad's SVG puts that edge at y = 132.7150 mm, which is row 1684.4 of the frame; our raster has the 0.1 mm stroke at rows 1682.4 to 1686.4 (coverage 0.6 and 0.4 at the two border rows). Edge draws the same stroke at rows 1682.5 to 1686.5 (both border rows at exactly 127, which the `< 128` threshold counts as ink), so KiCad gains a full row. The top edge agrees to the pixel. Skia's anti-aliasing samples 4 sub-scanlines per pixel, so it moves horizontal edges to the nearest quarter pixel. On a board whose coordinates sit on a regular grid, that offset has the same sign for many lines: on `ecc83-pp` F.Fab, 2,704 of the KiCad-only pixels lie above a shared pixel and 871 below (639 left, 512 right). A 0.1 to 0.15 mm stroke is 4 to 6 pixels wide at the 25 µm pitch, so one extra row costs 15 to 25 % of a horizontal line. The KiCad rasters show the quantization: on `ecc83-pp` F.Fab the most common grey levels are 127 (4,914 pixels), 191 (2,982), and 63 or 64 (3,066), which are coverages of 1/2, 1/4, and 3/4. A true coverage from 0.375 to 0.625 becomes exactly 1/2, level 127, which the threshold counts as ink, so every horizontal edge grows by 1/8 pixel on average; vertical edges, whose coverage is not quantized, do not. `video` B.Cu (IoU 0.9663, match 1.0000, pitch 52 µm because the board spans 313 mm) shows it best: of 76,861 KiCad-only pixels, 37,878 lie above shared ink and 38,608 below, but only 2,605 left and 2,304 right. It is the only copper layer that fails.
2. **KiCad SVG plotter bug.** `CM5_MINIMA_3` B.SilkS, largest region 0.109 mm² at (94.90, 73.55) mm: a footprint circle with radius 0.06 mm and width 0.25 mm. `SVG_PLOTTER::Circle` (`common/plotters/SVG_plotter.cpp:454`) switches a circle whose diameter is less than its width to a filled circle of radius r + w/2 = 0.185 mm, but it has already written the group style (`fill:none`, stroke 0.25), so the SVG shows a ring from 0.06 to 0.31 mm. The board editor (`PCB_PAINTER`) and our painter draw the intended disc of radius 0.185 mm. The same bug makes the only region over 0.5 mm²: `tinytapeout-demo` F.SilkS, 0.558 mm² at (136.50, 85.88) mm, where a circle at (136.42, 86.60) has radius 0.2236 mm and width 0.5 mm; the SVG has `r="0.4736"` in a `fill:none`, stroke 0.5 group, a ring from 0.2236 to 0.7236 mm instead of a disc of radius 0.4736 mm.

3. **Features below the raster's resolution.** `microwave` F.SilkS (IoU 0.0000, ours 0 px, KiCad 54 px, largest region 0.001 mm²): the layer holds only four footprints' fields `POLY` and `VAL**`, 0.0762 mm high, with the pen clamped to 0.019 mm. The board spans 293 mm, so the pitch is 48.7 µm: the strokes are 0.39 pixels wide and the glyphs 1.6 pixels high. Our coverage stays under 50 % in every pixel, and Skia's pushes 54 pixels over it. At a 25 µm pitch (`pcb_snap --view 202.95,116.95,203.45,117.45 --pitch 25 --plot --mono --layers F.SilkS`) we draw the text, with coverage up to 76 %, and a close view shows both fields.
5. **Outline-font text that KiCad re-renders with a substitute font.** `RoyalBlue54L-Feather` B.SilkS (match 0.9290) and F.SilkS (match 0.9665): text in the font "Ubuntu Sans", which is not installed on this machine. The two-line text `Guide at:
lordsboards.com/royalblue54l` at (140.1, 96.02) carries a `render_cache`. Its cached glyphs span x = 136.029 to 140.048 mm (line 1) and 126.398 to 140.028 mm (line 2). Our ink spans 136.025 to 140.05 and 126.45 to 140.025, which is the cache. KiCad's plot spans 135.75 to 140.05 and 125.55 to 140.025: `EDA_TEXT::GetRenderCache` regenerated the glyphs with the substitute font, which is wider. The single-line text `BAT` beside it uses the cache in both and matches.
6. **Barcodes are not drawn.** `api_kitchen_sink` F.Cu (region 43.776 mm², a QR code) and F.SilkS (region 233.694 mm², a 2D code), and `issue24525` Edge.Cuts (region 15.825 mm², a QR code and its text). The engine parses `PCB_BARCODE` (`crates/engine/src/pcb/barcode.rs`), but `paint/misc.rs` skips `Drawing::Barcode`: KiCad makes the symbol with libzint (QR, Micro QR, Data Matrix, Code 39, Code 128), which is a third-party library, not KiCad source. Everything else on these layers matches.
7. **Unconnected-layer removal needs connectivity.** `padstacks` B.Cu (match 0.9524, region 0.240 mm² at (121.92, 78.83) mm): a via at (122, 79.1) with `remove_unused_layers yes` and `keep_end_layers no`. KiCad drops its copper on B.Cu, where it connects to nothing; the gate gave the painter empty `Inputs`, so we drew the ring. Fixed in 5bec24b: `Inputs::from_connectivity` fills `unconnected` from `ConnectivityData::flash_layer`, and `pcb_snap` uses it.
4. The coarser pitch on large boards widens cause 1: on `jetson-agx-thor-baseboard` (30 µm pitch) F.SilkS, B.SilkS, and F.Fab have IoU 0.84 to 0.87, but match 0.9999 or higher and regions of 0.003 mm² or less.

### Round of 2026-11-21 (lane checks): causes found and cured

The orchestrator's full run on `5364611b` had 14 failing layers of 210. What the round changed, with the evidence:

8. **Minimum line width in plot mode (Kelvin's side, cured).** `issue18142` Edge.Cuts (KiCad 0 px, ours 472 px) and the thin layers: commit `c099bb04` made `thin()` in `coverage.wgsl` draw every line at full colour from 1 px width (the GAL `m_minLineWidth` of the board editor). The SVG plotter has no such minimum. `pcb_snap --plot` sets `Scene::min_line_px` to 0: a line under 1 px is drawn with coverage in proportion to its width. The default stays 1, so the app and the schematic scenes do not change. `issue18142` 7 of 7 pass; `tinytapeout-demo` B.SilkS moves from IoU 0.9700 to 0.9737.
9. **Stroke text in the plot has no editor fudge (Kelvin's side, cured).** `PCB_PAINTER::strokeText` (`pcbnew/pcb_painter.cpp:2451`) shifts a left or right aligned stroke text by `0.16 * stroke width` ("fudge factors to match 6.0 positioning"). `BRDITEMS_PLOTTER::PlotText` calls `PLOTTER::PlotText` with the text position and has no such shift. `issue11814` "2022 LOCKWOOD" (size 1 x 0.8, thickness 0.2, justify left): the bottom bar of the `2` has its centre line from x = 106.4959 to 106.9911 mm in KiCad's SVG and from 106.464 to 106.960 mm in our raster (a shift of 0.032 mm = 0.16 * 0.2 mm). `pcb_snap --plot` sets `DisplayOptions::plotting`; `stroke_text` leaves the shift out then. The text boxes keep the shift: their plot position is `m_pos` and not `GetDrawPos()` (`pcbnew/pcb_textbox.cpp:312`), and `textbox-border` F.SilkS passes with the shift (IoU 0.9737) and fails without it (0.9617). The plot position of a text box is an open item (Remainder, 1). Cures: `issue11814` F.SilkS (IoU 0.9609 to 0.9949), `multichannel_mixer` F.SilkS (0.9590 to 0.9952; `multichannel_mixer-unrouted` has the same F.SilkS content and the same numbers before, and is not rerun), `StickHub` B.SilkS (0.8983 to 0.9898).
1b. **The raster of the SVG at device scale 1 is the cause of the quarter-pixel layers (gate changed).** `textbox-border` F.SilkS: Edge at scale 1 draws 13,541 ink pixels, at scale 2 10,346, at scale 4 10,347 (ours 10,327 before the text change). The gate now screenshots the SVG at device scale 2 (4 when the frame is up to 1,024 px on its long side) and averages each block to coverage before the threshold at 128. Scale 2 and scale 4 agree, so the scale-1 raster, not KiCad's geometry, carried the extra ink. It clears `issue24525` Edge.Cuts, `One-Air-Max` F.Fab, `StickHub` B.SilkS, `multichannel_mixer` F.SilkS and `issue11814` F.SilkS together with 8 and 9.
2b. **Two circles, not one, carry the plotter bug.** `tinytapeout-demo` F.SilkS has `SVG_PLOTTER::Circle` output (radius 0.4736 mm in a `fill:none` group of stroke 0.5 mm) at (136.42, 86.60) and at (100.42, 86.60) mm. The other circles of that SVG (radius 0.1 mm, width 0.12 or 0.2 mm) have a diameter not below the width and are drawn as designed. The gate names the two circles in `PLOTTER_CIRCLE_BUGS` of `xtask/src/pcb_scene.rs` and clears both rasters inside a 0.78 mm radius around each (the ring reaches 0.7236 mm). The remainder of the layer is compared as before: IoU 0.9883, largest region 0.014 mm².
3b. **`microwave` F.SilkS is a sum of strokes, not a threshold artefact.** The page crop around the 32 ink pixels, rastered at scale 1, 2 and 16 and averaged: 27, 18 and 16 ink pixels. The true area coverage reaches 50 % in 16 pixels: the glyphs are 1.6 pixels high and two strokes of 0.39 pixels lie in one pixel. Our coverage pass takes the maximum of the primitives of one layer, so disjoint strokes do not add (0.39 stays 0.39). An experiment with a source-over blend in `pcb_snap --plot` (all four coverage pipelines) moved the layer to 11 ink pixels against 32 and moved `issue18142` Edge.Cuts to 1 pixel against 0; it is not kept.
5b. **Outline text, proof of the substitute font.** `RoyalBlue54L-Feather`: the SVG polygon of "Debugger" starts at (141.5642, 109.8809) mm and the `render_cache` of the file at (141.570717, 109.749689) mm; "BAT" differs the same way. `EDA_TEXT::GetRenderCache` (`common/eda_text.cpp:652`) discards a cache whose font pointer differs from the font of the plot; KiCad drew every outline text of the board from a font that this machine substitutes for "Ubuntu Sans". The SVG depends on the fonts installed on the machine that exports it.

Result of the round, 2026-11-21 (our runs, debug build, oracle scale 2): `issue18142` 7 of 7, `issue24525` 7 of 7, `issue11814`, `multichannel_mixer`, `StickHub`, `textbox-border`, `One-Air-Max`, `vme-wren`, `tinytapeout-demo` all layers ok. Still failing: `microwave` F.SilkS (cause 3b), `RoyalBlue54L-Feather` F.SilkS and B.SilkS (cause 5b). The full run of 210 layers takes about 4 hours at scale 2; the orchestrator's run gives the total.

The thresholds stay at IoU >= 0.97 and region <= 0.5 mm².

## Kelvin palette

- Zone fill: `ZONE_FILL_MIX = 0.28`, so a zone fill is 28 % of its copper colour over the ground. At 0.45 the F.Cu ground pours of StickHub and the stacked inner planes of vme-wren read as one salmon or olive slab; at 0.28 the pour reads as a tint and the tracks over it stay readable. The orchestrator checked pic_programmer and agreed.
- Copper: all copper layers share lightness 0.72 and chroma 0.13 in OKLCH and differ only in hue (F.Cu 25, B.Cu 270, inner layers 65 to 340), so no copper layer is louder than another.
- Pad labels: the pad number and net name follow KiCad's rule exactly. `PAD::ViewGetLOD` shows them when the smaller side of the pad box is at least 0.5 mm at view scale (`lodScaleForThreshold`, `itemLOD < m_scale`, 91 dpi), and `pad.rs::pad_lod` uses the same numbers. Their colour is `NETNAMES_LAYER_ID_START` (KiCad sets `LAYER_PAD_NETNAMES` from it in `LoadColors`). Kelvin had that colour at alpha 0.7, so labels blended into the light copper; it is now opaque (OKLCH 0.97, 0.006, 258). At whole-board zoom on pic_programmer the labels are 2 to 3 pixels high and still faint on L 0.72 copper; at working zoom (`pic_programmer-kelvin-zoom.png`) they read clearly.

## Remaining

- 2026-11-21 (lane shell): the entries "Selection shadow", "Per-item-type opacity" and "Zone triangulation display" below are closed: KiCad has no selection shadow (the locked item shadow is drawn); `BoardScene::step_layer_alpha` and `ViewOptions::opacity` exist; `ZoneDisplayMode::ShowTriangulation` draws the triangle edges (`paint/zone.rs`, `pcb_snap --zones triangulation`).

- The thin-line layers that fail on IoU only (see Causes). A possible oracle fix: take Edge's screenshot at device scale 2 and average each 2x2 block to coverage before the threshold, which makes Skia's quantization one eighth of a pixel. It costs four times the screenshot memory.
- Selection shadow: KiCad draws a selected item with a shadow (`LAYER_SELECT_OVERLAY` and the selection colours); the scene has `Emphasis::Highlight` only.
- Per-item-type opacity (`layerAlphaInc` and `layerAlphaDec`, the opacity sliders): `RenderSettings::opacity` exists and `get_color` applies it, but `BoardScene` has no setter.
- Net colours and the net colour mode (`netColorMode`): not ported.
- Zone triangulation display: the triangle edges are not drawn.
- Ratsnest drawing: owned by app-wire.
- `ItemId` is an index into the `Board`; adding or removing items shifts indices.
- `BoardScene::build` takes 2.5 to 3.2 s on jetson-agx-thor-baseboard (release). Per-item updates are cheap; a full rebuild (`set_view`) is not.

## Parity rows

The parity files are shared; this stream did not change their status cells.

- `docs/parity/02-actions-pcb.md` Highlight Net, Toggle Last Net Highlight, Clear Net Highlighting, Toggle Net Highlight, Highlight Net (selection), `highlightItem`: the scene supports them with `set_emphasis` and `scene.dim_normal`; the actions and the net-to-item map belong to the app.
- Sketch Tracks, Sketch Pads, Sketch Vias, Sketch Graphic Items, Sketch Text Items: ported as `DisplayOptions` `track_fill`, `pad_fill`, `via_fill`, `graphics_fill`, `text_fill` (rebuild with `set_view`).
- Show Pad Numbers: ported (`DisplayOptions::pad_numbers`).
- Draw Zone Fills, Draw Zone Outlines, Draw Zone Fill Fracture Borders, Toggle Zone Display: ported as `ZoneDisplayMode` (`ShowFilled`, `ShowZoneOutline`, `ShowFractureBorders`).
- Draw Zone Fill Triangulation: partial. `ShowTriangulation` draws the fracture borders; the triangle edges that KiCad's `DrawPolygon( polySet, true )` adds are not drawn.
- Flip Board View: ported (`ViewOptions::flipped`).
- `docs/parity/04-actions-common.md` Inactive Layer View Mode (2-state and 3-state): ported (`HighContrastMode` Normal, Dimmed, Hidden; `set_active_layer`).
- Increase and Decrease Layer Opacity: not done (see Remaining).
- Net Color Mode: not done.
- Show Ratsnest, Curved Ratsnest Lines, Ratsnest Mode, Hide and Show Net in Ratsnest: app-wire owns the ratsnest drawing.
