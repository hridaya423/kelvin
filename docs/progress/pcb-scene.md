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

## Results

<!-- gate:start -->
<!-- gate:end -->

