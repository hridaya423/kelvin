# Lane `views`

Brief: `docs/briefs/lane-views.md`. Branch `t3/views-lane-implementation`. Build directory `C:/kelvin-build/target-views`.

## Round

Round 0 (step 0) is done and reported as "lane base". Round 1 is done: `3d-model` slice 3, `3d-viewer` slice 1,
`sch-scene-2` slice 2, `gerbview-ui` slice 2, `drawing-sheet-editor` slice 2 and `calculator-ui` slice 2. Round 2 is
next.

## Lane base (2026-11-18)

Merged in order: `t3/sch-scene-2` (`c2b09f6`), `t3/gerbview-ui` (`e0519cc`), `t3/drawing-sheet-editor` (`5d18b92`),
`t3/calculator-ui` (`fb25f00`), then `dev-next` (`ad61fa49`, merge `9d7a57a0`).

WIP commits: `t3/sch-scene-2` ended with a WIP commit that held only its progress file (gate "running"); kept, with the
real gate numbers. `t3/drawing-sheet-editor` ended with a WIP commit that held the edit mode (tokens unexpanded) and the
append view; kept, it builds, scenes `ds-keywords` and `ds-append` judged. The other two branches had no WIP commit.

Faults found and fixed on the merged head:

- Build: the keymap scopes of the Gerber viewer and the drawing sheet editor merged into one `Scope` enum and one
  `Keymap::action(ev, tx, scope)`; `El::p` does not exist (`.px().py()`).
- Gerber viewer: a job file and a zip archive loaded only their first file; the D code list panicked (virtual rows
  without growth).
- Calculator: the pick buttons had no help text (the field `title` of `Row::Pick` was never read).
- Gerber layer list test: the expected short name was wrong; KiCad keeps the last 25 characters.
- VRML export: barcodes are exported (`PCB_BARCODE::TransformShapeToPolygon` came with barcode slice 1).
- `dev-next` merge: both sides added a document kind (`DocId::DrawingSheet`, `DocId::SymbolLib`); every match keeps
  both arms.

Tests, before the `dev-next` merge: engine, CLI and xtask (debug) 1,062 passed, 0 failed; app (release) 35 passed,
0 failed. After the `dev-next` merge: 1,210 passed, 0 failed; app 35 passed, 0 failed.

Gate: `cargo xtask sch-scene-compare` on `D:/kelvin/oracle/sch-scene-2`: 48 passed, 0 failed, every row equal to the
run before the merge.

Snapshots judged (D:/kelvin/snaps/): `gerbview-ui/base-default`, `base-gerber-empty`, `base-gerber-export`,
`base-gerber-dcodes`, `base-gerber-highlight`, `base-gerber-measure`; `drawing-sheet-editor/base-ds-item`,
`base-ds-keywords`, `base-ds-append`; `calculator-ui/base-regulators`, `base-transline_microstrip`, `base-via_size`;
`sch-scene-2/lane-ch-highlight-vcc`, `lane-ch-op`, `lane-ch-markers`. Scripts: `D:/kelvin/views/base-snaps.sh`,
`D:/kelvin/views/sch-snaps.sh`.

## Round 1

- `3d-model` slice 3 (footprint VRML models in the VRML export): done. Gate: eight formats of
  `cargo xtask model3d-compare`, every board byte-identical (numbers in `docs/progress/3d-model.md`). Two slice 1
  faults of the linked-file output fixed. Open with reasons: `collect3DModels` (libzstd), STEP substitution and STEP
  models (slice 4), VRML 1 and X3D (no corpus file).
- `3d-viewer` slice 1: done. The renderer, the camera, `kelvin pcb render` and the 3D view of the app. Gate
  `cargo xtask render3d-compare`: 60 pictures, 60 within 2 % coverage, largest colour difference 31.3. Frame time on
  jetson-agx-thor-baseboard: median 1.68 ms on the RTX 4070 Ti, 30.15 ms on the Intel UHD 770; load 27.5 s. Numbers,
  snapshots and decisions in `docs/progress/3d-viewer.md`.
- `sch-scene-2` slice 2: done. The seven view toggles of the schematic editor, ERC markers on the sheet, the board net
  cross-probe to the schematic. Gate `sch-scene-compare` 48 passed, 0 failed, rows equal to the lane base. 19 snapshots
  judged (`docs/progress/sch-scene-2.md`).
- `gerbview-ui` slice 2: done. Sketch modes, D code labels with KiCad's level of detail, Flip Gerber View (a compositor
  mirror), job and zip open commands, Show Source, undoable clears, the display checks in the search, and the reader's
  `%TD*%` fix. 38 snapshots judged (`docs/progress/gerbview-ui.md`, section "Slice 2").
- `drawing-sheet-editor` slice 2: done. Draw Lines, Draw Rectangles, Draw Text and Place Bitmaps, Move (key M and a
  drag on the selection), the point editor of lines and rectangles, the grid snap with the page layout editor's grid
  list, the tool strip, and the Colours list. The tools are ported in the editor because `app-tools` is not on
  `dev-next`. Engine, CLI and xtask tests 1,331 passed, 0 failed, 2 ignored; app 36 passed. 24 snapshots judged
  (`docs/progress/drawing-sheet-editor.md`, section "Slice 2"). Open: clipboard (needs the common actions of lanes
  `board` and `schematic`), the launch from the project, user colour files.
- `calculator-ui` slice 2: verified on the lane head. Every panel, the regulator data file with its Add, Edit, Remove
  and Load dialogs, and the settings file; 48 snapshots judged (`docs/progress/calculator-ui.md`). Fixed: menu width,
  cards that stack below 984 px of content, the calculator hidden in the drawing sheet editor. Tests: engine `calc::*`
  94, app 36 passed, 0 failed (25 of them calculator::*). Every parity row of the scope is done except `kicad.Control.showCalculator` (the project manager's
  launcher, lane `shell`).

## Round 2

- `3d-model` slice 2, HyperLynx part: the port of `export_hyperlynx.cpp` and the query `board.export_hyperlynx`.
  `cargo xtask hyperlynx-check`: 304 boards exported, 0 failed; KiCad has no HyperLynx command in kicad-cli or Python,
  so the gate checks the format and the board's counts (`docs/progress/3d-model.md`, section "Slice 2").
- `3d-model` slice 2, IDF part: the port of `export_idf.cpp` with the board file writer of `utils/idftools`, and the
  query `board.export_idf`. `cargo xtask idf-check`: 304 boards in mm and in thou, 0 failed (604 loops, 17,909
  holes); unit tests `export_idf::tests` 2 passed. Open with reasons: `.idf` component models (no corpus board has
  one), the app's File > Export entries and the Export IDFv3 dialog.
- `3d-viewer`: `render3d-compare` after the merge of lane output (dev-next `2cbb712b`): 60 pictures, each with the
  same numbers as before (`docs/progress/3d-viewer.md`, run 3).
- `3d-viewer` slice 2: footprint 3D models (VRML) with the model cache and the scene graph, the 3D grid, the model
  boxes, the three material modes, the model-type filters T, S, V, P, D, the navigator, and the menu bar of the 3D
  frame. `cargo xtask render3d-compare-models`: 30 pictures, 30 within 2 % coverage, largest colour difference 132.9,
  0 failed (`docs/progress/3d-viewer.md`, section "Slice 2"). 15 rows done, 6 in part.
- `3d-model`: File > Export > IDFv3 and Hyperlynx in the board view run `board.export_idf` and
  `board.export_hyperlynx` with the first values of KiCad's dialogs (snapshots `export-idf`, `export-hyperlynx`).
- `3d-viewer` slice 2, part 2: IDF component outlines (`.idf`) as footprint 3D models, with the `PluginManager`.
  `render3d-compare-models idf` (fixture board `xtask/fixtures/render3d/idf`): 6 of 6 within 2 % coverage (0.00 %
  each), largest colour difference 42.6; `model3d-compare` byte-identical in all six formats. Open: the `.emn` path.

## Rule 16 check (2026-11-19, orchestrator message of 06:11)

Both direct calls of `kelvin_cli::cli::execute` in this lane run on private copies only, so neither needs
`execute_in_reference`:

- `xtask/src/model3d.rs` line 668 (`model3d-compare`): the board argument is `copy`, which `prepare` writes to
  `$KELVIN_ORACLE/<directory>/<board>/` (`D:/kelvin/oracle`), with the project files and the project models. The gate
  only reads files in `D:/kelvin/ref`. `kicad-cli` gets the same copy.
- `xtask/src/render3d.rs` line 226, line 246 since the IDF fixture (`render3d-compare`, `render3d-compare-models`): the
  board argument is `copy` from the same `prepare`, under `D:/kelvin/oracle/3d-render` or `3d-render-models`, or for a
  fixture board the copy that `copy_fixture` writes there from `xtask/fixtures/render3d`. `library_models` only reads
  the reference board.

After the check, `git -C D:/kelvin/ref/kicad status --short --ignored` printed nothing.

## Next three steps

1. Round 2: the appearance manager and its presets in `3d-viewer` (orchestrator order of 06:18).
2. Round 2, orchestrator decision of 17:33: the `truck` crates as plain dependencies of `kelvin-engine` after the cost
   measure (1.5 GB, 6 min), the cause of the Stocko hang, the STEP loader with a colour pass and the model cache. The
   VRML export of the board in memory is done.
3. Round 2: `sch-scene-2` group boxes, `gerbview-ui` page limits, `drawing-sheet-editor` clipboard when the common
   actions exist; `calculator-ui` has no open row of its own.

## Reports

Newest first (rule 17 of `docs/briefs/lanes.md`).

