# Actions: schematic editor, symbol editor and simulator

Part of [docs/parity.md](../parity.md). Every `TOOL_ACTION` in `eeschema/tools/sch_actions.cpp`: name, default key, scope, tooltip. 226 rows.

| Feature | KiCad source | Kelvin stream | Oracle | Status |
| --- | --- | --- | --- | --- |
| Electrical Rules Checker (`eeschema.InspectionTool.runERC`; Show the electrical rules checker window) | eeschema/tools/sch_actions.cpp | erc | kicad-cli sch erc --format json | not started |
| Symbol Checker (`eeschema.InspectionTool.checkSymbol`; Show the symbol checker window) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Compare Symbol with Library (`eeschema.InspectionTool.diffSymbol`; Show differences between schematic symbol and its library equivalent) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Show Bus Syntax Help (`eeschema.InspectionTool.showBusSyntaxHelp`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Simulator (`eeschema.EditorControl.showSimulator`; Show simulation window for running SPICE or IBIS simulations.) | eeschema/tools/sch_actions.cpp | w5:spice | none | not started |
| Create Corner (`eeschema.PointEditor.addCorner`) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Remove Corner (`eeschema.PointEditor.removeCorner`) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Select Node (`eeschema.InteractiveSelection.SelectNode`; key Alt+3; Select a connection item under the cursor) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Select/Expand Connection (`eeschema.InteractiveSelection.SelectConnection`; key Ctrl+4; Selects a connection or expands an existing selection to pins, symbols, or entire connections) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| `eeschema.InteractiveSelection.SyncSelection` (internal event, no label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Design Blocks (`eeschema.SchDesignBlockControl.showDesignBlockPanel`; Show/hide design blocks library) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Remote Symbols (`eeschema.RemoteSymbols.showPanel`; Show/hide the remote symbol panel) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Save Current Sheet as Design Block... (`eeschema.SchDesignBlockControl.saveSheetAsDesignBlock`; Create a new design block from the current sheet) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Save Selection as Design Block... (`eeschema.SchDesignBlockControl.saveSelectionAsDesignBlock`; Create a new design block from the current selection) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Update Design Block from Current Sheet (`eeschema.SchDesignBlockControl.updateDesignBlockFromSheet`; Set design block schematic to current sheet) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Update Design Block from Selection (`eeschema.SchDesignBlockControl.updateDesignBlockFromSelection`; Set design block schematic to current selection) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Delete Design Block (`eeschema.SchDesignBlockControl.deleteDesignBlock`; Remove the selected design block from its library) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Properties... (`eeschema.SchDesignBlockControl.editDesignBlockProperties`; Edit properties of design block) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Save Library As... (`eeschema.SymbolLibraryControl.saveLibraryAs`; key Ctrl+Shift+S; Save the current library to a new file) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| New Symbol... (`eeschema.SymbolLibraryControl.newSymbol`; key Ctrl+N; Create a new symbol in an existing library) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Derive from Existing Symbol... (`eeschema.SymbolLibraryControl.deriveFromExistingSymbol`; Create a new symbol, derived from an existing symbol) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Edit Symbol (`eeschema.SymbolLibraryControl.editSymbol`; Show selected symbol on editor canvas) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Duplicate Symbol (`eeschema.SymbolLibraryControl.duplicateSymbol`) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Rename Symbol... (`eeschema.SymbolLibraryControl.renameFootprint`) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Save As... (`eeschema.SymbolLibraryControl.saveSymbolAs`; Save the current symbol to a different library or name) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Save Copy As... (`eeschema.SymbolLibraryControl.saveSymbolCopyAs`; Save a copy of the current symbol to a different library or name) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Delete Symbol (`eeschema.SymbolLibraryControl.deleteSymbol`; Remove the selected symbol from its library) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Cut (`eeschema.SymbolLibraryControl.cutSymbol`) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Copy (`eeschema.SymbolLibraryControl.copySymbol`) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Paste Symbol (`eeschema.SymbolLibraryControl.pasteSymbol`) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Import Symbol... (`eeschema.SymbolLibraryControl.importSymbol`; Import a symbol to the current library) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Export... (`eeschema.SymbolLibraryControl.exportSymbol`; Export a symbol to a new library file) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Update Symbol Fields... (`eeschema.SymbolLibraryControl.updateSymbolFields`; Update symbol to match changes made in parent symbol) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Flatten Symbol (`eeschema.SymbolLibraryControl.flattenSymbol`; Remove inheritance from symbol) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Bulk Edit Symbol Fields... (`eeschema.SymbolLibraryControl.showLibraryFieldsTable`; Edit a table of fields from all symbols in the library) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Bulk Edit Related Symbol Fields... (`eeschema.SymbolLibraryControl.showRelatedLibraryFieldsTable`; Edit a table of fields from all symbols related to the selected symbol) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Add Symbol to Schematic (`eeschema.SymbolLibraryControl.addSymbolToSchematic`; Add the current symbol to the schematic) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Show Pin Electrical Types (`eeschema.SymbolLibraryControl.showElectricalTypes`; Annotate pins with their electrical types) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Show Pin Numbers (`eeschema.SymbolLibraryControl.showPinNumbers`; Annotate pins with their numbers) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Export View as PNG... (`eeschema.SymbolLibraryControl.exportSymbolView`; Create PNG file from the current view) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Export Symbol as SVG... (`eeschema.SymbolLibraryControl.exportSymbolAsSVG`; Create SVG file from the current symbol) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Synchronized Pins Mode (`eeschema.SymbolLibraryControl.toggleSyncedPinsMode`; Synchronized Pins Mode When enabled propagates all changes (except pin numbers) to other units. Enabled by default for multiunit parts with interchangeable units.) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Show Hidden Pins (`eeschema.SymbolLibraryControl.showHiddenPins`) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Show Hidden Fields (`eeschema.SymbolLibraryControl.showHiddenFields`) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Display previous symbol (`eeschema.SymbolLibraryControl.previousSymbol`) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Display next symbol (`eeschema.SymbolLibraryControl.nextSymbol`) | eeschema/tools/sch_actions.cpp | editors | kicad-cli sym upgrade / sym export svg (symbol files) | not started |
| Draw Pins (`eeschema.SymbolDrawing.placeSymbolPin`; key P) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Draw Text (`eeschema.SymbolDrawing.placeSymbolText`) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Draw Text Boxes (`eeschema.SymbolDrawing.drawSymbolTextBox`) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Draw Lines (`eeschema.SymbolDrawing.drawSymbolLines`; Draw connected graphic lines) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Draw Polygons (`eeschema.SymbolDrawing.drawSymbolPolygon`) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Move Symbol Anchor (`eeschema.SymbolDrawing.placeSymbolAnchor`) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Push Pin Length (`eeschema.PinEditing.pushPinLength`; Copy pin length to other pins in symbol) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Push Pin Name Size (`eeschema.PinEditing.pushPinNameSize`; Copy pin name size to other pins in symbol) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Push Pin Number Size (`eeschema.PinEditing.pushPinNumSize`; Copy pin number size to other pins in symbol) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Place Symbols (`eeschema.InteractiveDrawing.placeSymbol`; key A) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Place Next Symbol Unit (`eeschema.InteractiveDrawing.placeNextSymbolUnit`; Place the next unit of the current symbol that is missing from the schematic) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Place Power Symbols (`eeschema.InteractiveDrawing.placePowerSymbol`; key P) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Place Design Block (`eeschema.InteractiveDrawing.placeDesignBlock`; key Shift+B; Add selected design block to current sheet) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Place Linked Design Block (`eeschema.InteractiveDrawing.placeLinkedDesignBlock`; Place design block linked to selected group) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Save to Linked Design Block (`eeschema.InteractiveDrawing.saveToLinkedDesignBlock`; Save selected group to linked design block) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Place No Connect Flags (`eeschema.InteractiveDrawing.placeNoConnect`; key Q) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Place Junctions (`eeschema.InteractiveDrawing.placeJunction`; key J) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Place Wire to Bus Entries (`eeschema.InteractiveDrawing.placeBusWireEntry`; key Z) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Place Net Labels (`eeschema.InteractiveDrawing.placeLabel`; key L) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Place Directive Labels (`eeschema.InteractiveDrawing.placeClassLabel`) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Place Hierarchical Labels (`eeschema.InteractiveDrawing.placeHierarchicalLabel`; key H) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Draw Hierarchical Sheets (`eeschema.InteractiveDrawing.drawSheet`; key S) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Draw Sheet from File (`eeschema.InteractiveDrawing.drawSheetFromFile`; Copy sheet into project and draw on current sheet) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Sheet from Design Block (`eeschema.InteractiveDrawing.drawSheetFromDesignBlock`; Copy design block into project as a sheet on current sheet) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Place Pins from Sheet (`eeschema.InteractiveDrawing.placeSheetPin`; Add sheet pins from existing hierarchical labels found on that sheet) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Autoplace All Sheet Pins (`eeschema.InteractiveDrawing.autoplaceAllSheetPins`; Imports and auto places all sheet pins) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Sync Selected Sheet Pins... (`eeschema.InteractiveDrawing.syncSheetPins`; Synchronize selected sheet pins and hierarchical labels) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Sync All Sheet Pins... (`eeschema.InteractiveDrawing.syncAllSheetsPins`; Synchronize all sheet pins and hierarchical labels) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Import Sheet... (`eeschema.InteractiveDrawing.importSheet`; Import sheet into project) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Place Global Labels (`eeschema.InteractiveDrawing.placeGlobalLabel`; key Ctrl+L) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Draw Text (`eeschema.InteractiveDrawing.placeSchematicText`; key T) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Text Boxes (`eeschema.InteractiveDrawing.drawTextBox`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Tables (`eeschema.InteractiveDrawing.drawTable`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Rectangles (`eeschema.InteractiveDrawing.drawRectangle`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Circles (`eeschema.InteractiveDrawing.drawCircle`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Arcs (`eeschema.InteractiveDrawing.drawArc`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Bezier Curve (`eeschema.InteractiveDrawing.drawBezier`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Place Images (`eeschema.InteractiveDrawing.placeImage`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Rule Areas (`eeschema.InteractiveDrawing.drawRuleArea`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Delete Last Point (`eeschema.InteractiveDrawing.deleteLastPoint`; scope context; Delete the last point added to the current item) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Close Outline (`eeschema.InteractiveDrawing.closeOutline`; scope context; Close the in-progress outline) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Repeat Last Item (`eeschema.InteractiveEdit.repeatDrawItem`; key Insert; Duplicates the last drawn item) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Rotate Clockwise (`eeschema.InteractiveEdit.rotateCW`; key Shift+R) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Rotate Counterclockwise (`eeschema.InteractiveEdit.rotateCCW`; key R) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Mirror Vertically (`eeschema.InteractiveEdit.mirrorV`; key Y; Flips selected item(s) from top to bottom) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Mirror Horizontally (`eeschema.InteractiveEdit.mirrorH`; key X; Flips selected item(s) from left to right) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Swap (`eeschema.InteractiveEdit.swap`; key Alt+S; Swap positions of selected items) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Swap Pins (`eeschema.InteractiveEdit.swapPins`; Swap the selected symbol pins' positions) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Swap Pin Labels (`eeschema.InteractiveEdit.swapPinLabels`; Swap the labels attached to selected pins) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Swap Unit Labels (`eeschema.InteractiveEdit.swapUnitLabels`; Swap labels between selected units) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Properties... (`eeschema.InteractiveEdit.properties`; key E) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Edit Reference Designator... (`eeschema.InteractiveEdit.editReference`; key U) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Edit Value... (`eeschema.InteractiveEdit.editValue`; key V) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Edit Footprint... (`eeschema.InteractiveEdit.editFootprint`; key F) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Autoplace Fields (`eeschema.InteractiveEdit.autoplaceFields`; key O; Runs the automatic placement algorithm on the symbol's (or sheet's) fields) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Change Symbols... (`eeschema.InteractiveEdit.changeSymbols`; Assign different symbols from the library) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Update Symbols from Library... (`eeschema.InteractiveEdit.updateSymbols`; Update symbols to include any changes from the library) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Change Symbol... (`eeschema.InteractiveEdit.changeSymbol`; Assign a different symbol from the library) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Update Symbol... (`eeschema.InteractiveEdit.updateSymbol`; Update symbol to include any changes from the library) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Assign Netclass... (`eeschema.InteractiveEdit.assignNetclass`; Assign a netclass to nets matching a pattern) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Find in Net Navigator (`eeschema.InteractiveEdit.findNetInInspector`; Locate the selected net in the net navigator) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Cycle Body Style (`eeschema.InteractiveEdit.toggleDeMorgan`; Switch between De Morgan (or other) representations) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Change to Label (`eeschema.InteractiveEdit.toLabel`; Change existing item to a label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Change to Directive Label (`eeschema.InteractiveEdit.toCLabel`; Change existing item to a directive label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Change to Hierarchical Label (`eeschema.InteractiveEdit.toHLabel`; Change existing item to a hierarchical label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Change to Global Label (`eeschema.InteractiveEdit.toGLabel`; Change existing item to a global label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Change to Text (`eeschema.InteractiveEdit.toText`; Change existing item to a text comment) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Change to Text Box (`eeschema.InteractiveEdit.toTextBox`; Change existing item to a text box) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Cleanup Sheet Pins (`eeschema.InteractiveEdit.cleanupSheetPins`; Delete unreferenced sheet pins) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Edit Text & Graphics Properties... (`eeschema.InteractiveEdit.editTextAndGraphics`; Edit text and graphics properties globally across schematic) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Symbol Properties... (`eeschema.InteractiveEdit.symbolProperties`) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Pin Table... (`eeschema.InteractiveEdit.pinTable`; Displays pin table for bulk editing of pins) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Convert Stacked Pins (`eeschema.InteractiveEdit.convertStackedPins`; Convert multiple pins at the same location to a single pin with stacked notation) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Explode Stacked Pin (`eeschema.InteractiveEdit.explodeStackedPin`; Convert a pin with stacked notation to multiple individual pins) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Break (`eeschema.InteractiveEdit.breakWire`; Divide into connected segments) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Slice (`eeschema.InteractiveEdit.slice`; Divide into unconnected segments) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| `eeschema.EditorControl.restartMove` (internal event, no label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Highlight Net (`eeschema.EditorControl.highlightNet`; key `; Highlight net under cursor) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| Clear Net Highlighting (`eeschema.EditorControl.clearHighlight`; key ~; Clear any existing net highlighting) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| `eeschema.EditorControl.updateNetHighlighting` (internal event, no label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Highlight Nets (`eeschema.EditorControl.highlightNetTool`; Highlight wires and pins of a net) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| Net Navigator (`eeschema.EditorControl.showNetNavigator`; Show/hide the net navigator) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Edit with Symbol Editor (`eeschema.EditorControl.editWithSymbolEditor`; key Ctrl+E; Open the selected symbol in the Symbol Editor) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Exclude from Bill of Materials (`eeschema.EditorControl.setExcludeFromBOM`; Set the exclude from bill of materials attribute) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Exclude from Simulation (`eeschema.EditorControl.setExcludeFromSimulation`; Set the exclude from simulation attribute) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Exclude from Board (`eeschema.EditorControl.setExcludeFromBoard`; Set the exclude from board attribute) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Exclude from Position Files (`eeschema.EditorControl.setExcludeFromPosFiles`; Set the exclude from position files attribute) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Do not Populate (`eeschema.EditorControl.setDNP`; Set the do not populate attribute) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Edit Library Symbol... (`eeschema.EditorControl.editLibSymbolWithSymbolEditor`; key Ctrl+Shift+E; Open the library symbol in the Symbol Editor) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Bulk Edit Symbol Fields... (`eeschema.EditorControl.editSymbolFields`; Edit a table of fields from all symbols in the schematic) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Bulk Edit Symbol Library Links... (`eeschema.EditorControl.editSymbolLibraryLinks`; Edit a table of links between schematic and library symbols) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Assign Footprints... (`eeschema.EditorControl.assignFootprints`; Run footprint assignment tool) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Import Footprint Assignments... (`eeschema.EditorControl.importFPAssignments`; Import symbol footprint assignments from .cmp file created by board editor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Annotate Schematic... (`eeschema.EditorControl.annotate`; Fill in schematic symbol reference designators) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Increment Annotations From... (`eeschema.EditorControl.incrementAnnotations`; Increment a subset of reference designators starting at a particular symbol) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Schematic Setup... (`eeschema.EditorControl.schematicSetup`; Edit schematic setup including annotation styles and electrical rules) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Edit Sheet Page Number... (`eeschema.EditorControl.editPageNumber`; Edit the page number of the current or selected sheet) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Rescue Symbols... (`eeschema.EditorControl.rescueSymbols`; Find old symbols in project and rename/rescue them) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Remap Legacy Library Symbols... (`eeschema.EditorControl.remapSymbols`; Remap library symbol references in legacy schematics to the symbol library table) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Next Net Item (`eeschema.EditorControl.nextNetItem`; key Tab; Select next item on the current net) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Previous Net Item (`eeschema.EditorControl.previousNetItem`; key Shift+static_cast<int>( WXK_TAB ); Select previous item on the current net) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Export Drawing to Clipboard (`eeschema.EditorControl.drawSheetOnClipboard`; Export drawing of current sheet to clipboard) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Import Graphics... (`eeschema.EditorControl.importGraphics`; key Ctrl+Shift+F; Import 2D drawing file) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Import Non-KiCad Schematic... (`eeschema.EditorControl.importNonKicadSchematic`; Replace current schematic sheet with one imported from another application) | eeschema/tools/sch_actions.cpp | w5:importers | none (kicad-cli has no schematic import) | not started |
| Switch to PCB Editor (`eeschema.EditorControl.showPcbNew`; Open PCB in board editor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Export Netlist... (`eeschema.EditorControl.exportNetlist`; Export file containing netlist in one of several formats) | eeschema/tools/sch_actions.cpp | sch-connectivity | kicad-cli sch export netlist | not started |
| Generate Bill of Materials... (`eeschema.EditorControl.generateBOM`; Generate a bill of materials for the current schematic) | eeschema/tools/sch_actions.cpp | fab | kicad-cli sch export bom | not started |
| Generate Legacy Bill of Materials... (`eeschema.EditorControl.generateBOMLegacy`; Generate a bill of materials for the current schematic (Legacy Generator)) | eeschema/tools/sch_actions.cpp | fab | kicad-cli sch export bom | not started |
| Generate Bill of Materials (External)... (`eeschema.EditorControl.generateBOMExternal`; Generate a bill of materials for the current schematic using external generator) | eeschema/tools/sch_actions.cpp | fab | kicad-cli sch export bom | not started |
| Export Symbols... (`eeschema.EditorControl.exportSymbolsToLibrary`; Add symbols from schematic to a new or an existing symbol library (does not remove other symbols from this library)) | eeschema/tools/sch_actions.cpp | editors | none | not started |
| Select on PCB (`eeschema.EditorControl.selectOnPCB`; Select corresponding items in PCB editor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Show Hidden Pins (`eeschema.EditorControl.showHiddenPins`) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| Show Hidden Fields (`eeschema.EditorControl.showHiddenFields`) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| Show Directive Labels (`eeschema.EditorControl.showDirectiveLabels`) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| Show ERC Warnings (`eeschema.EditorControl.showERCWarnings`; Show markers for electrical rules checker warnings) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| Show ERC Errors (`eeschema.EditorControl.showERCErrors`; Show markers for electrical rules checker errors) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| Show ERC Exclusions (`eeschema.EditorControl.showERCExclusions`; Show markers for excluded electrical rules checker violations) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| Mark items excluded from simulation (`eeschema.EditorControl.markSimExclusions`; Draw 'X's over items which have been excluded from simulation) | eeschema/tools/sch_actions.cpp | w5:spice | none | not started |
| Show OP Voltages (`eeschema.EditorControl.showOperatingPointVoltages`; Show operating point voltage data from simulation) | eeschema/tools/sch_actions.cpp | w5:spice | none | not started |
| Show OP Currents (`eeschema.EditorControl.showOperatingPointCurrents`; Show operating point current data from simulation) | eeschema/tools/sch_actions.cpp | w5:spice | none | not started |
| Show Pin Alternate Icons (`eeschema.EditorControl.togglePinAltIcons`; Show indicator icons for pins with alternate modes) | eeschema/tools/sch_actions.cpp | sch-scene | none | not started |
| Line Mode for Wires and Buses (`eeschema.EditorControl.lineModeFree`; Draw and drag at any angle) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Line Mode for Wires and Buses (`eeschema.EditorControl.lineModeOrthonal`; Constrain drawing and dragging to horizontal or vertical motions) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Line Mode for Wires and Buses (`eeschema.EditorControl.lineMode45`; Constrain drawing and dragging to horizontal, vertical, or 45-degree angle motions) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Line Mode for Wires and Buses (`eeschema.EditorControl.lineModeNext`; key Shift+static_cast<int>( WXK_SPACE ); Switch to next angle snapping mode) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| `eeschema.EditorControl.angleSnapModeChanged` (internal event, no label) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Annotate Automatically (`eeschema.EditorControl.annotateAutomatically`; Toggle automatic annotation of new symbols) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Previous Symbol Unit (`eeschema.EditorControl.previousUnit`; Open the previous unit of the symbol) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Next Symbol Unit (`eeschema.EditorControl.nextUnit`; Open the next unit of the symbol) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Change Sheet (`eeschema.NavigateTool.changeSheet`; scope context; Change to provided sheet's contents in the schematic editor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Enter Sheet (`eeschema.NavigateTool.enterSheet`; Display the selected sheet's contents in the schematic editor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Leave Sheet (`eeschema.NavigateTool.leaveSheet`; key Alt+static_cast<int>( WXK_BACK ); Display the parent sheet in the schematic editor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Navigate Up (`eeschema.NavigateTool.up`; key Alt+static_cast<int>( WXK_UP ); Navigate up one sheet in the hierarchy) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Navigate Back (`eeschema.NavigateTool.back`; key Alt+static_cast<int>( WXK_LEFT ); Move backward in sheet navigation history) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Navigate Forward (`eeschema.NavigateTool.forward`; key Alt+static_cast<int>( WXK_RIGHT ); Move forward in sheet navigation history) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Previous Sheet (`eeschema.NavigateTool.previous`; key Pageup; Move to previous sheet by number) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Next Sheet (`eeschema.NavigateTool.next`; key Pagedown; Move to next sheet by number) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Hierarchy Navigator (`eeschema.EditorTool.showHierarchy`; key Ctrl+H; Show/hide the schematic sheet hierarchy navigator) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Wires (`eeschema.InteractiveDrawingLineWireBus.drawWires`; key W) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Draw Buses (`eeschema.InteractiveDrawingLineWireBus.drawBuses`; key B) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Unfold from Bus (`eeschema.InteractiveDrawingLineWireBus.unfoldBus`; key C; Break a wire out of a bus) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Draw Lines (`eeschema.InteractiveDrawingLineWireBus.drawLines`; key I) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Undo Last Segment (`eeschema.InteractiveDrawingLineWireBus.undoLastSegment`; key Back; Walks the current line back one segment.) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Switch Segment Posture (`eeschema.InteractiveDrawingLineWireBus.switchPosture`; key /; Switches posture of the current segment.) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Move (`eeschema.InteractiveMove.move`; key M) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Drag (`eeschema.InteractiveMove.drag`; key G; Move items while keeping their connections) | eeschema/tools/sch_actions.cpp | sch-edit | none | not started |
| Align Items to Grid (`eeschema.AlignToGrid`) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Align to Top (`eeschema.Align.alignTop`; Aligns selected items to the top edge of the item under the cursor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Align to Bottom (`eeschema.Align.alignBottom`; Aligns selected items to the bottom edge of the item under the cursor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Align to Left (`eeschema.Align.alignLeft`; Aligns selected items to the left edge of the item under the cursor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Align to Right (`eeschema.Align.alignRight`; Aligns selected items to the right edge of the item under the cursor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Align to Horizontal Center (`eeschema.Align.alignCenterX`; Aligns selected items to the horizontal center of the item under the cursor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Align to Vertical Center (`eeschema.Align.alignCenterY`; Aligns selected items to the vertical center of the item under the cursor) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Save Current Sheet Copy As... (`eeschema.EditorControl.saveCurrSheetCopyAs`; Save a copy of the current sheet to another location or name) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| `eeschema.EditorControl.ddAppendFile` (internal event, no label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| `eeschema.EditorControl.ddAddImage` (internal event, no label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| `eeschema.EditorControl.ddImportGraphics` (internal event, no label) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| New Analysis Tab... (`eeschema.Simulation.newAnalysisTab`; key Ctrl+N; Create a new tab containing a simulation analysis) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Open Workbook... (`eeschema.Simulation.openWorkbook`; key Ctrl+O; Open a saved set of analysis tabs and settings) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Save Workbook (`eeschema.Simulation.saveWorkbook`; key Ctrl+S; Save the current set of analysis tabs and settings) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Save Workbook As... (`eeschema.Simulation.saveWorkbookAs`; key Ctrl+Shift+S; Save the current set of analysis tabs and settings to another location) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Export Current Plot as PNG... (`eeschema.Simulator.exportPNG`) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Export Current Plot as CSV... (`eeschema.Simulator.exportCSV`) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Export Current Plot to Clipboard (`eeschema.Simulator.exportToClipboard`) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Export Current Plot to Schematic (`eeschema.Simulator.exportPlotToSchematic`) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Show Simulation Side Panel (`eeschema.Simulator.toggleSimSidePanel`) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Show Simulation Console Panel (`eeschema.Simulator.toggleSimConsole`) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Show Legend (`eeschema.Simulator.toggleLegend`) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Dotted Current/Phase (`eeschema.Simulator.toggleDottedSecondary`; Draw secondary signal trace (current or phase) with a dotted line) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Dark Mode Plots (`eeschema.Simulator.toggleDarkModePlots`; Draw plots with a black background) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Edit Analysis Tab... (`eeschema.Simulation.simAnalysisProperties`; Edit the current analysis tab's SPICE command and plot setup) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Run Simulation (`eeschema.Simulation.runSimulation`; key R) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Stop Simulation (`eeschema.Simulation.stopSimulation`) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Probe Schematic... (`eeschema.Simulation.probe`; key Shift+P; Add a simulator probe) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Add Tuned Value... (`eeschema.Simulation.tune`; key Shift+T; Select a value to be tuned) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| User-defined Signals... (`eeschema.Simulation.editUserDefinedSignals`; Add, edit or delete user-defined simulation signals) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Show SPICE Netlist (`eeschema.Simulation.showNetlist`) | eeschema/tools/sch_actions.cpp | w5:spice | none (ngspice results compare to kicad-cli sch export netlist --format spice) | not started |
| Add Design Variant... (`eeschema.EditorControl.addVariant`; Add new design variant to the schematic.) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Remove Design Variant... (`eeschema.EditorControl.removeVariant`; Remove an existing design variant from the schematic.) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
| Edit Variant Description... (`eeschema.EditorControl.editVariantDescription`; Edit the description of an existing design variant.) | eeschema/tools/sch_actions.cpp | unassigned | none | not started |
