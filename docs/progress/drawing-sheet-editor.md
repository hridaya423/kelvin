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

## Slice 2 (lane views, 2026-11-19)

The canvas tools wait no longer for `app-tools`: that scope (lane `shell`) is not on `dev-next`, and the page layout
editor's tools are its own (`pagelayout_editor/tools/`). They are ported in `drawing_sheet_editor/tools.rs`. A shared
tool framework from `app-tools` can replace the event plumbing later; the tool logic stays.

- Draw Lines and Draw Rectangles (`PL_DRAWING_TOOLS::DrawShape`): a click starts the shape and a second click ends it;
  one drag does both. The tool stays on for the next shape; the new item is selected. Esc drops a half-drawn shape,
  then stops the tool; Undo drops a half-drawn shape.
- Draw Text and Place Bitmaps (`PlaceItem`): the item follows the pointer and a click places it; the next one follows
  at once. Place Bitmaps takes its PNG file from a field under the tool strip (KiCad opens a file dialog on the first
  click); a file that is not a PNG shows the engine's message there.
- Move (`PL_EDIT_TOOL::Main`, key M): the selection, or the item under the pointer, follows the pointer by grid steps
  from where the move started, until a click. A drag that starts on a selected item (within 20 points of its box,
  `selectionContains`) moves the selection. Esc and Undo put the items back.
- Point editor (`PL_POINT_EDITOR`): a single selected line shows its two ends, a rectangle its four corners. A drag
  moves the point; a rectangle corner takes its two neighbours along and keeps 1 mil (`pinEditedCorner`).
- Grid snap (`GetCursorPosition`): the page layout editor's grid list, 0.50 mm by default (`last_size_idx` 4), N and
  Shift+N step it, the status bar shows it, and Ctrl frees the pointer to the micrometre (`DisableGridSnapping`). A
  cross marks the grid point that the next click takes.
- Each preview is the real result: the previews run the commands' own geometry (`move_to_iu`, `move_end_point_to`,
  `move_start_point_to`, the micrometre rounding) and `build_draw_items`, and the scene draws them with the painter of
  the page. Each finished step is one engine command (`ds_item.add`, `ds_item.move`, `ds_item.set_point`), so it undoes
  in one step.
- Tool strip above the page: Select and the four tools with KiCad's names, the hint of the running tool, and the
  bitmap file field. The canvas cursor shows the tool: arrow, crosshair for the drawing tools, move, grab over an edit
  point and grabbing while it moves.
- Colours (`PANEL_PL_EDITOR_COLOR_SETTINGS`): a list in the Page tab picks the colour theme (Kelvin, KiCad, KiCad
  Classic); Alt+P cycles it.

Snapshots judged on the slice head (`D:/kelvin/snaps/drawing-sheet-editor/v2-*-1x.png`, script
`D:/kelvin/views/ds2-snaps.sh`, gestures in `D:/kelvin/views/ds2/scripts/*.json` on `logo.kicad_wks`):

| Snapshot | Shows |
| --- | --- |
| `v2-default` | the tool strip with Select on, the grid in the status bar |
| `v2-line`, `v2-line_done`, `v2-line_esc` | the line between two clicks with the snap cross; the placed line selected with its two edit points; Esc dropped the half-drawn line and the tool stays on |
| `v2-rect` | a rectangle drawn with one drag, selected, the tool still on |
| `v2-rect_hover`, `v2-rect_corner_mid`, `v2-rect_corner` | the corner under the pointer grows; the corner drag with its preview; the resized rectangle and its new end in the Item tab |
| `v2-text`, `v2-text_done` | the text that follows the pointer; the placed text selected and the next one following |
| `v2-image`, `v2-image_bad`, `v2-image_pending`, `v2-image_done` | Place Bitmaps asks for a file; a text file refused with the engine's message; the bitmap that follows the pointer; the placed bitmap |
| `v2-move_key`, `v2-move_key_done` | M: the logo follows the pointer and its old place is empty; put down by a click |
| `v2-move_drag`, `v2-move_undo` | a drag on the selected logo moves it by grid steps; Ctrl+Z puts it back |
| `v2-grid` | N steps the grid to 0.25 mm |
| `v2-image_focus` | the file field has the caret when Place Bitmaps starts with an empty path |
| `v2-colours_kicad` | the KiCad theme picked in the Colours list of the Page tab: the page on KiCad's light paper |
| `v2-narrow-image_bad` | at 960 by 640 the file field stays between the collapsed design tree and the properties panel |
| `v2-line-2x`, `v2-rect_corner-2x` | the line tool and the point editor at scale 2: sharp handles and text |

## Remains

- Cut, Copy and Paste (`PL_EDIT_TOOL::Cut`, `Copy`, `Paste`): the keymap has no common clipboard actions yet. The rows
  of `common.Interactive.cut`, `copy` and `paste` belong to `pcb-edit` and `sch-edit` (lanes `board` and
  `schematic`). When the actions exist, the editor needs `ds_items` as sheet text (`DS_DATA_MODEL::SaveInString` of
  the selection) and a paste through `ds_sheet.append` from text, then a move with the pasted items.
- Interactive delete (`common.Interactive.deleteTool`): a common action without a row in the keymap.
- File > New and the launch from the project (`kicad.Control.editDrawingSheet`, Ctrl+Y): the editor opens a file
  from the command line; a new unnamed sheet needs a save-as path, and the launcher belongs to the project view.
- Colour themes from the user's colour files: Kelvin reads none; the Colours list offers the three built-in themes.
- During a point drag the Item tab shows the old values until the drag ends (KiCad updates the panel as the point
  moves).
- Cursor keys do not move the pointer by a grid step during a tool (KiCad warps the cursor); the inspector's position
  rows move an item by keyboard.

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
- The tools are a port in the editor, not a shared framework: `app-tools` (lane `shell`) is not on `dev-next`, and the
  page layout editor's tools are its own source files.
- A drag with a drawing tool draws the whole shape; KiCad takes only clicks. Clicks work as in KiCad.
- A drag that starts outside the selection draws a selection box, as in slice 1; KiCad clears the selection there.
- Place Bitmaps reads its file from a field under the tool strip, not from a file dialog on the first click: the
  design bar puts inline before modal, and the file stays for the next placement.
- A placed text or bitmap is followed at once by the next one, as KiCad's text tool does; KiCad's bitmap tool asks for
  a new file on the next click.
- The point drag is one history step named "Move drawing sheet item point", though it sets the start and the end.
- The editor draws the calculator that Calculator Tools (`common.Control.showCalculatorTools`) opens: the command runs
  in every view of Kelvin. KiCad's page layout editor does not offer it.

## Kept KiCad behaviour

- The panel quantizes every length to whole micrometres.
- The pointer snaps to the page layout editor's grid list from the paper's upper left corner; Ctrl frees it.
- New items keep KiCad's default corner (lower right), so a snapped point shows from that corner as KiCad shows it:
  A4 is 11,693 by 8,268 mils, so the right margin edge lies at 287.0022 mm.
- A rectangle keeps at least 1 mil per side while a corner moves (`pinEditedCorner`).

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
- The empty sheet shows the page outline; the tool strip above it names the place tools.
