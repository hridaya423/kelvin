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

Slice 2 on lane `views` (2026-11-19) added the display commands, the D code labels on the canvas, the flipped view, the
job and zip open commands, Show Source and an undoable clear, and fixed `%TD*%` in the reader. Details and the judged
snapshots are in the section "Slice 2" below.

## Slice 2 (lane views, 2026-11-19)

- Sketch modes (`GERBVIEW_CONTROL::DisplayControl`, keys L, F and P): `DisplayOptions` of the scene builder
  (`m_DisplayLinesFill`, `m_DisplayFlashedItemsFill`, `m_DisplayPolygonsFill`). An outline is drawn in one-pixel lines as
  the OpenGL GAL strokes it: a track as two side lines and two half circles, an arc as its outer and inner arcs and two
  half circles, a flash as its circle, rectangle, oval or polygon outline, a region and a macro as the outlines of their
  fractured polygons (`render/src/gerber/shapes.rs`, `outline`).
- D codes on the canvas (`dcodeDisplay`, key D): `GetTextD_CodePrms` (position, size, `Normalize90` orientation) and the
  D code layer of `ViewGetLOD` (`lodScaleForThreshold` with 3 mm). Each image has a D code layer above its own runs, in
  the theme's `LAYER_DCODES` colour. The labels that the zoom passes are added and removed as the zoom changes
  (`Gerbers::show_dcodes`, called each frame like the board's level of detail).
- Flip Gerber View: `VIEW::SetMirror(true, false)` as a scene flag that the compositor reads (`Scene::mirror`, the
  `mirror` field of the composite placement); the canvas maps pointer, pan and zoom through the same mirror, so picks,
  the ruler and the cursor readout keep board coordinates. D code labels mirror back, as `BitmapText` does in a mirrored
  view.
- Open Gerber Job File and Open Zip File: the commands, with KiCad's dialog titles and filters (see Remaining for the
  dialog).
- Show Source (`GERBVIEW_INSPECTION_TOOL::ShowSource`): runs the `EDITOR` program on the active layer's file, with
  KiCad's messages for a missing file and an empty layer.
- Clear Current Layer and Clear All Layers are undoable: the toast names the layer and the file, and Ctrl+Z in the
  Gerber view restores the files, the slots and the active layer.
- The command search shows each display toggle's state, as KiCad's menu shows its check (`setupUIConditions`).
- Reader fix: `%TD*%` without a name now clears every object attribute (`GBR_NETLIST_METADATA::ClearAttribute`). Before,
  a track after a pad kept the pad's component and pad name, and Highlight Component lit every later track and region.
  Test `gerber::x2::tests::td_without_a_name_clears_the_pad_component_of_later_tracks`.

Snapshots judged on the slice head (`D:/kelvin/snaps/gerbview-ui/`, script `D:/kelvin/views/gv2-snaps.sh`; `v2-ch-*` load
the complex_hierarchy top and bottom copper, edge cuts and PTH drill files from `D:/kelvin/oracle/fab`):

| Snapshot | Shows |
| --- | --- |
| `v2-ch-default` | the four layers, the drill file active |
| `v2-ch-gerber-sketch-lines`, `-sketch-flashed`, `-sketch-polygons`, `-sketch-all` | each sketch mode alone and all three |
| `v2-ch-gerber-dcode-text`, `v2-ch-gerber-dcode-text-zoom` | D code labels at fit (large pads only) and at 830 % (track labels along the tracks) |
| `v2-ch-gerber-flip`, `-flip-dcode-text`, `-flip-dcode-text-zoom` | the mirrored board in the free canvas area; labels read normally |
| `v2-ch-gerber-cleared`, `-cleared-undo`, `-cleared-all`, `-cleared-all-undo` | the clears with their toasts, and the restore |
| `v2-ch-gerber-show-source` | Show Source without an `EDITOR` |
| `v2-ch-gerber-view-palette` | `>sketch`: the three toggles with their state |
| `v2-ch-gerber-collapsed`, `v2-ch-gerber-empty-layers` | the layer list collapsed; the layer keys (`layers.json`: PageDown, -, +, PageUp, Alt+L twice) |
| `v2-ch-gerber-active`, `-moved`, `-hidden`, `-reload` | active layer, move up, hidden layers, reload |
| `v2-ch-gerber-select`, `-dcodes`, `-highlight`, `-highlight-cleared`, `-highlight-component`, `-highlight-attribute`, `-dcode` | item panel, D code list, the four highlights and their clear |
| `v2-ch-gerber-xor`, `-opacity`, `-export`, `-measure` | XOR, forced opacity, the export panel, the ruler |
| `v2-clear-default`, `v2-clear-gerber-ghost` | `qa/data/gerbview/clear_polarity_plane.gbr`: the clear stripe, and in ghost grey |
| `v2-zip-default` | the RoyalBlue54L NFC antenna production zip: 12 layers and the skipped-files message |
| `v2-job-default` | complex_hierarchy's job file: 15 layers in X2 order |
| `v2-none-gerber-empty-drop` | four pic_programmer files dropped on the empty view (`drop.json`) |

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
| `crates/app/src/gerbview/display.rs` | Port of `DisplayControl`, the display checks of `setupUIConditions`, `ShowSource`, and the undoable clears. |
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
- Sketch outlines are one pixel wide: `m_outlineWidth` is 1 internal unit, which the OpenGL GAL draws as its minimum
  line.