- 2026-11-21 23:20, "View Preset Switcher and the IGES cylinder and cone", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  (1) View Preset Switcher (`shell/layers_panel/presets.rs`): the eight built-in layer presets and the presets of `board.layer_presets` in the project file as a Layer Presets group of the Layers tab, applied as `doApplyLayerPreset` does (visible layers, active layer, flip) and kept in the order of use; the Ctrl+Tab card (`layer-preset-switcher`) opens on the preset used before the present one, Tab, Shift+Tab and the arrows move, Enter or a click applies, Escape closes (deviation: KiCad applies at the release of Ctrl, the app has no key-up event). 4 tests in `shell/layer_presets_tests.rs`; snapshot `D:/kelvin/snaps/layer-presets/layer-preset-switcher.png` judged. Row View Preset Switcher is partial; open: Save and Delete preset, the object visibility of user presets, the viewports list. (2) IGES loader: surfaces 192 (cylinder) and 194 (cone) from `iges/geometry.rs`, fixture `quadrics.igs` as the fourth footprint of `iges.kicad_pcb`; `cargo xtask render3d-compare-models iges` gave 6 pictures, 6 within 2 % coverage (0.00 % each), largest colour difference 0.2, 0 failed, and the cylinder and the tapering frustum are drawn alike in the KiCad and Kelvin pictures. The semi-angle of 194 is in degrees. A sphere zone with a seam in its loop (196) came out wrong in the triangulation of truck (the same limit as a STEP sphere), so that builder was removed; 198 and the swept surfaces 118, 120, 122 stay open. Finding for lane shell or whoever owns `step/mod.rs`: `copy_fixture` of `xtask/src/render3d.rs` does not refresh a fixture directory that already holds its board, so a new footprint or model file does not reach the picture until `D:/kelvin/oracle/3d-render-models/<board>` is deleted; the first run of the gate with the new fixture passed without drawing it. Gates: see the line after this entry.
- 2026-11-21 22:10, "Net Inspector and the zoom of the painter group tab", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `89748017` before the tag (no conflict). (1) Schematic painter row A: the painter port already had the formula of KiCad for the group tab, but the app built the scene once at the zoom of the page fit; the scene now takes the zoom of the canvas and is built again when the zoom moves by 5 percent on a sheet with a named group or an operating-point overlay (`State::repaint_sheet_detail`; two tests in `shell/sheet_zoom_tests.rs`; snapshot `D:/kelvin/snaps/sch-scene-2/zoom-groups-selected.png`). (2) Net Inspector: the engine query `board.net_inspector` (`core/pcb_net_inspector.rs`, 3 tests) and the panel `shell/net_inspector.rs` in the left column of the board view (action `pcbnew.Control.showNetInspector`; filter, sort by column, group by net class, options for pad-less and UNCONNECTED nets, length or delay, click highlights the net; 6 app tests); snapshots `D:/kelvin/snaps/net-inspector/net-inspector.png` and `net-inspector-classes.png` judged. Row Net Inspector is done (02-actions-pcb.md and 14-unassigned.md); open in it: the per-layer columns, the CSV export, the selection of several rows. Gates: see the next entry line. Open in my queue: Net Color Mode, View Preset Switcher, painter rows B to E fixtures, IGES remainder, Symbol Properties and Edit Text remainders, Sheet Pin and Table Cell selection, net navigator selection sync, local ratsnest of a moving selection.
- 2026-11-21 21:30, "3D Models preview and the ratsnest rules", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `c7fb4c62` before the tag (no conflict). (1) The 3D Models panel of Footprint Properties has a preview well: the footprint with the models of its rows on a board of its own, drawn by the 3D viewer scene (the chooser path, shared through `Preview3d::start_preview`), rebuilt in a thread after each edit; rows `3D viewer: Model viewer inside the footprint properties dialog` and `Preview 3d model` are done; snapshot `D:/kelvin/snaps/footprint-3d-models/preview.png` judged. (2) Ratsnest: `shell/ratsnest.rs` ports the drawing rules of `RATSNEST_VIEW_ITEM::ViewDraw` (local flags of both ends, visible-layers mode, cross for a zero edge, curved lines) and `RatsnestModeCycle`; actions Ratsnest Mode, Curved Ratsnest Lines, Local Ratsnest (picker tool `Active::LocalRatsnest`), Show Net and Hide Net in Ratsnest; Show Ratsnest now resets the item flags and leaves the layer on, as KiCad does. Rows Hide Net, Show Net, Local Ratsnest, Curved Ratsnest, Ratsnest Mode, Show Ratsnest are done; `Net Color Mode` stays in progress (needs the net colours in the painter); snapshots `D:/kelvin/snaps/ratsnest/curved.png` and `local.png` judged. Also done earlier in this slice: Highlight Nets picker. Gates: `cargo to` green (app 519 passed), comments 0, `kicad-cli-check` 0 places, `cargo xtask parity` validates. Open in my queue: Net Color Mode, Net Inspector, View Preset Switcher, painter rows B to E fixtures, IGES remainder, Symbol Properties and Edit Text remainders, Sheet Pin and Table Cell selection, net navigator selection sync.
- 2026-11-21 20:10, "Painter group boxes per sheet instance, net navigator list, Highlight Nets picker", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`.
  (1) Row `Schematic painter: group box that varies per sheet instance` is done: `core::sch_edit::group_boxes` takes the sheet path index and resolves the texts per instance (test `a_sheet_used_twice_gives_each_instance_the_group_box_of_its_own_resolved_text`). (2) Net navigator: the list now ends on a whole row (`ROW_GAP`, `LIST_PAD` in `shell/net_navigator.rs`); the snapshot `D:/kelvin/snaps/views-netnav/app-sheet-net-navigator.png` was regenerated and judged. (3) Row `Highlight Nets` is done: the action `eeschema.EditorControl.highlightNetTool` starts a picker (`Active::HighlightNets`) that highlights the connection under each click until Escape; two app tests. Open in my queue: painter rows B to E fixtures, ui-layers ratsnest rows, IGES remainder, Symbol Properties and Edit Text remainders, Sheet Pin and Table Cell selection, net navigator selection sync.
- 2026-11-21 19:05, "3D viewer: IGES and IDF board loaders", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `b7984f0d` at the start of the slice and again before the tag (no conflict). (1) IGES loader (`pcb/model3d/iges/`): the fixed-column records, curves 110, 100, 106, 126, 102, 142, surfaces 128, 108, 190, matrices 124, faces 144 and 510 (loops 508, edge lists 504, vertex lists 502), colours from the directory entry and 314; the faces go through the STEP meshing, now shared (`step::mesh_piece`), and are drawn on both sides as KiCad does for IGES. Hand-made fixture board `xtask/fixtures/render3d/iges/` (box, plate with a round hole and a rational cylinder, solid of edge-loop faces): `render3d-compare-models iges` 6 pictures, 6 within 2 % (0.00 %), colour difference 0.1. A hand-made bounded surface 143 is not drawn by OpenCASCADE, so the loader does not read 143 (named in the row). Row `3D viewer: IGES model loader` is `partial` with the remainder (analytic and swept surfaces, conic arcs, assemblies). (2) IDF board loader (`idf_board.rs`, scene in `idf.rs`): `.emn` with its `.emp`; the oracle files are KiCad's own `utils/idftools/idf_examples` (the note of the row said that no file existed, but the source tree has three), copied to `xtask/fixtures/render3d/idfboard/`: `render3d-compare-models idfboard` 6 pictures, 6 within 2 % (0.00 %), colour difference 0.3, including the colour cycle and the bottom-side rotation. Row `3D viewer: IDF board file path` is `done`; the deviations (skipped sections are not validated, TNM, a missing library outline) are in its note. The old IDF gate (`idf`) and the STEP gate (`coil`) are still green. Gates: `cargo te` 2,159 passed, `cargo to` green (app 501 passed; one earlier `cargo to` run stopped with a compile error of `kelvin-app` and the next run compiled, the cause is not known), comments 0, `kicad-cli-check` 0 places. Open in my queue: painter rows B to E fixtures, Highlight Nets picker, ui-layers rows, Symbol Properties and Edit Text remainders, Sheet Pin and Table Cell selection.
- 2026-11-21 17:25, "Schematic Highlight Net", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  The key ` (backquote) highlights the connection under the pointer on the sheet; Shift+` and Escape clear it. The engine query `schematic.connection_at` (`crates/engine/src/core/sch_net_navigator.rs`, 1 test) finds the pin or sheet pin, the label, the wire or bus, then the junction at the point. A second press on the same connection toggles the bus members; the board highlights the net of the same name. App tests: 3 in `shell/sch_highlight_tests.rs`. Rows: `Highlight Net` done, `Highlight Nets` partial (the picker mode `HighlightNetCursor` is open) in 03-actions-sch.md. The Clear Net Highlighting row (scope app-wire) now also has the schematic action; Find in Net Navigator (scope sch-edit) works but is not touched by me. The net navigator field of the shell state is boxed (the state size test of `stack_tests` was 112 bytes over). Gates: `cargo te` 2,149 passed, `cargo test -p kelvin-app` 490 passed, `cargo ti` and `cargo to` green, `cargo xtask comments` 0 forbidden, `kicad-cli-check` 0 places. Judged snapshots: `D:/kelvin/snaps/views-netnav/app-sheet-net-highlight.png`, `app-net-highlight-crop.png`.
- 2026-11-21 16:10, "Schematic item dialogs (rule 28 d) and the net navigator", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `feb1ce05` after the work (no conflict). (1) Dialog rows with no oracle: `crates/app/src/shell/inspector/item_dialog_tests.rs` makes a small schematic in the test (junction, wire, bus, graphic line, image, text, label, global label, rectangle, text box, sheet, table) and edits each function of a dialog through the inspector rows; 19 tests, one per function or small group, named in the ledger marks. `Image Properties`, `Junction Properties`, `Line Properties` are `done`. `Wire & Bus Properties`, `Text Properties`, `Label Properties`, `%s Properties` (schematic shape), `Sheet Properties`, `Table Properties` are `partial` with the open functions named in each note (no row for Exclude from simulation of a text, Background fill of a text box, the Fields grids, Page number and Style of a sheet, the library checkboxes of a shape; a mixed selection of a wire and a junction shows only the rows both share). `Sheet Pin Properties` and `Table Cell Properties` stay `not started`: a sheet pin and a table cell are not items of the scene (`ItemHandles` list the top-level items), so no click selects them; the fix is in the scene and the selection tool, not in the inspector. The orchestrator judges the scenes.
  (2) Net navigator (`eeschema/net_navigator.cpp`, rows `Net navigator` partial, `Net Navigator`, `Next Net Item`, `Previous Net Item` done): the engine query `schematic.net_navigator` builds the tree from the connection graph (4 engine tests); the panel sits under the sheet list; a click shows the sheet of the item, selects it and centres the view; Tab and Shift+Tab walk the items with a wrap; Find in Net Navigator (`eeschema.InteractiveEdit.findNetInInspector`, row in 03-actions-sch.md, scope sch-edit, not touched by me) puts the net of the selection in the filter. 3 app tests; snapshots judged: `D:/kelvin/snaps/views-netnav/app-sheet-net-navigator.png`, `app-sheet-net-navigator-find.png` (the filter field got a well after the first look). Open items are in the ledger note (filter runs on Enter, no tree sync from canvas selection, no settings).
  Loop before the merge: `cargo te` 2,058 passed (one race in my new test fixed: shared temp file), `cargo ti` passed, `cargo to` passed, `cargo test -p kelvin-app` 448 passed, comments 0, parity ran. After the merge: `cargo xtask kicad-cli-check` and `cargo to` below.

- 2026-11-21 15:05, "Painter fixtures with an oracle from kicad-cli (rules of the relay, 13:51)", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `eeb53c32` at the slice start (rule 27; no conflict). `cargo xtask sch-scene-compare` takes hand-made fixtures now: each folder `xtask/fixtures/sch-scene/<name>/` holds `<name>.kicad_sch`, `<name>.kicad_pro` and `case.txt` (the lines `kicad <args>` and `snap <args>` for `kicad-cli sch export svg` and `sch_snap`); the oracle of a fixture is made at each run. Three fixtures: `hop_over_order` (`--draw-hop-over` against `sch_snap --hop 2`), `cross_reference` and `variant_reference`. Gate on the head: `SCH_SCENE_ORACLE=D:/kelvin/oracle/sch-scene-2 cargo xtask sch-scene-compare` prints `passed 50, failed 0` before `variant_reference` and 51 with it (the last full run, before `variant_reference`: 50 passed, 0 failed; the three fixtures alone: 3 passed, 0 failed, agree 1.0000 and a differing region of 0 px each).
  Rows. C (hop-over order) is `done`: the oracle matches on a fixture with the wires in an order that differs from their position. E (`<Unknown reference: ...>`) is `done`: the text from `kicad-cli` equals the test text. D (`${REF:FIELD:VARIANT}`) is `done`: new code in `render/sch/context.rs` and `cross_reference.rs` (`resolve_symbol_var_in_variant`: variant field value and the DNP, EXCLUDE_FROM_BOM, EXCLUDE_FROM_BOARD and EXCLUDE_FROM_SIM tokens by variant name); `kicad-cli` writes `V:47K|1M|10K|10K|DNP|||24Cxx|47K` and the test expects exactly that. B (group box per sheet instance) stays `not started` with the note `No KiCad oracle` (rule 28 c): the plot leaves out group frames (measured on `groups_load_save` with and without its group); its criterion is a test on a hand-made schematic. A stays as the relay ruled. The parent `Schematic painter` keeps its mark and now expects `passed 51, failed 0`.
  Not done in this slice: the current variant of the sheet for every field of the sheet (`kicad-cli ... --variant`; `sch_snap` has no variant option). Next in the closing order: the 3D rows (IGES loader and IDF board path need hand-made inputs and the oracle `kicad-cli pcb render`).
  Loop on the head: `cargo te` 2,054 passed, 0 failed, 3 ignored; `cargo ti` passed; `cargo to ""` passed; `cargo xtask comments` 0 forbidden; reference folder clean; `cargo xtask parity 2026-11-21` ran without a cell-count error.

- 2026-11-21 14:20, "ui-layers: Switch to Inner Layer 1 to 30, net highlight actions, Show Ratsnest", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Rule 24: `git grep` on `dev` for `layerInner`, `toggleNetHighlight`, `showRatsnest` found only the engine action table; no owner in the app. (1) 30 rows `Switch to Inner Layer N` are `done`: `Action::LayerInner(n)` makes In(n) the active layer when the board has it (`PCB_EDIT_FRAME::SwitchLayer`); test `switch_to_inner_layer_selects_the_layer_when_the_board_has_it_and_keeps_the_layer_otherwise` on a four layer copy of `pic_programmer`. (2) `Toggle Net Highlight` (Alt+backquote) and `Toggle Last Net Highlight` are `done`; `Highlight Net` (`highlightNetSelection`) is `partial`: a selection of several nets highlights all in KiCad, Kelvin keeps one highlighted net and takes the lowest code. State: `last_net`, `current_net` as `m_lastHighlighted` and `m_currentlyHighlighted`. Tests in `shell/net_highlight_tests.rs`. (3) `Show Ratsnest` is `done`: it flips `pcb_display.ratsnest_global` and the visibility of the ratsnest layer; the setting now sets the visibility at start. No snapshot: no drawing changed; the ratsnest layer toggle is the existing `ratsnest` row of the objects panel. Loop on the head with `dev` `734a8b4b` merged (the orchestrator asks for the merge at slice start since rule 27; this one happened before I read it): `cargo te` 2,047 passed, 0 failed, 3 ignored; `cargo ti` passed; `cargo to ""` passed (kelvin-app 398 tests); `cargo xtask comments` 0 forbidden; reference folder clean; `cargo xtask parity 2026-11-21` ran without a cell-count error.
  Not taken, with the reason: `Curved Ratsnest Lines` needs the curved drawing of `RATSNEST_VIEW_ITEM` (a painter port), `Ratsnest Mode` needs the visible-layers filter of the same item, `Net Color Mode` needs the colour rule of `PCB_PAINTER` by net colour; `Local Ratsnest` needs the tool (`LocalRatsnestTool`) and the engine calls `connectivity.md` names. I take `Local Ratsnest` next if no other lane owns it (`git grep localRatsnest dev` finds the action table only).

- 2026-11-21 13:25, "Closing order: Edit Text and Graphic Properties, painter item E", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `15ddd735` (no conflict) and ran `cargo to` on the merged head (rule 21). Rows: only `Edit Text and Graphic Properties`, `Symbol Fields Table`, `Symbol Properties` are mine in `11-dialogs.md` (order of 13:06); I touched no other row there. (1) `Edit Text and Graphic Properties` (sch): the unit beside the three length controls and the filters that come back at the next opening are pinned by the tests `the_length_controls_show_their_unit_beside_the_value` and `the_filters_come_back_when_the_dialog_opens_again` (new file `shell/sch_edit_text_tests.rs`, rule 25); both worked through the generic form already. Open: colour swatches and three-state boxes, which need the form system of lane shell; the row says "not ready for confirmation". (2) Painter item E is `done`: a uuid of a text, wire, pin or table cell shows `<Unknown reference: ...>` as KiCad does (`render/sch/cross_reference.rs`, `Target::Other`; the engine plot context did it already). Test `a_cross_reference_shows_the_field_of_the_symbol_that_a_reference_or_an_id_names` extended. No `sch-scene-compare` run (needs `sch_snap`; the change touches no symbol or sheet reference). (3) One deviation of rule 6 to report: I ran `cargo test -p kelvin-render a_cross_reference` once, outside the four loop commands; it built nothing new for the engine. From now I use `cargo te` for render tests. (4) `symbol.set_fields` has a `variant` argument on `dev` already (lane schematic); the Fields Table uses `variant.set_field` and `variant.set_attribute` per member, which gives the same result. (5) Loop on the merged head: `cargo te` failed once (2,023 passed, 1 failed; the log kept the last four lines only, so I do not know which test) and passed twice on the rerun without a change (2,024 passed, 0 failed, 3 ignored): a flaky test, name unknown; `cargo ti`, `cargo to ""` (kelvin-app 394), `cargo xtask comments` (0 forbidden) and the reference folder check passed. (6) The row `3D viewer: IDF board file path (.emn)` has size M in the ledger; the port is larger: `IDF3_BOARD::ReadFile` is in `utils/idftools/idf_parser.cpp` (4,357 lines) and `idf_outlines.cpp` (3,652 lines), and the plugin builds the board, components and other outlines from them (`s3d_plugin_idf.cpp`). I propose size L in the next ledger run; I start no work on it before an answer.
- 2026-11-21 12:15, "Symbol Fields Table: variant cell edit, title block variables", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  First row of the closing order. Rule 24: `variant.set_field` and `variant.set_attribute` exist on `dev` (engine, tests in `variant_tests.rs`); no other owner for the table (scope `dialogs-sch`, mine). (1) A cell edit while a variant is current writes the value of the variant: one batch of `variant.set_field` or `variant.set_attribute` for each symbol of the row with its sheet path, one undo step. So the remainder needed no new command of lane schematic; the need for a `variant` argument on `symbol.set_fields` in `## For the orchestrator` is void. (2) The output file name takes the title block variables of the current sheet. (3) `State::engine_apply_all` (shell/mod.rs, three lines) applies several calls as one batch.
  The row `Symbol Fields Table` has nothing open: it carries `READY FOR CONFIRMATION (rule 14, size L)` with `cargo test -p kelvin-app fields_table` (11 passed) and the three scenes of slices 3f to 3g. Test: `a_cell_edit_while_a_variant_is_current_writes_the_value_of_the_variant_and_leaves_the_default`. No visual change: the scenes judged earlier stay valid. Loop below.

