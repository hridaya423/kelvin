# Actions: PCB editor and footprint editor

Part of [docs/parity.md](../parity.md). Every `TOOL_ACTION` in `pcbnew/tools/pcb_actions.cpp`: name, default key, scope, tooltip. 353 rows.

Status, stream and note: set by the ledger run of 2026-11-17 and updated at 20:16 (method in [docs/progress/parity-ledger.md](../progress/parity-ledger.md)); a row is `done` only with a gate result in a progress file and code on `dev`.

| Feature | KiCad source | Kelvin stream | Size | Surface | Oracle | Status | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Create Polygon from Selection... (`pcbnew.Convert.convertToPoly`; Creates a graphic polygon from the selection) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Create Zone from Selection... (`pcbnew.Convert.convertToZone`; Creates a copper zone from the selection) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Create Rule Area from Selection... (`pcbnew.Convert.convertToKeepout`; Creates a rule area from the selection) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Create Lines from Selection... (`pcbnew.Convert.convertToLines`; Creates graphic lines from the selection) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Create Arc from Selection (`pcbnew.Convert.convertToArc`; Creates an arc from the selected line segment) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Create Tracks from Selection (`pcbnew.Convert.convertToTracks`; Creates tracks from the selected graphic lines) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Create Outsets from Selection... (`pcbnew.Convert.outsetItems`; Create outset lines from the selected item) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Draw Lines (`pcbnew.InteractiveDrawing.line`; key Ctrl+Shift+L) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Polygons (`pcbnew.InteractiveDrawing.graphicPolygon`; key Ctrl+Shift+P) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Rectangles (`pcbnew.InteractiveDrawing.rectangle`) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Circles (`pcbnew.InteractiveDrawing.circle`; key Ctrl+Shift+C) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Arcs (`pcbnew.InteractiveDrawing.arc`; key Ctrl+Shift+A) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Bezier Curve (`pcbnew.InteractiveDrawing.bezier`; key Ctrl+Shift+B) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Add Barcode (`pcbnew.InteractiveDrawing.barcode`; Add a barcode) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Add Board Characteristics (`pcbnew.InteractiveDrawing.placeCharacteristics`; Add a board characteristics table on a graphic layer) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Add Stackup Table (`pcbnew.InteractiveDrawing.placeStackup`; Add a board stackup table on a graphic layer) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Place Point (`pcbnew.InteractiveDrawing.placePoint`; Add reference/snap points) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Place Reference Images (`pcbnew.InteractiveDrawing.placeReferenceImage`; Add bitmap images to be used as reference (images will not be included in any output)) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Text (`pcbnew.InteractiveDrawing.text`; key Ctrl+Shift+T) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Text Boxes (`pcbnew.InteractiveDrawing.textbox`) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Tables (`pcbnew.InteractiveDrawing.drawTable`) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Increase Spacing (`pcbnew.lengthTuner.SpacingIncrease`; key 1; Increase tuning pattern spacing by one step.) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Decrease Spacing (`pcbnew.lengthTuner.SpacingDecrease`; key 2; Decrease tuning pattern spacing by one step.) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Increase Amplitude (`pcbnew.lengthTuner.AmplIncrease`; key 3; Increase tuning pattern amplitude by one step.) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Decrease Amplitude (`pcbnew.lengthTuner.AmplDecrease`; key 4; Decrease tuning pattern amplitude by one step.) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Draw Aligned Dimensions (`pcbnew.InteractiveDrawing.alignedDimension`) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Center Dimensions (`pcbnew.InteractiveDrawing.centerDimension`) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Radial Dimensions (`pcbnew.InteractiveDrawing.radialDimension`) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Orthogonal Dimensions (`pcbnew.InteractiveDrawing.orthogonalDimension`; key Ctrl+Shift+H) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Leaders (`pcbnew.InteractiveDrawing.leader`) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Filled Zones (`pcbnew.InteractiveDrawing.zone`; key Ctrl+Shift+Z) | pcbnew/tools/pcb_actions.cpp | zones | L | app | none | in progress |  |
| Place Vias (`pcbnew.InteractiveDrawing.via`; key Ctrl+Shift+X; Place free-standing vias) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Rule Areas (`pcbnew.InteractiveDrawing.ruleArea`; key Ctrl+Shift+K) | pcbnew/tools/pcb_actions.cpp | zones | M | app | none | in progress |  |
| Add a Zone Cutout (`pcbnew.InteractiveDrawing.zoneCutout`; key Shift+C; Add a cutout to an existing zone or rule area) | pcbnew/tools/pcb_actions.cpp | zones | M | app | none | in progress |  |
| Add a Similar Zone (`pcbnew.InteractiveDrawing.similarZone`; key Ctrl+Shift+.; Add a zone with the same settings as an existing zone) | pcbnew/tools/pcb_actions.cpp | zones | M | app | none | in progress |  |
| Import Graphics... (`pcbnew.InteractiveDrawing.placeImportedGraphics`; key Ctrl+Shift+F; Import 2D drawing file) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Place the Footprint Anchor (`pcbnew.InteractiveDrawing.setAnchor`; key Ctrl+Shift+N; Set the anchor point of the footprint) | pcbnew/tools/pcb_actions.cpp | footprint-editor | M | app | none | not started |  |
| Increase Line Width (`pcbnew.InteractiveDrawing.incWidth`; key Ctrl++; scope context) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Decrease Line Width (`pcbnew.InteractiveDrawing.decWidth`; key Ctrl+-; scope context) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Switch Arc Posture (`pcbnew.InteractiveDrawing.arcPosture`; key /; scope context) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Switch Dimension Arrows (`pcbnew.InteractiveDrawing.changeDimensionArrows`; scope context; Switch between inward and outward dimension arrows) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Snap to Objects on the Active Layer Only (`common.Control.magneticSnapActiveLayer`; Enables snapping to objects on the active layer only) | pcbnew/tools/pcb_actions.cpp | app-tools | S | app | none | in progress | was `canvas` (merged) |
| Snap to Objects on All Layers (`common.Control.magneticSnapAllLayers`; Enables snapping to objects on all visible layers) | pcbnew/tools/pcb_actions.cpp | app-tools | S | app | none | in progress | was `canvas` (merged) |
| Toggle Snapping Between Active and All Layers (`common.Control.magneticSnapToggle`; key Shift+S; Toggles between snapping on all visible layers and only the active area) | pcbnew/tools/pcb_actions.cpp | app-tools | S | app | none | in progress | was `canvas` (merged) |
| Delete Last Point (`pcbnew.InteractiveDrawing.deleteLastPoint`; key Back; scope context; Delete the last point added to the current item) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Close Outline (`pcbnew.InteractiveDrawing.closeOutline`; scope context; Close the in progress outline) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Design Rules Checker (`pcbnew.DRCTool.runDRC`; Show the design rules checker window) | pcbnew/tools/pcb_actions.cpp | drc | S | engine | kicad-cli pcb drc --format json | in progress |  |
| Place Design Block (`pcbnew.InteractiveDrawing.placeDesignBlock`; key Shift+B; Add selected design block to current board) | pcbnew/tools/pcb_actions.cpp | design-blocks | M | app | none | not started |  |
| Place Linked Design Block (`pcbnew.InteractiveDrawing.placeLinkedDesignBlock`; Place design block linked to selected group) | pcbnew/tools/pcb_actions.cpp | design-blocks | M | app | none | not started |  |
| Apply Design Block Layout (`pcbnew.InteractiveDrawing.applyDesignBlockLayout`; Apply linked design block layout to selected group) | pcbnew/tools/pcb_actions.cpp | design-blocks | S | engine | none | not started |  |
| Save to Linked Design Block (`pcbnew.InteractiveDrawing.saveToLinkedDesignBlock`; Save selected group to linked design block) | pcbnew/tools/pcb_actions.cpp | design-blocks | S | engine | none | not started |  |
| Design Blocks (`pcbnew.PcbDesignBlockControl.showDesignBlockPanel`; Show/hide design blocks library) | pcbnew/tools/pcb_actions.cpp | design-blocks | S | engine | none | not started |  |
| Save Board as Design Block... (`pcbnew.PcbDesignBlockControl.saveBoardAsDesignBlock`; Create a new design block from the current board) | pcbnew/tools/pcb_actions.cpp | design-blocks | S | engine | none | not started |  |
| Save Selection as Design Block... (`pcbnew.PcbDesignBlockControl.saveSelectionAsDesignBlock`; Create a new design block from the current selection) | pcbnew/tools/pcb_actions.cpp | design-blocks | S | engine | none | not started |  |
| Update Design Block from Board (`pcbnew.PcbDesignBlockControl.updateDesignBlockFromBoard`; Set design block layout to current board) | pcbnew/tools/pcb_actions.cpp | design-blocks | S | engine | none | not started |  |
| Update Design Block from Selection (`pcbnew.PcbDesignBlockControl.updateDesignBlockFromSelection`; Set design block layout to current selection) | pcbnew/tools/pcb_actions.cpp | design-blocks | S | engine | none | not started |  |
| Delete Design Block (`pcbnew.PcbDesignBlockControl.deleteDesignBlock`; Remove the selected design block from its library) | pcbnew/tools/pcb_actions.cpp | design-blocks | S | engine | none | not started |  |
| Properties... (`pcbnew.PcbDesignBlockControl.editDesignBlockProperties`; Edit properties of design block) | pcbnew/tools/pcb_actions.cpp | design-blocks | S | engine | none | not started |  |
| Open in Footprint Editor (`pcbnew.EditorControl.EditFpInFpEditor`; key Ctrl+E) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Edit Library Footprint... (`pcbnew.EditorControl.EditLibFpInFpEditor`; key Ctrl+Shift+E) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Exclude from Bill of Materials (`pcbnew.InteractiveEdit.toggleExcludeFromBOM`; Toggle the exclude from bill of materials attribute) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Exclude from Position Files (`pcbnew.InteractiveEdit.toggleExcludeFromPosFiles`; Toggle the exclude from position files attribute) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Get and Move Footprint (`pcbnew.InteractiveEdit.FindMove`; key T; Selects a footprint by reference designator and places it under the cursor for moving) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Move (`pcbnew.InteractiveMove.move`; key M) | pcbnew/tools/pcb_actions.cpp | pcb-edit | L | app | none | in progress |  |
| Move Individually (`pcbnew.InteractiveMove.moveIndividually`; key Ctrl+M; Moves the selected items one-by-one) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Move with Reference... (`pcbnew.InteractiveMove.moveWithReference`; Moves the selected item(s) with a specified starting point) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Copy with Reference... (`pcbnew.InteractiveMove.copyWithReference`; Copy selected item(s) to clipboard with a specified starting point) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Duplicate and Increment (`pcbnew.InteractiveEdit.duplicateIncrementPads`; key Ctrl+Shift+D; Duplicates the selected item(s), incrementing pad numbers) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Move Exactly... (`pcbnew.InteractiveEdit.moveExact`; key Shift+M; Moves the selected item(s) by an exact amount) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Move Corner To... (`pcbnew.InteractiveEdit.moveCorner`; Move the active corner to an exact location) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Move Midpoint To... (`pcbnew.InteractiveEdit.moveMidpoint`; Move the active midpoint to an exact location) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Rotate Clockwise (`pcbnew.InteractiveEdit.rotateCw`; key Shift+R) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Rotate Counterclockwise (`pcbnew.InteractiveEdit.rotateCcw`; key R) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Change Side / Flip (`pcbnew.InteractiveEdit.flip`; key F; Flips selected item(s) to opposite side of board) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Mirror Horizontally (`pcbnew.InteractiveEdit.mirrorHoriontally`; Mirrors selected item(s) across the Y axis) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Mirror Vertically (`pcbnew.InteractiveEdit.mirrorVertically`; Mirrors selected item(s) across the X axis) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Swap (`pcbnew.InteractiveEdit.swap`; key Alt+S; Swap positions of selected items) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Swap Pad Nets (`pcbnew.InteractiveEdit.swapPadNets`; Swap nets between two selected pads and their connected copper) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress | engine command `board.swap_pad_nets` (`core/pcb_swap_nets.rs`, lane `board`, 2026-11-18, unit test; not yet on `dev`) |
| Swap Gate Nets (`pcbnew.InteractiveEdit.swapGateNets`; Swap nets between gates of a footprint and their connected copper) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress | engine command `board.swap_gate_nets` (`core/pcb_swap_nets.rs`, lane `board`, 2026-11-18, unit test; not yet on `dev`) |
| Pack and Move Footprints (`pcbnew.InteractiveEdit.packAndMoveFootprints`; key P; Sorts selected footprints by reference, packs based on size and initiates movement) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Skip (`pcbnew.InteractiveEdit.skip`; key Tab; scope context; Skip to next item) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Change Track Width (`pcbnew.InteractiveEdit.changeTrackWidth`; Updates selected track & via sizes) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Switch Track to Next Layer (`pcbnew.Control.changeTrackLayerNext`; key Ctrl++; Switch track to next enabled copper layer) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Switch Track to Previous Layer (`pcbnew.Control.changeTrackLayerPrev`; key Ctrl+-; Switch track to previous enabled copper layer) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Fillet Tracks (`pcbnew.InteractiveEdit.filletTracks`; Adds arcs tangent to the selected straight track segments) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Fillet Lines... (`pcbnew.InteractiveEdit.filletLines`; Adds arcs tangent to the selected lines) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Chamfer Lines... (`pcbnew.InteractiveEdit.chamferLines`; Cut away corners between selected lines) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Dogbone Corners... (`pcbnew.InteractiveEdit.dogboneCorners`; Add dogbone corners to selected lines) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Simplify Polygons (`pcbnew.InteractiveEdit.simplifyPolygons`; Simplify polygon outlines, removing superfluous points) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Edit Corners... (`pcbnew.InteractiveEdit.editVertices`; Edit polygon corners using a table) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Heal Shapes (`pcbnew.InteractiveEdit.healShapes`; Connect shapes, possibly extending or cutting them, or adding extra geometry) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Extend Lines to Meet (`pcbnew.InteractiveEdit.extendLines`; Extend lines to meet each other) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Merge Polygons (`pcbnew.InteractiveEdit.mergePolygons`; Merge selected polygons into a single polygon) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Subtract Polygons (`pcbnew.InteractiveEdit.subtractPolygons`; Subtract selected polygons from the last one selected) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Intersect Polygons (`pcbnew.InteractiveEdit.intersectPolygons`; Create the intersection of the selected polygons) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Delete Full Track (`pcbnew.InteractiveEdit.deleteFull`; key Shift+static_cast<int>( WXK_DELETE ); Deletes selected item(s) and copper connections) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Properties... (`pcbnew.InteractiveEdit.properties`; key E) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Create Array... (`pcbnew.Array.createArray`; key Ctrl+T) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| New Footprint (`pcbnew.ModuleEditor.newFootprint`; key Ctrl+N; Create a new, empty footprint) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Create Footprint... (`pcbnew.ModuleEditor.createFootprint`; Create a new footprint using the Footprint Wizard) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Edit Footprint (`pcbnew.ModuleEditor.editFootprint`; Show selected footprint on editor canvas) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Duplicate Footprint (`pcbnew.ModuleEditor.duplicateFootprint`) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Rename Footprint... (`pcbnew.ModuleEditor.renameFootprint`) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Delete Footprint from Library (`pcbnew.ModuleEditor.deleteFootprint`) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Cut Footprint (`pcbnew.ModuleEditor.cutFootprint`) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Copy Footprint (`pcbnew.ModuleEditor.copyFootprint`) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Paste Footprint (`pcbnew.ModuleEditor.pasteFootprint`) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Import Footprint... (`pcbnew.ModuleEditor.importFootprint`; Import footprint from file) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Export Current Footprint... (`pcbnew.ModuleEditor.exportFootprint`; Export edited footprint to file) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Footprint Properties... (`pcbnew.ModuleEditor.footprintProperties`) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Pad Table... (`pcbnew.ModuleEditor.padTable`; Displays pad table for bulk editing of pads) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Footprint Checker (`pcbnew.ModuleEditor.checkFootprint`; Show the footprint checker window) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Load footprint from current PCB (`pcbnew.ModuleEditor.loadFootprintFromBoard`; Load footprint from current board) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Insert footprint into PCB (`pcbnew.ModuleEditor.saveFootprintToBoard`; Insert footprint into current board) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Display previous footprint (`pcbnew.Control.previousFootprint`) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Display next footprint (`pcbnew.Control.nextFootprint`) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Update Footprint... (`pcbnew.GlobalEdit.updateFootprint`; Update footprint to include any changes from the library) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Update Footprints from Library... (`pcbnew.GlobalEdit.updateFootprints`; Update footprints to include any changes from the library) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Migrate 3D Models... (`pcbnew.GlobalEdit.migrate3DModels`; Replace obsolete WRL 3D model references with current STEP models) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Remove Unused Pads... (`pcbnew.GlobalEdit.removeUnusedPads`; Remove or restore the unconnected inner layers on through hole pads and vias) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Change Footprint... (`pcbnew.GlobalEdit.changeFootprint`; Assign a different footprint from the library) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Change Footprints... (`pcbnew.GlobalEdit.changeFootprints`; Assign different footprints from the library) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Swap Layers... (`pcbnew.GlobalEdit.swapLayers`; Move tracks or drawings from one layer to another) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Edit Track & Via Properties... (`pcbnew.GlobalEdit.editTracksAndVias`; Edit track and via properties globally across board) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Edit Text & Graphics Properties... (`pcbnew.GlobalEdit.editTextAndGraphics`; Edit Text and graphics properties globally across board) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Edit Teardrops... (`pcbnew.GlobalEdit.editTeardrops`; Add, remove or edit teardrops globally across board) | pcbnew/tools/pcb_actions.cpp | zones | M | engine | none | in progress |  |
| Global Deletions... (`pcbnew.GlobalEdit.globalDeletions`; Delete tracks, footprints and graphic items from board) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Cleanup Tracks & Vias... (`pcbnew.GlobalEdit.cleanupTracksAndVias`; Cleanup redundant items, shorting items, etc.) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Cleanup Graphics... (`pcbnew.GlobalEdit.cleanupGraphics`; Cleanup redundant items, etc.) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Draw Microwave Gaps (`pcbnew.MicrowaveTool.createGap`; Create gap of specified length for microwave applications) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Microwave Stubs (`pcbnew.MicrowaveTool.createStub`; Create stub of specified length for microwave applications) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Microwave Arc Stubs (`pcbnew.MicrowaveTool.createStubArc`; Create stub (arc) of specified size for microwave applications) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Microwave Polygonal Shapes (`pcbnew.MicrowaveTool.createFunctionShape`; Create a microwave polygonal shape from a list of vertices) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Draw Microwave Lines (`pcbnew.MicrowaveTool.createLine`; Create line of specified length for microwave applications) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Copy Pad Properties to Default (`pcbnew.PadTool.CopyPadSettings`; Copy current pad's properties) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Paste Default Pad Properties to Selected (`pcbnew.PadTool.ApplyPadSettings`; Replace the current pad's properties with those copied earlier) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Push Pad Properties to Other Pads... (`pcbnew.PadTool.PushPadSettings`; Copy the current pad's properties to other pads) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Renumber Pads... (`pcbnew.PadTool.enumeratePads`; Renumber pads by clicking on them in the desired order) | pcbnew/tools/pcb_actions.cpp | footprint-editor | M | app | none | not started |  |
| Add Pad (`pcbnew.PadTool.placePad`; Add a pad) | pcbnew/tools/pcb_actions.cpp | footprint-editor | M | app | none | not started |  |
| Edit Pad as Graphic Shapes (`pcbnew.PadTool.explodePad`; key Ctrl+E; Ungroups a custom-shaped pad for editing as individual graphic shapes) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Finish Pad Edit (`pcbnew.PadTool.recombinePad`; key Ctrl+E; Regroups all touching graphic shapes into the edited pad) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Default Pad Properties... (`pcbnew.PadTool.defaultPadProperties`; Edit the pad properties used when creating new pads) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Open Plugin Directory (`pcbnew.ScriptingTool.pluginsShowFolder`; Opens the directory in the default system file manager) | pcbnew/tools/pcb_actions.cpp | ipc-api | S | engine | none | in progress |  |
| Append Board... (`pcbnew.EditorControl.appendBoard`; Open another board and append its contents to this board) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Rescue (`pcbnew.EditorControl.rescueAutosave`; Clear board and get last rescue file automatically saved by PCB editor) | pcbnew/tools/pcb_actions.cpp | project-manager | S | app | none | in progress |  |
| Import Non-KiCad Board File... (`pcbnew.EditorControl.openNonKicadBoard`; Import board file from other applications) | pcbnew/tools/pcb_actions.cpp | import-eagle | S | engine | kicad-cli pcb import --format <fmt> | in progress |  |
| Export Footprints... (`pcbnew.EditorControl.exportFootprints`; Add footprints from board to a new or an existing footprint library (does not remove other footprints from this library)) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Board Setup... (`pcbnew.EditorControl.boardSetup`; Edit board setup including layers, design rules and various defaults) | pcbnew/tools/pcb_actions.cpp | setup-panels | S | app | none | in progress |  |
| Import Netlist... (`pcbnew.EditorControl.importNetlist`; Read netlist and update board connectivity) | pcbnew/tools/pcb_actions.cpp | sync | S | engine | none | not started |  |
| Import Specctra Session... (`pcbnew.EditorControl.importSpecctraSession`; Import routed Specctra session (*.ses) file) | pcbnew/tools/pcb_actions.cpp | fab-export | S | engine | none | partial | specctra.md: model and file I/O ported; the board conversion is not |
| Export Specctra DSN... (`pcbnew.EditorControl.exportSpecctraDSN`; Export Specctra DSN routing info) | pcbnew/tools/pcb_actions.cpp | fab-export | S | engine | none | partial | specctra.md: model and file I/O ported; the board conversion is not |
| Gerbers (.gbr)... (`pcbnew.EditorControl.generateGerbers`; Generate Gerbers for fabrication) | pcbnew/tools/pcb_actions.cpp | fab | S | engine | kicad-cli pcb export gerbers | partial | board-plot.md: board-plot-compare 3,522 files equal, 8 different (jetson Lato hinting); cli-jobs.md: pcb export gerbers 23 equal; the export runs; the dialog is open |
| Drill Files (.drl)... (`pcbnew.EditorControl.generateDrillFiles`; Generate Excellon drill file(s)) | pcbnew/tools/pcb_actions.cpp | fab | S | engine | kicad-cli pcb export drill | partial | fab-export.md: the export runs (gate equal); the dialog is open |
| Component Placement (.pos, .gbr)... (`pcbnew.EditorControl.generatePosFile`; Generate component placement file(s) for pick and place) | pcbnew/tools/pcb_actions.cpp | fab | S | engine | kicad-cli pcb export pos | partial | fab-export.md: pos 269 equal, 0 different (with Gerber X3); the export runs; the dialog is open |
| Footprint Report (.rpt)... (`pcbnew.EditorControl.generateReportFile`; Create report of all footprints from current board) | pcbnew/tools/pcb_actions.cpp | fab-export | S | engine | kicad-cli pcb export stats (nearest) | partial | fab-export.md: `PlaceFileExporter::gen_report_data` ports `GenReportData` (unit test `footprint_report_of_custom_fields`); no command or directory dialog runs it yet |
| IPC-2581 File (.xml)... (`pcbnew.EditorControl.generateIPC2581File`; Generate an IPC-2581 file) | pcbnew/tools/pcb_actions.cpp | fab | S | engine | kicad-cli pcb export ipc2581 | partial | fab-export.md: ipc2581 130 equal, 0 different; the export runs; the dialog is open |
| ODB++ Output File... (`pcbnew.EditorControl.generateODBPPFile`; Generate ODB++ output files) | pcbnew/tools/pcb_actions.cpp | fab | S | engine | kicad-cli pcb export odb | partial | fab-export.md: odb 129 equal, 0 different; the export runs; the dialog is open |
| IPC-D-356 Netlist File... (`pcbnew.EditorControl.generateD356File`; Generate IPC-D-356 netlist file) | pcbnew/tools/pcb_actions.cpp | fab | S | engine | kicad-cli pcb export ipcd356 | partial | fab-export.md: the export runs (gate equal); the dialog is open |
| Bill of Materials... (`pcbnew.EditorControl.generateBOM`; Create bill of materials from board) | pcbnew/tools/pcb_actions.cpp | cli-jobs | S | engine | kicad-cli sch export bom | in progress | Not ported: the BOM from the board (build_BOM_from_board.cpp); cli-jobs.md, Not done |
| Export GenCAD... (`pcbnew.EditorControl.exportGenCAD`; Export GenCAD board representation) | pcbnew/tools/pcb_actions.cpp | fab-export | S | engine | kicad-cli pcb export gencad | partial | fab-export.md: gencad 90 equal, 0 different; the export runs; the dialog is open |
| Export VRML... (`pcbnew.EditorControl.exportVRML`; Export VRML 3D board representation) | pcbnew/tools/pcb_actions.cpp | 3d-model | S | engine | kicad-cli pcb export vrml | in progress |  |
| Export IDFv3... (`pcbnew.EditorControl.exportIDF`; Export IDF 3D board representation) | pcbnew/tools/pcb_actions.cpp | 3d-model | S | engine | none | in progress |  |
| Export STEP/GLB/BREP/XAO/PLY/STL... (`pcbnew.EditorControl.exportSTEP`; Export STEP, GLB, BREP, XAO, PLY or STL 3D board representation) | pcbnew/tools/pcb_actions.cpp | 3d-model | S | engine | kicad-cli pcb export step | in progress |  |
| Export Footprint Association (.cmp) File... (`pcbnew.EditorControl.exportFootprintAssociations`; Export footprint association file (*.cmp) for schematic back annotation) | pcbnew/tools/pcb_actions.cpp | fab-export | S | engine | none | partial | fab-export.md: `export_footprint_associations::recreate_cmp_file` ports `RecreateCmpFile` (unit test `cmp_file_of_custom_fields`); no command or file dialog runs it yet |
| Hyperlynx... (`pcbnew.EditorControl.exportHyperlynx`) | pcbnew/tools/pcb_actions.cpp | 3d-model | S | engine | none | in progress |  |
| Collect And Embed 3D Models (`pcbnew.EditorControl.collect3DModels`; Collect footprint 3D models and embed them into the board) | pcbnew/tools/pcb_actions.cpp | 3d-model | S | engine | none | in progress |  |
| Switch Track Width to Next (`pcbnew.EditorControl.trackWidthInc`; key W; Change track width to next pre-defined size) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Switch Track Width to Previous (`pcbnew.EditorControl.trackWidthDec`; key Shift+W; Change track width to previous pre-defined size) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Increase Via Size (`pcbnew.EditorControl.viaSizeInc`; key \'; Change via size to next pre-defined size) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Decrease Via Size (`pcbnew.EditorControl.viaSizeDec`; key \\; Change via size to previous pre-defined size) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Automatically select track width (`pcbnew.EditorControl.autoTrackWidth`; When routing from an existing track use its width instead of the current width setting) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| `pcbnew.EditorControl.trackViaSizeChanged` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Assign Netclass... (`pcbnew.EditorControl.assignNetclass`; Assign a netclass to nets matching a pattern) | pcbnew/tools/pcb_actions.cpp | setup-panels | S | app | none | in progress |  |
| Merge Zones (`pcbnew.EditorControl.zoneMerge`) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | none | in progress |  |
| Duplicate Zone onto Layer... (`pcbnew.EditorControl.zoneDuplicate`) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | none | in progress |  |
| Move to Top (`pcbnew.EditorControl.zonePriorityMoveToTop`) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | none | in progress |  |
| Raise (`pcbnew.EditorControl.zonePriorityRaise`) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | none | in progress |  |
| Lower (`pcbnew.EditorControl.zonePriorityLower`) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | none | in progress |  |
| Move to Bottom (`pcbnew.EditorControl.zonePriorityMoveToBottom`) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | none | in progress |  |
| Place Footprints (`pcbnew.EditorControl.placeFootprint`; key A) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Drill/Place File Origin (`pcbnew.EditorControl.drillOrigin`; Place origin point for drill files and component placement files) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Reset Drill Origin (`pcbnew.EditorControl.drillResetOrigin`) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| `pcbnew.EditorControl.drillSetOrigin` (internal event, no label; scope context) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Toggle Lock (`pcbnew.EditorControl.toggleLock`; key L; Lock or unlock selected items) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Line Modes (`pcbnew.EditorControl.lineModeFree`; Draw and drag at any angle) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Line Modes (`pcbnew.EditorControl.lineModeOrthonal`; Constrain drawing and dragging to horizontal or vertical motions) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Line Modes (`pcbnew.EditorControl.lineMode45`; Constrain drawing and dragging to horizontal, vertical, or 45-degree angle motions) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Line Modes (`pcbnew.EditorControl.lineModeNext`; key Shift+ ; Switch to next angle snapping mode) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| `pcbnew.EditorControl.angleSnapModeChanged` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Lock (`pcbnew.EditorControl.lock`; Prevent items from being moved and/or resized on the canvas) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Unlock (`pcbnew.EditorControl.unlock`; Allow items to be moved and/or resized on the canvas) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Highlight Net (`pcbnew.EditorControl.highlightNet`; key `; Highlight net under cursor) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (backquote, `State::net`; strip-net_highlight); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open; pcb-scene.md: set_emphasis and dim_normal support it; the action and the net-to-item map are open |
| Toggle Last Net Highlight (`pcbnew.EditorControl.toggleLastNetHighlight`; Toggle between last two highlighted nets) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: set_emphasis and dim_normal support it; the action and the net-to-item map are open |
| Clear Net Highlighting (`pcbnew.EditorControl.clearHighlight`; key ~) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (shift+backquote; strip-net_highlight); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open; pcb-scene.md: set_emphasis and dim_normal support it; the action and the net-to-item map are open |
| Toggle Net Highlight (`pcbnew.EditorControl.toggleNetHighlight`; key Alt+`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: set_emphasis and dim_normal support it; the action and the net-to-item map are open |
| Highlight Net (`pcbnew.EditorControl.highlightNetSelection`; Highlight all copper items on the selected net(s)) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: set_emphasis and dim_normal support it; the action and the net-to-item map are open |
| `pcbnew.EditorControl.highlightItem` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: set_emphasis and dim_normal support it; the action and the net-to-item map are open |
| Hide Net in Ratsnest (`pcbnew.EditorControl.hideNet`; Hide the selected net in the ratsnest of unconnected net lines/arcs) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress | pcb-scene.md: app-wire owns the ratsnest drawing |
| Show Net in Ratsnest (`pcbnew.EditorControl.showNet`; Show the selected net in the ratsnest of unconnected net lines/arcs) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress | pcb-scene.md: app-wire owns the ratsnest drawing |
| Switch to Schematic Editor (`pcbnew.EditorControl.showEeschema`; Open schematic in schematic editor) | pcbnew/tools/pcb_actions.cpp | app-wire | S | app | none | partial | app-wire.md: built on `dev` (`ViewSchematic`, mod+2; strip-view_switch); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| DRC Rule Editor (`pcbnew.DRETool.drcRuleEditor`; Open DRC rule editor window) | pcbnew/tools/pcb_actions.cpp | drc-rule-editor | S | app | none | in progress |  |
| Local Ratsnest (`pcbnew.Control.localRatsnestTool`; Toggle ratsnest display of selected item(s)) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | connectivity.md: the engine calls exist; the action is open |
| `pcbnew.Control.hideDynamicRatsnest` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | connectivity.md: the engine calls exist; the action is open |
| `pcbnew.Control.updateLocalRatsnest` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | connectivity.md: the engine calls exist; the action is open |
| Scripting Console (`pcbnew.Control.showPythonConsole`; Show the Python scripting console) | pcbnew/tools/pcb_actions.cpp | ipc-api | S | engine | none | in progress |  |
| Appearance (`pcbnew.Control.showLayersManager`; Show/hide the appearance manager) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (Layers panel, alt+l; `feather-default`); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Net Inspector (`pcbnew.Control.showNetInspector`; Show/hide the net inspector) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Zone Manager... (`pcbnew.Control.zonesManager`; Show the zone manager dialog) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | none | in progress |  |
| Flip Board View (`pcbnew.Control.flipBoard`; View board from the opposite side) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| `pcbnew.Control.rehatchShapes` (internal event, no label; scope context) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Show Ratsnest (`pcbnew.Control.showRatsnest`; Show lines/arcs representing missing connections on the board) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress | pcb-scene.md: app-wire owns the ratsnest drawing |
| Curved Ratsnest Lines (`pcbnew.Control.ratsnestLineMode`; Show ratsnest with curved lines) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress | pcb-scene.md: app-wire owns the ratsnest drawing |
| Ratsnest Mode (3-state) (`pcbnew.Control.ratsnestModeCycle`; Cycle between showing ratsnests for all layers, just visible layers, and none) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress | pcb-scene.md: app-wire owns the ratsnest drawing |
| Net Color Mode (3-state) (`pcbnew.Control.netColorMode`; Cycle between using net and netclass colors for all nets, just ratsnests, and none) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress | pcb-scene.md lists it as not done |
| Sketch Tracks (`pcbnew.Control.trackDisplayMode`; key K; Show tracks in outline mode) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Sketch Pads (`pcbnew.Control.padDisplayMode`; Show pads in outline mode) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Sketch Vias (`pcbnew.Control.viaDisplayMode`; Show vias in outline mode) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Sketch Graphic Items (`pcbnew.Control.graphicOutlines`; Show graphic items in outline mode) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Sketch Text Items (`pcbnew.Control.textOutlines`; Show footprint texts in line mode) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Show Pad Numbers (`pcbnew.Control.showPadNumbers`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Draw Zone Fills (`pcbnew.Control.zoneDisplayEnable`; Show filled areas of zones) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Draw Zone Outlines (`pcbnew.Control.zoneDisplayDisable`; Show only zone boundaries) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Draw Zone Fill Fracture Borders (`pcbnew.Control.zoneDisplayOutlines`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Draw Zone Fill Triangulation (`pcbnew.Control.zoneDisplayTesselation`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: the triangle edges are not drawn |
| Toggle Zone Display (`pcbnew.Control.zoneDisplayToggle`; Cycle between showing zone fills and just their outlines) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | pcb-scene.md: ported as a scene option; the action is open |
| Automatic zoom (`pcbnew.Control.fpAutoZoom`; Automatic Zoom on footprint change) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started | was `canvas` (merged) |
| Switch to Component (F.Cu) layer (`pcbnew.Control.layerTop`; key Pageup) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (pageup; strip-board_layers); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Switch to Inner Layer 1 (`pcbnew.Control.layerInner1`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 2 (`pcbnew.Control.layerInner2`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 3 (`pcbnew.Control.layerInner3`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 4 (`pcbnew.Control.layerInner4`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 5 (`pcbnew.Control.layerInner5`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 6 (`pcbnew.Control.layerInner6`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 7 (`pcbnew.Control.layerInner7`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 8 (`pcbnew.Control.layerInner8`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 9 (`pcbnew.Control.layerInner9`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 10 (`pcbnew.Control.layerInner10`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 11 (`pcbnew.Control.layerInner11`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 12 (`pcbnew.Control.layerInner12`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 13 (`pcbnew.Control.layerInner13`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 14 (`pcbnew.Control.layerInner14`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 15 (`pcbnew.Control.layerInner15`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 16 (`pcbnew.Control.layerInner16`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 17 (`pcbnew.Control.layerInner17`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 18 (`pcbnew.Control.layerInner18`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 19 (`pcbnew.Control.layerInner19`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 20 (`pcbnew.Control.layerInner20`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 21 (`pcbnew.Control.layerInner21`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 22 (`pcbnew.Control.layerInner22`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 23 (`pcbnew.Control.layerInner23`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 24 (`pcbnew.Control.layerInner24`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 25 (`pcbnew.Control.layerInner25`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 26 (`pcbnew.Control.layerInner26`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 27 (`pcbnew.Control.layerInner27`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 28 (`pcbnew.Control.layerInner28`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 29 (`pcbnew.Control.layerInner29`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Inner Layer 30 (`pcbnew.Control.layerInner30`) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Switch to Copper (B.Cu) Layer (`pcbnew.Control.layerBottom`; key Pagedown) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (pagedown; strip-board_layers); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Switch to Next Layer (`pcbnew.Control.layerNext`; key +) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (plus; strip-board_layers); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Switch to Previous Layer (`pcbnew.Control.layerPrev`; key -) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (minus; strip-board_layers); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Toggle Layer (`pcbnew.Control.layerToggle`; key V; Switch between layers in active layer pair) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (v; strip-board_layers); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Increase Layer Opacity (`pcbnew.Control.layerAlphaInc`; key }; Make the current layer less transparent) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (shift+bracketright; `PCB_CONTROL::LayerAlphaInc` steps); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Decrease Layer Opacity (`pcbnew.Control.layerAlphaDec`; key {; Make the current layer more transparent) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | partial | app-wire.md: built on `dev` (shift+bracketleft; `PCB_CONTROL::LayerAlphaDec` steps); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Cycle Layer Pair Presets (`pcbnew.Control.layerPairPresetCycle`; key Shift+V; Cycle between preset layer pairs) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| `pcbnew.Control.layerChanged` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | ui-layers | S | app | none | in progress |  |
| Show Board Statistics (`pcbnew.InspectionTool.ShowBoardStatistics`; Shows board statistics) | pcbnew/tools/pcb_actions.cpp | fab-export | S | engine | kicad-cli pcb export stats | partial | fab-export.md: stats 91 equal, 0 different; the report runs; the dialog is open |
| Clearance Resolution (`pcbnew.InspectionTool.InspectClearance`; Show clearance resolution for the active layer between two selected objects) | pcbnew/tools/pcb_actions.cpp | drc | S | engine | none | in progress |  |
| Constraints Resolution (`pcbnew.InspectionTool.InspectConstraints`; Show constraints resolution for the selected object) | pcbnew/tools/pcb_actions.cpp | drc | S | engine | none | in progress |  |
| Compare Footprint with Library (`pcbnew.InspectionTool.DiffFootprint`; Show differences between board footprint and its library equivalent) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Show Footprint Associations (`pcbnew.InspectionTool.ShowFootprintAssociations`; Show footprint library and schematic symbol associations) | pcbnew/tools/pcb_actions.cpp | fab-export | S | engine | none | in progress | Not ported: `DIALOG_FOOTPRINT_ASSOCIATIONS` of the selected footprint shows its library row and footprint descriptions and its symbol path, named by the schematic editor; it is a dialog and waits for the board editor UI |
| Geographical Reannotate... (`pcbnew.ReannotateTool.ShowReannotateDialog`; Reannotate PCB in geographical order) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Repair Board (`pcbnew.Control.repairBoard`; Run various diagnostics and attempt to repair board) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Repair Footprint (`pcbnew.ModuleEditor.repairFootprint`; Run various diagnostics and attempt to repair footprint) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | kicad-cli fp upgrade / fp export svg (footprint files) | not started |  |
| Align to Top (`pcbnew.AlignAndDistribute.alignTop`; Aligns selected items to the top edge of the item under the cursor) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Align to Bottom (`pcbnew.AlignAndDistribute.alignBottom`; Aligns selected items to the bottom edge of the item under the cursor) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Align to Left (`pcbnew.AlignAndDistribute.alignLeft`; Aligns selected items to the left edge of the item under the cursor) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Align to Right (`pcbnew.AlignAndDistribute.alignRight`; Aligns selected items to the right edge of the item under the cursor) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Align to Vertical Center (`pcbnew.AlignAndDistribute.alignCenterY`; Aligns selected items to the vertical center of the item under the cursor) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Align to Horizontal Center (`pcbnew.AlignAndDistribute.alignCenterX`; Aligns selected items to the horizontal center of the item under the cursor) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Distribute Horizontally by Centers (`pcbnew.AlignAndDistribute.distributeHorizontallyCenters`; Distributes selected items between the left-most item and the right-most item so that the item centers are equally distributed) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Distribute Horizontally with Even Gaps (`pcbnew.AlignAndDistribute.distributeHorizontallyGaps`; Distributes selected items between the left-most item and the right-most item so that the gaps between items are equal) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Distribute Vertically with Even Gaps (`pcbnew.AlignAndDistribute.distributeVerticallyGaps`; Distributes selected items between the top-most item and the bottom-most item so that the gaps between items are equal) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Distribute Vertically by Centers (`pcbnew.AlignAndDistribute.distributeVerticallyCenters`; Distributes selected items between the top-most item and the bottom-most item so that the item centers are equally distributed) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Create Corner (`pcbnew.PointEditor.addCorner`; key Insert; Create a corner) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Remove Corner (`pcbnew.PointEditor.removeCorner`; Remove corner) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Chamfer Corner (`pcbnew.PointEditor.chamferCorner`; Chamfer corner) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Position Relative To... (`pcbnew.PositionRelative.positionRelative`; key Shift+P; Positions the selected item(s) by an exact amount relative to another) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Interactive Offset Tool (`pcbnew.PositionRelative.interactiveOffsetTool`; Interactive tool for offsetting items by exact amounts) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| `pcbnew.Picker.selectItemInteractively` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| `pcbnew.Picker.selectPointInteractively` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | app | none | in progress |  |
| Select/Expand Connection (`pcbnew.InteractiveSelection.SelectConnection`; key U; Selects a connection or expands an existing selection to junctions, pads, or entire connections) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Unroute Selected (`pcbnew.InteractiveSelection.unrouteSelected`; Unroutes selected items to the nearest pad.) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| Unroute Segment (`pcbnew.InteractiveSelection.unrouteSegment`; key Back; Unroutes segment to the nearest segment.) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| `pcbnew.InteractiveSelection.SyncSelection` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | app-wire | S | app | none | partial | app-wire.md: built on `dev` (one selection holds a symbol and its footprint; strip-view_switch); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| `pcbnew.InteractiveSelection.SyncSelectionWithNets` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | app-wire | S | app | none | in progress |  |
| Select All Tracks in Net (`pcbnew.InteractiveSelection.SelectNet`; Selects all tracks & vias belonging to the same net.) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Deselect All Tracks in Net (`pcbnew.InteractiveSelection.DeselectNet`; Deselects all tracks & vias belonging to the same net.) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Select All Unconnected Footprints (`pcbnew.InteractiveSelection.SelectUnconnected`; key O; Selects all unconnected footprints belonging to each selected net.) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Grab Nearest Unconnected Footprints (`pcbnew.InteractiveSelection.GrabUnconnected`; key Shift+O; Selects and initiates moving the nearest unconnected footprint on each selected net.) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Sheet (`pcbnew.InteractiveSelection.SelectOnSheet`; Selects all footprints and tracks in the schematic sheet) | pcbnew/tools/pcb_actions.cpp | app-wire | S | app | none | in progress |  |
| Items in Same Hierarchical Sheet (`pcbnew.InteractiveSelection.SelectSameSheet`; Selects all footprints and tracks in the same schematic sheet) | pcbnew/tools/pcb_actions.cpp | app-wire | S | app | none | in progress |  |
| Select on Schematic (`pcbnew.InteractiveSelection.SelectOnSchematic`; Selects corresponding items in Schematic editor) | pcbnew/tools/pcb_actions.cpp | app-wire | S | app | none | partial | app-wire.md: built on `dev` (one selection holds a symbol and its footprint; strip-view_switch); shown in a snapshot (gate 4); no test or number covers it, and the frame-time gate is open |
| Filter Selected Items... (`pcbnew.InteractiveSelection.FilterSelection`; Remove items from the selection by type) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Draft Fill Selected Zone(s) (`pcbnew.ZoneFiller.zoneFill`; Update copper fill of selected zone(s) without regard to other interacting zones) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | stored fills in corpus boards; kicad-cli pcb drc --refill-zones | in progress |  |
| Fill All Zones (`pcbnew.ZoneFiller.zoneFillAll`; key B; Update copper fill of all zones) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | stored fills in corpus boards; kicad-cli pcb drc --refill-zones | in progress |  |
| `pcbnew.ZoneFiller.zoneFillDirty` (internal event, no label; scope context) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | stored fills in corpus boards; kicad-cli pcb drc --refill-zones | in progress |  |
| Unfill Selected Zone(s) (`pcbnew.ZoneFiller.zoneUnfill`; Remove copper fill from selected zone(s)) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | stored fills in corpus boards; kicad-cli pcb drc --refill-zones | in progress |  |
| Unfill All Zones (`pcbnew.ZoneFiller.zoneUnfillAll`; key Ctrl+B; Remove copper fill from all zones) | pcbnew/tools/pcb_actions.cpp | zones | S | engine | stored fills in corpus boards; kicad-cli pcb drc --refill-zones | in progress |  |
| Place Selected Footprints (`pcbnew.Autoplacer.autoplaceSelected`; Performs automatic placement of selected components) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Place Off-Board Footprints (`pcbnew.Autoplacer.autoplaceOffboard`; Performs automatic placement of components outside board area) | pcbnew/tools/pcb_actions.cpp | pcb-edit | M | engine | none | in progress |  |
| Generate Placement Rule Areas... (`pcbnew.Multichannel.generatePlacementRuleAreas`; Creates best-fit placement rule areas) | pcbnew/tools/pcb_actions.cpp | sync | M | engine | none | not started |  |
| Repeat Layout... (`pcbnew.Multichannel.repeatLayout`; Clones placement & routing across multiple identical channels) | pcbnew/tools/pcb_actions.cpp | sync | M | engine | none | not started |  |
| Route Single Track (`pcbnew.InteractiveRouter.SingleTrack`; key X; Route tracks) | pcbnew/tools/pcb_actions.cpp | router | L | app | none | in progress |  |
| Route Differential Pair (`pcbnew.InteractiveRouter.DiffPair`; key 6; Route differential pairs) | pcbnew/tools/pcb_actions.cpp | router | L | app | none | in progress |  |
| Interactive Router Settings... (`pcbnew.InteractiveRouter.SettingsDialog`; key Ctrl+<; Open Interactive Router settings) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Differential Pair Dimensions... (`pcbnew.InteractiveRouter.DiffPairDialog`; Open Differential Pair Dimension settings) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Router Highlight Mode (`pcbnew.InteractiveRouter.HighlightMode`; Switch router to highlight mode) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Router Shove Mode (`pcbnew.InteractiveRouter.ShoveMode`; Switch router to shove mode) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Router Walkaround Mode (`pcbnew.InteractiveRouter.WalkaroundMode`; Switch router to walkaround mode) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Cycle Router Mode (`pcbnew.InteractiveRouter.CycleRouterMode`; Cycle router to the next mode) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Set Layer Pair... (`pcbnew.InteractiveRouter.SelectLayerPair`; Change active layer pair for routing) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Tune Length of a Single Track (`pcbnew.LengthTuner.TuneSingleTrack`; key 7) | pcbnew/tools/pcb_actions.cpp | router | L | app | none | in progress |  |
| Tune Length of a Differential Pair (`pcbnew.LengthTuner.TuneDiffPair`; key 8) | pcbnew/tools/pcb_actions.cpp | router | L | app | none | in progress |  |
| Tune Skew of a Differential Pair (`pcbnew.LengthTuner.TuneDiffPairSkew`; key 9) | pcbnew/tools/pcb_actions.cpp | router | L | app | none | in progress |  |
| `pcbnew.InteractiveRouter.InlineDrag` (internal event, no label; scope context) | pcbnew/tools/pcb_actions.cpp | router | L | app | none | in progress |  |
| Undo Last Segment (`pcbnew.InteractiveRouter.UndoLastSegment`; key Back; scope context; Walks the current track back one segment.) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Route From Other End (`pcbnew.InteractiveRouter.ContinueFromEnd`; key Ctrl+E; scope context; Commits current segments and starts next segment from nearest ratsnest end.) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Attempt Finish (`pcbnew.InteractiveRouter.AttemptFinish`; key F; scope context; Attempts to complete current route to nearest ratsnest end.) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Route Selected (`pcbnew.InteractiveRouter.RouteSelected`; key Shift+X; Sequentially route selected items from ratsnest anchor.) | pcbnew/tools/pcb_actions.cpp | router | M | app | none | in progress |  |
| Route Selected From Other End (`pcbnew.InteractiveRouter.RouteSelectedFromEnd`; key Shift+E; Sequentially route selected items from other end of ratsnest anchor.) | pcbnew/tools/pcb_actions.cpp | router | M | app | none | in progress |  |
| Attempt Finish Selected (Autoroute) (`pcbnew.InteractiveRouter.Autoroute`; key Shift+F; Sequentially attempt to automatically route all selected pads.) | pcbnew/tools/pcb_actions.cpp | router | L | app | none | in progress |  |
| Cancel Current Item (`pcbnew.InteractiveRouter.CancelCurrentItem`; Skip current item and route next selected item.) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| Break Track (`pcbnew.InteractiveRouter.BreakTrack`; Splits the track segment into two segments connected at the cursor position.) | pcbnew/tools/pcb_actions.cpp | router | M | app | none | in progress |  |
| Drag 45 Degree Mode (`pcbnew.InteractiveRouter.Drag45Degree`; key D; Drags the track segment while keeping connected tracks at 45 degrees.) | pcbnew/tools/pcb_actions.cpp | router | M | app | none | in progress |  |
| Drag Free Angle (`pcbnew.InteractiveRouter.DragFreeAngle`; key G; Drags the nearest joint in the track without restricting the track angle.) | pcbnew/tools/pcb_actions.cpp | router | M | app | none | in progress |  |
| Update All Tuning Patterns (`pcbnew.Generator.regenerateAllTuning`; Attempt to re-tune existing tuning patterns within their bounds) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| Rebuild All Generators (`pcbnew.Generator.regenerateAll`; Rebuilds geometry of all generators) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| Rebuild Selected Generators (`pcbnew.Generator.regenerateSelected`; Rebuilds geometry of selected generator(s)) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| `pcbnew.Generator.genStartEdit` (internal event, no label; scope context) | pcbnew/tools/pcb_actions.cpp | router-board | M | app | none | in progress |  |
| `pcbnew.Generator.genUpdateEdit` (internal event, no label; scope context) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| `pcbnew.Generator.genFinishEdit` (internal event, no label; scope context) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| `pcbnew.Generator.genCacnelEdit` (internal event, no label; scope context) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| `pcbnew.Generator.genRemove` (internal event, no label; scope context) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| Generators Manager (`pcbnew.Generator.showManager`; Show a manager dialog for Generator objects) | pcbnew/tools/pcb_actions.cpp | router-board | S | engine | none | in progress |  |
| Length Tuning Settings (`pcbnew.LengthTuner.Settings`; key Ctrl+L; Displays tuning pattern properties dialog) | pcbnew/tools/pcb_actions.cpp | router | S | engine | none | in progress |  |
| `pcbnew.Control.DdAppendBoard` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | app-wire | S | app | none | in progress |  |
| `pcbnew.Control.ddImportFootprint` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | app-wire | S | app | none | in progress |  |
| `pcbnew.InteractiveDrawing.ddImportGraphics` (internal event, no label) | pcbnew/tools/pcb_actions.cpp | pcb-edit | S | engine | none | in progress |  |
| Show wizards selector (`pcbnew.FpWizard.showWizards`; Select wizard script to run) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Reset wizard parameters (`pcbnew.FpWizard.resetWizardPrms`; Reset wizard parameters to default) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Select previous wizard page (`pcbnew.FpWizard.selectPreviousWizardPage`; Select previous parameters page) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Select next wizard page (`pcbnew.FpWizard.selectNextWizardPage`; Select next parameters page) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Export footprint to editor (`pcbnew.FpWizard.exportFpToEditor`; Export footprint to editor) | pcbnew/tools/pcb_actions.cpp | footprint-editor | S | engine | none | not started |  |
