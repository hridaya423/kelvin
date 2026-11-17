# Stream: app-tools

Branch `t3/implement-app-tools`. Build directory `C:/kelvin-build/target-app-tools` (a copy of `target-app-wire` without its incremental caches, because drive C had 61.7 GB free), release profile only, tests too. Every cargo command runs alone with `-j 4`, `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`, and `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`. Snapshots go to `D:/kelvin/snaps/app-tools/`, scripts to `D:/kelvin/app-tools/` (`snap.sh` and `strip.sh` are copies of app-wire's with this stream's paths).

Brief: `docs/briefs/ui.md`, section `app-tools`.

## Plan

| Slice | Content | Needs | State |
| --- | --- | --- | --- |
| 1 | Tool framework, selection tool on both canvases, grid and snap with the snap indicator, measure tool | nothing | code written, first build running |
| 2 | Board tools on pcb-edit's commands | `t3/pcb-edit-commands` on `dev-next` | waits |
| 3 | Schematic tools on sch-edit's commands | `t3/schematic-edit-commands` on `dev-next` | waits |
| 4 | Router tools on router-board | `t3/route-board-track` on `dev-next` | waits |

## Files

- `crates/app/src/shell/tools/mod.rs`: the tool stack (`Tools`, `Active`), event routing from the canvas, Escape, the long-press timer and filter flash in `poll`, the overlay and the floating layer, the tool name for the status strip.
- `tools/select.rs`: the selection tool loop for both canvases: click, Shift add, Ctrl toggle, Ctrl+Shift remove, Alt skips the heuristics (not on Windows, as KiCad), window box (left to right inside, right to left touching), lasso (clockwise inside, else touching; Backspace, Delete, Ctrl+Z drop the last point; double click closes), long press opens the menu, double click enters a sheet or opens the inspector, select net.
- `tools/board.rs`: `PCB_SELECTION_TOOL` collector, `itemPassesFilter`, `GuessSelectionCandidates`, `hitTestDistance`, `GetCoverageArea`, area selection, `selectAllItemsOnNet` for tracks and shapes.
- `tools/sheet.rs`: `SCH_SELECTION_TOOL` `CollectHits`, filter, `GuessSelectionCandidates`, area selection, menu descriptions.
- `tools/clarify.rs`: the disambiguation menu of KiCad 10 (`doSelectionMenu`): 100 items, keys 1 to 9, Select All (A), Show More Choices (M), the pointed item lit on the canvas.
- `tools/filter.rs`: the selection filter panels of both editors and `HighlightSelectionFilter`.
- `tools/grid.rs`: `GRID_HELPER::BestSnapAnchor` subset and the snap indicator.
- `tools/measure.rs`: `PCB_VIEWER_TOOLS::MeasureTool` and `RULER_ITEM`, `TWO_POINT_ASSISTANT` readout.
- `crates/render/src/hit.rs`, `scene.rs`: uniform grid index for `Scene::hit_test`, `Scene::query`, `Scene::distance`.
- `crates/render/src/pcb/mod.rs`: `BoardScene::item_of(handle)`.
- Smallest edits in other streams' files: `shell/stage.rs` (canvas events go to the tools; the old click and box selection is gone), `shell/pcb.rs` (`item_of`, `handles`, sub-item selection in emphasis, bounds, and `on_board`; `item_at` and `items_in` removed), `shell/sheets.rs` (`item_of`; `item_at` and `items_in` removed), `shell/keymap.rs` (six `Action` variants and six rows), `shell/hud.rs` (tool name), `shell/mod.rs` (state, actions, keys, poll, layer).

## Keys

| Action | KiCad id | Kelvin key | KiCad key |
| --- | --- | --- | --- |
| Measure | `common.Interactive.measureTool` | Ctrl+Shift+M | from the KiCad preset |
| Selection tool | `common.InteractiveSelection.selectionTool` | none | from the KiCad preset |
| Rectangle / Lasso mode | `common.Interactive.selectSetRect` / `selectSetLasso` | none | from the KiCad preset |
| Select net | `pcbnew.InteractiveSelection.SelectNet` | none | from the KiCad preset |
| Selection filter | `kelvin.Shell.selectionFilter` | Alt+F | Alt+F |

## Decisions

- Escape follows KiCad's stack: the menu or lasso closes first, then the measure tool cancels its measurement, then leaves; then the selection clears; then the net highlight clears.
- A pad, field, or footprint graphic selects alone (its own uuid) as KiCad does. The board emphasis and bounds treat an item as selected when its own uuid or its footprint's uuid is selected.
- The selection filter is a floating card at the top right, toggled with Alt+F; KiCad docks it in the layers panel, which belongs to ui-layers.
- The measure tool exists only on the board, as in KiCad; eeschema has none.
- Right click selects the item under the pointer when nothing is selected, as KiCad's context menu does; the context menu itself is not part of this slice.

## Approximations (recorded, not hidden)

- Polygon areas in the heuristics use box areas; a footprint hit uses its drawn body box, not the courtyard hull.
- Text distance comes from the scene's primitives, not from the text's own hit test.
- Not ported: groups and entered groups, `FilterCollectorForFootprints` (matters only with a hidden footprint layer), `pruneObscured`, the courtyard preference in high contrast, snap lines and construction geometry, `PT_ON_ELEMENT`, dimension crossbar and text anchors, schematic fields and pins as separate selectable items (render/sch does not give per-field handles), select connection and expand selection (need retained connectivity in the shell), the Bezier point count in menu labels, text variables in schematic menu labels.

## Measurements

Hit test on `jetson-agx-thor-baseboard`, release build, machine under load from other streams:

| | Point hit (shell) | `Scene::hit_test` |
| --- | --- | --- |
| Before (linear scan) | 750 to 1,500 ms | 160 to 690 ms |
| After (grid index) | to measure | to measure |

## Gates

Not run yet.

## Remaining in slice 1

1. First build and its errors.
2. After-measurement of the hit test.
3. Tests: kelvin-app, kelvin-render, kelvin-engine, kelvin-cli.
4. Strips per interaction on both canvases; judge by eye.
5. Slice report on the merged `dev-next` head.