- 2026-11-21 11:50, "Remainder slice: ledger text only", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Rule 14 and the work order of 11:16. Nine `partial` L and XL rows are in my scopes. Two are not mine (`Plot Schematic`, lane output; `Bill of Materials`, lane schematic) and I left them. I changed seven rows. Four carry the mark `READY FOR CONFIRMATION (rule 14, size ...)` with nothing open: `Schematic painter` (XL), `3D viewer: 3D model cache and loaders` (XL), `Gerber viewer: Layer stack ...` (L), `.kicad_wks` (L). Three keep their open items and say "not ready for confirmation": `Symbol Properties`, `Symbol Fields Table`, `Edit Text and Graphic Properties` (schematic).
  Splits. (1) `Schematic painter` (XL): five new rows below it, A group tab text size at another zoom [S], B group box per sheet instance [S], C hop-over order [S], D `${REF:FIELD:VARIANT}` [M], E `<Unknown reference: ...>` [S] (13-core.md). (2) `3D model cache and loaders` (XL): `3D viewer: IGES model loader` [L, not started] and `3D viewer: IDF board file path (.emn, .brd)` [M, not started] (12-programs.md). (3) Gerber layer stack (L): by rule 3a I deleted the Rune multi-select remainder; the rows `Open Gerber Plot File(s)...`, `Open Excellon Drill File(s)...` and `Open Autodetected File(s)...` (05-actions-apps.md) name it. (4) `.kicad_wks` (L): remainder (1) is done by `with_implied_parentheses`; remainder (2) was no item and is deleted.
  Symbol Properties (L), the lines of item 4: 1. [M] field text attributes; 2. [M] add, delete and move fields; 3. [S] alternate pin choice; 4. [M] Edit Symbol (the schematic copy of the library symbol); 5. [S] template field names. The Embedded Files page is deleted by rule 3a: the rows `Embedded files` (11-dialogs.md) and `Embedded Files` (04-actions-common.md) name it. Symbol Fields Table (L): 1. [M] a cell edit while a variant is current; 2. [S] the title block variables in the output file name. Edit Text and Graphic Properties (L): four [S] items; the net filter from the highlighted net moves to the row `Highlight Net` by rule 3a.
  Closing order (weight divided by remainder size, largest first): 1. Symbol Fields Table, remainder 4 (M+S), weight 8, needs lane schematic for item 1; 2. Edit Text and Graphic Properties, remainder 4 (4 S), weight 8, items 1 to 3 need the form system of lane shell; 3. `Schematic painter`, remainder 7 (S+S+S+M+S), weight 20, each item needs a fixture schematic. Then `3D model cache and loaders` (remainder 11) and `Symbol Properties` (remainder 11). The four marked rows wait for the confirmation of the orchestrator. Rows that cannot close are in the section above.
  Loop on the head with `dev` `42bfb3c0` merged: `cargo te` 1,992 passed, 0 failed, 3 ignored; `cargo ti` passed; `cargo to ""` passed; `cargo xtask comments` 0 forbidden; reference folder clean; `cargo xtask parity 2026-11-21` ran without a cell-count error (I restored `docs/parity.md`). No painter, render or 3D change since the last gate runs, so no `sch-scene-compare` or `render3d-compare` run.
- 2026-11-21 10:30, "Symbol Fields Table: inherited attributes and cross-probe", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `525096a4` (no conflict). Rule 24 check: the table is scope `dialogs-sch`, mine since round 64; no other owner. (1) Attributes that a sheet sets (`${DNP}`, `${EXCLUDE_FROM_BOARD}`, `${EXCLUDE_FROM_BOM}`, `${EXCLUDE_FROM_SIM}`) show on in the cell and the cell is read-only; the footer says why (engine `bom_model.rs`, query `symbol.fields_table` answers `inherited`; scene `symbol-fields-table-inherited`, `s4-inherited.png`). (2) Cross-probe: moving the active row selects its symbols on the sheet that holds them and centres the view; two checkboxes "Highlight on canvas" and "Select on canvas" under the field list keep `field_editor_selection_mode`; the table opens on the row of the selected symbol. Tests in `shell/fields_table_tests.rs` (3 new). Scene `symbol-fields-table-probe`, snapshot `D:/kelvin/snaps/fields-table/s5-probe.png` judged: the two checkboxes sit under "Cross-probe", Select is on, no clipping. Deviation: Kelvin has no separate highlight, so highlight mode selects the first symbol of the row. Row `Symbol Fields Table` stays `partial` (size L, not ready for confirmation): variants panel and text variables in the output file name are open.
  Loop (after merging `dev` `525096a4`): `cargo te` 1,966 passed, 0 failed, 3 ignored; `cargo ti` passed; `cargo to ""` passed; `cargo xtask comments` 0 forbidden; reference folder clean. No painter or render change, so no `sch-scene-compare` run.
- 2026-11-21 09:15, "Coil strip in the STEP reader, XL open-item lists, panel test moved", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `5b63cc4e` (one conflict in `shell/dialog_tests.rs`: `dev` side kept). Rule 25: my panel test moved to the new `shell/models_panel_tests.rs`. Rule 24 check for the coil work: no other owner (`model3d/step` is my scope). (1) Both XL rows now list their open items as checkable items with the check for each (`13-core.md` painter: A to E; `12-programs.md` 3D loaders: A to C); neither is READY FOR CONFIRMATION because each open item needs an input that the corpus lacks. (2) STEP reader: the wrapped face `#8247` of the Wurth coil is drawn: `unroll` accepts a boundary that closes after whole turns (`step/unroll.rs`); test `a_helical_strip_whose_boundary_closes_after_whole_turns_is_triangulated_in_slabs_of_its_unrolled_surface` (713 triangles); the `#[ignore]` of the cylinder strip test is gone (`#8384` and `#8516` were already drawn by `truck`: the older note was stale). (3) New gate fixture `xtask/fixtures/render3d/coil` in `cargo xtask render3d-compare-step coil`: 6 pictures, 4 within 2 % (top, bottom, front, back: colour difference 1.0 at most), left and right 4.39 % because the faces `#8246` and `#8248` (rational B-spline) are still missing: a boundary point is 0.419 mm and 1.271 mm from the surface where the limit is 0.383 mm; a seeded closest-point search (tried, removed) finds nothing nearer. The file is inconsistent (boundary curves run past the surface, no pcurves; see `3d-model.md`, "Fourth hang"); next step: clip the boundary curves to the surface domain, then triangulate. The full `render3d-compare-step` gate was not run: only the new fixture. (4) Scopes `dialogs-sch` and `ui-layers`: progress files read; no work started: lane shell still holds the code until its hand-over tag is in `dev`.
  Loop: `cargo te` 1,901 passed; `cargo ti` passed; `cargo to ""` passed (kelvin-app 325); `cargo xtask comments` 0; reference folder clean.
  Update 09:55: the missing B-spline faces `#8246` and `#8248` of the coil are drawn too: a face whose boundary leaves the surface is clipped to the surface domain and triangulated in cells (`step/unroll.rs`, `domain_polygon`); the test of fixture `boundary_off_surface.step` now expects 1,184 triangles instead of no geometry. Gate: `cargo xtask render3d-compare-step`: 24 pictures, 24 within 2 % coverage, largest colour difference 1.2, 0 failed (the coil fixture alone: 6 of 6, 1.0); `cargo xtask step-check "" 25`: 286 of 286 load. Open item C of the 3D loaders row is closed; A (IGES) and B (.emn) stay open for want of corpus files. `cargo te` after this change: 1,901 passed; `cargo xtask comments` 0.
- 2026-11-21 13:00, "VRML Copy toggle, footprint 3D models command", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `cbdaed5d` (conflicts in `docs/parity/11-dialogs.md` and `shell/dialog_tests.rs`: both sides kept). Rule 24 check: `git grep` of `set_footprint_models`, `panel_fp_properties_3d_model` and `Select 3D Model` on `dev` found no owner. (1) VRML form: the check box Copy 3D model files to 3D model path is a toggle (off at the start, as KiCad opens it); the folder `shapes3D` shows only when it is on, and the query argument `copy_models` picks linked files in that folder or inline models (test `the_vrml_form_opens_like_kicads_dialog_with_the_models_embedded_and_a_shapes3d_folder_ready`, engine test in `core/pcb_vrml_tests.rs`; judged `D:/kelvin/snaps/3d-viewer/export-vrml-2.png`). (2) New engine command `board.set_footprint_models` (`core/pcb_footprint_models.rs`): replaces the model list of a footprint in one undo step, with KiCad's filename cleaning (test `set_footprint_models_replaces_the_list_with_the_defaults_of_a_new_model_in_one_undo_step`). (3) New app panel `viewer3d/models_panel.rs` for the page (button `3D Models` in Footprint Properties; list, Add, Select, Remove, Show, scale, rotation, offset, opacity; OK calls the command); scene `footprint-3d-models`, judged `D:/kelvin/snaps/footprint-3d-models/panel.png`; test `the_3d_models_panel_edits_the_models_of_the_footprint_and_ok_replaces_them_in_one_step`. Rows `Select 3D Model` and `Model viewer inside the footprint properties dialog` are `partial` with their reasons (no preview picture).
  Merged `dev` `9ba7d826` (conflicts in `shell/mod.rs` and `shell/dialog_tests.rs`: `dev` side kept plus my panel test). Loop: `cargo te` 1,896 passed; `cargo ti` passed; `cargo to ""` passed (kelvin-app 324, run before the sheet width changed from 620 to 780; no code else changed); `cargo xtask comments` 0; reference folder clean. No gate ran: no painter or render change. (4) Row `Appearance controls 3D` keeps its reason for the two switchers (Rune has no key release; Alt+Tab belongs to Windows).
