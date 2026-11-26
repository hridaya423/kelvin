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

- `sch/variants/mod.rs`: `Attribute` (DNP and the four exclusions), `DEFAULT_VARIANT_NAME`, `sort_variant_names` (`SortVariantNames`), `SchematicVariants` (the variant set, the descriptions of the project file, the current variant; `GetVariantNamesForUI`, `Get/SetCurrentVariant`, `AddVariant`, the list parts of `DeleteVariant`, `RenameVariant`, `CopyVariant`, `Get/SetVariantDescription`, the `schematic.variants` JSON both ways), `screen_variant_names`, `delete_item_variant`, `rename_item_variant`, `copy_item_variant` (the per-item bodies of `SCH_SCREEN::…Variant`), `Schematic::load_variants` (`LoadVariants`, called by `eeschema_helpers::load_schematic`), `Schematic::delete_variant`, `rename_variant`, `copy_variant`, `path_sheets`, `sheet_path_attribute` (`SCH_SHEET_PATH::GetDNP( variant )` and the exclusions). `Schematic` has a `variants` field.
- `sch/variants/symbol.rs`: `Symbol::new_variant` (`InitializeAttributes`), `has_differentials`, `get_attribute`, `set_attribute` (`Get/SetDNP` and the four exclusions with a sheet path and a variant), `get_field_text`, `set_field_text`, `set_value_field_text`, `get_variant`, `add_variant`, `delete_variant`, `rename_variant`, `copy_variant`.
- `sch/variants/sheet.rs`: the same for `Sheet`; the board exclusion of a sheet has no variant, a sheet has no position-file flag, the sheet name and file name have no variant value.
- `pcb/variants/mod.rs`: `Board::get_current_variant`, `set_current_variant`, `has_variant`, `add_variant`, `delete_variant`, `rename_variant`, `copy_variant`, `get_variant_description`, `set_variant_description`, `get_variant_names_for_ui` (names compare without case, as `CmpNoCase`); `Footprint::variant_mut`, `set_variant`, `delete_variant`, `rename_variant`, `has_variant`; `FootprintVariant::has_field_value`, `get_field_value`, `set_field_value`. `Board` has a `current_variant` field (no file stores it).
- `core/variants.rs` and rows in `COMMANDS` and `QUERIES`: commands `variant.add` (the checks of KiCad's new-variant dialog: trimmed, not empty, not the reserved name, not an existing name without case; the new variant becomes current), `variant.delete`, `variant.rename`, `variant.copy`, `variant.set_description`, `variant.set_current`, `variant.set_attribute`, `variant.set_field`; queries `variants` and `variant.item`. Each command takes `editor` (`schematic` or `board`) or an item id; a symbol or sheet takes an optional `sheet_path` (default: the first path that shows its screen).
- `core/commit.rs`: pickers `SchVariants` and `BoardVariants`, so the lists undo and redo with the items. `Engine::save` writes `schematic.variants` into the project file when a schematic list changed (`Picker::changes_project`).
- Netlist (`sch/netlist`): `export_file` takes the job's variant names; the first one that is not `all` becomes the current variant (`JobExportNetlist`). The text variables `${DNP}`, `${EXCLUDE_FROM_BOM}`, `${EXCLUDE_FROM_BOARD}`, `${EXCLUDE_FROM_SIM}` of symbols and sheets use the current variant, `${VARIANT}`, `${VARIANTNAME}`, `${VARIANT_DESC}` resolve (`sch/connectivity/text_vars.rs`). The XML exporter reads the ported list.
- Schematic plot: the variant goes through `SetCurrentVariant` (an unknown name plots the default variant), `${VARIANT_DESC}` resolves.
- `cargo xtask variants [filter]` (`xtask/src/variants.rs`): the gate, below.
- Unit tests `core/variant_tests.rs` (commands, refusals, queries, undo to the exact text, save and reopen, board and schematic).

## Gate

`cargo xtask variants`: for each corpus project with variants, each variant name of the design, the default variant, and an unknown name, the same command line goes to `kicad-cli` and to `kelvin_cli::cli::execute` on one private copy under `D:/kelvin/oracle/variants/work`. The exit codes and the output files are compared: text with the date and tool lines masked, SVG as `plot-compare` compares. Commands: `sch export netlist` in 6 formats, `sch export svg`, `sch export bom`, two variants with and without `${VARIANT}` in the output path, `pcb export pos` (ascii, and csv with `--exclude-dnp`), `pcb export svg` of the fab and silk layers. BOM and board SVG wait for cli-jobs and board-plot and are counted apart. Part two: three demo projects (`complex_hierarchy`, `pic_programmer`, `ecc83-pp`) get two schematic variants and one board variant through Kelvin's commands, are saved, and run the same cases (`D:/kelvin/oracle/variants/scripted`; the calls are in `.scripted` beside each project).

Tests on the merged head (dev-next at 122ecb6 merged, 77cdf6a and two fixes after it): `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`: 1,033 passed, 0 failed.

Gate numbers (lane `schematic`, round 1, 2026-11-18, release xtask after the fixes below), `cargo xtask variants`:
equal 250, different 0, kicad failed 0; 19 s with KiCad's results cached. Counted apart: 14 board SVG cases wait for
board-plot and 30 BOM cases wait for cli-jobs; in each, KiCad succeeds and Kelvin's CLI answers "not implemented yet"
(`pcb export svg`, `sch export bom`). The run of 2026-11-17 (`gate-3.txt`) failed on a write-protected drive: 62
equal, 10 different, 212 KiCad failures.

Fixes in round 1:

- The plot's load-time R-tree (`sch::tree::ScreenTree::at_load`) measured the texts of the plot's variant. KiCad's job
  selects the variant after `LoadSchematic`, so the load steps measure the default variant's texts, and only the
  plotter's `UpdateAllScreenReferences` measures the variant's. One SVG case differed by the plot order of a symbol whose
  variant value changed its box (`scripted/demos/pic_programmer`, variant `Full`).
- The gate's board SVG case passed a directory to `--mode-single`, which takes the file path: KiCad failed every board
  SVG case. The gate now prints the reason of each pending case (`WAITING` lines).
- `item.set_attribute` (sch-edit) reads and sets the attribute of the current variant on the current sheet path, as
  `SCH_EDIT_TOOL::SetAttribute` does with `GetCurrentVariant`; rule areas keep their own flags. Test:
  `core::variant_tests::attribute_toggles_change_the_current_variant`.
- `test_variant_field_text_vars.cpp` ported: `sch::plot::text_vars_tests::variant_overrides_resolve_text_vars_and_the_own_text_still_resolves`.

## Decisions

- One `get_attribute` and `set_attribute` per item with an `Attribute` argument replace KiCad's five getter and setter pairs; they differ only in the member.
- The reference field has no variant value (`SCH_SYMBOL_VARIANT` notes that it is immutable across variants); `get_field_text` and `set_field_text` leave it to the instance.
- KiCad's `SCH_SYMBOL::GetFieldText` dereferences a missing instance; the port treats it as no variant value.
- `SCH_FIELD::SetText( text, path, variant )` strips a mandatory field's text into a local and then passes the unstripped text on (`tmp` is unused). The port keeps that: a variant value is stored as given.
- Variant names in symbol and sheet instances are a `BTreeMap` (byte order); KiCad's `std::map<wxString>` orders UTF-16 code units on Windows. The orders differ only between characters above U+FFFF and U+E000–U+FFFF.
- Commands refuse a variant name that the editor does not know; KiCad's setters would create a per-instance variant that the list learns only on the next load.
- `variant.set_field` on a footprint without a variant is refused; the footprint's own field text goes through `item.set`.
- `SCH_SHEET::ResolveTextVar` looks the sheet's own instance up by the path that includes the sheet and finds none, so the sheet's own flag counts for `${DNP}` and the exclusions whatever the variant. The port keeps that.

## Remaining

- BOM `--variant`: done 2026-11-26. `JobExportBom` selects the variant on the schematic (`sch->SetCurrentVariant`) before the data model; the job loaded it through `with_netlist` and never set it, so `${VARIANT}` in a variant field stayed empty (`FULL ` for `FULL Full`). `cargo xtask variants`: equal 280, different 0, kicad failed 0; the 30 BOM cases count.
- Board plot `--variant` (DNP marks on fab layers, field text): `pcb export svg/gerbers/pdf/…` with a variant belong to board-plot; the gate counts them under "waiting for board-plot". After the merge: `Board::set_current_variant( job.variant )` and `PCB_FIELD::GetShownText` with the current variant.
- Position file `--variant`: the engine part on `dev-next` takes the variant; the CLI part is on `t3/implement-fab-exporters`. The gate compares it now; its numbers show what `dev-next` does.
- IPC-2581, ODB++, STEP, VRML, IDF, `pcb render`: owned by fab-export and the 3D streams, none on `dev-next` with a variant argument.
- SPICE netlist with a variant: sim-models owns `netlist --format spice`.
- `SCH_ITEM::ResolveDNP` through a rule area that holds the item: rule areas are not ported in any stream.
- Update PCB from schematic (symbol variants to footprint variants): sync stream.
- The symbol properties dialog edits the fields of the current variant (`DIALOG_SYMBOL_PROPERTIES`); `field.set` edits the symbol's own text. `item.set_attribute` takes the current variant since round 1. The UI streams take the variant selector.
