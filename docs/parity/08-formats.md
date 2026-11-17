# File formats, importers, exporters, plotters, netlists

Part of [docs/parity.md](../parity.md). File formats, import plugins (`PCB_IO`, `SCH_IO`), exporters, plotters, netlist exporters, BOM. 96 rows.

| Feature | KiCad source | Kelvin stream | Oracle | Status |
| --- | --- | --- | --- | --- |
| Board file `.kicad_pcb` (read and write, all versions KiCad 10 reads) | pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr.cpp, pcb_io_kicad_sexpr_parser.cpp | pcb-io | kicad-cli pcb upgrade (re-save must equal) | not started |
| Footprint file `.kicad_mod` and library directory `.pretty` | pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr.cpp | pcb-io | kicad-cli fp upgrade | not started |
| Schematic file `.kicad_sch` (read and write) | eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr.cpp, sch_io_kicad_sexpr_parser.cpp | sch-io | kicad-cli sch upgrade | not started |
| Symbol library `.kicad_sym` | eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr_lib_cache.cpp | sch-io | kicad-cli sym upgrade | not started |
| Project file `.kicad_pro` (JSON) and project settings schema | common/project/project_file.cpp, common/settings/json_settings.cpp | project-io | none (kicad-cli reads it; observe through pcb drc and sch erc settings) | not started |
| Project local settings `.kicad_prl` | common/project/project_local_settings.cpp | project-io | none | not started |
| Library tables `sym-lib-table`, `fp-lib-table`, `design-block-lib-table` | common/libraries/library_table.cpp, library_table_parser.cpp, library_manager.cpp, common/lib_table.keywords | project-io | kicad-cli fp export svg / sym export svg (resolve library ids through the tables) | not started |
| Net classes, component classes, tuning profiles inside the project file | common/project/net_settings.cpp, component_class_settings.cpp, tuning_profiles.cpp | project-io | kicad-cli pcb drc | not started |
| Custom DRC rules file `.kicad_dru` | pcbnew/drc/drc_rule_parser.cpp, common/drc_rules.keywords | drc | kicad-cli pcb drc --format json | not started |
| Drawing sheet file `.kicad_wks` (parser, model, writer) | common/drawing_sheet/drawing_sheet_parser.cpp, ds_data_model_io.cpp | unassigned | kicad-cli sch export svg (frame and title block) | not started |
| Job set file `.kicad_jobset` | common/jobs/jobset.cpp | unassigned | kicad-cli jobset run | not started |
| Design block `.kicad_block` and library `.kicad_blocks` | common/design_block_io.cpp | unassigned | none | not started |
| Embedded files in boards, schematics, footprints and symbols (compressed payloads) | common/embedded_files.cpp | unassigned | kicad-cli pcb upgrade (re-save) | not started |
| Autosave, backup zip and lock file (`.lck`) handling | common/history_lock.cpp, common/local_history.cpp | unassigned | none | not started |
| Application settings JSON (`kicad_common`, `pcbnew`, `eeschema`, hotkeys, colour themes, grids) | common/settings/settings_manager.cpp, app_settings.cpp, color_settings.cpp, grid_settings.cpp | unassigned | none | not started |
| Hotkey file `.hotkeys` and hotkey store | common/hotkey_store.cpp, hotkeys_basic.cpp | engine-core | none | not started |
| Database library `.kicad_dbl` (symbol source from a database) | eeschema/sch_io/database/sch_io_database.cpp | unassigned | none | not started |
| HTTP library `.kicad_httplib` | eeschema/sch_io/http_lib/sch_io_http_lib.cpp | unassigned | none | not started |
| Legacy schematic `.sch` and legacy symbol library `.lib` + `.dcm` | eeschema/sch_io/kicad_legacy/sch_io_kicad_legacy.cpp | unassigned | kicad-cli sch upgrade (reads legacy) | not started |
| Legacy board `.brd` and legacy footprint library `.mod` | pcbnew/pcb_io/kicad_legacy/pcb_io_kicad_legacy.cpp | unassigned | kicad-cli pcb upgrade (reads legacy) | not started |
| Older versions of the S-expression board, schematic, footprint and symbol formats (version field) | pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp (version switches) | pcb-io, sch-io | kicad-cli pcb/sch/sym/fp upgrade | not started |
| Footprint assignment file `.cmp` and equivalence file `.equ` | cvpcb/readwrite_dlgs.cpp, common/footprint_info.cpp | unassigned | none | not started |
| Macro file `.mcr` | common/tool/ (macro recorder) | unassigned | none | not started |
| Simulator workbook `.wbk` and legacy workbook | eeschema/sim/legacy_workbook.cpp | w5:spice | none | not started |
| IBIS model `.ibs` parser | eeschema/sim/kibis/ | w5:spice | none | not started |
| S-expression formatter (`Prettify`, token writer) | common/richio.cpp, common/io/kicad/kicad_io_utils.cpp | pcb-io, sch-io | cargo xtask roundtrip | done |
| S-expression lexer and parser (`DSNLEXER`, `SEXPR`) | common/dsnlexer.cpp, libs/sexpr/ | pcb-io, sch-io | cargo xtask roundtrip | not started |
| Import: Eagle 6.x XML board `.brd` and library `.lbr` | pcbnew/pcb_io/eagle/pcb_io_eagle.cpp | w5:importers | kicad-cli pcb import --format eagle | not started |
| Import: Altium Designer board `.PcbDoc` and library `.PcbLib`, `.IntLib` | pcbnew/pcb_io/altium/pcb_io_altium_designer.cpp | w5:importers | kicad-cli pcb import --format altium | not started |
| Import: Altium CircuitMaker board `.CMPcbDoc` | pcbnew/pcb_io/altium/pcb_io_altium_circuit_maker.cpp | w5:importers | kicad-cli pcb import --format altium | not started |
| Import: Altium CircuitStudio board `.CSPcbDoc` | pcbnew/pcb_io/altium/pcb_io_altium_circuit_studio.cpp | w5:importers | kicad-cli pcb import --format altium | not started |
| Import: EasyEDA (JLCEDA) Std board and library (`.json`, `.zip`) | pcbnew/pcb_io/easyeda/pcb_io_easyeda_plugin.cpp | w5:importers | none (kicad-cli pcb import has no easyeda format) | not started |
| Import: EasyEDA (JLCEDA) Pro project (`.epro`, `.elibz`, `.zip`) | pcbnew/pcb_io/easyedapro/pcb_io_easyedapro.cpp | unassigned | none | not started |
| Import: Solidworks PCB `.SWPcbDoc` | pcbnew/pcb_io/altium/pcb_io_solidworks.cpp | unassigned | kicad-cli pcb import --format solidworks | not started |
| Import: CADSTAR PCB archive `.cpa` | pcbnew/pcb_io/cadstar/pcb_io_cadstar_archive.cpp | unassigned | kicad-cli pcb import --format cadstar | not started |
| Import: Allegro `.brd` | pcbnew/pcb_io/allegro/pcb_io_allegro.cpp | unassigned | none | not started |
| Import: Fabmaster `.txt`, `.fab` | pcbnew/pcb_io/fabmaster/pcb_io_fabmaster.cpp | unassigned | kicad-cli pcb import --format fabmaster | not started |
| Import: P-CAD 200x ASCII `.pcb` | pcbnew/pcb_io/pcad/pcb_io_pcad.cpp | unassigned | kicad-cli pcb import --format pcad | not started |
| Import: PADS ASCII and binary `.pcb` | pcbnew/pcb_io/pads/pcb_io_pads.cpp, pcb_io_pads_binary.cpp | unassigned | kicad-cli pcb import --format pads | not started |
| Import: gEDA / Lepton PCB `.pcb` and footprint `.fp` | pcbnew/pcb_io/geda/pcb_io_geda.cpp | unassigned | none | not started |
| Import: automatic format detection and layer mapping dialog | pcbnew/pcb_io/pcb_io_mgr.cpp, pcbnew/pcb_io/common/plugin_common_layer_mapping.h | w5:importers | kicad-cli pcb import --format auto | not started |
| Import report (`--report-format json\|text`) | kicad/cli/command_pcb_import.cpp, common/jobs/job_pcb_import.cpp | w5:importers | kicad-cli pcb import --report-format json | not started |
| Import: Eagle schematic `.sch` and library `.lbr` | eeschema/sch_io/eagle/sch_io_eagle.cpp | w5:importers | none | not started |
| Import: Altium schematic `.SchDoc`, library `.SchLib`, `.IntLib` | eeschema/sch_io/altium/sch_io_altium.cpp | w5:importers | none | not started |
| Import: EasyEDA (JLCEDA) Std schematic `.json` | eeschema/sch_io/easyeda/sch_io_easyeda.cpp | w5:importers | none | not started |
| Import: EasyEDA (JLCEDA) Pro schematic and library | eeschema/sch_io/easyedapro/sch_io_easyedapro.cpp | unassigned | none | not started |
| Import: CADSTAR schematic archive `.csa` and parts library | eeschema/sch_io/cadstar/sch_io_cadstar_archive.cpp | unassigned | none | not started |
| Import: LTspice schematic `.asc` | eeschema/sch_io/ltspice/sch_io_ltspice.cpp | unassigned | none | not started |
| Import: PADS Logic schematic and library | eeschema/sch_io/pads/sch_io_pads.cpp | unassigned | none | not started |
| Import: gEDA / Lepton schematic `.sch` | eeschema/sch_io/geda/sch_io_geda.cpp | unassigned | none | not started |
| Gerber X2 writer (RS-274X, X2 attributes, aperture macros, netlist attributes, Protel or KiCad extensions) | common/plotters/GERBER_plotter.cpp, pcbnew/plot_board_layers.cpp | fab | kicad-cli pcb export gerbers (+ second-opinion raster compare) | not started |
| Gerber job file `.gbrjob` writer | pcbnew/exporters/gerber_jobfile_writer.cpp | fab | kicad-cli pcb export gerbers | not started |
| Excellon drill writer (PTH and NPTH, oval slots, units, zeros formats, mirror, minimal header) | pcbnew/exporters/gendrill_excellon_writer.cpp, gendrill_writer_base.cpp | fab | kicad-cli pcb export drill --format excellon | not started |
| Gerber drill writer (X2 drill files, tenting file) | pcbnew/exporters/gendrill_gerber_writer.cpp | fab | kicad-cli pcb export drill --format gerber | not started |
| Drill map and report (pdf, gerberx2, ps, dxf, svg) | pcbnew/exporters/gendrill_writer_base.cpp | fab | kicad-cli pcb export drill --generate-map --generate-report | not started |
| Position file writer (ascii, csv, gerber; SMD only, exclude through-hole, exclude DNP, bottom negate X) | pcbnew/exporters/place_file_exporter.cpp, gerber_placefile_writer.cpp | fab | kicad-cli pcb export pos | not started |
| IPC-D-356 netlist writer | pcbnew/exporters/export_d356.cpp | fab | kicad-cli pcb export ipcd356 | not started |
| IPC-2581 writer (versions B and C, BOM columns, compress) | pcbnew/pcb_io/ipc2581/pcb_io_ipc2581.cpp | fab | kicad-cli pcb export ipc2581 | not started |
| ODB++ writer (zip, tgz or directory) | pcbnew/pcb_io/odbpp/pcb_io_odbpp.cpp | fab | kicad-cli pcb export odb | not started |
| Specctra DSN export | pcbnew/specctra_import_export/specctra_export.cpp | fab | none (GUI only; compare with Freerouting load) | not started |
| Specctra SES import | pcbnew/specctra_import_export/specctra_import.cpp | fab | none (GUI only) | not started |
| SVG plotter (layers, theme, page size modes, drill shapes) | common/plotters/SVG_plotter.cpp | fab | kicad-cli pcb export svg | not started |
| PDF plotter (stroke font, outline font, property popups, hierarchical links) | common/plotters/PDF_plotter.cpp, pdf_stroke_font.cpp, pdf_outline_font.cpp | fab | kicad-cli pcb export pdf | not started |
| PostScript plotter (scale factors, track width correction, force A4) | common/plotters/PS_plotter.cpp | fab | kicad-cli pcb export ps | not started |
| DXF plotter (contours, units, drill shapes) | common/plotters/DXF_plotter.cpp | fab | kicad-cli pcb export dxf | not started |
| Plot parameter model stored in the board file | pcbnew/pcb_plot_params.cpp, pcbnew/plotcontroller.h | fab | kicad-cli pcb export gerbers --board-plot-params | not started |
| Board layer plotting (copper, mask subtract, silk, fab layers, DNP sketch and crossout) | pcbnew/plot_board_layers.cpp, plot_brditems_plotter.cpp, pcbplot.cpp | fab | kicad-cli pcb export svg/pdf/gerbers | not started |
| Board statistics report | pcbnew/board_statistics.cpp, board_statistics_report.cpp | unassigned | kicad-cli pcb export stats | not started |
| Board report file `.rpt` | pcbnew/exporters/ (generate report in board_editor_control.cpp) | unassigned | none | not started |
| GenCAD export | pcbnew/exporters/export_gencad.cpp, export_gencad_writer.cpp | unassigned | kicad-cli pcb export gencad | not started |
| IDF export | pcbnew/exporters/export_idf.cpp | unassigned | none | not started |
| Hyperlynx export | pcbnew/exporters/export_hyperlynx.cpp | unassigned | none | not started |
| VRML export | pcbnew/exporters/exporter_vrml.cpp | unassigned | kicad-cli pcb export vrml | not started |
| Footprint associations export | pcbnew/exporters/export_footprint_associations.cpp | unassigned | none | not started |
| STEP and STEPZ export (OpenCASCADE) | pcbnew/exporters/step/ | w5:step-export | kicad-cli pcb export step / stpz | not started |
| 3D mesh and CAD exports: BREP, XAO, PLY, STL, GLB, U3D, 3D PDF | pcbnew/exporters/step/, pcbnew/exporters/u3d/ | unassigned | kicad-cli pcb export brep/xao/ply/stl/glb/u3d/3dpdf | not started |
| Fab plot of the schematic (SVG, PDF, PS, DXF, HPGL) | eeschema/sch_plotter.cpp | unassigned | kicad-cli sch export svg/pdf/ps/dxf/hpgl | not started |
| Footprint and symbol SVG export | pcbnew/generate_footprint_info.cpp, eeschema/sch_plotter.cpp | unassigned | kicad-cli fp export svg / sym export svg | not started |
| 3D render to PNG or JPEG | 3d-viewer/3d_rendering/ | w5:3d-viewer | kicad-cli pcb render | not started |
| Netlist: KiCad S-expression (`kicadsexpr`) | eeschema/netlist_exporters/netlist_exporter_kicad.cpp | sch-connectivity | kicad-cli sch export netlist --format kicadsexpr | not started |
| Netlist: KiCad XML (`kicadxml`) | eeschema/netlist_exporters/netlist_exporter_xml.cpp | sch-connectivity | kicad-cli sch export netlist --format kicadxml | not started |
| Netlist: CADSTAR (`cadstar`) | eeschema/netlist_exporters/netlist_exporter_cadstar.cpp | sch-connectivity | kicad-cli sch export netlist --format cadstar | not started |
| Netlist: OrCAD PCB2 (`orcadpcb2`) | eeschema/netlist_exporters/netlist_exporter_orcadpcb2.cpp | sch-connectivity | kicad-cli sch export netlist --format orcadpcb2 | not started |
| Netlist: SPICE (`spice`) | eeschema/netlist_exporters/netlist_exporter_spice.cpp | sch-connectivity | kicad-cli sch export netlist --format spice | not started |
| Netlist: SPICE model (`spicemodel`) | eeschema/netlist_exporters/netlist_exporter_spice_model.cpp | sch-connectivity | kicad-cli sch export netlist --format spicemodel | not started |
| Netlist: PADS (`pads`) | eeschema/netlist_exporters/netlist_exporter_pads.cpp | sch-connectivity | kicad-cli sch export netlist --format pads | not started |
| Netlist: Allegro (`allegro`) | eeschema/netlist_exporters/netlist_exporter_allegro.cpp | sch-connectivity | kicad-cli sch export netlist --format allegro | not started |
| Netlist generator, incremental netlister and variant handling | eeschema/netlist_exporters/netlist_generator.cpp, netlist_exporter_base.cpp | sch-connectivity | kicad-cli sch export netlist --variant | not started |
| Netlist reader for the board (KiCad and legacy netlist, update board from netlist) | pcbnew/netlist_reader/kicad_netlist_reader.cpp, legacy_netlist_reader.cpp, board_netlist_updater.cpp | sch-edit | kicad-cli pcb drc --schematic-parity | not started |
| BOM export (presets, group by, sort, filter, delimiters, variants) | eeschema/fields_data_model.cpp, eeschema/eeschema_jobs_handler.cpp | fab | kicad-cli sch export bom | not started |
| BOM from the board | pcbnew/build_BOM_from_board.cpp | fab | none | not started |
| Legacy Python BOM XML (`python-bom`) and external BOM plugins | eeschema/bom_plugins.cpp | unassigned | kicad-cli sch export python-bom | not started |
| Gerber and Excellon reading (RS-274X, X2 attributes, aperture macros, drill files, job file) | gerbview/rs274x.cpp, gerbview/excellon_read_drill_file.cpp, gerbview/job_file_reader.cpp | gerber | all KiCad-exported Gerber and drill files parse | not started |
| Gerber export to a board (layer map, import into pcbnew) | gerbview/export_to_pcbnew.cpp | w5:gerber-viewer-ui | none | not started |
| Clipboard formats (KiCad clipboard for boards, schematics, symbols, footprints) | pcbnew/kicad_clipboard.cpp, eeschema/tools/sch_edit_tool.cpp | unassigned | none | not started |
| Graphics import (DXF, SVG) into the board, schematic, footprint, symbol | pcbnew/import_gfx/, eeschema/import_gfx/, common/import_gfx/ | unassigned | none | not started |