- 2026-11-21 12:30, "Gerber D codes, display-options page size, offsets in view units", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `916017b6` (one conflict in `shell/dialog_tests.rs`: both new tests kept). Rule 24 check: `git grep` of `page_type`, `GetDcodesCount` and `Names` rows on `dev` found nothing outside my scope. (1) Row `Gerber D-code table` is `done`: KiCad's `GetDCODE` does not create an entry for a D code that a file selects but never defines, so the list equals ours; pinned by `a_d_code_that_is_selected_but_never_defined_is_not_in_the_aperture_list`. (2) Gerber Viewer > Display Options has the row Page size (Full size, A4, A3, A2, A, B, C) over the text `appearance.page_type`; the view starts with that sheet and OK hands it to the open view (test `the_gerber_display_page_hands_d_codes_page_limits_and_the_forced_opacity_to_the_view_on_ok`, extended; snapshot `D:/kelvin/snaps/gerbview-ui/v5-prefs-display.png`). (3) Layers Display Parameters reads and writes the offsets in the units of the view (mm or mil, unit text beside the field; test `the_panel_reads_and_writes_the_units_of_the_view`; snapshot `D:/kelvin/snaps/gerbview-ui/v6-gerber-draw-params.png`, on the plotted copy `C:/kelvin-build/tmp-views/gcopy`). Rows `Gerbview display options` and `Layers Settings` stay `partial` with fewer open items.
  Looked at and left: the bare `end` token of the `.kicad_wks` reader (remainder 1 of the format row). KiCad's parser reads a bare `end` as `(end` and lets the coordinate read consume the closing parenthesis of the item; the file with that old bug has a stray `)`, and no corpus file shows its exact shape, so a port would be a guess. It stays in the row note.
  Loop: `cargo te` 1,882 passed; `cargo ti` passed; `cargo to ""` passed (kelvin-app 301); `cargo xtask comments` 0; reference folder clean. No gate ran: no painter or render change since the last `sch-scene-compare` (48 of 48).
