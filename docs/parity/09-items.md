# Item types

Part of [docs/parity.md](../parity.md). Item classes that the board and schematic models need. 59 rows.

| Feature | KiCad source | Kelvin stream | Oracle | Status |
| --- | --- | --- | --- | --- |
| Board item: BOARD (the board container, title block, layers, setup, net info) | pcbnew/board.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: FOOTPRINT (`PCB_FOOTPRINT_T`) | pcbnew/footprint.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PAD (`PCB_PAD_T`) | pcbnew/pad.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_SHAPE: segment, rectangle, circle, arc, polygon, bezier (`PCB_SHAPE_T`) | pcbnew/pcb_shape.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_REFERENCE_IMAGE | pcbnew/pcb_reference_image.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_FIELD (footprint reference, value, datasheet, user fields) | pcbnew/pcb_field.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_GENERATOR (generated parametric item container) | pcbnew/pcb_generator.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_TUNING_PATTERN (length-tuning generator) | pcbnew/generators/pcb_tuning_pattern.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_TEXT | pcbnew/pcb_text.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_TEXTBOX | pcbnew/pcb_textbox.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_TABLE | pcbnew/pcb_table.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_TABLECELL | pcbnew/pcb_tablecell.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_TRACK (`PCB_TRACE_T`) | pcbnew/pcb_track.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_VIA (through, blind, buried, micro) | pcbnew/pcb_track.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_ARC (track arc) | pcbnew/pcb_track.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_MARKER (DRC marker) | pcbnew/pcb_marker.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_DIM_ALIGNED | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_DIM_ORTHOGONAL | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_DIM_RADIAL | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_DIM_LEADER | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_DIM_CENTER | pcbnew/pcb_dimension.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_BARCODE (QR and linear codes) | pcbnew/pcb_barcode.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_TARGET (layout target mark) | pcbnew/pcb_target.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: ZONE (copper zone, rule area, keepout, non-copper zone, filled polygons) | pcbnew/zone.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: NETINFO_ITEM (net) | pcbnew/netinfo_item.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_GROUP | pcbnew/pcb_group.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_BOARD_OUTLINE | pcbnew/pcb_board_outline.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Board item: PCB_POINT (user point) | pcbnew/pcb_point.cpp | pcb-io | kicad-cli pcb upgrade (re-save equals) | not started |
| Schematic item: SCHEMATIC (project-level schematic, hierarchy, settings) | eeschema/schematic.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_SCREEN (one sheet of items) | eeschema/sch_screen.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_SYMBOL (placed symbol, unit, body style, instances, variants) | eeschema/sch_symbol.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: LIB_SYMBOL (library symbol, derived symbols, units, body styles) | eeschema/lib_symbol.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_PIN | eeschema/sch_pin.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_FIELD | eeschema/sch_field.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_LINE (wire, bus, graphic line) | eeschema/sch_line.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_JUNCTION | eeschema/sch_junction.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_NO_CONNECT | eeschema/sch_no_connect.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_BUS_WIRE_ENTRY | eeschema/sch_bus_entry.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_BUS_BUS_ENTRY | eeschema/sch_bus_entry.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_LABEL | eeschema/sch_label.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_GLOBAL_LABEL | eeschema/sch_label.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_HIER_LABEL | eeschema/sch_label.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_DIRECTIVE_LABEL (net class and other directives) | eeschema/sch_label.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_SHEET | eeschema/sch_sheet.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_SHEET_PIN | eeschema/sch_sheet_pin.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_TEXT | eeschema/sch_text.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_TEXTBOX | eeschema/sch_textbox.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_TABLE | eeschema/sch_table.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_TABLECELL | eeschema/sch_tablecell.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_SHAPE (rectangle, circle, arc, bezier, polygon) | eeschema/sch_shape.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_BITMAP (image) | eeschema/sch_bitmap.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_RULE_AREA | eeschema/sch_rule_area.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_GROUP | eeschema/sch_group.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Schematic item: SCH_MARKER (ERC marker) | eeschema/sch_marker.cpp | sch-io | kicad-cli sch upgrade (re-save equals) | not started |
| Other item: GERBER_DRAW_ITEM, GERBER_FILE_IMAGE (Gerber viewer items) | gerbview/gerber_draw_item.cpp, gerber_file_image.cpp | gerber | none | not started |
| Other item: Drawing sheet items WSG_LINE, WSG_RECT, WSG_POLY, WSG_TEXT, WSG_BITMAP, WSG_PAGE | common/drawing_sheet/ds_data_item.cpp | unassigned | kicad-cli sch export svg | not started |
| Other item: Library tables: SYMBOL_LIB_TABLE, FP_LIB_TABLE, DESIGN_BLOCK_LIB_TABLE rows | common/libraries/library_table.cpp | project-io | none | not started |
| Other item: Title block and page info | common/title_block.cpp, common/page_info.cpp | pcb-io, sch-io | none | not started |
| Other item: TITLE variables, text variables, project properties | common/project.cpp | project-io | none | not started |
