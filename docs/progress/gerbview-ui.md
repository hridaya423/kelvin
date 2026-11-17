# Stream gerbview-ui

Branch `t3/gerbview-ui`. Build directory `C:/kelvin-build/target-gerbview-ui`, release profile. Brief: `docs/briefs/ui.md`, section `gerbview-ui`. Snapshots: `D:/kelvin/snaps/gerbview-ui/`. Scripts: `D:/kelvin/gerbview-ui/` (`snap.sh`, `strip.sh`, `scripts/*.json`).

## State

Slice 1 is in progress: the code is written and committed; the first build runs.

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
- `kicad-cli` 10.0.8 has no `gerber` command (`kicad-cli --help` lists fp, jobset, pcb, sch, sym, version). The gate therefore compares the viewer's GPU picture with the engine's rasterizer (`docs/progress/gerber.md`), which was checked against KiCad's own SVG output.

## Remaining

- Slice 2: the D-code table, the item properties readout, layer mapping and export to a board file, print and plot, the display options (sketch modes, D-code text, forced opacity, flip), diff and XOR modes.
- The disambiguation menu of `selectPoint`.
- Grid snapping of the measure tool's points.
- The confirmation question of Clear Current Layer.