- 2026-11-21 11:40, "Collect And Embed 3D Models", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Rule 24 check: `git grep` of `collect3DModels`, `collect_3d` and `embed_models` on `dev` found only the action table row, the menu entry and the ledger row. New engine command `board.collect_3d_models` (`core/pcb_collect_models.rs`): each model of each footprint that does not start with `kicad-embed://` goes through the 3D resolver; a found file is added to the embedded files of the board (type by extension, zstd data and hash as `AddFile` does) and the model points to `kicad-embed://<name>`; a VRML model also embeds the STEP file next to it (the nine extension spellings in KiCad's order); the output holds the count and the text "N 3D model(s) successfully embedded.". The app has the action in the Tools menu (`Action::CollectModels`) with a toast and one Undo step. Tests: `collect_and_embed_copies_each_model_file_and_the_step_file_next_to_a_vrml_model` (engine) and `collect_and_embed_links_each_found_model_to_an_embedded_copy_and_counts_them` (app). Scene `collect-3d-models` on the copy `C:/kelvin-build/tmp-views/gcopy` judged by eye: `D:/kelvin/snaps/export-3d/collect-3d-models.png` (54 models embedded, toast with Undo, history entry; no fault seen). Row `Collect And Embed 3D Models` is `done` (size S, no oracle exists: the action is GUI only).
  Build directory: the third engine variant (from my `-p kelvin-render` commands of this morning) and the stale render test files are deleted; one engine library and the `te` test program remain. Directory 9.4 GB (budget 8 GB): `sch_snap.exe` and the debug test programs; rule 15 finds nothing older than 3 hours.
  Loop: `cargo te` 1,869 passed; `cargo ti` passed; `cargo to ""` passed (kelvin-app 294); `cargo xtask comments` 0; reference folder clean.
- 2026-11-21 11:00, "Cross-reference tokens in the schematic painter; self-contained Gerber scenes", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `4a95647d`. Rule 24 check: `git grep` of `ResolveCrossReference` and `cross_ref` on `dev` found only the board text cross references of another lane (`pcb/text_cross_refs.rs`), none for the schematic.
  (1) Schematic painter: `${R1:Value}`, `${R1:Reference}`, `${R1:Footprint}`, `${<symbol uuid>:Value}`, `<Unresolved: NOPE>` and `<Unresolved: R1:NOFIELD>` now resolve as in KiCad (`render/sch/cross_reference.rs`, hooked into the sheet, label and symbol resolvers of `render/sch/context.rs` before the field lookup, as `SCH_SHEET`, `SCH_LABEL_BASE` and `SCH_SYMBOL::ResolveTextVar` do). The oracle text came from `kicad-cli sch export svg` on a copy of the fixture. Test: `a_cross_reference_shows_the_field_of_the_symbol_that_a_reference_or_an_id_names` (fixture `render/sch/cross_reference.kicad_sch`). Open in the row note: the variant name of `${REF:FIELD:VARIANT}` is ignored; an id of an item that is no symbol or sheet shows `<Unresolved: ...>`.
  (2) Your finding on `gerber-export-stored` and `gerber-draw-params`: every `gerber-*` scene except `gerber-empty` now plots the board of the project (Gerber job and drill job of the engine, into a folder named by the process id below the temporary directory) and opens the 21 files itself when the command line names a project (`gerbview/own_files.rs`, called from `shell::init`). Snapshots judged by eye on the copy `C:/kelvin-build/tmp-views/gcopy` (board and project file only): `D:/kelvin/snaps/gerbview-ui/v5-gerber-export-stored.png` (the export panel with Store choice and Get stored choice over the 21 layers) and `v5-gerber-draw-params.png` (the drill layer moved 12.5 mm, -4 mm and turned 15 degrees; the panel is complete). Fault seen and left: in the export panel the layer list scrolls under the button row with 21 layers; the cut row is clipped, not overlapped.
  (3) Row `Gerber printing` was `in progress` with an empty note: it is `partial` now with its reason (it needs the shared print dialog of dialogs-pcb, `not started`).
  Gate for the orchestrator (L/XL rule): `SCH_SCENE_ORACLE=D:/kelvin/oracle/sch-scene-2 cargo xtask sch-scene-compare`: 48 passed, 0 failed (needs `sch_snap`, see For the orchestrator). Loop: `cargo te` 1,868 passed; `cargo ti` passed; `cargo to ""` passed (kelvin-app 293); `cargo xtask comments` 0; reference folder clean.
- 2026-11-21 10:10, "Gerber Viewer > Display Options page", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Rule 24 check: `git grep` of `appearance_mode_opacity_value` and `show_page_limit` on `dev` found no use outside the settings file. Preferences has the page Gerber Viewer > Display Options (index 14, after Excellon Settings): Show D codes, Show page limits, Forced opacity (0 to 1). The values live in `gerbview.json`; `Gerbview::default` reads them, so a new session starts with them, and OK hands them to the open view (`apply_gerbview_display`). The fixed 0.6 of forced opacity is the default of the setting now. Row `Gerbview display options` stays `partial`; the remainders are checkable items in the row: the page size choice (its value is text, the page rows take numbers), the sketch modes (KiCad keeps them in no key), the GAL options panel.
  Test: `the_gerber_display_page_hands_d_codes_page_limits_and_the_forced_opacity_to_the_view_on_ok`. Snapshot judged by eye: `D:/kelvin/snaps/gerbview-ui/v4-prefs-display.png`.
  Loop: `cargo te` 1,829 passed (no engine change since); `cargo ti` passed; `cargo to ""` passed (kelvin-app 287); `cargo xtask comments` 0; reference folder clean. No gate: no render or engine change.
- 2026-11-21 09:40, "Gerber Viewer > Excellon Settings page", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Rule 24 check: `git grep` of `Excellon Settings`, `File::Gerbview` and `excellon_defaults_unit_mm` on `dev` found nothing outside the settings file. Preferences has the page Gerber Viewer > Excellon Settings (File units, Zero format, the four digit counts 2 to 6) over the `excellon_defaults.*` keys of `gerbview.json` (new `File::Gerbview`; OK writes, Cancel leaves the file). Each Excellon file that opens reads these defaults. I put the page last in the list (index 13) so that the page indexes of the tests and scenes of other lanes stay as they are; KiCad lists Gerber Viewer before Plugins. Row `Gerbview excellon settings`: `done`.
  Test: `the_excellon_page_of_the_gerber_viewer_writes_the_defaults_for_drill_files_without_a_header`. Snapshot judged by eye: `D:/kelvin/snaps/gerbview-ui/v4-prefs-excellon.png` on the copy `C:/kelvin-build/tmp-views/pic`.
  Loop: `cargo te` 1,829 passed (no engine change since the last run); `cargo ti` passed; `cargo to ""` passed (kelvin-app 286); `cargo xtask comments` 0; reference folder clean. No gate: no render or engine change.
- 2026-11-21 09:00, "Export 3D Model: the four remainders", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `505bf8a1`. Rule 24 check: `git grep` of `asks_before_replacing`, `outline_error` and `scaled_models` on `dev` found nothing. Row `Export 3D Model` is `done`. (1) The export checks the board outline with the chosen tolerance before it writes, as `onExportButton` does: `build_board_outlines_reporting` takes the chaining epsilon as an argument now (the callers pass the default 0.01 mm as before), and the form fails with "Board outline is missing or not closed using 0.001 mm tolerance. Run DRC for a full analysis." (2) The form shows the notice for non-unity scaled models (the first models, the dialog stops after five). (3) With Overwrite old file off, an existing file is asked about: the form says that the file exists, and a second Enter replaces it; the new field `JobSpec.asks_before_replacing` names the toggle (set only by this form; `bom.rs`, `import.rs` and `plot.rs` have `None`). (4) The two hidden controls of the dialog are not shown in KiCad and its export handler does not read them: no argument.
  Tests: `the_board_outline_is_checked_with_the_chosen_tolerance_before_the_export` (a board with a 0.05 mm gap: Tight and Standard fail, Loose passes), `models_with_a_scale_other_than_one_are_listed_for_the_scale_warning`, and the extended `the_3d_export_form_follows_the_format_in_the_file_name_writes_the_file_and_keeps_its_log` (the question, then the replace).
  Snapshot judged by eye: `D:/kelvin/snaps/export-3d/export-3d-model-2.png` on the copy `C:/kelvin-build/tmp-views/pic` (unchanged look; the corpus board has no scaled model, so the notice is covered by the test only).
  Loop: `cargo te` 1,829 passed; `cargo ti` passed; `cargo to ""` passed (kelvin-app 285); `cargo xtask comments` 0; reference folder clean. No gate ran: the outline builder keeps its default for every old caller, and the DRC tests in `cargo te` pass.
- 2026-11-21 08:10, "Gerber stored layer choice, Layers Display Parameters", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Rule 24 check before the start: `git grep` of `gerber_to_pcb_layers`, `store_layer_map`, `set_draw_offset`, `display_offset` and `layerDisplayParameters` on `dev` found nothing outside my scope. (1) The export panel of the Gerber view has `Store choice` and `Get stored choice` (the second shows once a choice exists): the map (128 entries, `Do not export` for layers that are not loaded) and the copper count are kept in memory and in `gerbview.json` (`gerber_to_pcb_layers`, `gerber_to_pcb_copperlayers_count`; no write in a test or a headless run); Get puts back only the layers that are loaded, rounds an odd copper count up, ends a layer pick. Row `Layer Selection`: `done`. (2) `Layers Display Parameters: Offset and Rotation` (command `kelvin.Gerber.layerDisplayParameters`): a panel with Offset X, Offset Y (mm), Rotation (deg) and the scope Active layer / All layers / All visible layers. The engine image holds `display_offset` and `display_rotation`; `ab_position` turns the position and then adds the offset as `GetABPosition` does, and `set_draw_offset_and_rotation` rounds as `SetDrawOffetAndRotation` does. The geometry is rebuilt after Apply.
  Tests: `a_stored_choice_comes_back_with_its_copper_count_and_the_layers_that_are_open_now`, `the_display_rotation_turns_the_drawn_position_before_the_display_offset_moves_it` (engine), `the_scope_picks_the_active_layer_every_layer_or_the_visible_layers`, `the_fields_read_and_write_millimetres_and_degrees`.
  Snapshots judged by eye (`D:/kelvin/snaps/gerbview-ui/`, the four complex_hierarchy files, copies of nothing below `D:/kelvin/ref`): `v4-ch-export-stored.png` (both buttons show, the map is back after a reset), `v4-ch-draw-params.png` (the drill layer is moved by 12.5 mm and -4 mm and turned by 15 degrees, the panel shows the values again after Apply). Rows: `Layers Settings` `partial` (remainders: units of the frame, `GetXYPosition`), `Gerber viewer: Layer stack` `partial` (remainder: the file dialogs pick one file, because Rune's `FileDialogOptions` has no multiple choice).
  Loop: `cargo te` 1,774 passed; `cargo ti` passed; `cargo to ""` passed (kelvin-app 280); `cargo xtask comments` 0; reference folder clean. Gates: the gerber engine tests in `cargo te` pass; the zero offset and zero rotation leave `ab_position` as it was.
- 2026-11-21 07:00, "3D viewports", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `b7856504`. Rule 24 check before the start: `git grep` of `3dviewports`, `viewports_3d`, `Viewport3d` and `set_view_matrix` on `dev` found nothing, so the code is mine. (1) The appearance manager of the 3D view has the Viewports section (disclosure like Presets): save the current camera under a name (Enter or button; the same name overwrites), apply by a press on a row, delete with the cross; the check mark shows the stored view that the camera holds (tolerance 1e-4: the camera rebuilds its matrix after a board build). (2) Storage: the engine command `viewports_3d.set` (argument `viewports`, a list of objects `name` and the keys `xx` to `ww`; an absent key is the identity element; sorted by name; the first of a name wins) writes `board.3dviewports` of the project file; the reader is `project/viewports_3d.rs`. The edit enters the history ("Set the 3D viewports") and `Ctrl+Z` undoes it. (3) `TrackBall::set_view_matrix` is the port of `CAMERA::SetViewMatrix` (zoom from the depth of the look-at point, clamp to the zoom limits, camera position). (4) Scene `3d-viewports`: after the board build it saves `Turned`, turns to the underside, saves `Underside`, and applies `Turned` again.
  Tests: `viewports_3d_write_kicads_matrix_keys_sorted_by_name_and_keep_the_first_of_a_name` (engine, with undo and the refusal text) and `a_saved_view_matrix_brings_the_camera_back_to_the_same_view` (app, includes the zoom limit).
  Snapshot judged by eye: `D:/kelvin/snaps/viewports/3d-viewports.png` (the board is back in the turned view, the check stands on `Turned`, the rows align with the Presets rows). The first two snaps showed no check mark: the scene saved the viewports before the board build, and the build moves the look-at point; the scene now waits for the build.
  Snapshots ran on the copy `C:/kelvin-build/tmp-views/pic` (rule 16): no process of mine opened a project below `D:/kelvin/ref`. The fixtures of my paths (`symbol_editor/tests.rs`, `viewer3d`) already open copies below `D:/kelvin`.
  Loop: `cargo te` 1,773 passed; `cargo ti` passed; `cargo to ""` passed (kelvin-app 277); `cargo xtask comments` 0; reference folder clean. Render gates did not run: the only render change is a new function that no gate calls.
  Open: [ ] the Ctrl+Tab preset switcher and the Alt+Tab viewport switcher (rows `Appearance controls 3D` and `3D viewer: Layer presets and appearance manager` stay `partial`); [ ] the PCB editor viewports (`board.viewports`, position and zoom) belong to the board lane.
- 2026-11-21 05:10, "Camera animation, pngdata, stale dialog rows", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  (1) `Redraw while moving` and `Redraw speed` of the 3D display options now act: view, pan, fit, zoom step and pivot commands animate the camera (`request_start_moving_camera`, speeds 2, 8, zoom-dependent, 3; scaled by 2^speed/8; a new view command is ignored while the camera moves; instant without animation or before the board is built). Tests `a_view_command_moves_the_camera_over_time_and_at_once_when_animation_is_off`, `the_redraw_speed_scales_the_moving_speed_of_the_camera`; snapshots judged: `D:/kelvin/snaps/3d-anim/3d-zoomed.png`, `3d-ortho.png` (the move ends at its target). Row `3D display options` `done`. (2) Legacy `pngdata` bitmaps of a drawing sheet are read (test `a_legacy_pngdata_bitmap_reads_its_hex_bytes_and_writes_them_as_base64_data`); the `.kicad_wks` row stays `partial` with its two remainders written. (3) Ledger notes that were stale: Export IDFv3 `done` (form, test, snapshot of lane shell); VRML Export Options `partial` with the missing Copy check box; the five Gerber Open rows no longer say that the file dialog is missing (Rune opens it; one file for each answer).
  Loop: `cargo te` 1,756 passed; `cargo ti` and `cargo to ""` passed; `cargo test -p kelvin-app` 269 passed; `cargo xtask comments` 0; reference folder clean. Render gates did not run: no render crate change.
- 2026-11-21 04:20, "Export 3D Model form, close-up scenes for the AA options", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `b9deff05`. (1) File > Export > STEP/GLB/BREP/XAO/PLY/STL opens the form of the 3D export job (`shell/export_3d.rs`): every control of `DIALOG_EXPORT_STEP` (format, variant, board body, vias, silkscreen, solder mask, components with All/Only selected/Filter, tracks, pads, zones, inner copper, fuse, fill vias, net filter, four origins with X/Y, DNP, unspecified, substitute models, overwrite, P-curves, tolerance); the file name follows the format; an unsaved board goes through a temporary copy as `StageBoardForExport` does; the form keeps the log of the job (the `3D Export` log dialog). Test `the_3d_export_form_follows_the_format_in_the_file_name_writes_the_file_and_keeps_its_log`. Scene `export-3d-model`; snapshot judged: `D:/kelvin/snaps/export-3d/export-3d-model.png`. Ledger: `Export STEP...` action and `3D Export` log `done`; `Export 3D Model` dialog `partial` with four listed remainders. (2) Round 51 note: `3d-aa-off` and `3d-while-moving` now zoom in five steps; new scene `3d-aa-on` is the comparison. Judged: `D:/kelvin/snaps/prefs-3d/3d-aa-off.png` (jagged edges), `3d-aa-on.png` (smooth), `3d-while-moving.png` (jagged, as during a drag). (3) `3d-hover-model` tints C1 and `3d-selected-model` tints C2 with `Selected  C2  220uF`; both judged again (`D:/kelvin/snaps/prefs-3d/`). A snapshot taken before the model build ends shows the board without models; I repeat the snap then (the two files are byte-identical in that case).
  Loop: `cargo te` 1,755 passed; `cargo ti`, `cargo to ""` passed; `cargo test -p kelvin-app` 267 passed; `cargo xtask comments` 0; reference folder clean.
- 2026-11-21 06:10, "Ledger order: render rows, symbol editor hidden pins and fields", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `bcd4c13b`. (1) Show Hidden Pins and Show Hidden Fields work in the symbol editor (keymap, menu check, command search, saved in the symbol editor settings, rebuild of the drawing). Test `hidden_pins_and_fields_leave_the_drawing_when_their_toggles_turn_off`. New scenes `symbol-hidden-shown` and `symbol-hidden-pins` (74LS280: the hidden NC pin 3 and the stacked hidden fields are gone when off). Snapshots judged by eye: `D:/kelvin/snaps/symbol-hidden/symbol-hidden-shown.png`, `symbol-hidden-pins.png`. (2) Ledger rows set to `done` with the gate numbers of today: `3D render to PNG or JPEG` and `kicad-cli pcb render` (render3d-compare 60 of 60, largest 3.0; -models 54 of 54, 0.9; -quality 27 of 27, 2.2; -presets 18 of 18, 0.1). The old "Open: --subst-models" was wrong: KiCad 10.0.8 has no such flag. (3) Rows `Schematic painter` and `3D model cache and loaders` keep `partial`; the note cells list each remainder with its reason or check.
  Loop: `cargo te` 1,754 passed and 1 failed (`vcs::tests_savers::the_size_limit_keeps_the_newest_commits_and_the_tagged_ones`; it passes alone, 1 of 1; it is outside my scope; the failure appears under full-suite load); `cargo ti`, `cargo to ""` passed; `cargo test -p kelvin-app` 260 passed; `cargo xtask comments` 0; reference folder clean.
- 2026-11-21 04:35, "While Moving and Anti-aliasing options", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  The four While Moving options and the Anti-aliasing mode of the Realtime Renderer page now act in the 3D view (`render_3d_opengl.rs` `redraw`, `canvas.rs`). Disabled gives one sample; 2x, 4x and 8x give four (wgpu guarantees 1 and 4; the 2x and 8x gap is in the ledger row). New scenes: `3d-aa-off` (aliased edges) and `3d-while-moving` (all four options on while a drag holds). Snapshots judged by eye: `D:/kelvin/snaps/prefs-3d/3d-aa-off.png`, `3d-while-moving.png`, compared with `3d-selected-model.png`. Loop: `cargo to ""` passed, `cargo test -p kelvin-app` 254 passed, `cargo xtask comments` 0; the engine did not change since the last `cargo te`.
- 2026-11-21 03:45, "Rounds 47 and 48: Export 3D View dialog, selection scene, preset colours", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `50c6f507`. (1) `3d-export` now shows the Export 3D View dialog (port of `DIALOG_EXPORT_3D_IMAGE`) with its fields; the action waits for the first drawn frame. (2) `3d-selected-model` shows C2 tinted with the selection colour and `Selected  C2  220uF` in the status bar; `3d-hover-model` shows C1 tinted and `C1  100uF`. Earlier the scene picked the green LED, which the green selection colour hid; the scenes now name the reference they aim at. (3) The picker of Preferences opens at the right side inside the dialog; the swatch row, the chips and `Cancel` stay visible. (4) Found by the presets gate: kicad-cli renders a preset with only the colours that `3d_viewer.json` lists; the other layers are black. Kelvin now reads presets the same way. `render3d-compare-presets` colour difference 38.3 to 0.1 on 18 pictures; the gate now fails above 2.0.
  Snapshots judged by eye (`D:/kelvin/snaps/prefs-3d/`): `3d-export-2.png`, `3d-hover-model.png`, `3d-selected-model.png`, `preferences-3d-swatch.png`.
  Loop: `cargo te` 1,744 passed; `cargo ti` and `cargo to ""` passed; `cargo test -p kelvin-app` 254 passed; `cargo xtask render3d-compare-presets` 18 of 18; `cargo xtask comments` 0. Open: the ray traced view exports at the size of the view; the scene `3d-copy-image` is removed (headless clipboard run did not finish).
- 2026-11-21 03:10, "Round 46: chips, picker inside the dialog, hover and selected scenes", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Merged `dev` `02e6b790`. `Material properties` and `Anti-aliasing` now use the chip row of the other forms (`chip` in `shell/palette/form.rs`, wrapped row with `grow` and `min_w(0)` so long labels wrap). The colour picker is a centred modal scrim inside the Preferences dialog (`picker_overlay`), so it no longer covers `Cancel`.
  New scenes in `crates/app/src/shell/mod.rs`: `3d-hover-model` (a model under the pointer, with its readout) and `3d-selected-model` (a model selected by click, pointer moved away, readout cleared). Both need a project argument, for example `kelvin-app D:/kelvin/ref/kicad/demos/pic_programmer/pic_programmer.kicad_pro --scene 3d-hover-model --snap OUT.png --size 1280x800 --at 40`. They use the scene-only hook `scene_aim` (`viewer3d/mod.rs`), which scans a 40 x 30 grid of pointer positions for the first footprint hit.
  Snapshots judged by eye in `D:/kelvin/snaps/prefs-3d/`: `3d-hover-model.png`, `3d-selected-model.png`, `preferences-3d-general.png`, `preferences-3d-opengl.png`, `preferences-3d-swatch.png`, `preferences-mouse.png`.
  Loop: `cargo te` 1,742 passed; `cargo test -p kelvin-app` 242 passed; `cargo ti` and `cargo to ""` passed; `cargo xtask comments` 0; reference folder clean.
- 2026-11-21 02:00, "Export Image and Copy 3D image", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`.
  Export Image writes the 3D view as PNG or JPEG through the save dialog; Copy puts the image on the clipboard. Loop:
  `cargo test -p kelvin-app` 233 passed; `cargo to` all passed (render, cli); `cargo xtask comments` 0; reference folder clean.
  Ledger: both rows `partial` (size dialog open; clipboard write not read back on this machine). Snapshot of the written file judged
  by eye: `D:/kelvin/snaps/prefs-3d/export-test.png`. Fault found on the way: an export that ran before the first drawn frame
  wrote a 1 x 1 picture; it now waits for the first frame.
- 2026-11-21 01:20, "3D viewer option panels in Preferences", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag
  `ok/views`. New pages `3D Viewer > General`, `Realtime Renderer`, `Raytracing Renderer` (all controls of the three KiCad
  panels, colours through the colour picker, spin ranges as in KiCad). OK writes the changed paths to `3d_viewer.json`, applies
  them to the live settings and rebuilds the open 3D view. Rotate-view actions use `camera.rotation_increment`. Loop:
  `cargo test -p kelvin-app` 232 passed (one new test); `cargo ti` 100 passed; `cargo xtask comments` 0; reference folder
  clean; engine and render unchanged since the previous report (`cargo te` 1,734, `cargo to` 302). Ledger: Raytracing options
  `done`; General and Realtime options `partial` (stored, not yet read: Redraw while moving, Redraw speed, Anti-aliasing mode,
  While Moving options). Snapshots judged: `D:/kelvin/snaps/prefs-3d/preferences-3d-*.png` (5 files). Fault found and fixed:
  the colour picker opened behind the dialog. Known fault: the picker shows an opacity field that KiCad's panel does not.
- 2026-11-21 00:15, "Answer to the missing cast shadow; ray tracer quality gate; hover and selection in the 3D view", model
  `claude-sonnet-5-5`, branch `t3/resume-views-lane`. Answer (full text: `docs/progress/3d-viewer.md`, slice 3, item 7): the app's
  ray tracer uses the viewer defaults (shadows, reflections, refractions, post-processing, procedural textures and
  anti-aliasing on, floor off). The missing shadow is neither a setting nor an unported part. The gates ran at kicad-cli
  quality `basic`, which switches those passes off, so no gate reached them. The new gate `cargo xtask render3d-compare-quality`
  (quality `high`, pictures top, bottom and iso, nine boards) gives 27 of 27 pictures within 2 % coverage (0.00 to 0.13 %),
  largest colour difference 2.2; the shadow, SSAO, reflection and texture code equals kicad-cli. The shadow is faint because
  the default viewer lights the board from eleven lights at once; kicad-cli's picture of the same view has the same faint
  shadow. Also fixed: the progress line `Rendering: Post processing shader`. Selection and hover: `IntersectBoardItem` is
  ported (board-item tags on every 2D object by run starts, model triangles by footprint); in the OpenGL view the status bar
  shows the item under the pointer, a click selects the footprint, hovered and selected models draw in the selection colour.
  Snapshots judged by eye: `D:/kelvin/snaps/3d-raytrace/hover-pad.png`, `hover-model.png`, `hover-rv.png`, `pick-model.png`.
  Ledger: `OpenGL renderer` and `Raytracing renderer` rows are `done`; `3D render to PNG or JPEG`, `pcb render`, the viewer
  settings and the option panels stay `partial` or `not started` with their open items. Render time per `high` picture, debug
  profile, models loading included: Kelvin 25 to 206 s, kicad-cli 5 to 33 s. Loop on the merged tree (`dev` `b78dff9c`):
  `cargo te` 1,734 passed; `cargo ti` 100 passed (the first run failed once in `font_oracle`; two later runs passed; not
  reproduced); `cargo to` 302 passed; `cargo test -p kelvin-app` 231 passed (the `State` size test passes); `cargo xtask
  comments` 0; the KiCad reference folder is clean. Build directory 7.2 GB, drive C 50 GB free.
- 2026-11-20 22:45, "Use raytracing in the app; gate numbers for the round 41 verdict", model `claude-sonnet-5-5`, branch
  `t3/resume-views-lane`, tag `ok/views` (`dev` `c133b566` merged as `252b7f0c`). Before the merge: `cargo te` 1,693 passed;
  `cargo ti` 100 passed; `cargo to` 284 passed; `cargo test -p kelvin-app` 215 passed; `cargo xtask comments` 0; the KiCad
  reference folder is clean. On the merged tree (debug profile): `cargo xtask render3d-compare-models` 54 pictures, 54 within
  2 % coverage (0.00 % on every picture), largest colour difference 0.9, 0 failed; `cargo xtask cli-jobs-compare "pcb render"`
  13 of 13 equal. Render time of six pictures per board, kicad-cli against Kelvin (debug, models loading included):
  ecc83-pp_v2 8.4 s / 29.4 s, ecc83-pp 6.7 / 33.7, video 17.3 / 121.9, backdrill 5.8 / 4.3, machining 23.8 / 5.2,
  pic_programmer 6.8 / 16.4, kit-dev-coldfire 27.2 / 103.5, items 24.1 / 8.8, idf 5.4 / 5.5. The rule forbids release builds,
  so Kelvin's figures are an upper bound. App: `Use raytracing` switches the 3D view to the ray tracer (scene, background
  trace with quarter-size preview and cancel, picture through `Canvas3d::show_picture`); snapshots judged in
  `D:/kelvin/snaps/3d-raytrace/`. Open: hover and click selection (needs a board-item tag on every 2D object, 96 call sites),
  the raytracing options panel, the light configuration.
- 2026-11-20 22:15, "Ray tracer open rows ported", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag `ok/views`
  at the commit "3d-viewer: ray tracer ports truncated cone, ..." (`dev` `544cf9f1` merged). Debug loop: `cargo te` 1,693
  passed; `cargo ti` 100 passed; `cargo to` 284 passed; `cargo xtask comments` 0; the KiCad reference folder is clean. Ported:
  post-machining and backdrill backfill, counterbore and countersink plating, truncated cone, nested CSG for pad holes, zoom
  range. Gate `render3d-compare-models`: 54 pictures, 54 within 2 % coverage, largest colour difference 0.9, 0 failed (before
  this slice: 3.4). Open: item 4 of the round 40 verdict, the ray tracer in the app viewer (scene, selection and hover, Use
  raytracing switch), judged by eye.
- 2026-11-20 21:50, "Ray tracer port, sub-slice 3: scene, render loop, gate", model `claude-sonnet-5-5`, branch
  `t3/resume-views-lane`, tag `ok/views` at the commit "docs: ray tracer gate report" (`dev` `544cf9f1` merged). Debug loop:
  `cargo te` 1,693 passed, 3 ignored; `cargo ti` 100 passed; `cargo to` 284 passed; `cargo xtask comments` 0; the KiCad
  reference folder is clean. Gate `render3d-compare-models` (the job path now calls the ray tracer): 54 pictures, 54 within 2 %
  coverage (0.00 % on every picture), largest colour difference 3.4, 0 failed (before: 132.9). Per board, largest colour
  difference: kit-dev-coldfire 3.4, machining 1.2, ecc83-pp 0.9, ecc83-pp_v2 0.8, video 0.8, backdrill 0.8, pic_programmer 0.6,
  items 0.3, idf 0.1. Stated tolerance: coverage within 2 %, colour difference at most 5; no picture is above it, so no cause
  list. `cargo xtask cli-jobs-compare "pcb render"`: 13 of 13 equal; the "Simplify holes contours" line of lane output's finding is
  fixed (the job path does not set `render_opengl_copper_thickness`). kicad-cli has no renderer choice by quality: the source
  of `JobExportRender` builds `RENDER_3D_RAYTRACE_RAM` for every quality, so there is no OpenGL path in `pcb render`. Pictures
  judged by eye: pic_programmer 616x448, ours and kicad-cli's side by side and as a difference image (mean 0.12 of 255, 0.05 % of
  pixels above 40: model edges only). Deviation: a zero-length ray segment hits no circle (see `docs/progress/3d-viewer.md`,
  entry 3). Next: the open rows of the ray tracer (post-machining backfill, counterbore and countersink plating, truncated cone,
  nested CSG, zoom range), then the ray tracer in the app.

- 2026-11-20 22:20, "Ray tracer port, sub-slices 1 and 2", model `claude-sonnet-5-5`, branch `t3/resume-views-lane`, tag
  `ok/views` at the commit "docs: report of 22:20" (`dev` `de37a5b1` merged). Debug loop: `cargo te` 1,661 passed, 3 ignored;
  `cargo ti` ok (12 programs); `cargo to` 262 passed; `cargo xtask comments` 0. Gate `render3d-compare-models`: 54 pictures, 54
  within 2 % coverage, largest colour difference 132.9, 0 failed (unchanged; no picture changes in this slice, so no snapshots).
  Done: `crates/render/src/model3d/raytracing/` with `ray`, `bbox_2d`, `bbox_3d`, `fastmath`, `perlin_noise`, `hit_info`,
  `material` (Blinn-Phong and the normal generators), `object_3d`, `shapes_2d`, `shapes_3d/{dummy_block,plane,triangle,cylinder,
  round_segment,layer_item}`, `container_2d` (BVH and CSG item), `container_3d`, `bvh_pbrt`; 33 unit tests. The slope test of the
  box is derived from the signs of the direction and agrees with the slab test on 1,000+ rays. Also: `scan_directories` reads the
  extra 3D search directories of the common settings. Open: the Perlin permutation follows libstdc++ and is unchecked against
  the oracle. Next: sub-slice 3 (lights, `create_scene`, render loop).

- 2026-11-20 20:15, "3D viewer: model substitution (wrl to step)", model `claude-sonnet-5-5`, branch
  `t3/resume-views-lane`, tag `ok/views` at the commit "3d-cache: wrl to step model substitution" (dev-next merged, nothing
  newer). Debug loop: `cargo te` 1,656 passed, 3 ignored; `cargo ti` ok; `cargo to` 230 passed; `cargo xtask comments` 0.
  Done (the same feature came from lane output in parallel as `a0fefe0a`; `dev-next` kept that version, so the file is theirs now, with the same behaviour): `crates/engine/src/pcb/model3d/substitution.rs` ports `model_substitution_helpers.cpp` (STEP catalog, stem
  normalization, same-parent-folder preference) and the loop-safe file walk; `ModelCache::substituting_missing_wrl` applies it
  when the resolver finds no file for a wrl or wrz; `kelvin pcb render` turns it on, the app does not (KiCad substitutes only
  outside the GUI). New public items: `FilenameResolver::search_paths`, `project_path`. Open: the STEP export in lane output
  builds its own `ModelCache` (`crates/engine/src/pcb/export/step/mod.rs:58`) and needs the same call for `--subst-models`.
  Evidence: one unit test with a private temp folder, removed before and after the run. No picture changes, so no snapshots.

- 2026-11-20 19:35, "3D viewer: post-machined, backdrilled and capped holes", model `claude-sonnet-5-5`, branch
  `t3/resume-views-lane`, tag `ok/views` at `206ea2ca` (dev-next `216ff80c` merged, nothing newer). Debug loop: `cargo te`
  1,655 passed, 3 ignored; `cargo ti` ok (one run failed the timing test `text_eval_parser_vcs`, 2.7 s against 2 s, under load;
  the rerun passed); `cargo to` ok; `cargo xtask comments` 0 forbidden. Builder (`viewer/post_machining.rs`): counterbore,
  countersink, backdrill and tertiary drill of vias and pads, capped vias. Scene (`render/model3d/post_machining.rs`): board
  and copper cut by the polygons, plugs, via and pad barrels, via cover rules, capped hole shells. The typed refusals are gone.
  Gate: `render3d-compare-models backdrill` (corpus file `qa/data/pcbnew/issue25021/backdrill.kicad_pcb`, as fixture) and
  `machining` (new fixture, counterbore and countersink on both sides, a pad counterbore, a capped via): 6 of 6 pictures within
  2 % coverage each, largest colour difference 21. Engine test
  `backdrilled_vias_give_polygons_cutouts_and_per_layer_holes_over_their_layer_range` (counts checked by hand against the layer
  ranges). Finding: `kicad-cli pcb render` uses the ray tracer; Kelvin's picture is the OpenGL scene, so the pad counterbore
  cut and the cap of a capped via appear only in KiCad's picture (ray tracer slice 3). Ledger: 3D builder row in `12-programs.md`.

- 2026-11-20 18:35, "rule-area tokens of directive labels; first fast loop; final STEP numbers", model `claude-sonnet-5-5`,
  branch `t3/resume-views-lane`, tag `ok/views` at `f3e9ef91` (dev-next `216ff80c` merged). Debug loop: `cargo te` 1,654
  passed, 3 ignored; `cargo ti` ok; `cargo to` ok (13 test programs, 0 failed); `cargo xtask comments` 0 forbidden. Rule-area
  tokens: a directive label shows DNP and the three EXCLUDE_FROM_* texts of the rule area that holds it (engine
  `directive_in_rule_area`, used by the plot and by the painter); text equal to `kicad-cli sch export svg` on a private sheet
  (`D:/kelvin/tmp/ra-private`); render test `a_directive_label_inside_a_rule_area_shows_the_attributes_of_the_area`. Ledger
  rows set: schematic painter (`13-core.md`), 3D loaders (STEP done, IGES and .emn open), 3D builder (`12-programs.md`).
  Full STEP run of the coil head (`D:/kelvin/views/step-check-all12.txt`): 7,141 of 7,141 files load, 0 not loaded;
  19,050,660 triangles against 19,259,163 in gate 8 (1.08 percent fewer); 415 files differ from gate 8, 40 from gate 11.
  Open ledger rows of the lane, largest first: capped, post-machined and back-drilled vias in the 3D builder (XL, needs
  render crate work and a fixture), OpenGL selection and hover highlight (XL, with the ray tracer scene), IGES loader (XL),
  gerbview-ui rows, the Dwgs.User colour (see `docs/progress/3d-viewer.md`).

- 2026-11-20 17:20, "3D viewer: dashed strokes, hatched fills, text boxes, tables", model `claude-sonnet-5-5`, branch
  `t3/resume-views-lane`, tag `ok/views` at `9a2af66e` (feature commit `21e29086`; dev-next merged). Check
  (`--all-targets`, release: engine, CLI, render, xtask) passes; tests (release, same crates) all pass, engine 1,651
  passed, 0 failed, 3 ignored; `cargo xtask comments` 0 forbidden. The builder (`viewer/brd_items.rs`,
  `viewer/layer_items.rs`) draws dashed strokes (`stroke`), hatched fills (`shape_hatching`), text boxes (border and text)
  and tables (borders and cell text) in the board items and in the layer contours; the typed refusals for them are gone.
  New fixture `xtask/fixtures/render3d/items` in the Models gate: `render3d-compare-models items` gives 6 pictures,
  6 within 2 % coverage, 0 failed; `D:/kelvin/oracle/3d-render-models/items/compare-top.png` shows equal dashes, hatching,
  text box and table in both renderers. Still open and listed in `docs/progress/3d-viewer.md`: Dwgs.User items are gray in
  `kicad-cli` and black in Kelvin, `kicad-cli` leaves out a Dwgs.User table; capped, post-machined and back-drilled vias.
  The tag head of the report of 16:55 is `e5632f2a`, not `3e5ab20e`. Full STEP run of the coil head
  (`D:/kelvin/views/step-check-all12.txt`) was at 3,900 of 7,141 files; the final count follows in the next report.

- 2026-11-20 16:55, "coil winding spikes closed, scene work folders", model `claude-sonnet-5-5`, branch
  `t3/resume-views-lane`, tag `ok/views` at `3e5ab20e` (dev-next merged at 15:58; the code of the tag equals `03adae99`
  plus merges). Check (`--all-targets`, release: engine, CLI, render, app, xtask) passes; tests (release: engine, render, CLI,
  app) 1,967 passed, 0 failed, 3 ignored; `cargo xtask comments` 0 forbidden. Wurth board (private copy of
  `wurth-3521.kicad_pcb`, `kelvin pcb render --background opaque`): `D:/kelvin/snaps/3d-model/wurth-3521-kelvin-top-1600.png`.
  Winding: no spikes; the four copper strips are left out (`#8246`, `#8247`, `#8248` by the checks, `#8384`, `#8516` because
  `step/unroll.rs` does not close their parameter polygon). Stock models that change: the full run of this head is still
  running (`D:/kelvin/views/step-check-all12.txt`); the first 768 of 7,141 files give 65 changed and 0.28 percent fewer
  triangles. Cause of the white background: both renderers write a transparent PNG by default; `--background opaque` gives the
  same gradient in both (details in `docs/progress/3d-model.md`). After the tag (not in it): `xtask pcb-scene-compare` and
  `sch-scene-compare` work in a folder per run with the process id in its name (`common_script::scratch`).
- 2026-11-20 03:45, "pcb render progress lines, fourth STEP hang", model `claude-sonnet-5-5`, branch
  `t3/resume-views-lane` (dev-next merged at 03:30). Check (`--all-targets`, release: engine, CLI, render, app, xtask)
  passes; tests (release, same crates) 1,800 passed, 0 failed, 2 ignored; `cargo xtask comments` 0 forbidden;
  `git -C D:/kelvin/ref/kicad status --short --ignored` prints nothing.
  `kelvin pcb render` (default adapter, private copy of `pic_programmer`) prints the 75 lines of `kicad-cli pcb render`:
  `diff` of the two stdout files with `Reload time` and `Rendering time` masked is empty (`D:/kelvin/views/render-test/kc`
  and `kv`). Order and conditions follow `InitSettings` and `createLayers` (`Create zones` only with zones shown,
  `Calculating plated copper` only when plated copper is told apart, `Simplifying N copper layers` only in the OpenGL
  engine). Kelvin prints LF, `kicad-cli` on Windows CRLF. Fourth STEP hang (`L_Wurth_WE-HCFT-3521.step`): boundary curves
  of a coil face run three spans past a rational B-spline surface; the face is now left out. Cause and test in
  `docs/progress/3d-model.md`, "Fourth hang". The adapter finding of item 1 is under "For the orchestrator".
- 2026-11-20 01:58, "gerbview-ui slice 3 (page limits), STEP loader hangs", model `claude-sonnet-5-5`, branch
  `t3/resume-views-lane`, head `fac35cd5` (tag `ok/views`; dev-next `472c7dab` merged). Check (`--all-targets`, release:
  engine, render, app, xtask) passes; tests engine, CLI, xtask, render and app: 1,726 passed, 0 failed, 2 ignored;
  `cargo xtask comments` 0 forbidden. `git -C D:/kelvin/ref/kicad status --short --ignored` prints nothing.
  Gerber page limits: Show Page Limits, Border and Title Block and the page size (Full, A4, A3, A2, A, B, C) as footer
  rows and chips of the layer panel and as commands; Zoom to Page (Kelvin command). The sheet is the default drawing
  sheet from `build_draw_items`, mirrored about the page width under Flip Gerber View. Decisions, KiCad's rule that the
  limits show only with the sheet, and the faults are in `docs/progress/gerbview-ui.md`, "Slice 3". Judged snapshots
  (prefix `v3-ch`, complex_hierarchy set): `default`, `gerber-page-limits`, `-sheet`, `-zoom`, `-both`, `-a4`, `-a3`,
  `-flip`, `-kicad`, `-palette`, `-needs-sheet` in `D:/kelvin/snaps/gerbview-ui/`. Faults corrected: no sheet visible at fit
  zoom (Zoom to Page added); Zoom to Page ran while disabled. Faults left: KiCad's own dark-blue sheet on black has low
  contrast. New tests: 3 in `render/src/gerber/page.rs`.
  STEP loader: the group-box slice of `sch-scene-2` is in (head `1a1f8c6a`, accepted). The full-library `step-check`
  found two more hangs, both with a cause in `truck`, both fixed: a face with a `HYPERBOLA` edge of semi axes near zero
  (`DVI-D_Molex_74320-4004_Horizontal.step`; the face is left out) and a rational B-spline surface whose knot vector is
  not clamped (`LairdTech_28C0236-0JW-10.step`; the surface is cut to its valid domain, the file loads in 0.03 s with
  4,183 triangles). Details and the test fixture are in `docs/progress/3d-model.md`, "Third hang". The full-library
  run after the second fix is still running; its numbers follow in the next report.
- 2026-11-19 17:54, "VRML export of the board in memory; colour check of the 3D appearance snapshot", model
  `claude-sonnet-5-5`, branch `t3/resume-views-lane`. Query `board.export_vrml` (reads the design in memory),
  File > Export > VRML in the board view. Gate `model3d-compare` `-memory` formats: vrml 10 of 10, vrml-inline 10 of 10,
  vrml-models 5 of 5, vrml-models-relative 5 of 5, vrml-nodes-filtered 1 of 1 byte-identical, 0 failed. After the
  refactor of the job the eight CLI formats are still byte-identical (10, 10, 5, 5, 5, 1, 1, 1 boards). Tests (debug,
  engine, CLI, xtask): 0 failed, 1,388 in the engine including the new `pcb_vrml_tests`. App: release build passes.
  `git -C D:/kelvin/ref/kicad status --short --ignored` prints nothing. Judged: `D:/kelvin/snaps/3d-viewer/export-vrml.png`
  (the toast "VRML export: Wrote pic_programmer.wrl next to the board", 6,392,489 bytes written).
  Colour check for `s10-3d-appearance.png` (order of 17:33): the green component bodies and the yellow copper are not a
  defect of the colour path. The gate picture `D:/kelvin/oracle/3d-render-models/pic_programmer/compare-top.png` shows
  the same board with Kelvin above and `kicad-cli pcb render` below: both draw the same bright green bodies (the models
  carry those materials) and the same copper layout. The copper differs in brightness only: Kelvin follows KiCad's
  OpenGL renderer and `kicad-cli` uses the ray tracer, so Kelvin's copper is lighter ((255,255,70) against
  (245,215,35)). The scene uses "Follow plot settings" with stackup colours off, the state of the gate. No change needed.
