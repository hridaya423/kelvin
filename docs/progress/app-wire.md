# Stream: app-wire

Branch `t3/kelvin-app-wire`. Build directory `D:/kelvin/target-shell`. Every cargo command runs alone with `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`.

Brief: `docs/briefs/app-wire.md`. The board scene builder (`pcb-scene`) is not on `dev` yet, so the work runs in this order: open, schematic view, panels on engine data, palette and keys, then the board canvas after the orchestrator reports the pcb-scene merge.

## Plan and state

| Step | State |
| --- | --- |
| 1. Open off the UI thread, shell at once, canvas fades in | written, not built yet |
| 2. Canvas in the shell; delete the mock and the placeholders | written: `shell/board.rs`, `shell/sheet.rs`, `shell/mock.rs`, `shell/placeholder/` deleted |
| 3. Layers panel on the board layer table and `.kicad_prl` | panel reads the `layers` query; scene part waits for pcb-scene |
| 4. Palette and keys from `COMMANDS` and `engine::action` | written (`shell/keymap.rs`) |
| 5. Selection, hover, inspector | schematic click and box select written; net hover waits for pcb-scene |
| 6. Search: nets, parts, violations; travel | parts with travel written; nets wait for the board canvas |
| 7. Schematic view, hierarchy navigation, cross-probe | written (`shell/sheets.rs`, `shell/hierarchy.rs`) |
| 8. Checks panel | empty state until erc or drc is merged |
| 9. History: author and label, history query, scrubber | engine part written; scrubber to do |
| 10. `kelvin mcp --attach`, proposals with a ghost | to do |
| 11. Status strip | written: live cursor, grid, zoom |

## Engine and render additions

- `core::Author`, `core::Transaction`, `Engine::apply(Transaction)`; `apply_batch` is a human transaction labelled with the command titles. Each undo entry keeps its label and author.
- Queries in `QUERIES`: `nets`, `components`, `layers`, `history` (`core/listing.rs`). The `item` query also returns `label`, `x` and `y`.
- `Scene::hit_test` and `Scene::bounds` (`render/src/hit.rs`): exact tests on the primitives of visible layers.
- `Scene::add_layer` marks the layer's images dirty, so a renderer that draws a new scene drops the images of the old one.

## Decisions

- The board scene builder on branch `t3/pcb-scene-builder` adds `Scene::set_layer_order`. That is the layer reorder of step 3, so this stream does not add a second one.
- One `Renderer` per canvas (board and schematic), because `Renderer::sync` uploads only the dirty ranges of the scene it drew last.
- A headless `--snap` or `--tree` without `--script` or `--strip` opens the project in `init`, so every scene shows real data. A window, a script or a strip opens it on a thread; a headless run waits for that thread at virtual time 0.3 s, so strips are reproducible.
- Selection shows as scene emphasis (bright selected items, dim rest), not as KiCad's selection shadows, so a selection change does not rebuild the scene. The sheet scene sizes KiCad's selection shadows for a page that fills a 1400-pixel canvas.
- Cross-probe: a symbol and the footprint whose `path` equals the symbol's sheet path without the top-level sheet, then the symbol uuid, are one component; selecting one selects both.
- Delete runs `item.delete` on the selected items that the current view shows, as KiCad deletes only the symbol in the schematic editor.
- The inspector shows the engine's facts for the selection (kind, reference, value, position, document, footprint) and says that it is read-only until the `properties` stream merges.
- The tool strip is gone until `app-tools` gives the tools handlers. Commands without a handler are not in the keymap: route, place, move, rotate, flip, lock, property edit, run checks, next and previous violation, high contrast, net highlight.
- Grids are KiCad's default grid lists (`default_grid_size_list`) with KiCad's default index: 50 mil in the schematic, 0.25 mm on the board.

## Remains

See the plan table.
