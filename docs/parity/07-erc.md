# Electrical rule checks

Part of [docs/parity.md](../parity.md). Violation codes from `eeschema/erc/erc_item.cpp`, tests from `eeschema/erc/erc.cpp`, and engine features. 79 rows.

| Feature | KiCad source | Kelvin stream | Oracle | Status |
| --- | --- | --- | --- | --- |
| Violation `duplicate_sheet_names`: Duplicate sheet names within a given sheet (`ERCE_DUPLICATE_SHEET_NAME`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `endpoint_off_grid`: Symbol pin or wire end off connection grid (`ERCE_ENDPOINT_OFF_GRID`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `pin_not_connected`: Pin not connected (`ERCE_PIN_NOT_CONNECTED`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `pin_not_driven`: Input pin not driven by any Output pins (`ERCE_PIN_NOT_DRIVEN`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `power_pin_not_driven`: Input Power pin not driven by any Output Power pins (`ERCE_POWERPIN_NOT_DRIVEN`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `duplicate_pins`: Duplicate pins with different nets (`ERCE_DUPLICATE_PIN_ERROR`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `pin_to_pin`: Conflict problem between pins (`ERCE_PIN_TO_PIN_WARNING`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `pin_to_pin`: Conflict problem between pins (`ERCE_PIN_TO_PIN_ERROR`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `generic-warning`: Warning (`ERCE_GENERIC_WARNING`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `generic-error`: Error (`ERCE_GENERIC_ERROR`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `hier_label_mismatch`: Mismatch between hierarchical labels and sheet pins (`ERCE_HIERACHICAL_LABEL`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `four_way_junction`: Four connection points are joined together (`ERCE_FOUR_WAY_JUNCTION`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `label_multiple_wires`: Label connects more than one wire (`ERCE_LABEL_MULTIPLE_WIRES`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `no_connect_connected`: A pin with a \"no connection\" flag is connected (`ERCE_NOCONNECT_CONNECTED`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `no_connect_dangling`: Unconnected \"no connection\" flag (`ERCE_NOCONNECT_NOT_CONNECTED`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `label_dangling`: Label not connected (`ERCE_LABEL_NOT_CONNECTED`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `isolated_pin_label`: Label connected to only one pin (`ERCE_LABEL_SINGLE_PIN`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `similar_labels`: Labels are similar (lower/upper case difference only) (`ERCE_SIMILAR_LABELS`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `similar_power`: Power pins are similar (lower/upper case difference only) (`ERCE_SIMILAR_POWER`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `similar_label_and_power`: Power pin and label are similar (lower/upper case difference only) (`ERCE_SIMILAR_LABEL_AND_POWER`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `single_global_label`: Global label only appears once in the schematic (`ERCE_SINGLE_GLOBAL_LABEL`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `same_local_global_label`: Local and global labels have same name (`ERCE_SAME_LOCAL_GLOBAL_LABEL`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `same_local_global_power`: Local and global power symbols have same name (`ERCE_SAME_LOCAL_GLOBAL_POWER`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `different_unit_footprint`: Different footprint assigned in another unit of the symbol (`ERCE_DIFFERENT_UNIT_FP`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `different_unit_net`: Different net assigned to a shared pin in another unit of the symbol (`ERCE_DIFFERENT_UNIT_NET`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `bus_definition_conflict`: Conflict between bus alias definitions across schematic sheets (`ERCE_BUS_ALIAS_CONFLICT`) (defined but not emitted by any eeschema source file) | eeschema/erc/erc_item.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `multiple_net_names`: More than one name given to this bus or net (`ERCE_DRIVER_CONFLICT`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `net_not_bus_member`: Net is graphically connected to a bus but not a bus member (`ERCE_BUS_ENTRY_CONFLICT`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `bus_to_bus_conflict`: Buses are graphically connected but share no bus members (`ERCE_BUS_TO_BUS_CONFLICT`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `bus_to_net_conflict`: Invalid connection between bus and net items (`ERCE_BUS_TO_NET_CONFLICT`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `ground_pin_not_ground`: Ground pin not connected to ground net (`ERCE_GROUND_PIN_NOT_GROUND`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `stacked_pin_name`: Pin name resembles stacked pin (`ERCE_STACKED_PIN_SYNTAX`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `field_name_whitespace`: Field name has leading or trailing whitespace (`ERCE_FIELD_NAME_WHITESPACE`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `unresolved_variable`: Unresolved text variable (`ERCE_UNRESOLVED_VARIABLE`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `undefined_netclass`: Undefined netclass (`ERCE_UNDEFINED_NETCLASS`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `simulation_model_issue`: SPICE model issue (`ERCE_SIMULATION_MODEL`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `wire_dangling`: Wires not connected to anything (`ERCE_WIRE_DANGLING`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `lib_symbol_issues`: Library symbol issue (`ERCE_LIB_SYMBOL_ISSUES`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `lib_symbol_mismatch`: Symbol doesn't match copy in library (`ERCE_LIB_SYMBOL_MISMATCH`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `footprint_link_issues`: Footprint link issue (`ERCE_FOOTPRINT_LINK_ISSUES`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `footprint_filter`: Assigned footprint doesn't match footprint filters (`ERCE_FOOTPRINT_FILTERS`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `unannotated`: Symbol is not annotated (`ERCE_UNANNOTATED`) | eeschema/erc/erc_item.cpp, eeschema/sch_reference_list.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `extra_units`: Symbol has more units than are defined (`ERCE_EXTRA_UNITS`) | eeschema/erc/erc_item.cpp, eeschema/sch_reference_list.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `missing_unit`: Symbol has units that are not placed (`ERCE_MISSING_UNIT`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `missing_input_pin`: Symbol has input pins that are not placed (`ERCE_MISSING_INPUT_PIN`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `missing_bidi_pin`: Symbol has bidirectional pins that are not placed (`ERCE_MISSING_BIDI_PIN`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `missing_power_pin`: Symbol has power input pins that are not placed (`ERCE_MISSING_POWER_INPUT_PIN`) | eeschema/erc/erc_item.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `unit_value_mismatch`: Units of same symbol have different values (`ERCE_DIFFERENT_UNIT_VALUE`) | eeschema/erc/erc_item.cpp, eeschema/sch_reference_list.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `duplicate_reference`: Duplicate reference designators (`ERCE_DUPLICATE_REFERENCE`) | eeschema/erc/erc_item.cpp, eeschema/sch_reference_list.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `bus_entry_needed`: Bus Entry needed (`ERCE_BUS_ENTRY_NEEDED`) (emitted only by the Eagle importer) | eeschema/erc/erc_item.cpp, eeschema/sch_io/eagle/sch_io_eagle.cpp | erc | kicad-cli sch erc --format json | not started |
| Violation `unconnected_wire_endpoint`: Unconnected wire endpoint (`ERCE_UNCONNECTED_WIRE_ENDPOINT`) | eeschema/erc/erc_item.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestDuplicatePinNets` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestDuplicateSheetNames` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestFieldNameWhitespace` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestFootprintFilters` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestFootprintLinkIssues` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestFourWayJunction` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestGroundPins` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestLabelMultipleWires` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestLibSymbolIssues` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestMissingNetclasses` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestMissingUnits` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestMultUnitPinConflicts` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestMultiunitFootprints` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestNoConnectPins` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestOffGridEndpoints` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestPinToPin` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestSameLocalGlobalLabel` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestSimModelIssues` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestSimilarLabels` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestStackedPinNotation` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| Test `ERC_TESTER::TestTextVars` | eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| ERC engine: Pin conflict matrix (pin type against pin type: ok, warning, error) with user overrides | eeschema/erc/erc_settings.cpp, eeschema/erc/erc.cpp | erc | kicad-cli sch erc --format json | not started |
| ERC engine: Per-violation severity settings (error, warning, ignore) stored in the project | eeschema/erc/erc_settings.cpp | erc | kicad-cli sch erc --format json | not started |
| ERC engine: ERC exclusions (excluded markers stored in the schematic file) | eeschema/sch_marker.cpp, eeschema/erc/erc_settings.cpp | erc | kicad-cli sch erc --format json | not started |
| ERC engine: ERC marker model, navigation and context (`ERC_SCH_PIN_CONTEXT`) | eeschema/sch_marker.cpp, eeschema/erc/erc_sch_pin_context.cpp | erc | kicad-cli sch erc --format json | not started |
| ERC engine: ERC report: JSON and text, units (in, mm, mils), severity filters, exit code on violations | eeschema/erc/erc_report.cpp, eeschema/eeschema_jobs_handler.cpp | erc | kicad-cli sch erc --format json | not started |
| ERC engine: ERC of the full hierarchy including multiple top-level sheets and shared sub-sheets | eeschema/erc/erc.cpp, eeschema/connection_graph.cpp | erc | kicad-cli sch erc --format json | not started |
| ERC engine: Annotation checks reported as ERC items (unannotated, duplicate reference, extra units, unit value mismatch) | eeschema/sch_reference_list.cpp | erc | kicad-cli sch erc --format json | not started |
