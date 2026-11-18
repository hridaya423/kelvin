# Stream gerbview-ui

Branch `t3/gerbview-ui`. Build directory `C:/kelvin-build/target-gerbview-ui`, release profile. Brief: `docs/briefs/ui.md`, section `gerbview-ui`. Snapshots: `D:/kelvin/snaps/gerbview-ui/`. Scripts: `D:/kelvin/gerbview-ui/` (`snap.sh`, `strip.sh`, `scripts/*.json`).

## State

Slice 1 is built and merged into lane `views` (branch `t3/views-lane-implementation`, 2026-11-18). The lane base fixed
two faults that the merged head showed:

- A job file and a zip archive loaded only their first file: the slot loop took `filter_map(..).next()`, which stops
  at the first file. `Gerbview::add_all` now adds every file and returns the first slot.
- The D code list panicked ("virtualize needs growth"): its virtual rows now carry `GrowthSpec::default()`.

Snapshots `D:/kelvin/snaps/gerbview-ui/base-*.png` (pic_programmer X2 set, its job file and the merged drill file) were
written and judged on the lane head. The job file on the command line clears the layers that were loaded before it and
loads its own list, so the list shows 21 layers.

## Code map

| Path | Content |
| --- | --- |
| `crates/app/src/gerbview/mod.rs` | `Gerbview` state (files, 128 graphic-layer slots, active layer, highlight, ghost mode, selection), loading, scene build and show, commands, pick. A child module of `shell` through `#[path]`, so that it reaches the shell's private widgets. |
| `crates/app/src/gerbview/list.rs` | Port of `gerber_file_image_list.cpp`: display names, the file-extension order table, the two layer sorts (MSVC `std::sort` through `geom::stl_sort`). Unit tests. |
| `crates/app/src/gerbview/load.rs` | Port of `OpenProjectFiles`, `LoadListOfGerberAndDrillFiles`, `unarchiveFiles`, `LoadGerberJobFile`, `ReloadAllLayers` and the read messages. Files are read on a thread in a window and at once in a headless run. |
| `crates/app/src/gerbview/panel.rs` | The Gerber layer list (virtual rows), the collapsed pill, the stage (canvas, empty and loading notices, file drop), the measure readout. |
| `crates/app/src/gerbview/measure.rs` | The measure tool (`MeasureTool`, the ruler's distance, deltas and angle). |
| `crates/render/src/gerber/mod.rs` | Scene builder: one scene layer per polarity run of each image; `Gerbers::show` (colours, visibility, draw order, ghost colour), `emphasize`, `owner`, `bounds`. |
| `crates/render/src/gerber/shapes.rs` | The engine rasterizer's `Geo` to scene shapes; holes and macros with clear parts through `ShapePolySet` booleans. |
| `crates/render/examples/gerber_gate.rs` | Gate: GPU render of each layer against the engine rasterizer on the same pixel grid. |
| `crates/engine/src/gerber/archive.rs` | Zip reader (stored and deflate entries). |
| `crates/engine/src/gerber/job.rs` | `.gbrjob` reader (`ReadGerberJobFile`). |
| `crates/app/src/gerbview/inspect.rs` | Port of `GetMsgPanelInfo`, `ShowGBRShape` and `ShowDCodes`: the item panel and the D code list in the right column. |
| `crates/app/src/gerbview/export.rs` | Port of `ExportToPcbnew` and the layer map and layer select dialogs, as one right-column panel. |
| `crates/engine/src/gerber/export_to_pcbnew.rs` | Port of `GBR_TO_PCB_EXPORTER`: the board file text. |
| `crates/engine/src/gerber/layer_map.rs` | Port of `findKnownGerbersLoaded` (X2 file function, KiCad file-name suffixes, Altium extensions) and the copper count. |
| `crates/engine/examples/gerber_export.rs` | Exports files given on the command line with the automatic layer map; prints the map. |
| `crates/engine/examples/gerber_compare.rs` | Compares pairs of Gerber files with the engine rasterizer on one pixel grid. |

Shared edits (smallest): `shell/mod.rs` (`View::Gerber`, `GERBER` canvas, `List::Gerbers`, the `gerbview` field, init, setup, run, readouts, left and right columns, poll, scenes), `shell/stage.rs` (arms, `slot` and `notice` made `pub(super)`), `shell/hud.rs` (third segment), `shell/palette.rs` (scope test), `shell/keymap.rs` (appended actions and rows, `Scope::Gerber`, `action` takes a scope), `render/src/scene.rs` (`Knockout`, `set_layer_knockout`), `render/src/renderer.rs` and `shaders/composite.wgsl` (knockout groups), `engine/src/gerber/{x2.rs, raster.rs, mod.rs}` (file-function getters, `Geo` and `prepare` public).

## Decisions

- Clear polarity. KiCad's OpenGL GAL draws a negative item in the transparent colour with a depth test, and draws a layer's items newest first, so a clear item removes the earlier items of its own image and lets the layers under the image show through. The scene has one colour per layer, so each image is split into polarity runs, and the runs of an image with clear items form a knockout group: the compositor unions the group's dark coverage, multiplies it by one minus each clear run's coverage, and blends the result once in the image colour.
- Image polarity (`%IPNEG%`): KiCad's OpenGL painter ignores it (`SetNegativeDrawMode` is empty in OpenGL, and `readgerb.cpp` has a TODO for negative images). The viewer does the same. The engine rasterizer inverts such images; the gate files have none.
- Ghost negative objects draws the clear runs as plain layers in `LAYER_NEGATIVE_OBJECTS` grey, as `GetColor` does.
- Colours: `GERBVIEW_LAYER_ID_START + slot` from KiCad's default theme in every palette. The background is the Kelvin ground in the Kelvin palette and `LAYER_GERBVIEW_BACKGROUND` in the KiCad palettes.
- Draw order follows `SetTopLayer`: the last graphic layer at the bottom, the first at the top, the active layer above all.
- Highlight: net, component, aperture function, and D code from the selected item, as `HighlightControl`; matching items draw with scene emphasis (KiCad brightens them).
- Pick: KiCad shows a disambiguation menu when several items are under the cursor; Kelvin picks the topmost item in draw order (see Remaining).
- Files open from the command line, from a file drop on the Gerber view, and from the open commands. The open commands use Rune's file dialog, which needs Rune's `native-file-dialog` feature and the `rfd` crate; neither is in the build and `rfd` is not in the local registry, so these commands show a toast that points to the drop.
- Long layer names: `GetDisplayName` shortens a name of more than 30 characters to its first 2 and last 25 characters around "..."; the item panel uses the name-only form.
- Export writes `noname.kicad_pcb` (`NAMELESS_PROJECT`) in the directory of the last opened files, and the button reads "Replace" when that file exists. Rune has no save dialog in this build (see the open commands).
- The export panel is one right-column panel: the automatic assignment question, the copper count, one row per loaded layer, and a pick list with `SELECT_LAYER_DIALOG`'s choices.
- XOR mode follows `UpdateXORLayers` and `xor_diff_frag.glsl`: every image except the last visible one composes as `abs(colour - under)`; the active image is the last only when it is the only visible one. Forced opacity sets alpha to 0.6 (`appearance.mode_opacity_value`). The two modes exclude each other, as in `GERBVIEW_CONTROL::DisplayControl`.
- GerbView cannot be driven here: agent processes run in session 0, where GerbView opens no window. The export gate therefore plots each exported board with `kicad-cli pcb export gerbers` and compares every source layer with the plot of the PCB layer it was mapped to (`D:/kelvin/gerbview-ui/export-roundtrip.sh`). A byte comparison with GerbView's own export needs a machine with a desktop session (`D:/kelvin/gerbview-ui/gerbview-export.ps1` drives it through UI Automation).
- `kicad-cli` 10.0.8 has no `gerber` command (`kicad-cli --help` lists fp, jobset, pcb, sch, sym, version). The gate therefore compares the viewer's GPU picture with the engine's rasterizer (`docs/progress/gerber.md`), which was checked against KiCad's own SVG output.

## Remaining

- Print and plot: no print path exists in Rune or on this machine's agent session.
- Display options: the sketch modes for flashes, lines and polygons, D code text on the canvas, and Flip Gerber View (the render camera has no mirror).
- Storing and reading back the layer map (`Store`/`Get` of the map dialog).
- D codes that are in use but not defined: the engine reader creates no aperture entry for them, so the list omits them.
- The disambiguation menu of `selectPoint`.
- Grid snapping of the measure tool's points.
- The confirmation question of Clear Current Layer.
