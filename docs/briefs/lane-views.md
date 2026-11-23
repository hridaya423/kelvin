# Lane `views`: 3D model data and viewer, schematic canvas items, Gerber viewer, drawing-sheet editor, calculator

Read `lanes.md` first; for the UI scopes read `ui.md`, section "Rules for these streams", and `docs/progress/app-wire.md`, section "Directory map for UI streams". Build directory: `C:/kelvin-build/target-views` (release profile for everything that builds `kelvin-app` or `kelvin-render`; debug for engine tests). Lane index: `docs/progress/lane-views.md`.

Design bar: `docs/design-bar.md` applies to every scope of this lane (rule 13 of `lanes.md`).

## Step 0: merge order

| Scope | Branch | Head on 2026-11-18 |
| --- | --- | --- |
| sch-scene-2 | `t3/sch-scene-2` | `c2b09f6` (WIP commit last, progress file only) |
| gerbview-ui | `t3/gerbview-ui` | `e0519cc` |
| drawing-sheet-editor | `t3/drawing-sheet-editor` | `5d18b92` (WIP commit last, 5 files) |
| calculator-ui | `t3/calculator-ui` | `fb25f00` |

3d-model slice 1 is on `dev-next` already (`docs/progress/3d-model.md`); its branch `t3/board-3d-model-vrml` and the branch of 3d-viewer `t3/3d-viewer-rendering` hold nothing more.

## Scopes, in order

Since 2026-11-20 03:00 the 3D model export formats of scope 3d-model (`pcb export step`, `stpz`, `brep`, `xao`, `glb`, `stl`, `ply`, `u3d`, `3dpdf`, the rest of `vrml`) belong to lane `output`. This lane keeps the viewer, `pcb render`, and the model loaders; their public functions stay stable for lane `output`.

1. **3d-model**. Brief `wave5.md`, section `3d-model`. Slice 1 is merged (`model3d-compare vrml`: 10 of 10 boards byte-identical). Order: finish the `--models-dir` gate (9 boards); slice 3 before slice 2: model path resolution and the VRML and X3D loaders, placed in the VRML output (the viewer needs them); then slice 2, IDF and HyperLynx, ported line by line and gated with KiCad's QA data, a read-back through the ported IDF parser, and the format's rules, with a note that no KiCad 10 output exists to compare with; then slice 4, STEP, GLB, STL and the others. Remove each export refusal (text boxes, tables, dimensions, barcodes) as its geometry arrives on `dev-next`.
2. **3d-viewer**. Brief `ui.md`, section `3d-viewer`. Port the viewer's own geometry (`3d-viewer/3d_canvas/board_adapter.cpp`, `create_layer_items.cpp`, `create_3Dgraphic_brd_items.cpp`) under `crates/engine/src/pcb/model3d/viewer/`, so that `kelvin pcb render` shows what `kicad-cli pcb render` shows; use the exporter's meshes only for the first picture. The KiCad install has no 3D model folders after `Transformer_THT`: choose gate boards whose models exist, or boards without models, and record which. Slice 1: layer solids with KiCad's materials and visibility, the track ball camera, `kelvin pcb render` with every option of `kicad-cli pcb render`.
3. **sch-scene-2**. Brief `wave6.md`, section `sch-scene-2`. The hop-over geometry comes from plot-2 (lane `output`) through `dev-next`; do not port it twice.
4. **gerbview-ui**. Brief `ui.md`, section `gerbview-ui`.
5. **drawing-sheet-editor**. Brief `ui.md`, section `drawing-sheet-editor`. Its commands passed their tests before the stop; the WIP commit holds the editor view.
6. **calculator-ui**. Brief `ui.md`, section `calculator-ui`.

## Scope move of 2026-11-21 08:30

The orchestrator moved the scopes `dialogs-sch` and `ui-layers` from lane `shell` to this lane. They are your scopes 7 and 8. Brief `ui.md`, sections `dialogs-sch` and `ui-layers`; progress files `docs/progress/dialogs-sch.md` and `docs/progress/ui-layers.md` (read them first; keep them current). Their open rows are the rows of those streams in `docs/parity` that are not done and that the lane table does not give to lane output (Bill of Materials, Export Netlist and Plot Schematic are with lane output and lane schematic). The heavy ones: Symbol Properties, Symbol Fields Table, Edit Text and Graphic Properties of the schematic. Start after you merged the `dev` that holds the last tag of lane shell for these scopes; run the `git grep` of rule 24 before each row, and build on the code that is in `dev`. The shell parts that the scopes use (form system, palette, inspector) stay with lane shell: write a need in your report.

## Scope move of 2026-11-23 03:55

The stream `views-extra` is yours (11 open rows, weight 15): ten footprint editor rows (the Embedded Files page of Footprint Properties, the footprint viewer, the 3D model page, Automatic zoom, Display next and previous footprint, Export > View as PNG, Footprint Generators, the field defaults page, the Pad Table; from lane board) and Search (the PCB remainders; from lane plugins). The dialog row Update Schematic from PCB goes to lane schematic.

## Scope move of 2026-11-23 05:55

More rows in the stream `views-extra` (7 open rows): the four panels of the DRC rule editor (bitmap overlay, condition group, condition row, object selector), Setup rules: syntax colouring and line numbers, Mouse settings: the right button drag action, Common settings: effect on the open session (all from lane checks).

## Scope move of 2026-11-23 07:30

Toolbar customization (`panel_toolbar_customization`) is yours, in the stream `views-extra` (from lane output): the toolbars become a model that the user edits, in each editor.

## Scope move of 2026-11-23 08:02

To lane shell (`app-tools`): Mouse settings: the right button drag action, and Setup rules: syntax colouring and line numbers. Both need the Rune change that lane shell makes.

## Scope move of 2026-11-23 16:58

Work order of the relay, 2026-11-23 16:50 and 16:54 (the user: "ok hmu as soon as its 100"; "i want to make sure 100% means like fully 100% is done"). 100 % means: every row is `done`; no row has an `unverified: ` note (its full gate ran on the whole corpus and passed, or its interactive test ran); the row list is complete against KiCad's own lists. Order of work in a lane: feature rows, then the set-aside rows (speed rows, database drivers, the 5 zone fills as an exact port, the Board painter layer), then the `unverified: ` list. The one exception: a Space mouse row closes with `unverified: no 3Dconnexion device`. No route round the session boundary (rule 31). Yours (stream `views-extra`, from lanes shell and output): the three Space mouse rows. Port KiCad's navlib code once; load the 3Dconnexion library at run time when it is present; test with a stand-in library that makes the driver's calls. Then the list check of the dialog classes and the preference pages.

## Scope move of 2026-11-23 18:33

The user raised the cap of child agents from eight to ten on 2026-11-23 (the user's words: "can you make sure it is working as much as possible bro. like you can raise it to about 2 more lanes. so 10 lanes. i want it done ASAP"). At most ten child agents run at one time; never an eleventh. Lane `dialogs` (new, 17 rows, stream `dialogs-extra`), lane schematic (5) and lane interchange (5) take the 27 rows of your list check: every row of `views-extra` whose title holds `list check 2026-11-23`. You keep the Space mouse rows, the 3D viewer and your `unverified: ` list. Build none of those dialogs.
