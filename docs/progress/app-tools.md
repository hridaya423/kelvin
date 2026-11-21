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

## Hosting the tools in another editor

The symbol editor and the footprint editor host the tools through one trait, `crates/app/src/shell/tools/mod.rs`:

- `tools::Editor`: `canvas()` (the index in `State::canvases`), `nm_per_iu()`, `filter_rows()` (`tools::BOARD_ROWS` or `tools::SHEET_ROWS`), `point(s, at, accuracy, mods) -> Picked` (the collector with filter and heuristics), `area(s, &Area) -> Vec<Kiid>`, `anchors(s, lo, hi, keep) -> Vec<Anchor>` (object snap), `grid_origin(s)`, `moving(s) -> Moving` (the top-level ids that `item.move` names, the scene handles that the preview shifts, the locked count).
- Implementations: `tools::BoardEditor` (`tools/board.rs`) and `tools::SheetEditor` (`tools/sheet.rs`). The footprint editor can reuse `BoardEditor`'s functions on its own `Pcb` and canvas; the symbol editor writes its own `point` and `area` over its scene, as `sheet.rs` does.
- `tools::editor(s)` returns the implementation for `s.ui.view`. A hosting editor adds its `View` variant there.
- The canvas: build the slot with `canvas::slot(index, canvases, tools::primary)`, `.on_pointer_move_local(|s, e, tx| tools::moved(s, [e.x, e.y], tx))`, `.on_secondary_press_local(tools::secondary)`, and add `tools::overlay(s)` to the canvas area, as `shell/stage.rs` does. The shell already routes Escape (`tools::cancel`), keys (`tools::on_key`), `tools::poll`, `tools::layer` (menu and filter) and `tools::status`.
- Selection state is the shell's: `State::selected` with `set_selection`, and `emphasize`, which each view must answer for its own canvas.
- The move tool commits one `item.move` through `State::engine_call`; any document whose items `item.move` takes works.

## Keys

| Action | KiCad id | Kelvin key | KiCad key |
| --- | --- | --- | --- |
| Measure | `common.Interactive.measureTool` | Ctrl+Shift+M | from the KiCad preset |
| Selection tool | `common.InteractiveSelection.selectionTool` | none | from the KiCad preset |
| Rectangle / Lasso mode | `common.Interactive.selectSetRect` / `selectSetLasso` | none | from the KiCad preset |
| Select net | `pcbnew.InteractiveSelection.SelectNet` | none | from the KiCad preset |
| Selection filter | `kelvin.Shell.selectionFilter` | Alt+F | Alt+F |
| Move | `pcbnew.InteractiveMove.move` (both canvases) | M | M |

## Decisions