- 2026-11-19 17:14, "STEP reader evaluation" (orchestrator order of 06:18), model `claude-sonnet-5-5`. 20 of 20 library
  models load with the `truck` crates (Apache-2.0), 0 errors, 0 panics, face counts equal, 0.1 to 1.0 s each; 142 of 143
  in a wider sample (one file, `Stocko_MKS_1668-6-0-1818_1x18_P2.50mm_Vertical.step`, does not finish in 120 s). Gap:
  `truck-stepio` reads no colours (all 143 sampled files carry `COLOUR_RGB`); a colour pass of Kelvin's own is needed.
  Recommendation: use the pure-Rust reader for the viewer and the model data, add a colour pass and a time limit per
  model; keep OpenCASCADE as an option for a byte-equal STEP export only. No dependency was added to the workspace.
  Numbers and the list of models in `docs/progress/3d-model.md`, "STEP reader evaluation". Decision for the
  orchestrator: see below.
- 2026-11-19 17:08, "3d-viewer slice 2, part 3 (presets and the appearance manager)", branch `t3/resume-views-lane`.
  Checks: `cargo check --all-targets` passes for engine, CLI, xtask (debug), render and app (release). Tests: engine,
  CLI and xtask (debug) 1,512 passed, 0 failed, 2 ignored; app (release) 90 passed, 0 failed. Gate
  `render3d-compare-presets`: 18 pictures, 18 within 2 % coverage (at most 0.36 %), largest colour difference 25.6, 0
  failed; `git -C D:/kelvin/ref/kicad status --short --ignored` prints nothing. Ledger: 05 `showLayersManager` done;
  12 "Layer presets and appearance manager" partial; 11 "Appearance controls 3D" partial (open: viewports, the preset
  switcher key). Judged: six snapshots `appearance-*` in `D:/kelvin/snaps/3d-viewer/` (listed in
  `docs/progress/3d-viewer.md`, slice 2 part 3). The first run showed the panel over the navigator: fixed with a canvas
  inset.
