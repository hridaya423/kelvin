# File formats, importers, exporters, plotters, netlists

Part of [docs/parity.md](../parity.md). File formats, import plugins (`PCB_IO`, `SCH_IO`), exporters, plotters, netlist exporters, BOM. 96 rows.

Status, stream and note: set by the ledger run of 2026-11-17 (method in [docs/progress/parity-ledger.md](../progress/parity-ledger.md)); a row is `done` only with a gate result in a progress file.

| Feature | KiCad source | Kelvin stream | Oracle | Status | Note |
| --- | --- | --- | --- | --- | --- |
| Board file `.kicad_pcb` (read and write, all versions KiCad 10 reads) | pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr.cpp, pcb_io_kicad_sexpr_parser.cpp | pcb-io | kicad-cli pcb upgrade (re-save must equal) | partial | pcb-io.md: pcb-roundtrip 309 identical of 314 demos; 10 different over the corpus, all explained; the KiCad 5 dimension format is open (pcb-io-2) |
| Footprint file `.kicad_mod` and library directory `.pretty` | pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr.cpp | pcb-io | kicad-cli fp upgrade | partial | pcb-io.md: reader and writer done; text boxes and tables inside footprints are errors; stock-library gate belongs to pcb-io-2 |
| Schematic file `.kicad_sch` (read and write) | eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr.cpp, sch_io_kicad_sexpr_parser.cpp | sch-io | kicad-cli sch upgrade | done | sch-io.md: sch-roundtrip identical 689, different 0, error 0 |
| Symbol library `.kicad_sym` | eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr_lib_cache.cpp | sch-io | kicad-cli sym upgrade | done | sch-io.md: sch-roundtrip covers 44 corpus and 223 stock libraries, 0 different |
| Project file `.kicad_pro` (JSON) and project settings schema | common/project/project_file.cpp, common/settings/json_settings.cpp | project-manager | none (kicad-cli reads it; observe through pcb drc and sch erc settings) | partial | project-io.md: 323 identical, 123 older-format, 1 different of 447; schema migration and defaults for missing keys open; was `project-io` (merged) |
| Project local settings `.kicad_prl` | common/project/project_local_settings.cpp | project-manager | none | partial | project-io.md: only 2 older-format files in the corpus; no KiCad 10 file checks the writer; was `project-io` (merged) |
| Library tables `sym-lib-table`, `fp-lib-table`, `design-block-lib-table` | common/libraries/library_table.cpp, library_table_parser.cpp, library_manager.cpp, common/lib_table.keywords | project-manager | kicad-cli fp export svg / sym export svg (resolve library ids through the tables) | partial | project-io.md: sym-lib-table and fp-lib-table verified; design-block-lib-table is not covered; was `project-io` (merged) |
| Net classes, component classes, tuning profiles inside the project file | common/project/net_settings.cpp, component_class_settings.cpp, tuning_profiles.cpp | project-manager | kicad-cli pcb drc | partial | project-io.md: net settings typed; component classes and tuning profiles kept as raw JSON; was `project-io` (merged) |
| Custom DRC rules file `.kicad_dru` | pcbnew/drc/drc_rule_parser.cpp, common/drc_rules.keywords | drc | kicad-cli pcb drc --format json | partial | libeval.md: 54 of 54 corpus rule files parse; drc-engine.md: text variables in rule files and board layer names open |
| Drawing sheet file `.kicad_wks` (parser, model, writer) | common/drawing_sheet/drawing_sheet_parser.cpp, ds_data_model_io.cpp | drawing-sheet-editor | kicad-cli sch export svg (frame and title block) | partial | project-io.md: 40 older-format files re-read and re-write stable; no KiCad 10 header file; pngdata open |
| Job set file `.kicad_jobset` | common/jobs/jobset.cpp | cli-jobs | kicad-cli jobset run | partial | cli-surface.md: 3 of 3 corpus files canonical, 0 byte-identical |
| Design block `.kicad_block` and library `.kicad_blocks` | common/design_block_io.cpp | design-blocks | none | not started |  |
| Embedded files in boards, schematics, footprints and symbols (compressed payloads) | common/embedded_files.cpp | pcb-io-2 | kicad-cli pcb upgrade (re-save) | partial | pcb-io.md and sch-io.md: payload parse and write ported; no progress file covers compression |
| Autosave, backup zip and lock file (`.lck`) handling | common/history_lock.cpp, common/local_history.cpp | project-manager | none | not started |  |
| Application settings JSON (`kicad_common`, `pcbnew`, `eeschema`, hotkeys, colour themes, grids) | common/settings/settings_manager.cpp, app_settings.cpp, color_settings.cpp, grid_settings.cpp | app-wire | none | partial | settings.md: 27 real files load with 0 keys lost; migrations of legacy files skipped |
| Hotkey file `.hotkeys` and hotkey store | common/hotkey_store.cpp, hotkeys_basic.cpp | engine-core | none | done | actions.md: 251 default keys survive the name round trip; user hotkey file write then read equal |
| Database library `.kicad_dbl` (symbol source from a database) | eeschema/sch_io/database/sch_io_database.cpp | import-misc | none | not started |  |
| HTTP library `.kicad_httplib` | eeschema/sch_io/http_lib/sch_io_http_lib.cpp | import-misc | none | not started |  |
| Legacy schematic `.sch` and legacy symbol library `.lib` + `.dcm` | eeschema/sch_io/kicad_legacy/sch_io_kicad_legacy.cpp | import-misc | kicad-cli sch upgrade (reads legacy) | partial | erc.md: legacy-lib-compare 19 of 19 `.lib` files equal kicad-cli sym upgrade; legacy `.sch` and `.dcm` open |
| Legacy board `.brd` and legacy footprint library `.mod` | pcbnew/pcb_io/kicad_legacy/pcb_io_kicad_legacy.cpp | import-misc | kicad-cli pcb upgrade (reads legacy) | not started |  |
| Older versions of the S-expression board, schematic, footprint and symbol formats (version field) | pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp (version switches) | pcb-io, sch-io | kicad-cli pcb/sch/sym/fp upgrade | partial | sch-io.md: 355 older schematics equal kicad-cli upgrade; pcb-io.md: older boards equal the re-save; KiCad 5 dimensions open |
| Footprint assignment file `.cmp` and equivalence file `.equ` | cvpcb/readwrite_dlgs.cpp, common/footprint_info.cpp | footprint-assignment | none | not started |  |
| Macro file `.mcr` | common/tool/ (macro recorder) | app-tools | none | not started |  |
| Simulator workbook `.wbk` and legacy workbook | eeschema/sim/legacy_workbook.cpp | sim | none | not started | sim-models.md lists the workbook for the simulator stream |
| IBIS model `.ibs` parser | eeschema/sim/kibis/ | sim | none | not started | sim-models.md: kibis is not ported (the reader is a stub) |
| S-expression formatter (`Prettify`, token writer) | common/richio.cpp, common/io/kicad/kicad_io_utils.cpp | pcb-io, sch-io | cargo xtask roundtrip | done | progress.md: roundtrip 767 byte-identical (set before this run) |
| S-expression lexer and parser (`DSNLEXER`, `SEXPR`) | common/dsnlexer.cpp, libs/sexpr/ | pcb-io, sch-io | cargo xtask roundtrip | partial | progress.md: roundtrip 3 corpus files fail the raw parser; pcb-io.md matches what KiCad does with them |
| Import: Eagle 6.x XML board `.brd` and library `.lbr` | pcbnew/pcb_io/eagle/pcb_io_eagle.cpp | import-eagle | kicad-cli pcb import --format eagle | not started |  |
| Import: Altium Designer board `.PcbDoc` and library `.PcbLib`, `.IntLib` | pcbnew/pcb_io/altium/pcb_io_altium_designer.cpp | import-altium | kicad-cli pcb import --format altium | not started |  |
| Import: Altium CircuitMaker board `.CMPcbDoc` | pcbnew/pcb_io/altium/pcb_io_altium_circuit_maker.cpp | import-altium | kicad-cli pcb import --format altium | not started |  |
| Import: Altium CircuitStudio board `.CSPcbDoc` | pcbnew/pcb_io/altium/pcb_io_altium_circuit_studio.cpp | import-altium | kicad-cli pcb import --format altium | not started |  |
| Import: EasyEDA (JLCEDA) Std board and library (`.json`, `.zip`) | pcbnew/pcb_io/easyeda/pcb_io_easyeda_plugin.cpp | import-easyeda | none (kicad-cli pcb import has no easyeda format) | not started |  |
| Import: EasyEDA (JLCEDA) Pro project (`.epro`, `.elibz`, `.zip`) | pcbnew/pcb_io/easyedapro/pcb_io_easyedapro.cpp | import-easyeda | none | not started |  |
| Import: Solidworks PCB `.SWPcbDoc` | pcbnew/pcb_io/altium/pcb_io_solidworks.cpp | import-altium | kicad-cli pcb import --format solidworks | not started |  |
| Import: CADSTAR PCB archive `.cpa` | pcbnew/pcb_io/cadstar/pcb_io_cadstar_archive.cpp | import-cadstar-pads | kicad-cli pcb import --format cadstar | not started |  |
| Import: Allegro `.brd` | pcbnew/pcb_io/allegro/pcb_io_allegro.cpp | import-misc | none | not started |  |
| Import: Fabmaster `.txt`, `.fab` | pcbnew/pcb_io/fabmaster/pcb_io_fabmaster.cpp | import-misc | kicad-cli pcb import --format fabmaster | not started |  |
| Import: P-CAD 200x ASCII `.pcb` | pcbnew/pcb_io/pcad/pcb_io_pcad.cpp | import-misc | kicad-cli pcb import --format pcad | not started |  |
| Import: PADS ASCII and binary `.pcb` | pcbnew/pcb_io/pads/pcb_io_pads.cpp, pcb_io_pads_binary.cpp | import-cadstar-pads | kicad-cli pcb import --format pads | not started |  |
| Import: gEDA / Lepton PCB `.pcb` and footprint `.fp` | pcbnew/pcb_io/geda/pcb_io_geda.cpp | import-misc | none | not started |  |
| Import: automatic format detection and layer mapping dialog | pcbnew/pcb_io/pcb_io_mgr.cpp, pcbnew/pcb_io/common/plugin_common_layer_mapping.h | import-eagle | kicad-cli pcb import --format auto | not started |  |
| Import report (`--report-format json\|text`) | kicad/cli/command_pcb_import.cpp, common/jobs/job_pcb_import.cpp | import-eagle | kicad-cli pcb import --report-format json | not started |  |
| Import: Eagle schematic `.sch` and library `.lbr` | eeschema/sch_io/eagle/sch_io_eagle.cpp | import-eagle | none | not started |  |
| Import: Altium schematic `.SchDoc`, library `.SchLib`, `.IntLib` | eeschema/sch_io/altium/sch_io_altium.cpp | import-altium | none | not started |  |
| Import: EasyEDA (JLCEDA) Std schematic `.json` | eeschema/sch_io/easyeda/sch_io_easyeda.cpp | import-easyeda | none | not started |  |
| Import: EasyEDA (JLCEDA) Pro schematic and library | eeschema/sch_io/easyedapro/sch_io_easyedapro.cpp | import-easyeda | none | not started |  |
| Import: CADSTAR schematic archive `.csa` and parts library | eeschema/sch_io/cadstar/sch_io_cadstar_archive.cpp | import-cadstar-pads | none | not started |  |
| Import: LTspice schematic `.asc` | eeschema/sch_io/ltspice/sch_io_ltspice.cpp | import-misc | none | not started |  |
| Import: PADS Logic schematic and library | eeschema/sch_io/pads/sch_io_pads.cpp | import-cadstar-pads | none | not started |  |
| Import: gEDA / Lepton schematic `.sch` | eeschema/sch_io/geda/sch_io_geda.cpp | import-misc | none | not started |  |
| Gerber X2 writer (RS-274X, X2 attributes, aperture macros, netlist attributes, Protel or KiCad extensions) | common/plotters/GERBER_plotter.cpp, pcbnew/plot_board_layers.cpp | fab | kicad-cli pcb export gerbers (+ second-opinion raster compare) | partial | plot.md: the Gerber plotter is ported with unit tests only; board-plot gate open |
| Gerber job file `.gbrjob` writer | pcbnew/exporters/gerber_jobfile_writer.cpp | fab | kicad-cli pcb export gerbers | in progress |  |
| Excellon drill writer (PTH and NPTH, oval slots, units, zeros formats, mirror, minimal header) | pcbnew/exporters/gendrill_excellon_writer.cpp, gendrill_writer_base.cpp | fab | kicad-cli pcb export drill --format excellon | done | fab-export.md: drill 308 files equal, 0 different |
| Gerber drill writer (X2 drill files, tenting file) | pcbnew/exporters/gendrill_gerber_writer.cpp | fab | kicad-cli pcb export drill --format gerber | done | fab-export.md: drill 308 files equal, 0 different (gendrill_gerber_writer.rs) |
| Drill map and report (pdf, gerberx2, ps, dxf, svg) | pcbnew/exporters/gendrill_writer_base.cpp | fab | kicad-cli pcb export drill --generate-map --generate-report | partial | fab-export.md: maps and reports in the drill gate; the plotter-based map formats have no separate gate |
| Position file writer (ascii, csv, gerber; SMD only, exclude through-hole, exclude DNP, bottom negate X) | pcbnew/exporters/place_file_exporter.cpp, gerber_placefile_writer.cpp | fab | kicad-cli pcb export pos | partial | fab-export.md: 176 equal, 88 different (Gerber X3 format) |
| IPC-D-356 netlist writer | pcbnew/exporters/export_d356.cpp | fab | kicad-cli pcb export ipcd356 | done | fab-export.md: 44 equal, 0 different |
| IPC-2581 writer (versions B and C, BOM columns, compress) | pcbnew/pcb_io/ipc2581/pcb_io_ipc2581.cpp | fab | kicad-cli pcb export ipc2581 | in progress |  |
| ODB++ writer (zip, tgz or directory) | pcbnew/pcb_io/odbpp/pcb_io_odbpp.cpp | fab | kicad-cli pcb export odb | in progress |  |
| Specctra DSN export | pcbnew/specctra_import_export/specctra_export.cpp | fab | none (GUI only; compare with Freerouting load) | partial | specctra.md: model and writer re-save 20 of 20 DSN files byte-identical; the board to Specctra conversion is not ported |
| Specctra SES import | pcbnew/specctra_import_export/specctra_import.cpp | fab | none (GUI only) | partial | specctra.md: reader ported; the session to board conversion is not ported |
| SVG plotter (layers, theme, page size modes, drill shapes) | common/plotters/SVG_plotter.cpp | fab | kicad-cli pcb export svg | partial | plot.md: plot-compare on 152 demo pages: content equal, many pages in another item order (plot-2 open) |
| PDF plotter (stroke font, outline font, property popups, hierarchical links) | common/plotters/PDF_plotter.cpp, pdf_stroke_font.cpp, pdf_outline_font.cpp | fab | kicad-cli pcb export pdf | partial | plot.md: plot-compare on 152 demo pages: content equal, many pages in another item order (plot-2 open) |
| PostScript plotter (scale factors, track width correction, force A4) | common/plotters/PS_plotter.cpp | fab | kicad-cli pcb export ps | partial | plot.md: plot-compare on 152 demo pages: content equal, many pages in another item order (plot-2 open) |
| DXF plotter (contours, units, drill shapes) | common/plotters/DXF_plotter.cpp | fab | kicad-cli pcb export dxf | partial | plot.md: plot-compare on 152 demo pages: content equal, many pages in another item order (plot-2 open) |
| Plot parameter model stored in the board file | pcbnew/pcb_plot_params.cpp, pcbnew/plotcontroller.h | fab | kicad-cli pcb export gerbers --board-plot-params | done | pcb-io.md: plot params are read and written in the board; pcb-roundtrip identical |
| Board layer plotting (copper, mask subtract, silk, fab layers, DNP sketch and crossout) | pcbnew/plot_board_layers.cpp, plot_brditems_plotter.cpp, pcbplot.cpp | fab | kicad-cli pcb export svg/pdf/gerbers | in progress |  |
| Board statistics report | pcbnew/board_statistics.cpp, board_statistics_report.cpp | fab-export | kicad-cli pcb export stats | partial | fab-export.md: stats 86 equal, 2 different |
| Board report file `.rpt` | pcbnew/exporters/ (generate report in board_editor_control.cpp) | fab-export | none | in progress |  |
| GenCAD export | pcbnew/exporters/export_gencad.cpp, export_gencad_writer.cpp | fab-export | kicad-cli pcb export gencad | partial | fab-export.md: GenCAD 84 equal, 4 different |
| IDF export | pcbnew/exporters/export_idf.cpp | 3d-model | none | not started |  |
| Hyperlynx export | pcbnew/exporters/export_hyperlynx.cpp | 3d-model | none | not started |  |
| VRML export | pcbnew/exporters/exporter_vrml.cpp | 3d-model | kicad-cli pcb export vrml | not started |  |
| Footprint associations export | pcbnew/exporters/export_footprint_associations.cpp | fab-export | none | in progress |  |
| STEP and STEPZ export (OpenCASCADE) | pcbnew/exporters/step/ | 3d-model | kicad-cli pcb export step / stpz | not started |  |
| 3D mesh and CAD exports: BREP, XAO, PLY, STL, GLB, U3D, 3D PDF | pcbnew/exporters/step/, pcbnew/exporters/u3d/ | 3d-model | kicad-cli pcb export brep/xao/ply/stl/glb/u3d/3dpdf | not started |  |
| Fab plot of the schematic (SVG, PDF, PS, DXF, HPGL) | eeschema/sch_plotter.cpp | plot-2 | kicad-cli sch export svg/pdf/ps/dxf/hpgl | partial | plot.md: SVG, PS, DXF, PDF content equal; item order open (plot-2) |
| Footprint and symbol SVG export | pcbnew/generate_footprint_info.cpp, eeschema/sch_plotter.cpp | board-plot, plot-2 | kicad-cli fp export svg / sym export svg | in progress |  |
| 3D render to PNG or JPEG | 3d-viewer/3d_rendering/ | 3d-viewer | kicad-cli pcb render | not started |  |
| Netlist: KiCad S-expression (`kicadsexpr`) | eeschema/netlist_exporters/netlist_exporter_kicad.cpp | plot-2 | kicad-cli sch export netlist --format kicadsexpr | partial | progress.md: netlist-compare kicadsexpr 235 equal, 4 different; was `sch-connectivity` (merged) |
| Netlist: KiCad XML (`kicadxml`) | eeschema/netlist_exporters/netlist_exporter_xml.cpp | plot-2 | kicad-cli sch export netlist --format kicadxml | partial | sch-connectivity.md: kicadxml 210 equal, 29 different at the last measure; re-measure after the item-order merge; was `sch-connectivity` (merged) |
| Netlist: CADSTAR (`cadstar`) | eeschema/netlist_exporters/netlist_exporter_cadstar.cpp | sch-connectivity | kicad-cli sch export netlist --format cadstar | done | sim-models.md: allegro, pads, cadstar, orcadpcb2 netlists 239 equal, 0 different on 241 schematics (Allegro devices files are not written) |
| Netlist: OrCAD PCB2 (`orcadpcb2`) | eeschema/netlist_exporters/netlist_exporter_orcadpcb2.cpp | sch-connectivity | kicad-cli sch export netlist --format orcadpcb2 | done | sim-models.md: allegro, pads, cadstar, orcadpcb2 netlists 239 equal, 0 different on 241 schematics (Allegro devices files are not written) |
| Netlist: SPICE (`spice`) | eeschema/netlist_exporters/netlist_exporter_spice.cpp | plot-2 | kicad-cli sch export netlist --format spice | partial | sim-models.md: spice and spicemodel 212 equal, 22 different (item order); was `sch-connectivity` (merged) |
| Netlist: SPICE model (`spicemodel`) | eeschema/netlist_exporters/netlist_exporter_spice_model.cpp | plot-2 | kicad-cli sch export netlist --format spicemodel | partial | sim-models.md: spice and spicemodel 212 equal, 22 different (item order); was `sch-connectivity` (merged) |
| Netlist: PADS (`pads`) | eeschema/netlist_exporters/netlist_exporter_pads.cpp | sch-connectivity | kicad-cli sch export netlist --format pads | done | sim-models.md: allegro, pads, cadstar, orcadpcb2 netlists 239 equal, 0 different on 241 schematics (Allegro devices files are not written) |
| Netlist: Allegro (`allegro`) | eeschema/netlist_exporters/netlist_exporter_allegro.cpp | sch-connectivity | kicad-cli sch export netlist --format allegro | done | sim-models.md: allegro, pads, cadstar, orcadpcb2 netlists 239 equal, 0 different on 241 schematics (Allegro devices files are not written) |
| Netlist generator, incremental netlister and variant handling | eeschema/netlist_exporters/netlist_generator.cpp, netlist_exporter_base.cpp | sch-edit | kicad-cli sch export netlist --variant | partial | sch-connectivity.md: LoadVariants and variant handling not ported |
| Netlist reader for the board (KiCad and legacy netlist, update board from netlist) | pcbnew/netlist_reader/kicad_netlist_reader.cpp, legacy_netlist_reader.cpp, board_netlist_updater.cpp | sch-edit | kicad-cli pcb drc --schematic-parity | in progress |  |
| BOM export (presets, group by, sort, filter, delimiters, variants) | eeschema/fields_data_model.cpp, eeschema/eeschema_jobs_handler.cpp | cli-jobs | kicad-cli sch export bom | not started |  |
| BOM from the board | pcbnew/build_BOM_from_board.cpp | cli-jobs | none | not started |  |
| Legacy Python BOM XML (`python-bom`) and external BOM plugins | eeschema/bom_plugins.cpp | cli-jobs | kicad-cli sch export python-bom | partial | sch-connectivity.md: pythonbom 210 equal, 29 different at the last measure; BOM plugin scripts run an external Python |
| Gerber and Excellon reading (RS-274X, X2 attributes, aperture macros, drill files, job file) | gerbview/rs274x.cpp, gerbview/excellon_read_drill_file.cpp, gerbview/job_file_reader.cpp | gerbview-ui | all KiCad-exported Gerber and drill files parse | partial | gerber.md: 833 files parse with 0 messages; .gbrjob files are not read; was `gerber` (merged) |
| Gerber export to a board (layer map, import into pcbnew) | gerbview/export_to_pcbnew.cpp | gerbview-ui | none | not started |  |
| Clipboard formats (KiCad clipboard for boards, schematics, symbols, footprints) | pcbnew/kicad_clipboard.cpp, eeschema/tools/sch_edit_tool.cpp | pcb-edit | none | in progress |  |
| Graphics import (DXF, SVG) into the board, schematic, footprint, symbol | pcbnew/import_gfx/, eeschema/import_gfx/, common/import_gfx/ | pcb-edit | none | in progress |  |
