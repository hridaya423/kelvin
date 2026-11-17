# Actions: shared framework

Part of [docs/parity.md](../parity.md). Every `TOOL_ACTION` in `common/tool/actions.cpp`. Every editor uses these. 189 rows.

| Feature | KiCad source | Kelvin stream | Oracle | Status |
| --- | --- | --- | --- | --- |
| New... (`common.Control.new`; key Ctrl+N; Create a new document in the editor) | common/tool/actions.cpp | engine-core | none | not started |
| New Library... (`common.Control.newLibrary`; Create a new library folder) | common/tool/actions.cpp | editors | none | not started |
| Add Library... (`common.Control.addLibrary`; Add an existing library folder) | common/tool/actions.cpp | editors | none | not started |
| Open... (`common.Control.open`; key Ctrl+O; Open existing document) | common/tool/actions.cpp | engine-core | none | not started |
| Edit in a Text Editor... (`common.Control.openWithTextEditor`; Open a library file with a text editor) | common/tool/actions.cpp | unassigned | none | not started |
| Open in file explorer... (`common.Control.openDirectory`; Open a library file with system file explorer) | common/tool/actions.cpp | engine-core | none | not started |
| Save (`common.Control.save`; key Ctrl+S; Save changes) | common/tool/actions.cpp | engine-core | none | not started |
| Save As... (`common.Control.saveAs`; key Ctrl+Shift+S; Save current document to another location) | common/tool/actions.cpp | engine-core | none | not started |
| Save a Copy... (`common.Control.saveCopy`; Save a copy of the current document to another location) | common/tool/actions.cpp | engine-core | none | not started |
| Save All (`common.Control.saveAll`; Save all changes) | common/tool/actions.cpp | engine-core | none | not started |
| Revert (`common.Control.revert`; Throw away changes) | common/tool/actions.cpp | engine-core | none | not started |
| Page Settings... (`common.Control.pageSettings`; Settings for paper size and title block info) | common/tool/actions.cpp | unassigned | none | not started |
| Print... (`common.Control.print`; key Ctrl+P) | common/tool/actions.cpp | unassigned | none | not started |
| Plot... (`common.Control.plot`) | common/tool/actions.cpp | fab | kicad-cli pcb export gerbers / sch export pdf | not started |
| Quit (`common.Control.quit`; Close the current editor) | common/tool/actions.cpp | shell | none | not started |
| `common.InteractiveSelection` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| `common.InteractiveSelection.cursor` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| `common.InteractiveSelection.selectItem` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| `common.InteractiveSelection.selectItems` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| `common.InteractiveSelection.unselectItem` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| `common.InteractiveSelection.unselectItems` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| `common.InteractiveSelection.reselectItem` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| `common.InteractiveSelection.clear` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| `common.InteractiveSelection.selectionMenu` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Group Items (`common.Interactive.group`; Group the selected items so that they are treated as a single item) | common/tool/actions.cpp | unassigned | none | not started |
| Ungroup Items (`common.Interactive.ungroup`; Ungroup any selected groups) | common/tool/actions.cpp | unassigned | none | not started |
| Add Items (`common.Interactive.addToGroup`; Add items to group) | common/tool/actions.cpp | unassigned | none | not started |
| Remove Items (`common.Interactive.removeFromGroup`; Remove items from group) | common/tool/actions.cpp | unassigned | none | not started |
| Enter Group (`common.Interactive.groupEnter`; Enter the group to edit items) | common/tool/actions.cpp | unassigned | none | not started |
| Leave Group (`common.Interactive.groupLeave`; Leave the current group) | common/tool/actions.cpp | unassigned | none | not started |
| `common.Groups.groupProperties` (internal event, no label) | common/tool/actions.cpp | unassigned | none | not started |
| `common.Groups.selectNewGroupMember` (internal event, no label) | common/tool/actions.cpp | unassigned | none | not started |
| Cancel (`common.Interactive.cancel`; Cancel current tool) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Finish (`common.Interactive.finish`; key End; Finish current tool) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Show Context Menu (`common.Control.showContextMenu`; Perform the right-mouse-button action) | common/tool/actions.cpp | shell | none | not started |
| `common.Interactive.updateMenu` (internal event, no label) | common/tool/actions.cpp | unassigned | none | not started |
| Undo (`common.Interactive.undo`; key Ctrl+Z) | common/tool/actions.cpp | engine-core | none | not started |
| Redo (`common.Interactive.redo`; key Ctrl+Y) | common/tool/actions.cpp | engine-core | none | not started |
| Cut (`common.Interactive.cut`; key Ctrl+X; Cut selected item(s) to clipboard) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Copy (`common.Interactive.copy`; key Ctrl+C; Copy selected item(s) to clipboard) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Copy as Text (`common.Interactive.copyAsText`; key Ctrl+Shift+C; Copy selected item(s) to clipboard as text) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Paste (`common.Interactive.paste`; key Ctrl+V; Paste item(s) from clipboard) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Rectangle (`common.Interactive.selectSetRect`; Set selection mode to use rectangle) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Lasso (`common.Interactive.selectSetLasso`; Set selection mode to use polygon lasso) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Select All (`common.Interactive.selectAll`; key Ctrl+A; Select all items on screen) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Unselect All (`common.Interactive.unselectAll`; key Ctrl+Shift+A; Unselect all items on screen) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Paste Special... (`common.Interactive.pasteSpecial`; key Ctrl+Shift+V; Paste item(s) from clipboard with options) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Duplicate (`common.Interactive.duplicate`; key Ctrl+D; Duplicates the selected item(s)) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Delete (`common.Interactive.delete`; key Delete; Delete selected item(s)) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Interactive Delete Tool (`common.Interactive.deleteTool`; Delete clicked items) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Left Justify (`common.Control.leftJustify`; Left-justify fields and text items) | common/tool/actions.cpp | unassigned | none | not started |
| Center Justify (`common.Control.centerJustify`; Center-justify fields and text items) | common/tool/actions.cpp | unassigned | none | not started |
| Right Justify (`common.Control.rightJustify`; Right-justify fields and text items) | common/tool/actions.cpp | unassigned | none | not started |
| Expand All (`common.Control.expandAll`) | common/tool/actions.cpp | shell | none | not started |
| Collapse All (`common.Control.collapseAll`) | common/tool/actions.cpp | shell | none | not started |
| Increment (`eeschema.Interactive.increment`; Increment the selected item(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Increment Primary (`eeschema.Interactive.incrementPrimary`; Increment the primary field of the selected item(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Decrement Primary (`eeschema.Interactive.decrementPrimary`; Decrement the primary field of the selected item(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Increment Secondary (`eeschema.Interactive.incrementSecondary`; Increment the secondary field of the selected item(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Decrement Secondary (`eeschema.Interactive.decrementSecondary`; Decrement the secondary field of the selected item(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Select Column(s) (`common.InteractiveSelection.SelectColumns`; Select complete column(s) containing the current selected cell(s)) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Select Row(s) (`common.InteractiveSelection.Rows`; Select complete row(s) containing the current selected cell(s)) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Select Table (`common.InteractiveSelection.SelectTable`; Select parent table of selected cell(s)) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Add Row Above (`common.TableEditor.addRowAbove`; Insert a new table row above the selected cell(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Add Row Below (`common.TableEditor.addRowBelow`; Insert a new table row below the selected cell(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Add Column Before (`common.TableEditor.addColBefore`; Insert a new table column before the selected cell(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Add Column After (`common.TableEditor.addColAfter`; Insert a new table column after the selected cell(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Delete Row(s) (`common.TableEditor.deleteRows`; Delete rows containing the currently selected cell(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Delete Column(s) (`common.TableEditor.deleteColumns`; Delete columns containing the currently selected cell(s)) | common/tool/actions.cpp | unassigned | none | not started |
| Merge Cells (`common.TableEditor.mergeCells`; Turn selected table cells into a single cell) | common/tool/actions.cpp | unassigned | none | not started |
| Unmerge Cells (`common.TableEditor.unmergeCell`; Turn merged table cells back into separate cells.) | common/tool/actions.cpp | unassigned | none | not started |
| Edit Table... (`pcbnew.TableEditor.editTable`; key Ctrl+E) | common/tool/actions.cpp | unassigned | none | not started |
| Export Table to CSV (`common.TableEditor.exportTableCSV`; Export table contents to CSV file with resolved text variables) | common/tool/actions.cpp | unassigned | none | not started |
| `common.Control.activatePointEditor` (internal event, no label) | common/tool/actions.cpp | unassigned | none | not started |
| Keep Arc Center, Adjust Radius (`pcbnew.PointEditor.arcKeepCenter`; Switch arc editing mode to keep center, adjust radius and endpoints) | common/tool/actions.cpp | pcb-edit | none | not started |
| Keep Arc Endpoints or Direction of Starting Point (`pcbnew.PointEditor.arcKeepEndpoint`; Switch arc editing mode to keep endpoints, or to keep direction of the other point) | common/tool/actions.cpp | pcb-edit | none | not started |
| Keep Arc Radius and Center, adjust angle (`pcbnew.PointEditor.arcKeepRadius`; Switch arc editing mode to maintaining radius when endpoint are moved) | common/tool/actions.cpp | pcb-edit | none | not started |
| Cycle Arc Editing Mode (`common.Interactive.cycleArcEditMode`; key Ctrl+ ; Switch to a different method of editing arcs) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Search (`common.Interactive.search`; key Ctrl+G; Show/hide the search panel) | common/tool/actions.cpp | unassigned | none | not started |
| Find (`common.Interactive.find`; key Ctrl+F) | common/tool/actions.cpp | unassigned | none | not started |
| Find and Replace (`common.Interactive.findAndReplace`; key Ctrl+Alt+F) | common/tool/actions.cpp | unassigned | none | not started |
| Find Next (`common.Interactive.findNext`; key F3) | common/tool/actions.cpp | unassigned | none | not started |
| Find Previous (`common.Interactive.findPrevious`; key Shift+static_cast<int>( WXK_F3 )) | common/tool/actions.cpp | unassigned | none | not started |
| Find Next Marker (`common.Interactive.findNextMarker`; key Ctrl+Shift+static_cast<int>( WXK_F3 )) | common/tool/actions.cpp | unassigned | none | not started |
| Replace and Find Next (`common.Interactive.replaceAndFindNext`) | common/tool/actions.cpp | unassigned | none | not started |
| Replace All (`common.Interactive.replaceAll`) | common/tool/actions.cpp | unassigned | none | not started |
| `common.Control.updateFind` (internal event, no label) | common/tool/actions.cpp | unassigned | none | not started |
| Previous Marker (`common.Checker.prevMarker`) | common/tool/actions.cpp | drc, erc | none | not started |
| Next Marker (`common.Checker.nextMarker`) | common/tool/actions.cpp | drc, erc | none | not started |
| Exclude Marker (`common.Checker.excludeMarker`; Mark current violation in Checker window as an exclusion) | common/tool/actions.cpp | drc, erc | none | not started |
| Refresh (`common.Control.zoomRedraw`; key F5) | common/tool/actions.cpp | canvas | none | not started |
| Zoom to Fit (`common.Control.zoomFitScreen`; key Home; Zoom to worksheet area if exists or edited object) | common/tool/actions.cpp | canvas | none | not started |
| Zoom to All Objects (`common.Control.zoomFitObjects`; key Ctrl+static_cast<int>( WXK_HOME ); Zoom to all objects on screen) | common/tool/actions.cpp | canvas | none | not started |
| Zoom to Selected Objects (`common.Control.zoomFitSelection`; Zoom to items currently selected) | common/tool/actions.cpp | canvas | none | not started |
| Zoom In at Cursor (`common.Control.zoomIn`; key F1) | common/tool/actions.cpp | canvas | none | not started |
| Zoom Out at Cursor (`common.Control.zoomOut`; key F2) | common/tool/actions.cpp | canvas | none | not started |
| Zoom In (`common.Control.zoomInCenter`) | common/tool/actions.cpp | canvas | none | not started |
| Zoom Out (`common.Control.zoomOutCenter`) | common/tool/actions.cpp | canvas | none | not started |
| Zoom In Horizontally (`common.Control.zoomInHorizontally`; Zoom in horizontally the plot area) | common/tool/actions.cpp | canvas | none | not started |
| Zoom Out Horizontally (`common.Control.zoomOutHorizontally`; Zoom out horizontally the plot area) | common/tool/actions.cpp | canvas | none | not started |
| Zoom In Vertically (`common.Control.zoomInVertically`; Zoom in vertically the plot area) | common/tool/actions.cpp | canvas | none | not started |
| Zoom Out Vertically (`common.Control.zoomOutVertically`; Zoom out vertically the plot area) | common/tool/actions.cpp | canvas | none | not started |
| Center on Cursor (`common.Control.zoomCenter`; key F4) | common/tool/actions.cpp | canvas | none | not started |
| Zoom to Selection Area (`common.Control.zoomTool`; key Ctrl+static_cast<int>( WXK_F5 ); Zoom to an area selection created by a mouse drag) | common/tool/actions.cpp | canvas | none | not started |
| Undo Last Zoom (`common.Control.undoZoom`; Return zoom to level prior to last zoom action) | common/tool/actions.cpp | canvas | none | not started |
| Redo Last Zoom (`common.Control.redoZoom`; Return zoom to level prior to last zoom undo) | common/tool/actions.cpp | canvas | none | not started |
| `common.Control.zoomPreset` (internal event, no label) | common/tool/actions.cpp | canvas | none | not started |
| `common.Control.centerContents` (internal event, no label) | common/tool/actions.cpp | canvas | none | not started |
| Pan to Center Selected Objects (`common.Control.centerSelection`) | common/tool/actions.cpp | canvas | none | not started |
| Cursor Up (`common.Control.cursorUp`; key Up) | common/tool/actions.cpp | canvas | none | not started |
| Cursor Down (`common.Control.cursorDown`; key Down) | common/tool/actions.cpp | canvas | none | not started |
| Cursor Left (`common.Control.cursorLeft`; key Left) | common/tool/actions.cpp | canvas | none | not started |
| Cursor Right (`common.Control.cursorRight`; key Right) | common/tool/actions.cpp | canvas | none | not started |
| Cursor Up Fast (`common.Control.cursorUpFast`; key Ctrl+static_cast<int>( WXK_UP )) | common/tool/actions.cpp | canvas | none | not started |
| Cursor Down Fast (`common.Control.cursorDownFast`; key Ctrl+static_cast<int>( WXK_DOWN )) | common/tool/actions.cpp | canvas | none | not started |
| Cursor Left Fast (`common.Control.cursorLeftFast`; key Ctrl+static_cast<int>( WXK_LEFT )) | common/tool/actions.cpp | canvas | none | not started |
| Cursor Right Fast (`common.Control.cursorRightFast`; key Ctrl+static_cast<int>( WXK_RIGHT )) | common/tool/actions.cpp | canvas | none | not started |
| Click (`common.Control.cursorClick`; key Return; Performs left mouse button click) | common/tool/actions.cpp | canvas | none | not started |
| Double-click (`common.Control.cursorDblClick`; key End; Performs left mouse button double-click) | common/tool/actions.cpp | canvas | none | not started |
| `common.Control.refreshPreview` (internal event, no label) | common/tool/actions.cpp | canvas | none | not started |
| Pin Library (`common.Control.pinLibrary`; Keep the library at the top of the list) | common/tool/actions.cpp | editors | none | not started |
| Unpin Library (`common.Control.unpinLibrary`; No longer keep the library at the top of the list) | common/tool/actions.cpp | editors | none | not started |
| Library Tree (`common.Control.showLibraryTree`) | common/tool/actions.cpp | editors | none | not started |
| Hide Library Tree (`common.Control.hideLibraryTree`) | common/tool/actions.cpp | editors | none | not started |
| Focus Library Tree Search Field (`common.Control.libraryTreeSearch`; key Ctrl+L) | common/tool/actions.cpp | editors | none | not started |
| Pan Up (`common.Control.panUp`; key Shift+static_cast<int>( WXK_UP )) | common/tool/actions.cpp | canvas | none | not started |
| Pan Down (`common.Control.panDown`; key Shift+static_cast<int>( WXK_DOWN )) | common/tool/actions.cpp | canvas | none | not started |
| Pan Left (`common.Control.panLeft`; key Shift+static_cast<int>( WXK_LEFT )) | common/tool/actions.cpp | canvas | none | not started |
| Pan Right (`common.Control.panRight`; key Shift+static_cast<int>( WXK_RIGHT )) | common/tool/actions.cpp | canvas | none | not started |
| Switch to Fast Grid 1 (`common.Control.gridFast1`; key Alt+1) | common/tool/actions.cpp | canvas | none | not started |
| Switch to Fast Grid 2 (`common.Control.gridFast2`; key Alt+2) | common/tool/actions.cpp | canvas | none | not started |
| Cycle Fast Grid (`common.Control.gridFastCycle`; key Alt+4) | common/tool/actions.cpp | canvas | none | not started |
| Switch to Next Grid (`common.Control.gridNext`; key N) | common/tool/actions.cpp | canvas | none | not started |
| Switch to Previous Grid (`common.Control.gridPrev`; key Shift+N) | common/tool/actions.cpp | canvas | none | not started |
| Grid Origin (`common.Control.gridSetOrigin`; Place the grid origin point) | common/tool/actions.cpp | canvas | none | not started |
| Reset Grid Origin (`common.Control.gridResetOrigin`) | common/tool/actions.cpp | canvas | none | not started |
| `common.Control.gridPreset` (internal event, no label) | common/tool/actions.cpp | canvas | none | not started |
| Show Grid (`common.Control.toggleGrid`; Display background grid in the edit window) | common/tool/actions.cpp | canvas | none | not started |
| Grid Overrides (`common.Control.toggleGridOverrides`; key Ctrl+Shift+G; Enables item-specific grids that override the current grid) | common/tool/actions.cpp | canvas | none | not started |
| Edit Grids... (`common.Control.editGrids`; Edit grid definitions) | common/tool/actions.cpp | canvas | none | not started |
| Grid Origin... (`common.Control.editGridOrigin`; Set the grid origin point) | common/tool/actions.cpp | canvas | none | not started |
| Inches (`common.Control.imperialUnits`) | common/tool/actions.cpp | shell | none | not started |
| Mils (`common.Control.mils`) | common/tool/actions.cpp | shell | none | not started |
| Millimeters (`common.Control.metricUnits`) | common/tool/actions.cpp | shell | none | not started |
| `common.Control.updateUnits` (internal event, no label) | common/tool/actions.cpp | shell | none | not started |
| `common.Control.updatePreferences` (internal event, no label) | common/tool/actions.cpp | shell | none | not started |
| Select Columns... (`common.Control.selectColumns`) | common/tool/actions.cpp | unassigned | none | not started |
| Switch units (`common.Control.toggleUnits`; key Ctrl+U; Switch between imperial and metric units) | common/tool/actions.cpp | shell | none | not started |
| Polar Coordinates (`common.Control.togglePolarCoords`; Switch between polar and cartesian coordinate systems) | common/tool/actions.cpp | shell | none | not started |
| Reset Local Coordinates (`common.Control.resetLocalCoords`; key  ) | common/tool/actions.cpp | canvas | none | not started |
| Always Show Crosshairs (`common.Control.toggleCursor`; Display crosshairs even when not drawing objects) | common/tool/actions.cpp | canvas | none | not started |
| Small crosshairs (`common.Control.cursorSmallCrosshairs`; Use small crosshairs aligned at 0 and 90 degrees) | common/tool/actions.cpp | canvas | none | not started |
| Full-Window Crosshairs (`common.Control.cursorFullCrosshairs`; Display full-window crosshairs aligned at 0 and 90 degrees) | common/tool/actions.cpp | canvas | none | not started |
| 45 Degree Crosshairs (`common.Control.cursor45Crosshairs`; Display full-window crosshairs aligned at 45 and 135 degrees) | common/tool/actions.cpp | canvas | none | not started |
| Inactive Layer View Mode (`common.Control.highContrastMode`; Toggle inactive layers between normal and dimmed) | common/tool/actions.cpp | pcb-scene | none | not started |
| Inactive Layer View Mode (3-state) (`common.Control.highContrastModeCycle`; key H; Cycle inactive layers between normal, dimmed, and hidden) | common/tool/actions.cpp | pcb-scene | none | not started |
| Draw Bounding Boxes (`common.Control.toggleBoundingBoxes`) | common/tool/actions.cpp | canvas | none | not started |
| Select item(s) (`common.InteractiveSelection.selectionTool`) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Measure Tool (`common.Interactive.measureTool`; key Ctrl+Shift+M; Interactively measure distance between points) | common/tool/actions.cpp | unassigned | none | not started |
| `common.InteractivePicker.pickerTool` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| `common.InteractivePicker.pickerSubTool` (internal event, no label) | common/tool/actions.cpp | pcb-edit, sch-edit | none | not started |
| Switch to Project Manager (`common.Control.showProjectManager`; Show project window) | common/tool/actions.cpp | shell | none | not started |
| 3D Viewer (`common.Control.show3DViewer`; key Alt+3; Show 3D viewer window) | common/tool/actions.cpp | w5:3d-viewer | none | not started |
| Symbol Library Browser (`common.Control.showSymbolBrowser`) | common/tool/actions.cpp | shell | none | not started |
| Symbol Editor (`common.Control.showSymbolEditor`; Create, delete and edit schematic symbols) | common/tool/actions.cpp | editors | none | not started |
| Footprint Library Browser (`common.Control.showFootprintBrowser`) | common/tool/actions.cpp | shell | none | not started |
| Footprint Editor (`common.Control.showFootprintEditor`; Create, delete and edit board footprints) | common/tool/actions.cpp | editors | none | not started |
| Calculator Tools (`common.Control.showCalculatorTools`; Run component calculations, track width calculations, etc.) | common/tool/actions.cpp | w5:calculators | none | not started |
| Properties (`common.Control.showProperties`; Show/hide the properties manager) | common/tool/actions.cpp | unassigned | none | not started |
| Show Datasheet (`common.Control.showDatasheet`; key D; Open the datasheet in a browser) | common/tool/actions.cpp | unassigned | none | not started |
| Update PCB from Schematic... (`common.Control.updatePcbFromSchematic`; key F8; Update PCB with changes made to schematic) | common/tool/actions.cpp | sch-edit | kicad-cli pcb drc --schematic-parity | not started |
| Update Schematic from PCB... (`common.Control.updateSchematicFromPCB`; Update schematic with changes made to PCB) | common/tool/actions.cpp | unassigned | none | not started |
| Preferences... (`common.SuiteControl.openPreferences`; key Ctrl+,; Show preferences for all open tools) | common/tool/actions.cpp | shell | none | not started |
| Configure Paths... (`common.SuiteControl.configurePaths`; Edit path configuration environment variables) | common/tool/actions.cpp | project-io | none | not started |
| Manage Symbol Libraries... (`common.SuiteControl.showSymbolLibTable`; Edit the global and project symbol library lists) | common/tool/actions.cpp | project-io | none | not started |
| Manage Footprint Libraries... (`common.SuiteControl.showFootprintLibTable`; Edit the global and project footprint library lists) | common/tool/actions.cpp | project-io | none | not started |
| Manage Design Block Libraries... (`common.SuiteControl.showDesignBLockLibTable`; Edit the global and project design block library lists) | common/tool/actions.cpp | project-io | none | not started |
| Getting Started with KiCad (`common.SuiteControl.gettingStarted`; Open "Getting Started in KiCad" guide for beginners) | common/tool/actions.cpp | unassigned | none | not started |
| Help (`common.SuiteControl.help`; Open product documentation in a web browser) | common/tool/actions.cpp | unassigned | none | not started |
| About KiCad (`common.SuiteControl.about`) | common/tool/actions.cpp | unassigned | none | not started |
| List Hotkeys... (`common.SuiteControl.listHotKeys`; key Ctrl+static_cast<int>( WXK_F1 ); Displays current hotkeys table and corresponding commands) | common/tool/actions.cpp | engine-core | none | not started |
| Get Involved (`common.SuiteControl.getInvolved`; Open "Contribute to KiCad" in a web browser) | common/tool/actions.cpp | unassigned | none | not started |
| Donate (`common.SuiteControl.donate`; Open "Donate to KiCad" in a web browser) | common/tool/actions.cpp | unassigned | none | not started |
| Report Bug (`common.SuiteControl.reportBug`; Report a problem with KiCad) | common/tool/actions.cpp | unassigned | none | not started |
| `common.Control.ddaddLibrary` (internal event, no label) | common/tool/actions.cpp | editors | none | not started |
| Refresh Plugins (`common.API.pluginsReload`; Reload all python plugins and refresh plugin menus) | common/tool/actions.cpp | w5:ipc-api | none | not started |
| Embedded Files (`common.Embed.embededFile`; Manage embedded files) | common/tool/actions.cpp | unassigned | none | not started |
| Remove File (`common.Embed.removeFile`; Remove an embedded file) | common/tool/actions.cpp | unassigned | none | not started |
| Extract File (`common.Embed.extractFile`; Extract an embedded file) | common/tool/actions.cpp | unassigned | none | not started |