- Escape follows KiCad's stack: the menu or lasso closes first, then the measure tool cancels its measurement, then leaves; then the selection clears; then the net highlight clears.
- A pad, field, or footprint graphic selects alone (its own uuid) as KiCad does. The board emphasis and bounds treat an item as selected when its own uuid or its footprint's uuid is selected.
- The selection filter is a floating card at the top right, toggled with Alt+F; KiCad docks it in the layers panel, which belongs to ui-layers.
- The measure tool exists only on the board, as in KiCad; eeschema has none.
- Right click selects the item under the pointer when nothing is selected, as KiCad's context menu does; the context menu itself is not part of this slice.
- Move (`EDIT_TOOL::doMoveSelection`): M, or a drag that starts within 20 px of a selected item (`selectionContains`, `MOUSE_DRAG_ACTION::DRAG_SELECTED`, KiCad's default). The preview shifts the scene primitives of the moved items (`Scene::translate`); a click, or the release of the drag, commits one `item.move`; Escape and undo put the items back. With an empty selection, M takes the item under the pointer and clears it after the move (hover selection).
- KiCad warps the pointer to the drag origin (`input.warp_mouse_on_move`, default on). Rune cannot move the pointer, so the cursor keeps the offset from the pointer to the drag origin; the drag origin then lands where KiCad's warped cursor puts it.
- The engine moves top-level items only, so a selected pad or field moves its footprint (KiCad does this for pads, `FilterCollectorForFreePads`; a field would move alone in KiCad). Locked items stay, with KiCad's message "Selection contains locked items." (`FilterCollectorForLockedItems`; Kelvin has no override-locks setting).
- A selection of tracks only moves; KiCad's default track drag (`TRACK_DRAG_ACTION::DRAG`) routes them with the router, which is slice 4.
- The schematic has no object snap anchors yet (`EE_GRID_HELPER` is not ported); it snaps to the grid.
- Footprint boxes (lane `shell`): the selection collector took each footprint's box from its scene primitives, built on the first click and cleared at each zoom step and visibility change; on jetson that cost 369 ms per click after a zoom. The boxes are now the engine's `FOOTPRINT::GetBoundingBox( false )` and `( true )`, which change with neither. `Pcb::new` computes them once per board scene in board coordinates, and `Pcb::footprint_box` mirrors them while the view is flipped. The collector skips a footprint and its items while the footprint layer of its side is hidden (`GENERAL_COLLECTORS_GUIDE::IgnoreFootprintsOnBack` and `IgnoreFootprintsOnFront`, from `LAYER_FOOTPRINTS_BK` and `LAYER_FOOTPRINTS_FR`); before, a footprint whose layers were all hidden had no scene box.
- The click path (lane `shell`): `Pcb::new` and `Pcb::flip` build the scene's hit index (`Scene::build_hit_index`), so the first click does not build it; the open builds it on its own thread. `Pcb` keeps a map from each id that a selection can hold to its painted items and its board order (`picks`): the emphasis, the selection bounds and `Pcb::on_board` read it instead of scanning every painted item. Only a net highlight still scans the board. `Scene::distance` returns 0 when one of the handle's triangles holds the point, which is KiCad's `Collide` distance inside a zone fill.
- A flipped board (lane `shell`): the board scene mirrors x while the view is flipped, so the tools' pointer is in mirrored coordinates. `Editor::mirror` maps a canvas point or vector to the document and back: the move commits the mirrored offset, the grid origin and the snap anchors are mirrored into the scene. The measure tool's readout is not mirrored (its angle reads as on the mirrored view).

## Approximations (recorded, not hidden)

- Polygon areas in the heuristics use box areas. A footprint hit uses `FOOTPRINT::GetBoundingBox( false )` (the engine's `pcb::item_bbox::footprint_bbox`), which is KiCad's `FOOTPRINT::HitTest`; KiCad's second test, `HitTestAccurate` (the courtyard or the hull), is not ported.
- Text distance comes from the scene's primitives, not from the text's own hit test.
- Not ported: groups and entered groups, `FilterCollectorForFootprints` (matters only with a hidden footprint layer), `pruneObscured`, the courtyard preference in high contrast, snap lines and construction geometry, `PT_ON_ELEMENT`, dimension crossbar and text anchors, schematic fields and pins as separate selectable items (render/sch does not give per-field handles), select connection and expand selection (need retained connectivity in the shell), the Bezier point count in menu labels, text variables in schematic menu labels.

## Measurements

Hit test on `jetson-agx-thor-baseboard`, release build, machine under load from other streams:

| | Point hit (shell) | `Scene::hit_test` |
| --- | --- | --- |
| Before (linear scan) | 750 to 1,500 ms | 160 to 690 ms |
| Grid index over handles, built on the first click | first click about 300 ms, later 15 to 30 ms | first 184 ms, later 4 to 10 ms |
| Grid index over chunks of 32, built with the scene; boxes kept per handle | 3.7 to 9.4 ms | 1.3 to 1.9 ms |

The last row is 2026-11-18, on the NVIDIA adapter (`WGPU_ADAPTER_NAME=NVIDIA`), script `D:/kelvin/shell/scripts/hit_jetson.json`. The index holds 1,450,103 chunk entries (4,805,297 cell entries, cell 0.41 mm, 512 by 395 cells); 9,272 entries span more than 256 cells, 7,760 of them triangles of zone fills (earcut slivers), and a query tests only those whose box meets it. The board scene build grew from 4,210 ms to 4,520 ms on the open thread (the box of each handle and the index).

Click frames on jetson (`--trace`, frame CPU of the frame that takes the click), head `72890ac6`: 26.8, 12.7, 27.7 and 18.9 ms; before this work 37.7 to 135 ms after the first click and about 300 ms for the first. The target is 8.33 ms, so the click frame does not meet it yet. The parts measured with temporary prints (removed): the collector 3.7 to 9.4 ms (hit test 1.3 to 1.9 ms, the footprint box loop over every footprint 0.7 to 1.5 ms, the footprint handles and cover 0.4 to 5.1 ms), the emphasis 0.2 to 4 ms, the description 2.8 to 4.5 ms (`props::board_items` scans every list, 2.5 ms). About 10 ms of the frame lie outside the click handler: the first layout of the inspector rows of the new selection. A click on a zone cost 89 ms in the engine `item` query, which writes the zone's fill as file text; the board view no longer calls it.

## Gates

- Move gate (`D:/kelvin/shell/gate_move.py`), 2026-11-18: PASS. The app moves RV1 of `pic_programmer` by (16,215,000, 6,245,000) nm with M and saves; `item.move` with the same offset through `kelvin mcp` leaves every document byte-identical. The `.kicad_prl` is not compared: the app writes its view state on save, as KiCad's `SaveProjectLocalSettings` does, and the CLI has none.
- Gate 4, judged by eye: `D:/kelvin/snaps/app-tools/state-*.png` (select one, Shift add, Ctrl toggle, window box, box result, crossing box, clarify menu, clarify pick, filter, measure, measure done, move preview, move done, undo, drag move, sheet select, sheet move, sheet box, sheet long press). A long press with two or more items selected opens no menu and selects nothing on release, as `onDisambiguationExpire` and the `IsRunning` test of the click do.
- Tests: kelvin-app 36 passed, kelvin-render 2 passed.

## Remaining in slice 1

1. The click frame on jetson: 12.7 to 27.7 ms against 8.33 ms (see Measurements for the parts).
2. Slices 2 to 4 wait for the board, schematic and router commands on `dev-next`.

## Coroutines (decision of 2026-11-21)

KiCad runs each interactive tool as a coroutine (`COROUTINE` in `include/tool/coroutine.h`): the tool loop calls `Wait()`, the manager suspends it, and `TOOL_MANAGER::dispatchInternal` resumes it with the next `TOOL_EVENT` that matches its wait list.

Kelvin has no coroutines and no threads in the tool layer. The form is a state machine per tool:

- A tool is a struct that holds everything its loop keeps across `Wait()` calls (the points placed so far, the lasso, the preview). It is one variant of `shell::tools::Active`.
- `Wait()` is the return from the handler. The tool loop of KiCad is the body of one handler per `ToolEvent` variant, and the field values are the state of the loop.
- `tools::dispatch(s, ToolEvent, tx)` is the single dispatcher: it takes one typed event (`Primary`, `Secondary`, `Moved`, `Key`, `Cancel`), and it resumes the active tool, or the selection tool when the stack is empty. `primary`, `secondary`, `moved`, `cancel` and `on_key` are the entry points that the canvas and the shell call, and each builds one event.
- A tool that needs a second stage (for example the router after the first click) changes its own fields. A tool that hands over to another tool replaces `s.tools.active`, as `PushTool` and `PopTool` do.

Why not `async` or a thread per tool: the tool state must be readable by the shell (status line, overlay, snapshots) and must survive a document undo. A suspended future hides its state; a struct shows it. The test `recorded_escape_events_unwind_the_stack_in_the_order_of_the_tool_loops` (`shell/tool_events_tests.rs`) replays a recorded event list through `dispatch`.

Ported from the QA suite as engine tests: `action/action_manager.rs` (`promote_user_bound_frame_action`, `frame_namespace_prefix`: 3 tests of `test_action_manager.cpp` plus one for the stable order inside each group) and `action/tool_dispatcher.rs` (`should_drop_auto_repeat`: the 5 tests of `test_tool_dispatcher.cpp`). The 5 tests of user-bound detection and the shared-default case were already in `action/tool_action.rs`. `ToolManagerContextMenu` of `test_tool_dispatcher.cpp` needs a wx event loop and a `TOOL_MANAGER`, and has no counterpart.