- A flash with a round or rectangular hole shows only its outer outline in sketch mode (`drawFlashedShape` draws the
  circle, rectangle or oval without the hole); a polygon aperture with a hole and a macro show their fractured outlines.
- D code text uses the stroke font in place of the GAL's bitmap font, as the board painter's `bitmap_text` does.
- A macro flash's level of detail takes the width of the macro's polygon as if `ConvertShapeToPolygon` had run. In
  KiCad that polygon is empty until something converts it, so macro labels can stay hidden there.
- Flip Gerber View keeps the middle of the free canvas area (the canvas less the floating panels) in place;
  `VIEW::SetMirror` keeps the view centre, which in Kelvin lies under the layer panel's side.
- Clear Current Layer asks no question: the design bar forbids a confirmation for a reversible action, so the clear is
  undoable (one step, until the next load). KiCad asks "Clear layer %d?".
- Show Source takes the editor from Preferences > Common > Text editor and else from the `EDITOR` environment variable, as `PGM_BASE::GetTextEditor` does; without either the toast names both. KiCad then asks the user to choose an editor; the viewer does not.
- Pick: KiCad shows a disambiguation menu when several items are under the cursor; Kelvin picks the topmost item in draw order (see Remaining).
- Files open from the command line, from a file drop on the Gerber view, and from the open commands. The open commands use Rune's file dialog, which needs Rune's `native-file-dialog` feature and the `rfd` crate; neither is in the build and `rfd` is not in the local registry, so these commands show a toast that points to the drop.
- Long layer names: `GetDisplayName` shortens a name of more than 30 characters to its first 2 and last 25 characters around "..."; the item panel uses the name-only form.
- Export writes `noname.kicad_pcb` (`NAMELESS_PROJECT`) in the directory of the last opened files, and the button reads "Replace" when that file exists. Rune has no save dialog in this build (see the open commands).
- The export panel is one right-column panel: the automatic assignment question, the copper count, one row per loaded layer, and a pick list with `SELECT_LAYER_DIALOG`'s choices.
- XOR mode follows `UpdateXORLayers` and `xor_diff_frag.glsl`: every image except the last visible one composes as `abs(colour - under)`; the active image is the last only when it is the only visible one. Forced opacity sets alpha to 0.6 (`appearance.mode_opacity_value`). The two modes exclude each other, as in `GERBVIEW_CONTROL::DisplayControl`.
- GerbView cannot be driven here: agent processes run in session 0, where GerbView opens no window. The export gate therefore plots each exported board with `kicad-cli pcb export gerbers` and compares every source layer with the plot of the PCB layer it was mapped to (`D:/kelvin/gerbview-ui/export-roundtrip.sh`). A byte comparison with GerbView's own export needs a machine with a desktop session (`D:/kelvin/gerbview-ui/gerbview-export.ps1` drives it through UI Automation).
- `kicad-cli` 10.0.8 has no `gerber` command (`kicad-cli --help` lists fp, jobset, pcb, sch, sym, version). The gate therefore compares the viewer's GPU picture with the engine's rasterizer (`docs/progress/gerber.md`), which was checked against KiCad's own SVG output.

## Slice 3: page limits (lane views, 2026-11-19)

Task note (interface rule, written before the code):

- Who: a fab or CAM reviewer who compares the extents of a Gerber set with a sheet size, or checks a plot against a
  reference drawing sheet.
- How often: rare, once per review at most. The setting is a preference in KiCad (`panel_gerbview_display_options`), not a
  step of the work.
- Shortest path: one click on a footer row of the layer panel or one command in the search, no dialog. The page size
  needs one more click, on a chip, and shows only while the page is on.
- KiCad's function list: `Show page limits` and `Border and Title Block` (checks), `Page Size` (Full size, A4, A3, A2, A,
  B, C). KiCad draws the grey page limits inside the drawing sheet item, which the layer `LAYER_DRAWINGSHEET` hides. The
  limits therefore show only while the border and title block show. The panel row for the limits says so when the
  limits are on and the sheet is off.

Built (`render/src/gerber/page.rs`, `app/src/gerbview/{display,mod,panel}.rs`, `render/src/sch/ds_editor.rs`):

- The drawing sheet is the engine's default sheet on the chosen page, built with `build_draw_items` in Gerber units
  (100 000 per mm, as `gerbIUScale`), line width 100 000 (`m_drawingSheetLineWidth`), the title block empty as the frame's
  `GetTitleBlock()` is, page number "1" of 1. The limits are four one-pixel lines (`DrawBorder` with a pen of 0).
- Page sizes follow `panel_gerbview_display_options`: Full size is `GERBER` (32 000 x 32 000 mils), then A4, A3, A2, A, B,
  C. The default is Full size with the sheet and the limits off, as `GERBVIEW_SETTINGS`.
