# drawing-sheet-editor

Branch `t3/drawing-sheet-editor`. Owned: `crates/app/src/drawing_sheet_editor/`, `crates/engine/src/core/drawing_sheet/`, the scene builder `crates/render/src/sch/ds_editor.rs`.
Sources: `pagelayout_editor/`, `common/drawing_sheet/`.

## Done

Engine (slice 1, commands and queries, all with undo):

- The drawing sheet is the third document of a design (`DocId::DrawingSheet`). `Engine::open` opens a `.kicad_wks` file. Undo swaps the whole state (`Picker::DrawingSheet`), as KiCad's page layout editor does.
- Commands: `ds_item.add` (line, rectangle, text, polygon via the model, bitmap from a PNG file), `ds_item.delete`, `ds_item.move` (keeps each corner anchor), `ds_item.set` (every property of the panel), `ds_item.set_point`, `ds_settings.set`, `ds_settings.reset`, `ds_preview.set`.
- Queries: `ds_items` (the design tree rows), `ds_item` (the panel rows), `ds_settings`, `ds_preview`.
- Property tables, ranges, and messages follow `properties_frame.cpp` and `UNIT_BINDER::Validate`.
- A no-change edit records nothing.

Render: `build_drawing_sheet_scene` draws the page limits and each draw item and maps every primitive back to its data item and repeat index.

App (slice 1): `kelvin-app file.kicad_wks` shows the page, selection by click, shift click and marquee, the design tree (virtual rows), the properties panel with the Item, Options and Page tabs, undo, redo, save, delete, select all, zoom to fit and to selection.

## Remains

- Slice 2: place tools (line, rectangle, text, image), move and resize on the canvas, preview modes (edit mode with tokens unexpanded), append a sheet file, colours. The canvas tools wait for app-tools slice 1 on `dev-next`.
- Gate 4 snapshots and the `scripts/bench.json` frame times.
- A corpus gate over the 36 template sheets in the KiCad install (the unit test covers the 4 corpus files).

## Parity rows (docs/parity/14-unassigned.md, nearest stream `drawing-sheet-editor`)

- Drawing sheet file `.kicad_wks` (parser, model, writer): the parser and writer belong to `drawing-sheet-items`. This stream opens and re-saves the corpus files through the engine: see the gate.
- Drawing sheet items: done by the model; the editor reaches every kind through `ds_item.*`.

## Decisions

- Items have no UUID; commands address them by index in the file.
- Lengths are millimetres as `f64`, rounded to whole micrometres (`toMM(GetIntValue)`).
- The page and the title block of the preview live in the document state, so they undo, and the file does not hold them.
- A repeat count outside 1..100 is an error. KiCad clamps it silently.
- A bitmap comes from a PNG file only.
- Multi-line text shows as one field with a literal `\n`.

## Kept KiCad behaviour

- The panel quantizes every length to whole micrometres.

## Gate numbers

To fill in.
