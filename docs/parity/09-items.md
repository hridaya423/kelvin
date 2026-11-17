# Item types

Part of [docs/parity.md](../parity.md). Item classes that the board and schematic models need. 59 rows.

Status, stream and note: set by the ledger run of 2026-11-17 and updated at 20:16 (method in [docs/progress/parity-ledger.md](../progress/parity-ledger.md)); a row is `done` only with a gate result in a progress file and code on `dev`.

| Feature | KiCad source | Kelvin stream | Oracle | Status | Note |
| --- | --- | --- | --- | --- | --- |
| Board item: BOARD (the board container, title block, layers, setup, net info) | pcbnew/board.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: FOOTPRINT (`PCB_FOOTPRINT_T`) | pcbnew/footprint.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io-2.md: 344 of 344 footprints and 597 of 652 board files identical in `pcb-roundtrip`; text boxes and tables inside footprints are ported (fixture `footprint_text_box.kicad_pcb` equals `kicad-cli pcb upgrade`); `FootprintSave` limits are on the footprint file row |
| Board item: PAD (`PCB_PAD_T`) | pcbnew/pad.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_SHAPE: segment, rectangle, circle, arc, polygon, bezier (`PCB_SHAPE_T`) | pcbnew/pcb_shape.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_REFERENCE_IMAGE | pcbnew/pcb_reference_image.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_FIELD (footprint reference, value, datasheet, user fields) | pcbnew/pcb_field.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_GENERATOR (generated parametric item container) | pcbnew/pcb_generator.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_TUNING_PATTERN (length-tuning generator) | pcbnew/generators/pcb_tuning_pattern.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_TEXT | pcbnew/pcb_text.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_TEXTBOX | pcbnew/pcb_textbox.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io-2.md: `PCB_TEXTBOX::Rotate` and `Move`, tables and text boxes inside footprints ported; fixture `footprint_text_box.kicad_pcb` (four text boxes and a table at several angles) equals `kicad-cli pcb upgrade`; whole corpus 597 identical of 652 |
| Board item: PCB_TABLE | pcbnew/pcb_table.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io-2.md: `PCB_TEXTBOX::Rotate` and `Move`, tables and text boxes inside footprints ported; fixture `footprint_text_box.kicad_pcb` (four text boxes and a table at several angles) equals `kicad-cli pcb upgrade`; whole corpus 597 identical of 652 |
| Board item: PCB_TABLECELL | pcbnew/pcb_tablecell.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io-2.md: `PCB_TEXTBOX::Rotate` and `Move`, tables and text boxes inside footprints ported; fixture `footprint_text_box.kicad_pcb` (four text boxes and a table at several angles) equals `kicad-cli pcb upgrade`; whole corpus 597 identical of 652 |
| Board item: PCB_TRACK (`PCB_TRACE_T`) | pcbnew/pcb_track.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_VIA (through, blind, buried, micro) | pcbnew/pcb_track.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_ARC (track arc) | pcbnew/pcb_track.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_MARKER (DRC marker) | pcbnew/pcb_marker.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | drc-engine.md: drc-compare compares markers of 300 boards |
| Board item: PCB_DIM_ALIGNED | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | partial | pcb-io-2.md: the KiCad 5 dimension format is ported (`ZoneFill-4.0.7` loads), written text equals; `Dimension::update` still skips the arrow and crossbar shapes |
| Board item: PCB_DIM_ORTHOGONAL | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | partial | pcb-io-2.md: the KiCad 5 dimension format is ported (`ZoneFill-4.0.7` loads), written text equals; `Dimension::update` still skips the arrow and crossbar shapes |
| Board item: PCB_DIM_RADIAL | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | partial | pcb-io-2.md: the KiCad 5 dimension format is ported (`ZoneFill-4.0.7` loads), written text equals; `Dimension::update` still skips the arrow and crossbar shapes |
| Board item: PCB_DIM_LEADER | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | partial | pcb-io-2.md: the KiCad 5 dimension format is ported (`ZoneFill-4.0.7` loads), written text equals; `Dimension::update` still skips the arrow and crossbar shapes |
| Board item: PCB_DIM_CENTER | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | partial | pcb-io-2.md: the KiCad 5 dimension format is ported (`ZoneFill-4.0.7` loads), written text equals; `Dimension::update` still skips the arrow and crossbar shapes |
| Board item: PCB_BARCODE (QR and linear codes) | pcbnew/pcb_barcode.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | partial | pcb-io.md: parameters round-trip; the symbol polygons come from libzint (barcode stream) |
| Board item: PCB_TARGET (layout target mark) | pcbnew/pcb_target.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: ZONE (copper zone, rule area, keepout, non-copper zone, filled polygons) | pcbnew/zone.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: NETINFO_ITEM (net) | pcbnew/netinfo_item.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_GROUP | pcbnew/pcb_group.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Board item: PCB_BOARD_OUTLINE | pcbnew/pcb_board_outline.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | in progress |  |
| Board item: PCB_POINT (user point) | pcbnew/pcb_point.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | done | pcb-io.md: pcb-roundtrip on the whole corpus, every difference explained |
| Schematic item: SCHEMATIC (project-level schematic, hierarchy, settings) | eeschema/schematic.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_SCREEN (one sheet of items) | eeschema/sch_screen.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_SYMBOL (placed symbol, unit, body style, instances, variants) | eeschema/sch_symbol.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: LIB_SYMBOL (library symbol, derived symbols, units, body styles) | eeschema/lib_symbol.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_PIN | eeschema/sch_pin.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_FIELD | eeschema/sch_field.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_LINE (wire, bus, graphic line) | eeschema/sch_line.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_JUNCTION | eeschema/sch_junction.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_NO_CONNECT | eeschema/sch_no_connect.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_BUS_WIRE_ENTRY | eeschema/sch_bus_entry.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_BUS_BUS_ENTRY | eeschema/sch_bus_entry.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_LABEL | eeschema/sch_label.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_GLOBAL_LABEL | eeschema/sch_label.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_HIER_LABEL | eeschema/sch_label.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_DIRECTIVE_LABEL (net class and other directives) | eeschema/sch_label.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_SHEET | eeschema/sch_sheet.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_SHEET_PIN | eeschema/sch_sheet_pin.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_TEXT | eeschema/sch_text.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_TEXTBOX | eeschema/sch_textbox.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_TABLE | eeschema/sch_table.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_TABLECELL | eeschema/sch_tablecell.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_SHAPE (rectangle, circle, arc, bezier, polygon) | eeschema/sch_shape.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_BITMAP (image) | eeschema/sch_bitmap.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_RULE_AREA | eeschema/sch_rule_area.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_GROUP | eeschema/sch_group.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | sch-io.md: sch-roundtrip identical 689, different 0 |
| Schematic item: SCH_MARKER (ERC marker) | eeschema/sch_marker.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | done | erc.md: erc-compare compares markers of 422 schematics |
| Other item: GERBER_DRAW_ITEM, GERBER_FILE_IMAGE (Gerber viewer items) | gerbview/gerber_draw_item.cpp, gerber_file_image.cpp | gerber | none | done | gerber.md: 833 files parse, 2,178,882 items |
| Other item: Drawing sheet items WSG_LINE, WSG_RECT, WSG_POLY, WSG_TEXT, WSG_BITMAP, WSG_PAGE | common/drawing_sheet/ds_data_item.cpp | drawing-sheet-editor | kicad-cli sch export svg | done | drawing-sheet.md: drawing-sheet-compare 0 difference over 1,353 schematic pages |
| Other item: Library tables: SYMBOL_LIB_TABLE, FP_LIB_TABLE, DESIGN_BLOCK_LIB_TABLE rows | common/libraries/library_table.cpp | project-manager | none | partial | project-io.md: design-block-lib-table not covered; was `project-io` (merged) |
| Other item: Title block and page info | common/title_block.cpp, common/page_info.cpp | pcb-io, sch-io | none | done | pcb-io.md, sch-io.md: title block and page info round-trip |
| Other item: TITLE variables, text variables, project properties | common/project.cpp | project-io | none | done | drawing-sheet.md: title block text variables resolve in 1,353 pages |
