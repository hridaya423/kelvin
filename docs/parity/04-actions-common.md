# Actions: shared framework

Part of [docs/parity.md](../parity.md). Every `TOOL_ACTION` in `common/tool/actions.cpp`. Every editor uses these. 189 rows.

Status, stream and note: set by the ledger run of 2026-11-17 and updated at 20:16 (method in [docs/progress/parity-ledger.md](../progress/parity-ledger.md)); a row is `done` only with a gate result in a progress file and code on `dev`.

| Feature | KiCad source | Kelvin stream | Size | Surface | Oracle | Status | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| New... (`common.Control.new`; key Ctrl+N; Create a new document in the editor) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `engine-core` (merged) |
| New Library... (`common.Control.newLibrary`; Create a new library folder) | common/tool/actions.cpp | symbol-editor, footprint-editor | S | engine | none | not started |  |
| Add Library... (`common.Control.addLibrary`; Add an existing library folder) | common/tool/actions.cpp | symbol-editor, footprint-editor | S | engine | none | not started |  |
| Open... (`common.Control.open`; key Ctrl+O; Open existing document) | common/tool/actions.cpp | app-wire | S | app | none | partial | engine-core.md: Engine::open and save exist; the UI action is open |
| Edit in a Text Editor... (`common.Control.openWithTextEditor`; Open a library file with a text editor) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Open in file explorer... (`common.Control.openDirectory`; Open a library file with system file explorer) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `engine-core` (merged) |
| Save (`common.Control.save`; key Ctrl+S; Save changes) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: mod+s runs `Engine::save`; the move gate saves through it and compares the bytes (PASS, `D:/kelvin/shell/gate_move.py`) |
| Save As... (`common.Control.saveAs`; key Ctrl+Shift+S; Save current document to another location) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `engine-core` (merged) |
| Save a Copy... (`common.Control.saveCopy`; Save a copy of the current document to another location) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `engine-core` (merged) |
| Save All (`common.Control.saveAll`; Save all changes) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `engine-core` (merged) |
| Revert (`common.Control.revert`; Throw away changes) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `engine-core` (merged) |
| Page Settings... (`common.Control.pageSettings`; Settings for paper size and title block info) | common/tool/actions.cpp | sch-edit | S | engine | none | in progress |  |
| Print... (`common.Control.print`; key Ctrl+P) | common/tool/actions.cpp | board-plot | S | engine | none | in progress | Not ported: printing |
| Plot... (`common.Control.plot`) | common/tool/actions.cpp | board-plot | S | engine | kicad-cli pcb export gerbers / sch export pdf | partial | board-plot.md: 3,522 files equal, 8 different; plot.md: the schematic plots; the plots run; the dialog is open |
| Quit (`common.Control.quit`; Close the current editor) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| `common.InteractiveSelection` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| `common.InteractiveSelection.cursor` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| `common.InteractiveSelection.selectItem` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| `common.InteractiveSelection.selectItems` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| `common.InteractiveSelection.unselectItem` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| `common.InteractiveSelection.unselectItems` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| `common.InteractiveSelection.reselectItem` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| `common.InteractiveSelection.clear` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| `common.InteractiveSelection.selectionMenu` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| Group Items (`common.Interactive.group`; Group the selected items so that they are treated as a single item) | common/tool/actions.cpp | pcb-edit | S | engine | none | done | `board_item.group`; gate `pcb-edit-oracle 1 2000` (pcb-edit.md); test in `core/pcb_delete_tests.rs` |
| Ungroup Items (`common.Interactive.ungroup`; Ungroup any selected groups) | common/tool/actions.cpp | pcb-edit | S | engine | none | done | `board_item.ungroup`; gate `pcb-edit-oracle 1 2000` (pcb-edit.md); test in `core/pcb_tests.rs` |
| Add Items (`common.Interactive.addToGroup`; Add items to group) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Remove Items (`common.Interactive.removeFromGroup`; Remove items from group) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Enter Group (`common.Interactive.groupEnter`; Enter the group to edit items) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Leave Group (`common.Interactive.groupLeave`; Leave the current group) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| `common.Groups.groupProperties` (internal event, no label) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| `common.Groups.selectNewGroupMember` (internal event, no label) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Cancel (`common.Interactive.cancel`; Cancel current tool) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| Finish (`common.Interactive.finish`; key End; Finish current tool) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| Show Context Menu (`common.Control.showContextMenu`; Perform the right-mouse-button action) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| `common.Interactive.updateMenu` (internal event, no label) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Undo (`common.Interactive.undo`; key Ctrl+Z) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: mod+z runs `Engine::undo`; judged `D:/kelvin/snaps/app-tools/state-move-undone.png`; test `a_mixed_edit_is_one_undo_step` |
| Redo (`common.Interactive.redo`; key Ctrl+Y) | common/tool/actions.cpp | app-wire | S | app | none | partial | lane-shell: mod+shift+z runs `Engine::redo` (engine-core: exact in core-fuzz); no app test or snapshot shows it |
| Cut (`common.Interactive.cut`; key Ctrl+X; Cut selected item(s) to clipboard) | common/tool/actions.cpp | pcb-edit, sch-edit | S | engine | none | in progress |  |
| Copy (`common.Interactive.copy`; key Ctrl+C; Copy selected item(s) to clipboard) | common/tool/actions.cpp | pcb-edit, sch-edit | S | engine | none | partial | sch-edit.md: the schematic side is the query `clipboard.copy` on `t3/schematic-lane-port`; `core/sch_clipboard_tests.rs` (6 tests); `core-fuzz` 0 failures (demos 650 steps, `qa/data/eeschema` 1,350 steps). Open: the board side (stream pcb-edit) |
| Copy as Text (`common.Interactive.copyAsText`; key Ctrl+Shift+C; Copy selected item(s) to clipboard as text) | common/tool/actions.cpp | pcb-edit, sch-edit | S | engine | none | partial | the query `clipboard.copy_as_text` on `t3/schematic-lane-port` (slice 6, a9287762), for schematic items and for the draw items of a library symbol (symbol editor). sch-edit.md: test `copy_as_text_joins_the_shown_texts_in_order`. Open: the board editor's Copy as Text (pcb-edit), and the label tokens that need the connection graph |
| Paste (`common.Interactive.paste`; key Ctrl+V; Paste item(s) from clipboard) | common/tool/actions.cpp | pcb-edit, sch-edit | M | engine | none | partial | sch-edit.md: the schematic side is `clipboard.paste` on `t3/schematic-lane-port` (`SCH_EDITOR_CONTROL::Paste` with sheets and re-annotation); `core/sch_clipboard_tests.rs` (6 tests); `core-fuzz` 0 failures (demos 650 steps, `qa/data/eeschema` 1,350 steps). Open: the board side (stream pcb-edit) |
| Rectangle (`common.Interactive.selectSetRect`; Set selection mode to use rectangle) | common/tool/actions.cpp | app-tools | M | app | none | done | lane-shell: the palette sets the rectangle mode; judged `D:/kelvin/snaps/app-tools/state-box-window.png`, `state-box-crossing.png` |
| Lasso (`common.Interactive.selectSetLasso`; Set selection mode to use polygon lasso) | common/tool/actions.cpp | app-tools | M | app | none | partial | lane-shell: the palette sets the lasso mode (`shell/tools/select.rs`); no judged snapshot shows a lasso |
| Select All (`common.Interactive.selectAll`; key Ctrl+A; Select all items on screen) | common/tool/actions.cpp | app-tools | S | app | none | partial | app-wire.md: built on `dev` (mod+a); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Unselect All (`common.Interactive.unselectAll`; key Ctrl+Shift+A; Unselect all items on screen) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| Paste Special... (`common.Interactive.pasteSpecial`; key Ctrl+Shift+V; Paste item(s) from clipboard with options) | common/tool/actions.cpp | pcb-edit, sch-edit | M | engine | none | partial | sch-edit.md: the schematic side is `clipboard.paste` with its Paste Special modes on `t3/schematic-lane-port`; `core/sch_clipboard_tests.rs` (6 tests); `core-fuzz` 0 failures (demos 650 steps, `qa/data/eeschema` 1,350 steps). Open: the board side (stream pcb-edit) |
| Duplicate (`common.Interactive.duplicate`; key Ctrl+D; Duplicates the selected item(s)) | common/tool/actions.cpp | pcb-edit, sch-edit | S | engine | none | partial | sch-edit.md: the schematic side is `item.duplicate` on `t3/schematic-lane-port`; `core/sch_clipboard_tests.rs` (6 tests); `core-fuzz` 0 failures (demos 650 steps, `qa/data/eeschema` 1,350 steps). Open: the board side (stream pcb-edit) |
| Delete (`common.Interactive.delete`; key Delete; Delete selected item(s)) | common/tool/actions.cpp | pcb-edit, sch-edit | S | engine | none | partial | sch-edit.md: `item.delete` (core/sch_delete.rs, with KiCad's DeleteJunction and wire merge) on `dev`, in `core-fuzz` with 0 failures, and the app Delete key runs it; the board side is `pcb-edit` |
| Interactive Delete Tool (`common.Interactive.deleteTool`; Delete clicked items) | common/tool/actions.cpp | pcb-edit, sch-edit | M | app | none | in progress |  |
| Left Justify (`common.Control.leftJustify`; Left-justify fields and text items) | common/tool/actions.cpp | sch-edit | S | engine | none | done | `text.justify` on `t3/schematic-lane-port`. sch-edit.md: `core/sch_text_tests.rs` (9 tests) |
| Center Justify (`common.Control.centerJustify`; Center-justify fields and text items) | common/tool/actions.cpp | sch-edit | S | engine | none | done | `text.justify` on `t3/schematic-lane-port`. sch-edit.md: `core/sch_text_tests.rs` (9 tests) |
| Right Justify (`common.Control.rightJustify`; Right-justify fields and text items) | common/tool/actions.cpp | sch-edit | S | engine | none | done | `text.justify` on `t3/schematic-lane-port`. sch-edit.md: `core/sch_text_tests.rs` (9 tests) |
| Expand All (`common.Control.expandAll`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| Collapse All (`common.Control.collapseAll`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| Increment (`eeschema.Interactive.increment`; Increment the selected item(s)) | common/tool/actions.cpp | sch-edit | S | engine | none | done | `text.increment` on `t3/schematic-lane-port`. sch-edit.md: `core/sch_text_tests.rs` (9 tests); `core-fuzz` 0 failures (demos 650 steps, `qa/data/eeschema` 1,350 steps) |
| Increment Primary (`eeschema.Interactive.incrementPrimary`; Increment the primary field of the selected item(s)) | common/tool/actions.cpp | sch-edit | S | engine | none | done | `text.increment` on `t3/schematic-lane-port`. sch-edit.md: `core/sch_text_tests.rs` (9 tests); `core-fuzz` 0 failures (demos 650 steps, `qa/data/eeschema` 1,350 steps) |
| Decrement Primary (`eeschema.Interactive.decrementPrimary`; Decrement the primary field of the selected item(s)) | common/tool/actions.cpp | sch-edit | S | engine | none | done | `text.increment` on `t3/schematic-lane-port`. sch-edit.md: `core/sch_text_tests.rs` (9 tests); `core-fuzz` 0 failures (demos 650 steps, `qa/data/eeschema` 1,350 steps) |
| Increment Secondary (`eeschema.Interactive.incrementSecondary`; Increment the secondary field of the selected item(s)) | common/tool/actions.cpp | sch-edit | S | engine | none | done | `text.increment` on `t3/schematic-lane-port`. sch-edit.md: `core/sch_text_tests.rs` (9 tests); `core-fuzz` 0 failures (demos 650 steps, `qa/data/eeschema` 1,350 steps) |
| Decrement Secondary (`eeschema.Interactive.decrementSecondary`; Decrement the secondary field of the selected item(s)) | common/tool/actions.cpp | sch-edit | S | engine | none | done | `text.increment` on `t3/schematic-lane-port`. sch-edit.md: `core/sch_text_tests.rs` (9 tests); `core-fuzz` 0 failures (demos 650 steps, `qa/data/eeschema` 1,350 steps) |
| Select Column(s) (`common.InteractiveSelection.SelectColumns`; Select complete column(s) containing the current selected cell(s)) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| Select Row(s) (`common.InteractiveSelection.Rows`; Select complete row(s) containing the current selected cell(s)) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| Select Table (`common.InteractiveSelection.SelectTable`; Select parent table of selected cell(s)) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| Add Row Above (`common.TableEditor.addRowAbove`; Insert a new table row above the selected cell(s)) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Add Row Below (`common.TableEditor.addRowBelow`; Insert a new table row below the selected cell(s)) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Add Column Before (`common.TableEditor.addColBefore`; Insert a new table column before the selected cell(s)) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Add Column After (`common.TableEditor.addColAfter`; Insert a new table column after the selected cell(s)) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Delete Row(s) (`common.TableEditor.deleteRows`; Delete rows containing the currently selected cell(s)) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Delete Column(s) (`common.TableEditor.deleteColumns`; Delete columns containing the currently selected cell(s)) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Merge Cells (`common.TableEditor.mergeCells`; Turn selected table cells into a single cell) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Unmerge Cells (`common.TableEditor.unmergeCell`; Turn merged table cells back into separate cells.) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Edit Table... (`pcbnew.TableEditor.editTable`; key Ctrl+E) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Export Table to CSV (`common.TableEditor.exportTableCSV`; Export table contents to CSV file with resolved text variables) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| `common.Control.activatePointEditor` (internal event, no label) | common/tool/actions.cpp | app-wire | M | app | none | in progress |  |
| Keep Arc Center, Adjust Radius (`pcbnew.PointEditor.arcKeepCenter`; Switch arc editing mode to keep center, adjust radius and endpoints) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Keep Arc Endpoints or Direction of Starting Point (`pcbnew.PointEditor.arcKeepEndpoint`; Switch arc editing mode to keep endpoints, or to keep direction of the other point) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Keep Arc Radius and Center, adjust angle (`pcbnew.PointEditor.arcKeepRadius`; Switch arc editing mode to maintaining radius when endpoint are moved) | common/tool/actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Cycle Arc Editing Mode (`common.Interactive.cycleArcEditMode`; key Ctrl+ ; Switch to a different method of editing arcs) | common/tool/actions.cpp | pcb-edit, sch-edit | S | engine | none | in progress |  |
| Search (`common.Interactive.search`; key Ctrl+G; Show/hide the search panel) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Find (`common.Interactive.find`; key Ctrl+F) | common/tool/actions.cpp | ui-palette | M | app | none | partial | app-wire.md: built on `dev` (the palette in search mode, mod+f); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Find and Replace (`common.Interactive.findAndReplace`; key Ctrl+Alt+F) | common/tool/actions.cpp | dialogs-pcb, dialogs-sch | M | app | none | not started |  |
| Find Next (`common.Interactive.findNext`; key F3) | common/tool/actions.cpp | dialogs-pcb, dialogs-sch | S | app | none | not started |  |
| Find Previous (`common.Interactive.findPrevious`; key Shift+static_cast<int>( WXK_F3 )) | common/tool/actions.cpp | dialogs-pcb, dialogs-sch | S | app | none | not started |  |
| Find Next Marker (`common.Interactive.findNextMarker`; key Ctrl+Shift+static_cast<int>( WXK_F3 )) | common/tool/actions.cpp | ui-checks | S | app | none | not started |  |
| Replace and Find Next (`common.Interactive.replaceAndFindNext`) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Replace All (`common.Interactive.replaceAll`) | common/tool/actions.cpp | sch-edit | S | engine | none | partial | sch-edit.md: `schematic.replace_all` and the query `schematic.find` on `dev`; regular expressions, net names and the selection scope are not ported |
| `common.Control.updateFind` (internal event, no label) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Previous Marker (`common.Checker.prevMarker`) | common/tool/actions.cpp | drc, erc | S | engine | none | partial | lane-checks.md, Round 4 slice 3: `rc_tree::prev_marker` (test `navigation_stops_at_both_ends`) over the order of the pages of `drc.markers` and `erc.markers`. Open: the selection that the action moves is the app's (ui-checks) |
| Next Marker (`common.Checker.nextMarker`) | common/tool/actions.cpp | drc, erc | S | engine | none | partial | lane-checks.md, Round 4 slice 3: `rc_tree::next_marker` (test `navigation_stops_at_both_ends`) over the order of the pages of `drc.markers` and `erc.markers`. Open: the selection that the action moves is the app's (ui-checks) |
| Exclude Marker (`common.Checker.excludeMarker`; Mark current violation in Checker window as an exclusion) | common/tool/actions.cpp | drc, erc | S | engine | none | done | lane-checks.md, Round 4 slice 3: commands `drc.exclude` and `erc.exclude` with a comment, `drc.include` and `erc.include`; the exclusions undo, save into the project file as KiCad writes them, and load again (`core::checks_tests`) |
| Refresh (`common.Control.zoomRedraw`; key F5) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Zoom to Fit (`common.Control.zoomFitScreen`; key Home; Zoom to worksheet area if exists or edited object) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: shift+1 fits the view; judged `D:/kelvin/snaps/app-wire/feather-default-1x.png` |
| Zoom to All Objects (`common.Control.zoomFitObjects`; key Ctrl+static_cast<int>( WXK_HOME ); Zoom to all objects on screen) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Zoom to Selected Objects (`common.Control.zoomFitSelection`; Zoom to items currently selected) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: shift+2 zooms to the selection; judged `D:/kelvin/snaps/app-wire/strip-select_zoom.png` |
| Zoom In at Cursor (`common.Control.zoomIn`; key F1) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: mod+equal and the wheel zoom in at the cursor; judged `D:/kelvin/snaps/app-wire/strip-pan_zoom.png` |
| Zoom Out at Cursor (`common.Control.zoomOut`; key F2) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: mod+minus and the wheel zoom out at the cursor; judged `D:/kelvin/snaps/app-wire/strip-pan_zoom.png` |
| Zoom In (`common.Control.zoomInCenter`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Zoom Out (`common.Control.zoomOutCenter`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Zoom In Horizontally (`common.Control.zoomInHorizontally`; Zoom in horizontally the plot area) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Zoom Out Horizontally (`common.Control.zoomOutHorizontally`; Zoom out horizontally the plot area) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Zoom In Vertically (`common.Control.zoomInVertically`; Zoom in vertically the plot area) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Zoom Out Vertically (`common.Control.zoomOutVertically`; Zoom out vertically the plot area) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Center on Cursor (`common.Control.zoomCenter`; key F4) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Zoom to Selection Area (`common.Control.zoomTool`; key Ctrl+static_cast<int>( WXK_F5 ); Zoom to an area selection created by a mouse drag) | common/tool/actions.cpp | app-wire | M | app | none | in progress | was `canvas` (merged) |
| Undo Last Zoom (`common.Control.undoZoom`; Return zoom to level prior to last zoom action) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Redo Last Zoom (`common.Control.redoZoom`; Return zoom to level prior to last zoom undo) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| `common.Control.zoomPreset` (internal event, no label) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| `common.Control.centerContents` (internal event, no label) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Pan to Center Selected Objects (`common.Control.centerSelection`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Cursor Up (`common.Control.cursorUp`; key Up) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Cursor Down (`common.Control.cursorDown`; key Down) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Cursor Left (`common.Control.cursorLeft`; key Left) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Cursor Right (`common.Control.cursorRight`; key Right) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Cursor Up Fast (`common.Control.cursorUpFast`; key Ctrl+static_cast<int>( WXK_UP )) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Cursor Down Fast (`common.Control.cursorDownFast`; key Ctrl+static_cast<int>( WXK_DOWN )) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Cursor Left Fast (`common.Control.cursorLeftFast`; key Ctrl+static_cast<int>( WXK_LEFT )) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Cursor Right Fast (`common.Control.cursorRightFast`; key Ctrl+static_cast<int>( WXK_RIGHT )) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Click (`common.Control.cursorClick`; key Return; Performs left mouse button click) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Double-click (`common.Control.cursorDblClick`; key End; Performs left mouse button double-click) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| `common.Control.refreshPreview` (internal event, no label) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Pin Library (`common.Control.pinLibrary`; Keep the library at the top of the list) | common/tool/actions.cpp | symbol-editor, footprint-editor | S | engine | none | not started |  |
| Unpin Library (`common.Control.unpinLibrary`; No longer keep the library at the top of the list) | common/tool/actions.cpp | symbol-editor, footprint-editor | S | engine | none | not started |  |
| Library Tree (`common.Control.showLibraryTree`) | common/tool/actions.cpp | symbol-editor, footprint-editor | S | engine | none | not started |  |
| Hide Library Tree (`common.Control.hideLibraryTree`) | common/tool/actions.cpp | symbol-editor, footprint-editor | S | engine | none | not started |  |
| Focus Library Tree Search Field (`common.Control.libraryTreeSearch`; key Ctrl+L) | common/tool/actions.cpp | symbol-editor, footprint-editor | S | engine | none | not started |  |
| Pan Up (`common.Control.panUp`; key Shift+static_cast<int>( WXK_UP )) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Pan Down (`common.Control.panDown`; key Shift+static_cast<int>( WXK_DOWN )) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Pan Left (`common.Control.panLeft`; key Shift+static_cast<int>( WXK_LEFT )) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Pan Right (`common.Control.panRight`; key Shift+static_cast<int>( WXK_RIGHT )) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Switch to Fast Grid 1 (`common.Control.gridFast1`; key Alt+1) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Switch to Fast Grid 2 (`common.Control.gridFast2`; key Alt+2) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Cycle Fast Grid (`common.Control.gridFastCycle`; key Alt+4) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Switch to Next Grid (`common.Control.gridNext`; key N) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Switch to Previous Grid (`common.Control.gridPrev`; key Shift+N) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Grid Origin (`common.Control.gridSetOrigin`; Place the grid origin point) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Reset Grid Origin (`common.Control.gridResetOrigin`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| `common.Control.gridPreset` (internal event, no label) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Show Grid (`common.Control.toggleGrid`; Display background grid in the edit window) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Grid Overrides (`common.Control.toggleGridOverrides`; key Ctrl+Shift+G; Enables item-specific grids that override the current grid) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Edit Grids... (`common.Control.editGrids`; Edit grid definitions) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Grid Origin... (`common.Control.editGridOrigin`; Set the grid origin point) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Inches (`common.Control.imperialUnits`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| Mils (`common.Control.mils`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| Millimeters (`common.Control.metricUnits`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| `common.Control.updateUnits` (internal event, no label) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| `common.Control.updatePreferences` (internal event, no label) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| Select Columns... (`common.Control.selectColumns`) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Switch units (`common.Control.toggleUnits`; key Ctrl+U; Switch between imperial and metric units) | common/tool/actions.cpp | app-wire | S | app | none | partial | app-wire.md: built on `dev` (mod+u; millimetres and mils only); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Polar Coordinates (`common.Control.togglePolarCoords`; Switch between polar and cartesian coordinate systems) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| Reset Local Coordinates (`common.Control.resetLocalCoords`; key  ) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Always Show Crosshairs (`common.Control.toggleCursor`; Display crosshairs even when not drawing objects) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Small crosshairs (`common.Control.cursorSmallCrosshairs`; Use small crosshairs aligned at 0 and 90 degrees) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Full-Window Crosshairs (`common.Control.cursorFullCrosshairs`; Display full-window crosshairs aligned at 0 and 90 degrees) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| 45 Degree Crosshairs (`common.Control.cursor45Crosshairs`; Display full-window crosshairs aligned at 45 and 135 degrees) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Inactive Layer View Mode (`common.Control.highContrastMode`; Toggle inactive layers between normal and dimmed) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: the palette runs `HighContrastToggle` (Normal and Dim); judged `D:/kelvin/snaps/ui-layers/options-dim.png` |
| Inactive Layer View Mode (3-state) (`common.Control.highContrastModeCycle`; key H; Cycle inactive layers between normal, dimmed, and hidden) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: H cycles Normal, Dim and Hide with KiCad's labels in a toast; judged `D:/kelvin/snaps/ui-layers/strip-options.png` |
| Draw Bounding Boxes (`common.Control.toggleBoundingBoxes`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `canvas` (merged) |
| Select item(s) (`common.InteractiveSelection.selectionTool`) | common/tool/actions.cpp | app-tools | L | app | none | partial | lane-shell: click, Shift add, Ctrl toggle, window and crossing boxes, the clarify menu and drag move work on both canvases (judged `D:/kelvin/snaps/app-tools/state-*.png`); open: groups, `HitTestAccurate`, `pruneObscured`; the click frame on jetson is 12.7 to 27.7 ms against 8.33 ms |
| Measure Tool (`common.Interactive.measureTool`; key Ctrl+Shift+M; Interactively measure distance between points) | common/tool/actions.cpp | app-tools | M | app | none | done | lane-shell: Ctrl+Shift+M starts the measure tool on the board; judged `D:/kelvin/snaps/app-tools/state-measure.png`, `state-measure-done.png`, `strip-tool_measure.png` |
| `common.InteractivePicker.pickerTool` (internal event, no label) | common/tool/actions.cpp | app-tools | M | app | none | in progress |  |
| `common.InteractivePicker.pickerSubTool` (internal event, no label) | common/tool/actions.cpp | app-tools | S | app | none | in progress |  |
| Switch to Project Manager (`common.Control.showProjectManager`; Show project window) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: alt+m opens the project manager; judged `D:/kelvin/snaps/shell-base/start-manager.png`, `pic-manager-files.png` |
| 3D Viewer (`common.Control.show3DViewer`; key Alt+3; Show 3D viewer window) | common/tool/actions.cpp | 3d-viewer | S | app | none | done | 3d-viewer.md: the 3D view of the app, Alt+3 and the 3D segment; background build with progress and Cancel; snapshots judged in D:/kelvin/snaps/3d-viewer/ (pic-3d, pic-3d-building, no-board-3d) |
| Symbol Library Browser (`common.Control.showSymbolBrowser`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| Symbol Editor (`common.Control.showSymbolEditor`; Create, delete and edit schematic symbols) | common/tool/actions.cpp | symbol-editor | S | engine | none | not started |  |
| Footprint Library Browser (`common.Control.showFootprintBrowser`) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| Footprint Editor (`common.Control.showFootprintEditor`; Create, delete and edit board footprints) | common/tool/actions.cpp | footprint-editor | S | engine | none | not started |  |
| Calculator Tools (`common.Control.showCalculatorTools`; Run component calculations, track width calculations, etc.) | common/tool/actions.cpp | calculator-ui | S | app | none | done | calculator-ui.md: the command opens the calculator over the editor and closes it again; judged in D:/kelvin/snaps/calculator-ui/v2-palette, v2-palette_open |
| Properties (`common.Control.showProperties`; Show/hide the properties manager) | common/tool/actions.cpp | ui-inspector | S | app | none | done | lane-shell: alt+i shows and hides the Inspector; an edit applies as one undo step; judged `D:/kelvin/snaps/ui-inspector/video-inspect-track-edit-1x.png`; tests `item_set_through_the_inspector_writes_the_bytes_kelvin_writes`, `a_mixed_edit_is_one_undo_step` |
| Show Datasheet (`common.Control.showDatasheet`; key D; Open the datasheet in a browser) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Update PCB from Schematic... (`common.Control.updatePcbFromSchematic`; key F8; Update PCB with changes made to schematic) | common/tool/actions.cpp | sch-edit | S | engine | kicad-cli pcb drc --schematic-parity | in progress |  |
| Update Schematic from PCB... (`common.Control.updateSchematicFromPCB`; Update schematic with changes made to PCB) | common/tool/actions.cpp | sync | S | engine | none | not started |  |
| Preferences... (`common.SuiteControl.openPreferences`; key Ctrl+,; Show preferences for all open tools) | common/tool/actions.cpp | app-wire | S | app | none | in progress | was `shell` (merged) |
| Configure Paths... (`common.SuiteControl.configurePaths`; Edit path configuration environment variables) | common/tool/actions.cpp | setup-panels | S | app | none | in progress | dialog; project-io.md has the tables and paths, no dialog |
| Manage Symbol Libraries... (`common.SuiteControl.showSymbolLibTable`; Edit the global and project symbol library lists) | common/tool/actions.cpp | setup-panels | S | app | none | in progress | dialog; project-io.md has the tables and paths, no dialog |
| Manage Footprint Libraries... (`common.SuiteControl.showFootprintLibTable`; Edit the global and project footprint library lists) | common/tool/actions.cpp | setup-panels | S | app | none | in progress | dialog; project-io.md has the tables and paths, no dialog |
| Manage Design Block Libraries... (`common.SuiteControl.showDesignBLockLibTable`; Edit the global and project design block library lists) | common/tool/actions.cpp | setup-panels | S | app | none | in progress | dialog; project-io.md has the tables and paths, no dialog |
| Getting Started with KiCad (`common.SuiteControl.gettingStarted`; Open "Getting Started in KiCad" guide for beginners) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Help (`common.SuiteControl.help`; Open product documentation in a web browser) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| About KiCad (`common.SuiteControl.about`) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| List Hotkeys... (`common.SuiteControl.listHotKeys`; key Ctrl+static_cast<int>( WXK_F1 ); Displays current hotkeys table and corresponding commands) | common/tool/actions.cpp | app-wire | S | app | none | done | lane-shell: mod+f1 opens the hotkey list with KiCad's sections and the key editor; judged `D:/kelvin/snaps/ui-palette/pic-hotkeys-1x.png`; tests `a_key_in_use_asks_before_it_moves`, `the_filter_matches_names_and_keys` |
| Get Involved (`common.SuiteControl.getInvolved`; Open "Contribute to KiCad" in a web browser) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Donate (`common.SuiteControl.donate`; Open "Donate to KiCad" in a web browser) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| Report Bug (`common.SuiteControl.reportBug`; Report a problem with KiCad) | common/tool/actions.cpp | app-wire | S | app | none | in progress |  |
| `common.Control.ddaddLibrary` (internal event, no label) | common/tool/actions.cpp | symbol-editor, footprint-editor | S | engine | none | not started |  |
| Refresh Plugins (`common.API.pluginsReload`; Reload all python plugins and refresh plugin menus) | common/tool/actions.cpp | ipc-api | S | engine | none | in progress |  |
| Embedded Files (`common.Embed.embededFile`; Manage embedded files) | common/tool/actions.cpp | pcb-io-2 | S | engine | none | in progress |  |
| Remove File (`common.Embed.removeFile`; Remove an embedded file) | common/tool/actions.cpp | pcb-io-2 | S | engine | none | in progress |  |
| Extract File (`common.Embed.extractFile`; Extract an embedded file) | common/tool/actions.cpp | pcb-io-2 | S | engine | none | in progress |  |
