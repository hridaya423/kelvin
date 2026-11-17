# Stream variants: design variants

Branch `t3/port-schematic-variants`. Build directory `C:/kelvin-build/target-variants`. Oracle and scratch data under `D:/kelvin/oracle/variants/`. Brief: `docs/briefs/wave6.md`, section `variants`.

## What KiCad 10.0.8 has

Found with a search for `variant` over `eeschema`, `pcbnew`, `common`, `kicad/cli`, and `include` (205 files; most hits are `std::variant` and `wxVariant`, which are not design variants).

### Model and file format

| Feature | KiCad source | State on `dev-next` at 1874304 |
| --- | --- | --- |
| `SCH_SYMBOL_VARIANT`, `SCH_SHEET_VARIANT` (`VARIANT`: name, DNP, the four exclusions, field values), in each symbol and sheet instance | `eeschema/sch_sheet_path.h`, `.cpp` | model in `sch/symbol.rs` (`Variant`), `sch/sheet.rs` |
| `(variant ...)` in `(instances ...)` of a symbol and a sheet: read and write | `sch_io_kicad_sexpr_parser.cpp`, `sch_io_kicad_sexpr.cpp` | ported (`sch/sch_read.rs`, `sch/sch_write.rs`) |
| `InitializeAttributes`, `HasDifferentials` | `sch_sheet_path.cpp` | not ported |
| Symbol getters and setters with a sheet path and a variant: `Get/SetDNP`, `Get/SetExcludedFromBOM`, `…Sim`, `…Board`, `…PosFiles`, `GetFieldText`, `SetFieldText`, `GetValue`, `SetValueFieldText`, `GetVariant`, `AddVariant`, `DeleteVariant`, `RenameVariant`, `CopyVariant` | `eeschema/sch_symbol.cpp` | read-only fragments in `sch/plot/resolve.rs` and `sch/netlist/xml.rs` |
| Sheet getters and setters (board exclusion has no variant) | `eeschema/sch_sheet.cpp`, `sch_sheet.h` | read-only fragment in `sch/plot/sheet.rs` |
| `SCH_SHEET_PATH::GetDNP( variant )` and the three exclusions | `sch_sheet_path.cpp` | `netlist::sheet_flag` (different walk, see Decisions) |
| `SCH_ITEM::ResolveDNP` and the exclusions (item or a rule area that contains it) | `eeschema/sch_item.cpp` | rule-area part not ported anywhere |
| `SCH_FIELD::GetText( path, variant )`, `SetText( text, path, variant )`, `GetShownText( path, extra, depth, variant )` | `eeschema/sch_field.cpp` | fragment in `sch/plot/resolve.rs` |
| `SCH_SCREEN(S)::GetVariantNames`, `DeleteVariant`, `RenameVariant`, `CopyVariant` | `eeschema/sch_screen.cpp` | names only (`netlist::variant_names`) |
| `SCHEMATIC`: variant name set, `LoadVariants`, `Get/SetCurrentVariant`, `AddVariant`, `DeleteVariant`, `RenameVariant`, `CopyVariant`, `Get/SetVariantDescription`, `GetVariantNamesForUI` | `eeschema/schematic.cpp` | not ported |
| `${VARIANT}`, `${VARIANTNAME}`, `${VARIANT_DESC}` text variables; `${REF:FIELD:VARIANT}` cross-reference | `schematic.cpp`, `pcbnew/board.cpp`, `sch_symbol.cpp` `ResolveTextVar` | `VARIANT_DESC` is empty in `sch/plot/resolve.rs` |
| Project file `schematic.variants`: name and description list | `eeschema/schematic_settings.cpp` | read in `netlist::variant_descriptions` |
| `GetDefaultVariantName` ("< Default >"), `SortVariantNames` | `common/string_utils.cpp` | constant in three files |
| Board `(variants (variant (name …) (description …)))` | `pcb_io_kicad_sexpr*.cpp` | ported (`pcb/board.rs`) |
| `BOARD`: names, descriptions, current variant, `HasVariant`, `AddVariant`, `DeleteVariant`, `RenameVariant`, `CopyVariant`, `Get/SetVariantDescription`, `GetVariantNamesForUI` | `pcbnew/board.cpp` | add only (reader) |
| `FOOTPRINT_VARIANT` and `(variant …)` in a footprint | `pcbnew/footprint.h`, `footprint.cpp`, IO | ported (`pcb/footprint_variant.rs`) |
| `FOOTPRINT::GetVariant`, `SetVariant`, `AddVariant`, `DeleteVariant`, `RenameVariant`, `HasVariant`, `Get…ForVariant`, `GetFieldValueForVariant` | `pcbnew/footprint.cpp` | getters ported (`pcb/footprint_query.rs`), setters not |
| `PCB_FIELD::GetShownText` with the board's current variant | `pcbnew/pcb_field.cpp` | not ported |

