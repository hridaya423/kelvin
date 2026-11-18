# Actions: Gerber viewer, drawing-sheet editor, project manager, 3D viewer, footprint assignment

Part of [docs/parity.md](../parity.md). Every `TOOL_ACTION` in `gerbview/tools/gerbview_actions.cpp`, `pagelayout_editor/tools/pl_actions.cpp`, `kicad/tools/kicad_manager_actions.cpp`, `3d-viewer/3d_viewer/tools/eda_3d_actions.cpp`, `cvpcb/tools/cvpcb_actions.cpp`. 124 rows.

Status, stream and note: set by the ledger run of 2026-11-17 and updated at 20:16 (method in [docs/progress/parity-ledger.md](../progress/parity-ledger.md)); a row is `done` only with a gate result in a progress file and code on `dev`.

| Feature | KiCad source | Kelvin stream | Size | Surface | Oracle | Status | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Open Autodetected File(s)... (`gerbview.Control.openAutodetected`; Open Autodetected file(s) on a new layer.) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none (files parse via the gerber stream) | in progress |  |
| Open Gerber Plot File(s)... (`gerbview.Control.openGerber`; Open Gerber plot file(s) on a new layer.) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none (files parse via the gerber stream) | in progress |  |
| Open Excellon Drill File(s)... (`gerbview.Control.openDrillFile`; Open Excellon drill file(s) on a new layer.) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none (files parse via the gerber stream) | in progress |  |
| Open Gerber Job File... (`gerbview.Control.openJobFile`; Open a Gerber job file and its associated gerber plot files) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none (files parse via the gerber stream) | in progress |  |
| Open Zip Archive File... (`gerbview.Control.openZipFile`; Open a zipped archive (Gerber and Drill) file) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none (files parse via the gerber stream) | in progress |  |
| Show Layers Manager (`gerbview.Control.toggleLayerManager`) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| List DCodes... (`gerbview.Inspection.showDCodes`; List D-codes defined in Gerber files) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Show Source... (`gerbview.Inspection.showSource`; Show source file for the current layer) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Export to PCB Editor... (`gerbview.Control.exportToPcbnew`; Export data as a KiCad PCB file) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Clear Current Layer... (`gerbview.Control.clearLayer`) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Clear All Layers (`gerbview.Control.clearAllLayers`) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Reload All Layers (`gerbview.Control.reloadAllLayers`) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| `gerbview.Control.layerChanged` (internal event, no label) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Clear Highlight (`gerbview.Control.highlightClear`) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Highlight Net (`gerbview.Control.highlightNet`) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Highlight Component (`gerbview.Control.highlightComponent`) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Highlight Attribute (`gerbview.Control.highlightAttribute`) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Highlight DCode (`gerbview.Control.highlightDCode`) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Next Layer (`gerbview.Control.layerNext`; key Pagedown) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Previous Layer (`gerbview.Control.layerPrev`; key Pageup) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Move Layer Up (`gerbview.Control.moveLayerUp`; key +) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Move Layer Down (`gerbview.Control.moveLayerDown`; key -) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Sketch Lines (`gerbview.Control.linesDisplayOutlines`; key L; Show lines in outline mode) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Sketch Flashed Items (`gerbview.Control.flashedDisplayOutlines`; key F; Show flashed items in outline mode) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Sketch Polygons (`gerbview.Control.polygonsDisplayOutlines`; key P; Show polygons in outline mode) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Ghost Negative Objects (`gerbview.Control.negativeObjectDisplay`; Show negative objects in ghost color) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Show DCodes (`gerbview.Control.dcodeDisplay`; key D; Show dcode numbers) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Show with Forced Opacity Mode (`gerbview.Control.toggleForceOpacityMode`; Show layers using opacity color forced mode) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Show in XOR Mode (`gerbview.Control.toggleXORMode`; Show layers in exclusive-or compare mode) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Flip Gerber View (`gerbview.Control.flipGerberView`; Show as mirror image) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| `gerbview.Control.loadZipFile` (internal event, no label) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none (files parse via the gerber stream) | in progress |  |
| `gerbview.Control.loadGerbFiles` (internal event, no label) | gerbview/tools/gerbview_actions.cpp | gerbview-ui | S | app | none (files parse via the gerber stream) | in progress |  |
| Draw Lines (`plEditor.InteractiveDrawing.drawLine`) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | M | app | none | in progress |  |
| Draw Rectangles (`plEditor.InteractiveDrawing.drawRectangle`) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | M | app | none | in progress |  |
| Draw Text (`plEditor.InteractiveDrawing.placeText`) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | M | app | none | in progress |  |
| Place Bitmaps (`plEditor.InteractiveDrawing.placeImage`) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | M | app | none | in progress |  |
| Move (`plEditor.InteractiveMove.move`; key M) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | M | app | none | in progress |  |
| Append Existing Drawing Sheet... (`plEditor.InteractiveEdit.appendWorksheet`; Append an existing drawing sheet file to the current file) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | S | app | none | in progress |  |
| Show Design Inspector (`plEditor.EditorControl.ShowInspector`) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | S | app | none | in progress |  |
| Page Preview Settings... (`plEditor.EditorControl.PreviewSettings`; Edit preview data for page size and title block) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | S | app | none | in progress |  |
| Show Title Block in Preview Mode (`plEditor.EditorControl.LayoutNormalMode`; Text placeholders will be replaced with preview data) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | S | app | none | in progress |  |
| Show Title Block in Edit Mode (`plEditor.EditorControl.LayoutEditMode`; Text placeholders are shown as ${keyword} tokens) | pagelayout_editor/tools/pl_actions.cpp | drawing-sheet-editor | S | app | none | in progress |  |
| New Project... (`kicad.Control.newProject`; key Ctrl+N; Create a new project based on an existing project) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `project-io` (merged) |
| Clone Project from Repository... (`kicad.Control.newFromRepository`) | kicad/tools/kicad_manager_actions.cpp | vcs | S | engine | none | in progress |  |
| New Jobset File... (`kicad.Control.newJobs`) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | kicad-cli jobset run | in progress |  |
| Open Demo Project... (`kicad.Control.openDemoProject`) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress |  |
| Open Project... (`kicad.Control.openProject`; key Ctrl+O) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `project-io` (merged) |
| Open Jobset File... (`kicad.Control.openJobset`) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | kicad-cli jobset run | in progress |  |
| Close Project (`kicad.Control.closeProject`) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `project-io` (merged) |
| `kicad.Control.loadProject` (internal event, no label) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `project-io` (merged) |
| `kicad.Control.viewDroppedGerbers` (internal event, no label) | kicad/tools/kicad_manager_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Schematic Editor (`kicad.Control.editSchematic`; key Ctrl+E; Edit schematic in schematic editor) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `shell` (merged) |
| Symbol Editor (`kicad.Control.editSymbols`; key Ctrl+L; Create, delete and edit schematic symbols) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `shell` (merged) |
| PCB Editor (`kicad.Control.editPCB`; key Ctrl+P; Edit PCB in PCB editor) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `shell` (merged) |
| Footprint Editor (`kicad.Control.editFootprints`; key Ctrl+F; Create, delete and edit PCB footprints) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `shell` (merged) |
| Gerber Viewer (`kicad.Control.viewGerbers`; key Ctrl+G; Preview Gerber output files) | kicad/tools/kicad_manager_actions.cpp | gerbview-ui | S | app | none | in progress |  |
| Image Converter (`kicad.Control.convertImage`; key Ctrl+B; Convert bitmap images to schematic or PCB components) | kicad/tools/kicad_manager_actions.cpp | footprint-editor | S | engine | none | not started |  |
| Calculator Tools (`kicad.Control.showCalculator`; Run component calculations, track width calculations, etc.) | kicad/tools/kicad_manager_actions.cpp | calculator-ui | S | app | none | in progress |  |
| Drawing Sheet Editor (`kicad.Control.editDrawingSheet`; key Ctrl+Y; Edit drawing sheet borders and title block) | kicad/tools/kicad_manager_actions.cpp | drawing-sheet-editor | S | app | none | in progress |  |
| Plugin and Content Manager (`kicad.Control.pluginContentManager`; key Ctrl+M; Run Plugin and Content Manager) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress |  |
| Open Text Editor (`kicad.Control.openTextEditor`; Launch preferred text editor) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress |  |
| `kicad.Control.editOtherSch` (internal event, no label) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `shell` (merged) |
| `kicad.Control.editOtherPCB` (internal event, no label) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress | was `shell` (merged) |
| Archive Project... (`kicad.Control.archiveProject`; Archive all project files) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress |  |
| Unarchive Project... (`kicad.Control.unarchiveProject`; Unarchive project files from zip archive) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress |  |
| Browse Project Files (`kicad.Control.OpenProjectDirectory`; Open project directory in file explorer) | kicad/tools/kicad_manager_actions.cpp | project-manager | S | app | none | in progress |  |
| Restore Project from Local History... (`kicad.Control.restoreLocalHistory`; Restore project files from local history) | kicad/tools/kicad_manager_actions.cpp | vcs | S | engine | none | in progress |  |
| Local History (`kicad.Control.showLocalHistory`; Show or hide local history panel) | kicad/tools/kicad_manager_actions.cpp | vcs | S | engine | none | in progress |  |
| `3DViewer.Control` (internal event, no label) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Use raytracing (`3DViewer.Control.toggleRaytacing`; Render current view using Raytracing) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Copy 3D image to clipboard (`3DViewer.Control.copyToClipboard`; Copy the current 3D image to the clipboard) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Export Image... (`3DViewer.Control.exportImage`; Export the Current View as an image file) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Set Pivot (`3DViewer.Control.pivotCenter`; key  ; scope active; Place point around which the board will be rotated (middle mouse click)) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Rotate X Clockwise (`3DViewer.Control.rotateXclockwise`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Rotate X Counterclockwise (`3DViewer.Control.rotateXcounterclockwise`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Rotate Y Clockwise (`3DViewer.Control.rotateYclockwise`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Rotate Y Counterclockwise (`3DViewer.Control.rotateYcounterclockwise`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Rotate Z Clockwise (`3DViewer.Control.rotateZclockwise`; key Shift+R) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Rotate Z Counterclockwise (`3DViewer.Control.rotateZcounterclockwise`; key R) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Move Board Left (`3DViewer.Control.moveLeft`; key Left; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Move Board Right (`3DViewer.Control.moveRight`; key Right; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Move Board Up (`3DViewer.Control.moveUp`; key Up; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Move Board Down (`3DViewer.Control.moveDown`; key Down; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| `3DViewer.Control.homeView` (internal event, no label; key Home; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Flip Board (`3DViewer.Control.flipView`; key F; scope active; Flip the board view) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Toggle Orthographic Projection (`3DViewer.Control.toggleOrtho`; Enable/disable orthographic projection) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| View Front (`3DViewer.Control.viewFront`; key Y; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| View Back (`3DViewer.Control.viewBack`; key Shift+Y; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| View Left (`3DViewer.Control.viewLeft`; key Shift+X; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| View Right (`3DViewer.Control.viewRight`; key X; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| View Top (`3DViewer.Control.viewTop`; key Z; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| View Bottom (`3DViewer.Control.viewBottom`; key Shift+Z; scope active) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| No 3D Grid (`3DViewer.Control.noGrid`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| 3D Grid 10mm (`3DViewer.Control.show10mmGrid`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| 3D Grid 5mm (`3DViewer.Control.show5mmGrid`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| 3D Grid 2.5mm (`3DViewer.Control.show2_5mmGrid`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| 3D Grid 1mm (`3DViewer.Control.show1mmGrid`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Render Realistic Materials (`3DViewer.Control.materialNormal`; scope active; Use all material properties from each 3D model file) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Render Solid Colors (`3DViewer.Control.materialDiffuse`; scope active; Use only the diffuse color property from 3D model file) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Render CAD Colors (`3DViewer.Control.materialCAD`; scope active; Use a CAD color style based on the diffuse color of the material) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Show Through Hole 3D Models (`3DViewer.Control.attributesTHT`; key T; scope active; Show 3D models for 'Through hole' type footprints) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Show SMD 3D Models (`3DViewer.Control.attributesSMD`; key S; scope active; Show 3D models for 'Surface mount' type footprints) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Show Unspecified 3D Models (`3DViewer.Control.attributesOther`; key V; scope active; Show 3D models for 'unspecified' type footprints) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Show 3D Models not in POS File (`3DViewer.Control.attribute_not_in_posfile`; key P; scope active; Show 3D models even if not found in .pos file) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Show 3D Models marked DNP (`3DViewer.Control.attribute_dnp`; key D; scope active; Show 3D models even if marked 'Do Not Place') | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Show Model Bounding Boxes (`3DViewer.Control.showBoundingBoxes`; Show 3D model bounding boxes in realtime renderer) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Show 3D Navigator (`3DViewer.Control.showNavigator`) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| Show Appearance Manager (`3DViewer.Control.showLayersManager`; Show/hide the appearance manager) | 3d-viewer/3d_viewer/tools/eda_3d_actions.cpp | 3d-viewer | S | app | kicad-cli pcb render (view, material and lighting options) | not started |  |
| `cvpcb.Control` (internal event, no label) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| View Selected Footprint (`cvpcb.Control.ShowFootprintViewer`) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Manage Footprint Association Files... (`cvpcb.Control.ShowEquFileTable`; Edit the footprint association files list.  These files are used to automatically assign footprints based on symbol values.) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Save to Schematic (`cvpcb.Control.SaveAssociationsToSchematic`; key Ctrl+S; Save footprint assignments in 'footprint' fields of schematic symbols) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Save to Schematic and File (`cvpcb.Control.SaveAssociationsToFile`; key Ctrl+S; Save footprint assignments in 'footprint' fields of schematic symbols and then save schematic files) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| `cvpcb.Control.changeFocusRight` (internal event, no label; key Tab) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| `cvpcb.Control.changeFocusLeft` (internal event, no label; key Shift+static_cast<int>( WXK_TAB )) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Select Next Unassigned Symbol (`cvpcb.Control.GotoNextNA`; Select next symbol with no footprint assignment) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Select Previous Unassigned Symbol (`cvpcb.Control.GotoPreviousNA`; Select previous symbol with no footprint assignment) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Assign Footprint (`cvpcb.Association.Associate`; key Return) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Automatically Assign Footprints (`cvpcb.Association.AutoAssociate`; Assign footprints automatically using a footprint association file) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Delete Footprint Assignment (`cvpcb.Association.Delete`; key Delete) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Delete All Footprint Assignments (`cvpcb.Association.DeleteAll`) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Use symbol footprint filters (`cvpcb.Control.FilterFPbyFPFilters`; Filter footprint list by footprint filters defined in the symbol) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Filter by pin count (`cvpcb.Control.FilterFPByPin`; Filter footprint list by pin count) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
| Filter by library (`cvpcb.Control.FilterFPbyLibrary`; Filter footprint list by library) | cvpcb/tools/cvpcb_actions.cpp | footprint-assignment | S | engine | none | not started |  |
