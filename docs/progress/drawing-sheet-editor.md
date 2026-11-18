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

## Views lane base (2026-11-18)

Merged into lane `views`. The branch ended with a WIP commit that held the edit mode (tokens shown unexpanded, scene
`ds-keywords`) and the append view (Options tab, scene `ds-append`). Both build on the lane head; the lane kept them.
The two scenes were judged on the lane head (`D:/kelvin/snaps/drawing-sheet-editor/base-ds-keywords.png`,
`base-ds-append.png`).

## Remains

- Slice 2: place tools (line, rectangle, text, image), move and resize on the canvas, preview modes (edit mode with tokens unexpanded), append a sheet file, colours. The canvas tools wait for app-tools slice 1 on `dev-next`.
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

Gate 1 (corpus, engine tests `core::drawing_sheet`, release, 10 tests pass):

- `every_corpus_sheet_opens_and_a_no_change_edit_writes_what_the_writer_writes`: the 4 corpus `.kicad_wks` files open, take a no-change edit (it records no history), and the saved text equals the writer of the reader (`DrawingSheet::parse(text).write()`).
- `every_scripted_change_of_every_sheet_writes_a_stable_file_and_undo_gives_back_the_bytes`: 41 sheets (4 corpus, 36 templates of the KiCad install, the built-in default sheet), 11 scripted changes each (add line, rectangle and text; move; set comment and page option; set_point; settings set and reset; delete). After each change the text re-parses and re-writes to the same bytes, and undo gives back the bytes from before.
- Limit: KiCad has no command that writes a drawing sheet, so there is no `kicad-cli` oracle for the written file. The writer was compared with KiCad by the drawing-sheet-items stream.

Gate 4: see the snapshot list.

## Snapshots (D:/kelvin/snaps/drawing-sheet-editor/)

Scenes `ds-*` of `kelvin-app file.kicad_wks --snap`, made with `D:/kelvin/drawing-sheet-editor/snap.sh`:

- `logo-default-1x.png`: the sheet with a title block and a bitmap-like logo, nothing selected.
- `logo-ds-item-1x.png`, `logo-ds-polygon-1x.png`, `logo-ds-polygon-2x.png`, `logo-ds-rect-1x.png`: one item selected (text, imported shape, rectangle).
- `logo-ds-all-1x.png`: 31 items selected (mixed kinds).
- `logo-ds-error-1x.png`: a refused edit with KiCad message.
- `logo-ds-choice-1x.png`: a choice list open.
- `logo-ds-options-1x.png`, `logo-ds-page-1x.png`: the Options and Page tabs.
- `logo-ds-empty-1x.png`: all items deleted.
- `logo-ds-light-1x.png`: the KiCad palette.
- `narrow-ds-item-1x.png`: 960 x 640 window.
- `custom-default-1x.png`, `custom-ds-item-1x.png`: a second sheet with text items.
- Strips (`--script`, `D:/kelvin/drawing-sheet-editor/scripts/ds_*.json`): `strip-edit.png` (select in the tree, edit a field, undo), `strip-canvas.png` (click, marquee, delete, undo), `strip-tabs.png` (tabs, choice list, page size).

## Frame times

`strip-tabs` (150 frames, 1440 x 900, release, loaded machine): frame cpu p50 3.9 ms, p95 138 ms, max 1652 ms (first frame and the scene rebuild after a page size change; canvas encode of a new scene up to 326 ms). `scripts/bench.json` on jetson-agx-thor-baseboard (board view, 1,100 frames at 120 fps, `--scale 0.5`, release, merged head, machine loaded by other streams: the board scene took 28 s): frame cpu p50 40.4 ms, p95 142.2 ms, max 90 s (the first frames, while the board loads); scene gpu p50 52.6 ms. The editor does not draw this view, so the numbers measure the shell, not the editor. The editor strips on the merged head: `strip-canvas` frame cpu p50 1.3 ms, p95 182 ms; `strip-tabs` p50 3.3 ms, p95 30 ms (first frame 634 ms).

## Tests (merged head, `cargo test --release -j 4 --no-fail-fast -p kelvin-app -p kelvin-engine -p kelvin-cli`)

0 failed. kelvin-app 6, kelvin-cli 14 + 1 + 1 + 12 + 6 (lib, bin, mcp, and two more binaries), kelvin-engine 948 (library).

## Public API (engine)

Commands `ds_item.add|delete|move|set|set_point`, `ds_settings.set|reset`, `ds_preview.set`; queries `ds_items`, `ds_item`, `ds_settings`, `ds_preview`; `Engine::open` takes a `.kicad_wks` file; `Design::drawing_sheet()`; `DocId::DrawingSheet`; `DsState` (sheet, page, title block). App: `kelvin-app file.kicad_wks`; actions `plEditor.EditorControl.ShowInspector` and `PreviewSettings` in the keymap; scenes `ds-*`.

## Known limits of slice 1

- The editor is a child module of `shell` (`#[path]` in `shell/mod.rs`) so that it reaches the shell's private items without new `pub` exports.
- A window narrower than 1,200 points starts with the design tree collapsed.
- The empty sheet shows the page outline and no hint; the place tools of slice 2 bring the hint.
- Preview of the title block shows the expanded tokens only; the edit mode is slice 2.