- Layer order: the page layers draw above all Gerber layers, as the layer `LAYER_DRAWINGSHEET` (285) is above the
  Gerber orders 0 to 255 after `SetTopLayer`.
- Colours: the KiCad palettes use `LAYER_GERBVIEW_DRAWINGSHEET` and `LAYER_GERBVIEW_PAGE_LIMITS` from the default theme;
  the Kelvin palette uses the interface ink and the muted ink at 60 % alpha, as the drawing sheet editor does.
- Flip Gerber View: `ViewDraw` mirrors the sheet about the page width so that the title block reads normally and fills the
  same rectangle. `ds_editor::insert_drawing_sheet_items_mirrored` mirrors every primitive about the page width
  (arcs swap their ends, bitmaps flip their rows) before it goes into the scene, because the compositor mirrors the whole
  scene.
- Panel: footer rows "Border and Title Block" and "Page Limits" (On, Off, and "On, no sheet" when the limits wait for
  the sheet) and, while the sheet is on, a "Page Size" row of seven radio chips. Commands: `kelvin.Gerber.pageLimits`,
  `borderAndTitleBlock`, `pageSizeFull`, `pageSizeA4` ... `pageSizeC`, each with its state in the command search.
- Zoom to Page (`kelvin.Gerber.zoomPage`) is a Kelvin command: KiCad's Zoom to Fit frames the Gerber items only, so a
  sheet of 812 mm around a 100 mm board shows at fit zoom as nothing but the board. The command frames the page, and is
  disabled with "Show the border and title block first." while the sheet is off.

Snapshots judged on the slice head (`D:/kelvin/snaps/gerbview-ui/`, script `D:/kelvin/views/gv2-snaps.sh`, prefix
`v3-ch`, the complex_hierarchy set as in slice 2). The `gerber-*` scenes need Gerber files on the command line, as every
scene of the Gerber view does; without them the app opens the project's board view. The files of the snapshots are
`D:/kelvin/oracle/fab/complex_hierarchy/gerber-x2/complex_hierarchy-{top_copper.gtl,bottom_copper.gbl,Edge_Cuts.gm1}` and
`.../drill-separate/complex_hierarchy-PTH.drl`; for example `kelvin-app <the four files> --scene gerber-page-a4 --snap out.png`:

| Snapshot | Shows |
| --- | --- |
| `v3-ch-default` | both rows Off, no chips |
| `v3-ch-gerber-page-limits` | limits On, sheet Off: the row reads "On, no sheet" and nothing is drawn (KiCad) |
| `v3-ch-gerber-page-sheet` | sheet On at Full size: the chips appear; at fit zoom the page is out of view |
| `v3-ch-gerber-page-zoom` | Zoom to Page at Full size: the 812 mm sheet with the 105 mm board at its top left |
| `v3-ch-gerber-page-both`, `-a4`, `-a3` | sheet and limits, A4 and A3: frame, zone marks, title block, grey limits outside the frame |
| `v3-ch-gerber-page-flip` | A4 with Flip Gerber View: the board mirrored, the title block unmirrored in the same place |
| `v3-ch-gerber-page-kicad` | KiCad colours: blue sheet and grey limits on black |
| `v3-ch-gerber-page-palette` | `>page`: the commands with their state |
| `v3-ch-gerber-page-needs-sheet` | `>zoom to page` with the sheet off: the row names the reason |

Faults found and corrected: the first render showed no sheet at fit zoom at any size, because the Gerber items sit far
from the page origin (the A4 sheet is 297 mm wide; the board lies well inside the 812 mm Full size page); Zoom to Page
was added. Zoom to Page ran from a scene while it was disabled; the command now checks the sheet itself. Faults left:
the KiCad palette's dark blue on black is KiCad's own default and has low contrast; the sheet's text stays small at
Full size because the sheet scales with the page. `design-slop` audit of the snapshots: no generic-default findings; the
footer reuses the layer panel's row and chip patterns, with no new surface, icon or colour.

## Remaining

- Print and plot: no print path exists in Rune or on this machine's agent session.
- Display options panel: the opacity value of forced opacity (a fixed 0.6 here, a spin control in
  `panel_gerbview_display_options`) and the GAL options (`PANEL_GAL_OPTIONS`). The sketch modes, D codes, page limits,
  border and title block and page size are done.
- The file dialogs of the open commands: Rune's dialog needs its `native-file-dialog` feature and `rfd`, which is not in
  the local registry. Files open from the command line, a drop and the job and zip loaders.
- Show Source's editor launch is not run in a headless snapshot (it would open a window).
- The layer settings dialog (`dialog_draw_layers_settings`: offset and rotation of a layer).
- The Excellon settings panel (`panel_gerbview_excellon_settings`).
- The export gate against GerbView's own export on 5 sets needs a machine with a desktop session.
- Storing and reading back the layer map (`Store`/`Get` of the map dialog).
- D codes that are in use but not defined: the engine reader creates no aperture entry for them, so the list omits them.
- The disambiguation menu of `selectPoint`.
- Grid snapping of the measure tool's points.
- The confirmation question of Clear Current Layer.
