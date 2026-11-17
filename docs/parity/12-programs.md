# Other programs and services

Part of [docs/parity.md](../parity.md). Capabilities of the other programs that the action and dialog lists do not cover. 190 rows.

| Feature | KiCad source | Kelvin stream | Oracle | Status |
| --- | --- | --- | --- | --- |
| 3D viewer: OpenGL renderer (board adapter, layer items, copper, mask, silk, paste, models) | 3d-viewer/3d_rendering/opengl/ | w5:3d-viewer | kicad-cli pcb render --quality basic (by eye) | not started |
| 3D viewer: Raytracing renderer (materials, lights, shadows, SSAO post-processing) | 3d-viewer/3d_rendering/raytracing/ | w5:3d-viewer | kicad-cli pcb render --quality high (by eye) | not started |
| 3D viewer: Board 3D geometry builder (`create_3Dgraphic_brd_items`, layer items, holes, vias) | 3d-viewer/3d_rendering/ (board_adapter, create_layer_items) | w5:3d-viewer | kicad-cli pcb export glb / stl (mesh equals) | not started |
| 3D viewer: 3D model cache and loaders (VRML wrl, STEP stp/step/stpz, IGES igs, IDF via plugins) | 3d-viewer/3d_cache/, plugins/3d/vrml, plugins/3d/oce, plugins/3d/idf | w5:3d-viewer | kicad-cli pcb export step (model placement) | not started |
| 3D viewer: 3D model scene graph (`sg`) and model substitution (wrl to step) | 3d-viewer/3d_cache/sg/, 3d-viewer/3d_cache/model_substitution_helpers.cpp | w5:3d-viewer | kicad-cli pcb export step --subst-models | not started |
| 3D viewer: Layer presets and appearance manager (visible layers, colours, board-stackup colours) | 3d-viewer/3d_viewer/ (appearance controls, layer presets) | w5:3d-viewer | kicad-cli pcb render --preset | not started |
| 3D viewer: Camera: trackball, pivot, perspective and orthographic, preset views | 3d-viewer/3d_rendering/track_ball.cpp, 3d-viewer/3d_canvas/eda_3d_canvas_pivot.cpp | w5:3d-viewer | kicad-cli pcb render --rotate/--pan/--zoom/--perspective/--side | not started |
| 3D viewer: Space mouse and NavLib input | 3d-viewer/3d_spacenav/, 3d-viewer/3d_navlib/ | w5:3d-viewer | none | not started |
| 3D viewer: Model viewer inside the footprint properties dialog (3D model preview) | 3d-viewer/3d_model_viewer/ | w5:3d-viewer | none | not started |
| 3D viewer: 3D viewer settings (render quality, lights, floor, shadows, SSAO) | 3d-viewer/3d_viewer/eda_3d_viewer_settings.cpp | w5:3d-viewer | kicad-cli pcb render --quality/--floor/--light-* | not started |
| Gerber viewer: Layer stack of up to 32 Gerber layers (load, clear, reorder, map) | gerbview/gerber_file_image_list.cpp, gerbview_frame.cpp | w5:gerber-viewer-ui | none (judge by eye against KiCad Gerber viewer) | not started |
| Gerber viewer: D-code table and aperture macros display | gerbview/dcode.cpp, aperture_macro.cpp, am_primitive.cpp, am_param.cpp | w5:gerber-viewer-ui | none (judge by eye against KiCad Gerber viewer) | not started |
| Gerber viewer: X2 attribute display (file, aperture, object attributes) | gerbview/X2_gerber_attributes.cpp | w5:gerber-viewer-ui | none (judge by eye against KiCad Gerber viewer) | not started |
| Gerber viewer: Highlight by net, component, attribute, D-code | gerbview/gerber_collectors.cpp | w5:gerber-viewer-ui | none (judge by eye against KiCad Gerber viewer) | not started |
| Gerber viewer: Draw modes (outline, negative, XOR, force opacity, flipped view) | gerbview/gerbview_painter.cpp | w5:gerber-viewer-ui | none (judge by eye against KiCad Gerber viewer) | not started |
| Gerber viewer: Gerber printing | gerbview/gerbview_printout.cpp | w5:gerber-viewer-ui | none (judge by eye against KiCad Gerber viewer) | not started |
| Drawing-sheet editor: Drawing sheet items: line, rectangle, text, polygon, bitmap, page and title block fields | common/drawing_sheet/ds_data_item.cpp, ds_data_model.cpp | w5:drawing-sheet-editor | kicad-cli sch export svg --drawing-sheet | not started |
| Drawing-sheet editor: Repeat parameters, anchors, page options (all pages, page 1, not on page 1), incrementing text | common/drawing_sheet/ds_data_item.cpp | w5:drawing-sheet-editor | kicad-cli sch export svg --drawing-sheet | not started |
| Drawing-sheet editor: Drawing sheet default description and preview with sample title block data | common/drawing_sheet/drawing_sheet_default_description.cpp, pagelayout_editor/pl_editor_layout.cpp | w5:drawing-sheet-editor | kicad-cli sch export svg --drawing-sheet | not started |
| Drawing-sheet editor: Drawing sheet undo and redo (proxy items) | common/drawing_sheet/ds_proxy_undo_item.cpp, pagelayout_editor/pl_editor_undo_redo.cpp | w5:drawing-sheet-editor | kicad-cli sch export svg --drawing-sheet | not started |
| Drawing-sheet editor: Drawing sheet renderer (painter) | common/drawing_sheet/ds_painter.cpp | w5:drawing-sheet-editor | kicad-cli sch export svg --drawing-sheet | not started |
| Calculator: Regulators (linear regulator resistor and voltage calculation, regulator data file) | pcb_calculator/calculator_panels/panel_regulator.cpp, pcb_calculator/class_regulator_data.h | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Track width versus current (IPC-2221 formulas) | pcb_calculator/calculator_panels/panel_track_width.cpp, pcb_calculator/tracks_width_versus_current_formula.md | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Via size (resistance, inductance, capacitance, thermal) | pcb_calculator/calculator_panels/panel_via_size.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Electrical spacing (IPC-2221, IEC 60664) | pcb_calculator/calculator_panels/panel_electrical_spacing.cpp, panel_electrical_spacing_ipc2221.cpp, panel_electrical_spacing_iec60664.cpp, iec60664.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Board classes (IPC board class table) | pcb_calculator/calculator_panels/panel_board_class.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Transmission line calculators: microstrip, coplanar waveguide, stripline, rectangular waveguide, coax, twisted pair, coupled microstrip, coupled stripline | pcb_calculator/transline/ (microstrip, coplanar, stripline, rectwaveguide, coax, twistedpair, c_microstrip, c_stripline) | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: RF attenuators: pi, tee, bridged tee, resistive splitter | pcb_calculator/attenuators/ | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Resistor calculator (R substitution, E-series) | pcb_calculator/calculator_panels/panel_r_calculator.cpp, panel_eseries_display.cpp, pcb_calculator/eseries.cpp, resistor_substitution_utils.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Color code (resistor bands) | pcb_calculator/calculator_panels/panel_color_code.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Cable size | pcb_calculator/calculator_panels/panel_cable_size.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Fusing current | pcb_calculator/calculator_panels/panel_fusing_current.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Galvanic corrosion | pcb_calculator/calculator_panels/panel_galvanic_corrosion.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Wavelength | pcb_calculator/calculator_panels/panel_wavelength.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Calculator: Calculator data file read and write | pcb_calculator/datafile_read_write.cpp, params_read_write.cpp | w5:calculators | none (KiCad has no CLI for the calculator; compare formulas against KiCad GUI) | not started |
| Image converter: Bitmap to footprint (silkscreen or other layers, threshold, negative, scale, border) | bitmap2component/bitmap2component.cpp, bitmap2cmp_panel.cpp, bitmap2cmp_control.cpp | unassigned | none | not started |
| Image converter: Bitmap to symbol | bitmap2component/bitmap2component.cpp, bitmap2cmp_panel.cpp, bitmap2cmp_control.cpp | unassigned | none | not started |
| Image converter: Bitmap to drawing sheet | bitmap2component/bitmap2component.cpp, bitmap2cmp_panel.cpp, bitmap2cmp_control.cpp | unassigned | none | not started |
| Image converter: Bitmap to PCB layer image | bitmap2component/bitmap2component.cpp, bitmap2cmp_panel.cpp, bitmap2cmp_control.cpp | unassigned | none | not started |
| Footprint assignment: auto-association by footprint filters and equivalence files | cvpcb/auto_associate.cpp, cvpcb_mainframe.cpp | unassigned | none | not started |
| Footprint assignment: footprint viewer with 3D preview | cvpcb/display_footprints_frame.cpp | unassigned | none | not started |
| Simulator: ngspice shared-library adapter (load, run, halt, get vectors) | eeschema/sim/ngspice.cpp, spice_simulator.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: Analysis commands: OP, DC sweep, AC, transient, noise, distortion, S-parameter, FFT (`.op .dc .ac .tran .noise .disto .sp`) | eeschema/sim/simulator_frame.cpp, sim_types.h, spice_circuit_model.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: Simulation model library: SPICE library files, IBIS, subcircuits, raw SPICE | eeschema/sim/sim_library.cpp, sim_library_spice.cpp, sim_library_ibis.cpp, sim_lib_mgr.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: Ideal models (R, L, C, mutual inductance L_mutual, potentiometer) | eeschema/sim/sim_model_ideal.cpp, sim_model_l_mutual.cpp, sim_model_r_pot.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: Sources, behavioural, switch and transmission-line models | eeschema/sim/sim_model_source.cpp, sim_model_behavioral.cpp, sim_model_switch.cpp, sim_model_tline.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: ngspice device models (BJT, diode, JFET, MES, HFET, MOS 1-9, BSIM1-4, B3SOI, B4SOI, HiCUM2, VBIC, HSIM) | eeschema/sim/sim_model_ngspice.cpp, eeschema/sim/sim_model_ngspice_data_*.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: XSPICE code models | eeschema/sim/sim_model_xspice.cpp, sim_xspice_parser.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: Model serialization into symbol fields (Sim.Device, Sim.Type, Sim.Params, Sim.Pins) | eeschema/sim/sim_model_serializer.cpp, sim_property.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: SPICE netlist generator (spice_generator, directives, library includes) | eeschema/sim/spice_generator.cpp, spice_model_parser.cpp, spice_library_parser.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: Plot tabs: traces, cursors, measurements, user-defined signals, legend, dark mode, export (PNG, CSV, clipboard, to schematic) | eeschema/sim/sim_plot_tab.cpp, sim_tab.cpp, sim_plot_colors.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: Tuner (interactive component value sliders) and probe tools | eeschema/sim/simulator_frame.cpp, eeschema/widgets/tuner_slider.cpp | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| Simulator: Simulator settings and preferences | eeschema/sim/spice_settings.cpp, sim_preferences.h | w5:spice | KiCad QA qa/tests/spice, kicad-cli sch export netlist --format spice | not started |
| IPC API server (protobuf over NNG sockets), plugin manager, plugin launch | common/api/api_server.cpp, api_plugin_manager.cpp, api_plugin.cpp, api/proto/ | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API schema (`api.v1.schema.json`) for plugin manifests | api/schemas/api.v1.schema.json | w5:ipc-api | KiCad QA qa/tests/common/test_json_schema_validator.cpp | not started |
| IPC API command `AddEmbeddedFiles` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `AddToSelection` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `AddVariant` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `BeginCommit` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `CheckPadstackPresenceOnLayers` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `ClearSelection` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetVersion` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `CopyVariant` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `CreateItems` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `DeleteItems` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `DeleteVariant` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `EndCommit` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `ExpandTextVariables` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `FlipItems` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetActiveLayer` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetBoardEditorAppearanceSettings` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetBoardEnabledLayers` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetBoardLayerByName` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetBoardLayerName` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetBoardStackup` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetBoundingBox` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetConnectedItems` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetCurrentVariant` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetEmbeddedFiles` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetGraphicsDefaults` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetItems` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetItemsById` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetItemsByNet` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetItemsByNetClass` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetKiCadBinaryPath` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetNetClasses` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetNetClassForNets` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetNets` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetOpenDocuments` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetPadShapeAsPolygon` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetPluginSettingsPath` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetSelection` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetTextAsShapes` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetTextVariables` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetTitleBlockInfo` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetVariants` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `GetVisibleLayers` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `HitTest` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `InjectDrcError` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `InteractiveMoveItems` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `ParseAndCreateItemsFromString` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `Ping` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `RefillZones` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `RemoveFromSelection` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `RenameVariant` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `RevertDocument` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `RunAction` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SaveCopyOfDocument` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SaveDocument` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SaveDocumentToString` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SaveSelectionToString` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetActiveLayer` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetBoardEditorAppearanceSettings` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetBoardEnabledLayers` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetBoardOrigin` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetCurrentVariant` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetEmbeddedFiles` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetNetClasses` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetTextVariables` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetTitleBlockInfo` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetVariantDescription` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `SetVisibleLayers` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API command `UpdateItems` | pcbnew/api/api_handler_pcb.cpp, common/api/api_handler_common.cpp, common/api/api_handler_editor.cpp | w5:ipc-api | KiCad QA qa/tests/api | not started |
| IPC API schematic handler (schematic items and commands in `schematic_commands.proto`) | eeschema/api/api_handler_sch.cpp, api/proto/schematic/ | w5:ipc-api | KiCad QA qa/tests/api | not started |
| Python scripting: embedded interpreter, `pcbnew` module (SWIG), action plugins, scripting console (`kipython`) | scripting/, pcbnew/python/, pcbnew/action_plugin.cpp | unassigned | KiCad QA qa/tests/pcbnewswig | not started |
| Project manager: Project tree (files, directories, open with, rename, delete, copy) | kicad/project_tree.cpp, project_tree_pane.cpp, project_tree_item.cpp | unassigned | none | not started |
| Project manager: Project templates (create project from template, template selector) | kicad/project_template.cpp, kicad/dialogs/dialog_template_selector.cpp | unassigned | none | not started |
| Project manager: Project import of non-KiCad projects | kicad/import_proj.cpp, import_project.cpp | unassigned | none | not started |
| Project manager: Update manager (new release notice) | kicad/update_manager.cpp | unassigned | none | not started |
| Project manager: Plugin and Content Manager: repositories, package install, update, remove, dependencies | kicad/pcm/ (pcm.cpp, pcm_data.cpp, pcm_task_manager.cpp) | unassigned | none | not started |
| Project manager: Local history pane (project snapshots, restore) | kicad/local_history_pane.cpp, common/local_history.cpp | unassigned | none | not started |
| Project manager: Version control: init, clone, commit, branch, switch, push, pull, revert, resolve conflict, compare, status in project tree | common/git/, kicad/project_tree.cpp | unassigned | none | not started |
| Project manager: Start wizard (libraries, privacy, settings) | common/startwizard/ | unassigned | none | not started |
| Project manager: Remote providers (OAuth, secure token store, remote symbols) | common/remote_provider_client.cpp, remote_provider_settings.cpp | unassigned | none | not started |
| Job type `export_pcb_3d` | common/jobs/job_export_pcb_3d.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_drill` | common/jobs/job_export_pcb_drill.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_dxf` | common/jobs/job_export_pcb_dxf.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_gencad` | common/jobs/job_export_pcb_gencad.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_gerber` | common/jobs/job_export_pcb_gerber.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_gerbers` | common/jobs/job_export_pcb_gerbers.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_ipc2581` | common/jobs/job_export_pcb_ipc2581.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_ipcd356` | common/jobs/job_export_pcb_ipcd356.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_odb` | common/jobs/job_export_pcb_odb.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_pdf` | common/jobs/job_export_pcb_pdf.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_plot` | common/jobs/job_export_pcb_plot.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_pos` | common/jobs/job_export_pcb_pos.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_ps` | common/jobs/job_export_pcb_ps.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_stats` | common/jobs/job_export_pcb_stats.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_pcb_svg` | common/jobs/job_export_pcb_svg.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_sch_bom` | common/jobs/job_export_sch_bom.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_sch_netlist` | common/jobs/job_export_sch_netlist.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_sch_plot` | common/jobs/job_export_sch_plot.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `export_sch_pythonbom` | common/jobs/job_export_sch_pythonbom.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `fp_export_svg` | common/jobs/job_fp_export_svg.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `fp_upgrade` | common/jobs/job_fp_upgrade.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `pcb_drc` | common/jobs/job_pcb_drc.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `pcb_import` | common/jobs/job_pcb_import.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `pcb_render` | common/jobs/job_pcb_render.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `pcb_upgrade` | common/jobs/job_pcb_upgrade.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `sch_erc` | common/jobs/job_sch_erc.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `sch_upgrade` | common/jobs/job_sch_upgrade.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `special_copyfiles` | common/jobs/job_special_copyfiles.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `special_execute` | common/jobs/job_special_execute.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `sym_export_svg` | common/jobs/job_sym_export_svg.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Job type `sym_upgrade` | common/jobs/job_sym_upgrade.cpp | unassigned | kicad-cli jobset run (runs this job from a `.kicad_jobset`) | not started |
| Jobsets: Jobset runner (sequential jobs, stop on error, per-output selection) | common/jobs/jobset.cpp, kicad/jobs_runner.cpp | unassigned | kicad-cli jobset run | not started |
| Jobsets: Jobs output: folder and archive | common/jobs/jobs_output_folder.cpp, jobs_output_archive.cpp | unassigned | kicad-cli jobset run | not started |
| Jobsets: Job registry and dispatcher | common/jobs/job_registry.cpp, job_dispatcher.cpp | unassigned | kicad-cli jobset run | not started |
| Jobsets: Jobset editor panel | kicad/dialogs/panel_jobset.cpp | unassigned | kicad-cli jobset run | not started |
| Design blocks: Design block library (read, write, tree, search, info) | common/design_block_library_adapter.cpp, design_block_io.cpp, design_block_info.cpp | unassigned | none | not started |
| Design blocks: Design block panel (place, save from sheet or selection, update from board or sheet, delete, properties) | pcbnew/tools/pcb_design_block_control.cpp, eeschema/tools/sch_design_block_control.cpp | unassigned | none | not started |
| Design blocks: Linked design blocks (apply layout, save to linked block) | pcbnew/pcb_design_block_utils.cpp, eeschema/sch_design_block_utils.cpp | unassigned | none | not started |
| Autoplacer and footprint spreading (`AR_AUTOPLACER`, `spread_footprints`) | pcbnew/autorouter/ar_autoplacer.cpp, ar_matrix.cpp, autoplace_tool.cpp, spread_footprints.cpp | unassigned | none | not started |
| Microwave footprints: gap, stub, arc stub, polygonal shape, inductor | pcbnew/microwave/microwave_footprint.cpp, microwave_inductor.cpp, microwave_polygon.cpp, microwave_tool.cpp | unassigned | none | not started |
| Board tables: board characteristics table and stackup table items | pcbnew/board_tables/board_characteristics_table.cpp, board_stackup_table.cpp | unassigned | kicad-cli pcb upgrade (re-save) | not started |
| Component classes: assignment rules, cache and manager | pcbnew/component_classes/component_class.cpp, component_class_assignment_rule.cpp, component_class_cache_proxy.cpp, component_class_manager.cpp | unassigned | KiCad QA qa/tests/pcbnew/test_component_classes.cpp; kicad-cli pcb drc (`hasComponentClass`) | not started |
| Board merge for version control (`kigit_pcb_merge`) | pcbnew/git/kigit_pcb_merge.cpp | unassigned | none | not started |
| Legacy symbol library reader (`.lib`, `.dcm`) and symbol library adapter | eeschema/libraries/legacy_symbol_library.cpp, eeschema/libraries/symbol_library_adapter.cpp | unassigned | kicad-cli sym upgrade (reads legacy) | not started |
| Symbol viewer (browse symbol libraries with preview) | eeschema/symbol_viewer_frame.cpp | editors | none | not started |
| Symbol chooser (search, filter and preview when placing a symbol) | eeschema/symbol_chooser_frame.cpp, common/lib_tree_model_adapter.cpp | editors | none | not started |
| Footprint viewer (browse footprint libraries with preview and 3D) | pcbnew/footprint_viewer_frame.cpp | editors | none | not started |
| Footprint chooser (search, filter and preview when placing a footprint) | pcbnew/footprint_chooser_frame.cpp, common/lib_tree_model_adapter.cpp | editors | none | not started |
| Symbol editor services: import and export of symbols, undo and redo, library manager, plotter, logger | eeschema/symbol_editor/symbol_editor_import_export.cpp, symbol_editor_undo_redo.cpp, lib_symbol_library_manager.cpp, symbol_editor_plotter.cpp, lib_logger.cpp | editors | kicad-cli sym export svg | not started |
| BOM and netlist plugin scripts shipped with KiCad (CSV, HTML, TXT BOMs, round-robin value, CADSTAR, OrCAD and PADS netlist forms) | eeschema/python_scripts/ | unassigned | kicad-cli sch export python-bom | not started |
| Interactive drawing overlays: arc and Bezier assistants, rulers, snap indicator, construction geometry, selection area, polygon preview | common/preview_items/ | unassigned | none | not started |
| Space mouse input for the 2D editors (SpaceNav and NavLib) | common/spacenav/, pcbnew/navlib/, eeschema/navlib/ | unassigned | none | not started |
| Authentication for remote providers: OAuth loopback server, PKCE, session, secure token store | common/oauth/ | unassigned | KiCad QA qa/tests/common/test_oauth_pkce.cpp, test_oauth_loopback_server.cpp, test_secure_token_store.cpp | not started |
| HTTP and database library connections (fields from a remote or SQL source) | common/http_lib/http_lib_connection.cpp, common/database/database_connection.cpp | unassigned | KiCad QA qa/tests/common/test_database.cpp, qa/tests/eeschema/test_http_lib_connection.cpp | not started |
| Netlist reader shared by the board and the CLI (KiCad S-expression and legacy netlists) | common/netlist_reader/netlist_reader.cpp, common/netlist_reader/kicad_netlist_reader.cpp, common/netlist_reader/legacy_netlist_reader.cpp | sch-edit | kicad-cli pcb drc --schematic-parity | not started |
| Transmission line calculations shared by the calculator and the router | common/transline_calculations/ | w5:calculators | none | not started |