### Consumers

| Consumer | KiCad source | `kicad-cli` | Owner |
| --- | --- | --- | --- |
| Schematic plot (svg, pdf, ps, dxf): DNP marks and field text of the variant | `eeschema_jobs_handler.cpp` `JobExportPlot`, `sch_plotter.cpp`, `sch_painter.cpp` | `sch export svg/pdf/ps/dxf --variant` | plot (on `dev-next`); plot-2 on `t3/plot-item-order` |
| Netlist: current variant for text variables; XML `variants` nodes for every variant | `JobExportNetlist`, `netlist_exporter_xml.cpp` | `sch export netlist --variant` | this stream (variant argument) |
| BOM: the fields data model with the selected variant | `JobExportBom`, `fields_data_model.cpp` | `sch export bom --variant` | cli-jobs (`t3/cli-jobs`, not merged) |
| ERC sim-model test uses the current variant | `erc/erc.cpp` `TestSimModelIssues` | no `--variant` on `sch erc` | no CLI path |
| SPICE netlist | `netlist_exporter_spice.cpp` | `sch export netlist --format spice --variant` | sim-models |
| Board plot (gerber, svg, pdf, ps, dxf): DNP on fab layers, field text | `pcbnew_jobs_handler.cpp`, `plot_board_layers.cpp`, `plot_brditems_plotter.cpp` | `pcb export gerbers/svg/pdf/ps/dxf --variant` | board-plot |
| Position file and Gerber place file | `place_file_exporter.cpp`, `gerber_placefile_writer.cpp` | `pcb export pos --variant` | fab-export (`t3/implement-fab-exporters`, not merged); engine part on `dev-next` |
| IPC-2581, ODB++ | `pcb_io_ipc2581.cpp`, `odb_component.cpp` | `pcb export ipc2581/odb --variant` | fab-export |
| STEP, VRML, IDF, 3D render | `exporter_step.cpp`, `exporter_vrml.cpp`, `export_idf.cpp` | `pcb export step/vrml/… --variant`, `pcb render --variant` | 3D streams |
| Multiple `--variant` with `${VARIANT}` in the output path | `kicad/cli/command.cpp` | all of the above | cli-surface (argument check ported) |
| Update PCB from schematic: symbol variants to footprint variants | `board_netlist_updater.cpp`, `kicad_netlist_reader.cpp`, `pcb_netlist.cpp` | none | sync |
| IPC API `AddVariant`, `CopyVariant`, `DeleteVariant`, `SetCurrentVariant`, … | `pcbnew/api/api_handler_pcb.cpp` | none | ipc-api |
| Dialogs, toolbars, properties panel, symbol fields table | `dialogs/`, `toolbars_*.cpp`, `widgets/` | none | UI streams |
| Imports: Altium, Eagle, CADSTAR, PADS variants | `sch_io/*`, `common/io/*` | `sch import`, `pcb import` | import streams |

### Corpus projects with variants

`qa/data/eeschema/variants`, `qa/data/eeschema/issue24217`, `qa/data/eeschema/issue22938` (two sheets), `qa/data/cli/variants`, `qa/data/pcbnew/variant_test` (schematic and board). Other project files name `variants` only as an empty list.

## Plan

1. Model ports (`sch/variants/`, `pcb/variants/`): every getter and setter of the tables above, the schematic and board variant lists, the current variant.
2. Commands (`core/variants.rs`) and queries.
3. Variant argument of the merged exporters (netlist, schematic plot), and the gate.
4. After fab-export, cli-jobs, and plot-2 reach `dev-next`: the variant argument of the position file, BOM, and the board plot.

## Done

Nothing yet.

## Gate

Not run yet.

## Decisions

## Remaining