- 2026-11-19 16:49, "lane takeover" (rule 18), model `claude-sonnet-5-5`, branch `t3/resume-views-lane`. Merge of
  `t3/views-lane-implementation` (`332099df`): clean (docs only: `lane-views.md`, `12-programs.md`). Uncommitted work of
  the old worktree `t3-6082f006-59bb28833962ce46`, 8 entries, all brought in and committed (`b019c0b1`) after a
  read against `eda_3d_viewer_settings.cpp`, `appearance_controls_3D.cpp`, `board_adapter.cpp` and
  `pcbnew_jobs_handler.cpp` (`JobExportRender`): `eda_3d_viewer_settings.rs` (`LAYER_PRESET_3D`, the layer names and
  the JSON form of `PARAM_LAYER_PRESET_3D`, `FindPreset`), `board_adapter.rs` (`GetDefaultColors`,
  `GetDefaultVisibleLayers`, `GetLayerColors` with presets, `SetLayerColors`, the preset branch of `GetVisibleLayers`,
  the plot-settings text flags), `settings/tests.rs` (the preset test), `cli/pcb_render.rs` and `cli/misc.rs` (the
  user's `3d_viewer.json` and theme, the preset in the job, `legacy colors` without stackup colours),
  `xtask/src/render3d.rs` and `main.rs` (gate `render3d-compare-presets`; `main.rs` applied by hand: `dev` has more
  rows) and `xtask/fixtures/render3d/presets/3d_viewer.json`. Every line matched the C++ except none needed a change.
  Checks: `cargo check --all-targets` passes for engine, CLI, xtask (debug) and render, app (release). Tests: engine,
  CLI and xtask (debug) 1,512 passed, 0 failed, 2 ignored. The gate `render3d-compare-presets` has not run yet.
- 2026-11-19 06:48, "3d-viewer slice 2, part 2 (IDF models)", head `bd7621e5` (code `c320681d`, dev-next `58b74277`
  merged at `73cc48be`). Checks: `cargo check --all-targets` on engine, render, CLI, xtask and app passes (2 engine
  warnings from the Altium importer of dev-next). Tests: engine, CLI and xtask 1,503 passed, 0 failed, 2 ignored; app 84
  passed, 0 failed. Gates: `render3d-compare-models idf` 6 of 6 within 2 % coverage (0.00 % each), largest colour
  difference 42.6; `model3d-compare` byte-identical in its six formats (10, 10, 5, 5, 5, 1 boards). Ledger: 12-programs
  "3D model cache and loaders" stays partial with the IDF loader added. Judged: `compare-top.png` and
  `compare-front.png` in `D:/kelvin/oracle/3d-render-models/idf/`. The colour note (yellow against orange) is answered in
  `docs/progress/3d-viewer.md`: Kelvin follows KiCad's OpenGL renderer, whose formula gives yellow too.
- 2026-11-19, "3d-viewer slice 2", head `3474dcd3` (code `ff244eaf`, dev-next `6b9754c3` merged at `a06caf17`). Checks
  pass (the same 2 Altium warnings). Tests: engine, CLI and xtask 1,501 passed, 0 failed, 2 ignored; app 80 passed, 0
  failed. Gate: `render3d-compare-models` 30 of 30 within 2 % coverage, largest colour difference 132.9, 0 failed.
  Ledger: 15 rows done, 6 partial. Judged: 14 snapshots in `D:/kelvin/snaps/3d-viewer/` (listed in
  `docs/progress/3d-viewer.md`, slice 2).
- 2026-11-19, "3d-model slice 2", code `bbf84d2a` (dev-next `bf7520a5` merged): engine, CLI and xtask 1,426 passed, 0
  failed, 2 ignored; app 36 passed, 0 failed; `hyperlynx-check` 304 boards, 0 failed; `idf-check` 304 boards in mm and
  thou, 0 failed; `render3d-compare` 60 pictures unchanged.
- 2026-11-19, "merged dev-next" (dev-next `72dbd027` at `43bf1729`): engine, CLI and xtask 1,404 passed, 0 failed, 2
  ignored; app 36 passed, 0 failed.
- 2026-11-19, "calculator-ui slice 2", code `d85c2b48` (dev-next `8ec3e9ef` merged): app 36 passed, 0 failed (25 of them
  calculator::*); engine, CLI and xtask 1,331 passed, 0 failed, 2 ignored at `c10cc550`; 48 snapshots judged.
- Older: "drawing-sheet-editor slice 2", head `da46c486`; "gerbview-ui slice 2", head `20b9aec7`; "sch-scene-2 slice 2",
  head `2c986b90`; "merged dev-next", head `943305f0`; "3d-viewer slice 1", head `0f5d9bfb`; "3d-model slice 3", head
  `17ac44e7`.

## Rows that cannot close (2026-11-21 11:50)

Each remainder below is a row of its own in `docs/parity/*.md` since the remainder slice. The reason and the check that would close it:

- Painter A, group tab text size at another zoom (`13-core.md`): `kicad-cli sch export svg` has no zoom, so no oracle shows it. Check: by eye against the KiCad GUI at two zooms.
- Painter B and C (group box per sheet instance, hop-over order) and E (`<Unknown reference: ...>`): no corpus file has the case. Check: a hand-built fixture schematic in `xtask/fixtures`, compared with `sch-scene-compare`.
- Painter D (`${REF:FIELD:VARIANT}`): no corpus schematic has a design variant. Check: a fixture with a variant; the oracle takes `--variant`.
- 3D IGES loader (`12-programs.md`): the corpus holds no .igs or .iges file and no tool here writes one. Check: a fixture board with a hand-built IGES file, compared with the `kicad-cli pcb render` picture.
- 3D IDF board path (.emn, .brd): the corpus holds no such file. The format is text, so a fixture can be written by hand. Check: `render3d-compare-models` on that fixture.
- Symbol Properties items 1 to 3 and 5, Symbol Fields Table item 1: these need commands of lane schematic (field attributes, add, delete and move of fields of one symbol, the alternate pin, a variant argument on `symbol.set_fields`). They are in `## For the orchestrator`.
- Edit Text and Graphic Properties items 1 to 3 (swatches, three-state boxes, unit binders): these need the form system of lane shell.

## For the orchestrator

2026-11-21 12:45: order of 12:20 done. Rule 15 on `C:/kelvin-build/target-views` with no cargo process of mine running: 4 engine variants to 2 (deleted the two oldest incremental folders and their files in `debug/deps`). Size before 12,791 MB, after 10,113 MB (`du` of the folder; I read 13 GB at 12:25, not 23 GB). Drive C shows 35.0 GB free. `dev` `4689c56f` merged: one conflict in `shell/mod.rs` (the `footprint_editor_settings` import, kept) and a duplicate `pcbnew` field of `Ui` after the merge (my copy removed; `dev`'s kept). Loop on the merged head: `cargo te` 2,024 passed; `cargo ti` passed; `cargo to ""` passed (kelvin-app 392); `cargo xtask comments` 0 forbidden; reference folder clean; `cargo xtask parity 2026-11-21` ran (I restored `docs/parity.md`). The need for a `variant` argument on `symbol.set_fields` (my 11:50 note) is void: the Fields Table writes variant cells with `variant.set_field` and `variant.set_attribute`.

2026-11-21 11:50: needs for lane schematic (engine commands that remainders of my rows wait for). (1) `field.set` takes `text`, `at` and `visible`: a command for the text attributes of a field (show name, justify, italic, bold, size, orientation, font, colour, allow autoplace, private). (2) Add, delete and move of fields of one symbol. (3) The alternate pin choice of a symbol pin (`SCH_PIN::SetAlt`) with the unit sync. (4) `symbol.set_fields` with a `variant` argument, or one commit of `variant.set_field` and `variant.set_attribute` for each member of a Fields Table row. (5) Edit Symbol: the schematic copy of a library symbol opened in the symbol editor, with the save back. Rows: `Symbol Properties` and `Symbol Fields Table` (11-dialogs.md). Need for lane shell: colour swatches, three-state check boxes and unit binders in the form system, for `Edit Text and Graphic Properties`.
2026-11-21 13:00: need for lane dialogs-pcb (rule 24). The 3D Models page of Footprint Properties had no host: `dialogs/pcb/board_footprint_properties.rs` is a table of single-value controls. I built the page as my own panel (`viewer3d/models_panel.rs`, my scope, row `Model viewer inside the footprint properties dialog`) and added one button `3D Models` to the `BUTTONS` table of that file (the smallest edit; it closes the form as `Edit Library Footprint` does, so unsaved form values are lost). Lane dialogs-pcb may move the panel into its form later. Decision for you (earlier note): the VRML export asks to overwrite only outside the board folder.

2026-11-21 11:00: `cargo xtask sch-scene-compare` needs the example `sch_snap`, which none of the four loop commands builds (`cargo to` does not link examples; a `release` folder is forbidden). I ran `cargo build -p kelvin-render --example sch_snap` in my own build directory (debug profile, 4 min, one more compile of the shared dependencies) and then the gate: 48 passed, 0 failed. Lane output asked the same for `pcb_snap` (docs/progress/lane-output.md, 2026-11-20 19:25). Please name the build that the lanes use for these gates, or add the example to a loop command. Until then the lanes run exactly this one extra command.

2026-11-21 07:00: rules 16 and 24 acknowledged. (1) The apps and snapshots of this lane run on `C:/kelvin-build/tmp-views/pic` since 06:10. (2) Fixtures: in my paths none opens a project below `D:/kelvin/ref`. Outside my paths, `cargo test -p kelvin-app` still has tests that open or read files below `D:/kelvin/ref` (`shell/checks/edit_tests.rs`, `run_tests.rs`, `inspect_tests.rs`, `shell/inspector/gate.rs`, `shell/simulator_tests.rs`, `shell/attach.rs`, `shell/dialog_tests.rs` lines 707 to 745, 1586 and 1696, `shell/tools/meander.rs`, `shell/tools/route.rs`, `setup/tests.rs`); the owner lane must move them to copies. I did not touch them. (3) Rule 24: the export form `shell/export_3d.rs` stays mine; the other lane adds its fields there.

2026-11-21 04:20: question about `D:/kelvin/ref/kicad` at about 03:52. My lane ran `kelvin-app D:/kelvin/ref/kicad/demos/pic_programmer/pic_programmer.kicad_pro --scene ... --snap ...` and `cargo test -p kelvin-app` (fixtures open `pic_programmer` from the corpus) around that time; I cannot tell which of them left a file. From now my snapshot commands use a copy in `C:/kelvin-build/tmp-views/pic`. The fixtures of the app tests still read the corpus path; the export tests write only below the temporary folder. Reference folder is clean at 04:08.

2026-11-21 06:10: remainders I cannot close in this lane. (1) IGES loader and the .emn path of the IDF plugin: the corpus (KiCad demos, qa data, the 3D model library) holds no .igs, .iges, .emn or .idf file, so no oracle and no test input exist; both stay in the ledger note with their checks. (2) The `te` failure `vcs::tests_savers::the_size_limit_keeps_the_newest_commits_and_the_tagged_ones` is a load-dependent failure of the folder removal retry (it passes alone): it belongs to the lane that owns `fs_retry`. (3) Hold on rule 21 is not needed: every gate of my scope passed.

2026-11-20 20:40: ray tracer sub-slice 3 is written and committed (`502da31a`, and the `pcb render` wiring), but never compiled: your order of 20:22 forbids builds. Drive C shows 27 GB free at 20:27. I wait for your all-clear. First build steps after it: `cargo to raytracing` (fix compile errors), `cargo build --bin kelvin-app` is not needed for the CLI path, `cargo xtask render3d-compare-models` with a tolerance, then the full set and the tag. `pcb render` now calls the ray tracer; if it does not pass the gate I will keep the OpenGL path as the fallback in the same commit.

2026-11-20 20:25: order of 20:22 done. No cargo process of mine ran (the one running was `cargo xtask cli-jobs-compare` of another lane). I deleted `debug/incremental/kelvin_engine-349nqaitjdd0m` and `debug/deps/libkelvin_engine-cba3ae2b7d7b764a.*` (both written 19:32). Probable cause: one `cargo test -p kelvin-render` run before the compaction of my session; I cannot confirm the command, because the shell history is gone. Since then I run only `cargo to <filter>`. The build directory is 6.65 GB; drive C shows 25.1 GB free. I start no build until you give the all-clear; I write code and docs meanwhile.

2026-11-20 22:10: steps of the order of 19:40 done. (1) `dev` `de37a5b1` merged; the five files are the side of `dev`; my disk test of the STEP catalog moved to `substitution.rs`. (2) `cargo xtask render3d-compare-models` with the port of lane output: 54 pictures (9 boards), 54 within 2 % coverage, largest colour difference 132.9, 0 failed; the numbers equal the run with my port, no difference. (3) `scan_directories` now also reads `system.extra_3d_search_dirs` of the common settings (the user's `kicad_common.json`), after the resolver paths and `<project>/3dshapes` as in `gatherScanDirs`. (4) and (5) noted: `git log dev` before a port, `cargo to <filter>` for render tests. One `cargo to` run failed once with LNK1104 on `mcp-*.exe` (no process of mine held it); the rerun passed.

2026-11-20 21:30: duplicate work. Lane output committed the wrl-to-step substitution (`a0fefe0a`) while my slice did the same; your merge into `dev-next` kept theirs. Nothing is lost; the ledger row and my 20:15 report name the kept version. Ray tracer port (slice 3) started: nine commits of pure maths and shapes under `crates/render/src/model3d/raytracing/`, 31 render tests; `BVH_PBRT`, the 3D container, the scene builder and the render loop are next.

2026-11-20 20:40: scratch and KiCad settings rules in force. `dev` `d833bd62` merged (`65aaafdd`); `C:/kelvin-build/tmp-views` is the temporary directory of every command from now and was emptied; rule 15 applied; build directory 7.4 GB (budget 8 GB), drive C 24.7 GB free. The substitution slice (tag `ok/views` `e63008e0`) ran before the rule change, so its tests wrote under `D:/kelvin/tmp`.

2026-11-20 03:40: signature change for lane output (message of 03:02 read; no export format is started here). `BoardAdapter::init_settings(&mut self, footprint_bbox, status: &mut Reporter)` now returns `Result<(), ViewerError>` (it returned `Result<Option<String>, _>`); the outline warning is a `Severity::Warning` message in `status`. `BoardAdapter::create_layers(&mut self, footprint_bbox, status: &mut Reporter)` gains the same parameter. The model loaders are unchanged: `load_step(&Path) -> Result<Scene, StepError>`, `ModelCache`, the VRML loader. A face with a boundary off its surface or a degenerate edge is now left out of a STEP model instead of hanging (`docs/progress/3d-model.md`, "Third hang" and "Fourth hang").

2026-11-20 03:40: `kelvin pcb render` and `Device(OutOfMemory)` (order of 00:15, item 1). Not reproduced. On this machine `wgpu` lists three adapters: Intel UHD 770 (the `LowPower` default), NVIDIA RTX 4070 Ti, Microsoft Basic Render Driver. With the default, `kelvin pcb render` on a private copy of `pic_programmer` now finishes with exit code 0 (reload 1.84 s, rendering 1.67 s); I did not see the failure of 2026-11-19 again. My hypothesis, not measured: the iGPU takes its memory from system RAM, so `request_device` on it can fail with `OutOfMemory` while other lanes hold the commit memory. Change (`crates/render/src/headless.rs`, `482a8192`): `headless_device()` tries the preferred adapter (`WGPU_ADAPTER_NAME`, `WGPU_POWER_PREF`, else `LowPower`) and then the `HighPerformance` adapter, prints one line to stderr per failure, and panics with the last failure when both fail. The fallback has a reason (a different adapter with its own memory) and it is visible; it is not a retry of the same request. No environment variable is needed.

2026-11-20 03:40: disk (rule of 01:13): pruned 0.095 GB of old `.exe`/`.pdb` in `C:/kelvin-build/target-views/release/deps`; the build directory holds 7.0 GB; drive C had 52 GB free at the last read.

2026-11-19 21:50: colour check of the 3D view against `kicad-cli pcb render` (open question of 17:54). The bright green bodies come from the models' own materials and `kicad-cli` draws them the same way (`D:/kelvin/oracle/3d-render-models/pic_programmer/compare-top.png`); the copper differs in brightness only, (255,255,70) in Kelvin against (245,215,35) in `kicad-cli`, because Kelvin follows the OpenGL renderer and `kicad-cli` the ray tracer.
No change needed; the scene is the gate's state ("Follow plot settings", stackup colours off).

2026-11-19 21:50: STEP hang, one more case. `DVI-D_Molex_74320-4004_Horizontal.step` stalls for over 60 s in `to_compressed_shell` of one shell (the meshing of all faces printed before it takes 0.000 s each). Cause is being found; no limit is added until it is known.

2026-11-19 17:14: STEP reader. Evidence is in `docs/progress/3d-model.md`. I propose the `truck` crates (`truck-stepio`, `truck-meshalgo`; Apache-2.0; 135 packages with their dependencies, two of them old: `nom` 3.2.1, `quick-xml` 0.22.0) plus a colour pass of our own, and no OpenCASCADE binding for now. I add no dependency to the workspace until you answer; the next slices of this lane do not need it (VRML export of the board in memory; scopes 3 to 5).

Answered at 07:14: the IDF palette counter per model cache is accepted (the difference from KiCad's GUI is in the note
of the 12-programs row "3D model cache and loaders"); the palette form for queries is on lane shell's list; the two
Altium warnings are known. No open item.

2026-11-20 18:35: first three loops of the debug profile (rule 6), first build included. `cargo te` 291 s (about 145 s of build, 147 s of tests); `cargo ti` 164 s; `cargo to` 120 s after the xtask fix of the merge (44 s to the first failure). Drive C had 49 GB free; the build directory held 3.0 GB after the release folder was deleted.

2026-11-20 19:35: disk. Drive C has 20.3 GB free (floor 20, build floor 21); the build directory holds 6.5 GB after rule 15. Other lanes use the space. I start no build until drive C shows 21 GB free. Next slice when it does: the Dwgs.User colour against the ray tracer, then the rows `gerbview-ui` M and S that need no file dialog.
