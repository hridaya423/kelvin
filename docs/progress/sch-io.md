# Stream sch-io: schematic and symbol-library I/O

Branch `t3/schematic-io-parser-writer`. Build directory `D:/kelvin/target-sch-io`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p xtask` only. Scratch files go to `D:/kelvin/scratch-sch-io`.

## Done

- `crates/engine/src/sch/` shared model and helpers:
  - `format.rs`: number formatting (`FormatInternalUnits`, `FormatAngle`, `FormatDouble2Str`, `%g`) and `KiROUND`.
  - `common.rs`: colour, stroke, fill, `EdaText`, `LibId`, `KiidPath` (ordered as `KIID_PATH::operator<`, shorter first), `KIID::Increment`, `UnescapeString`.
  - `shape.rs`: `SCH_SHAPE`/`EDA_SHAPE` with arc geometry, `CalcArcCenter`, `EDA_SHAPE::Compare`.
  - `field.rs`: `SCH_FIELD` ids, names, ordinals, netclass-name translations.
  - `text.rs`: `SCH_TEXT`, `SCH_TEXTBOX`, table cell.
  - `lib_symbol.rs`: `LIB_SYMBOL`, `SCH_PIN` (library pins), draw-item ordering, `StrNumCmp`.
  - `embedded.rs`: `EMBEDDED_FILES` parse and write.
  - `read.rs`: reader helpers, `parseKIID` deduplication, `parseEDA_TEXT`, stroke, fill, `ConvertToNewOverbarNotation`.
  - `write.rs`: stroke, fill, effects, shape writers.
- Symbol library reader (`lib_read.rs`) and writer (`lib_write.rs`). API: `sch::parse_symbol_lib`, `sch::write_symbol_lib`.
- Schematic model: `screen.rs` (`SCH_SCREEN` state, `PAGE_INFO`, `TITLE_BLOCK`, the `SchItem` enum), `symbol.rs` (`SCH_SYMBOL`, transform and orientation, instances, variants, `UpdatePins`), `sheet.rs` (`SCH_SHEET`, sheet pins, `ConstrainOnEdge`), `label.rs` (four label kinds, spin style, `KeepUpright`), `items.rs` (junction, no-connect, bus entry, line, rule area, bitmap with PNG PPI, table, group, bus alias, base64).
- Schematic reader: `sch_read.rs` and `sch_read_items.rs`, port of `SCH_IO_KICAD_SEXPR_PARSER::ParseSchematic` and every item parser, with the version fix-ups, `UpdateLocalLibSymbolLinks`, `FixupEmbeddedData` and `resolveGroups`. API: `sch::parse_schematic(&str) -> Result<Screen, SchError>`. A file newer than 20260306 is `SchError::FutureFormat`.
- Schematic writer: `sch_write.rs`, port of `SCH_IO_KICAD_SEXPR::Format` and every save function. API: `sch::write_screen(&Screen, &SaveContext)` and `sch::write_schematic(&Screen)` (the screen as the only top-level sheet of a schematic without a project file).
- Hierarchy loader: `hierarchy.rs`, port of `LoadSchematicFile`/`loadHierarchy` (relative file names, shared screens, ancestor recursion check, sub-sheet errors collected), `BuildSheetList` per top-level sheet, `SortByPageNumbers`, `ComparePageNum`, `GetOrdinalPath`, and `PROJECT_FILE` `top_level_sheets` (with its migration and stale-name fix). API: `sch::load_schematic(file, project_name)`, `sch::load_top_level_sheets(&[(file, uuid)], project_name)`, `sch::project_top_level_sheets(json, dir, name)`, `Schematic::save_context(screen)`, `Schematic::sheet_count()`.
- Gate `cargo xtask sch-roundtrip [filter]` in `xtask/src/sch.rs`, and `cargo xtask sch-write <file>` to print one file as the gate writes it.

## Gate numbers

`cargo run --release -j 4 -q -p xtask -- sch-roundtrip` (2026-11-17, head of this branch):

- identical 689, different 0, error 0, rejected as newer than KiCad 10: 2.
- That is 422 corpus schematics, 44 corpus libraries and 223 stock libraries. The two rejected files are `qa/data/pcbnew/issue24543/issue24543.kicad_sch` (20260508) and `qa/data/pcbnew/issue24544/issue24544.kicad_sch` (20260512).
- Of the 422 schematics: 67 are at the current version. 48 of those equal their source byte for byte when saved with the editor context. 19 are files that KiCad 10.0.8 itself would change (see Oracle facts); they equal the `kicad-cli sch upgrade --force` re-save. The other 355 are older formats and equal the `kicad-cli sch upgrade` output. 40 files were compared with generated identifiers masked. The oracle cache holds 374 upgrade outputs (355 + 19).
- Demo projects: 36 loaded, 36 with the sheet count of their project file's `sheets` list (`microwave` has no schematic and lists 0).
- Stock libraries (223 files, 235 MB) in a release build: read in 4.59 s, written in 4.84 s.
- `cargo test -p kelvin-engine`: 9 passed. `cargo clippy -p kelvin-engine -p xtask`: no warnings.

## How the gate decides the expected text

- A current-version file is saved as the editor saves it: the gate opens the first project (`.kicad_pro`) in the file's directory or its parent whose hierarchy reaches the file, with every top-level sheet the project lists, as `SCH_EDIT_FRAME::OpenProjectFiles` does. Without one, the file is opened alone with an empty project name.
- If that save differs from the file, the file is one that KiCad 10.0.8 would change on save, and the expected text is the `kicad-cli sch upgrade --force` output. Both outcomes are printed for a failure.
- An older file is saved as `kicad-cli sch upgrade` saves it (see Oracle facts). The upgrade output is cached in `D:/kelvin/oracle/upgrade/<path>.kicad_sch.expected`; it is made on a mirror of the corpus schematics and project files under `D:/kelvin/oracle/upgrade/work`.
- Generated identifiers: an old file without identifiers gets random ones on load, and the save orders items by identifier, so the output order is random in KiCad too. When written or expected text contains an identifier that is not in the source, both texts have those identifiers masked and are compared as unordered sets of top-level items. Inside an item, runs of pins with generated identifiers are sorted: `UpdatePins` creates them in heap-address order, and the oracle shows two `Device:R` symbols in one file with their new pins in opposite orders.

## Decisions

- Library draw items get the nil KIID. KiCad gives them random ones, which only break ties between geometrically identical shapes; nil keeps file order for those ties.
- Embedded-file checksum validation and the SHA-256 to MurmurHash3 rehash are not ported. They need zstd, and no corpus file has a checksum that needs them.
- The reference for a stock library is `kicad-cli sym upgrade --force`, not the installed file.
- Items with equal type and identifier keep file order in the save. KiCad inserts them from the R-tree; only duplicate identifiers that `parseKIID` does not deduplicate (shapes, text boxes) can tie.
- `resolveGroups` takes the first item in file order with a member's identifier. KiCad iterates its R-tree. The cycle repair of `GroupsSanityCheck` is not ported; no file has a group cycle.
- `UpdatePins` keeps KiCad's pointer-ordered sets as allocation order: schematic pins in file order, library pins in draw-item order.
- Font resolution and font embedding (`EmbedFonts`) are not ported. A save with `embedded_fonts yes` writes the fonts the files already embed.
- Bus-to-bus entries are never made by the parser, so the writer has no case for them.
- Text variables in sheet file names are not expanded on load.
- `write_schematic(&Screen)` has no project: instances of the current project get the empty project name, as `kicad-cli` writes for a file without a project file.

## Oracle facts

- `kicad-cli` on Windows writes CRLF. Normalize to LF before a comparison.
- `kicad-cli sch upgrade` (`JobUpgrade`) first loads the schematic with `EESCHEMA_HELPERS::LoadSchematic`: the file's `<stem>.kicad_pro` if it exists; every listed top-level sheet when the project lists several and the file is one of them, else the file alone. It then loads the file again with `LoadSchematicFile` into a new root sheet and saves that sheet against the first schematic. The new sheet is not the first top-level sheet, so the save writes no `embedded_fonts` and no `embedded_files`. Its screen is not in the hierarchy, so `GetOrdinalPath` fails and each symbol takes unit and reference from `instances[0]`, or the prefix and unit 1 without instances.
- The current project's name is the project file's stem, or empty when there is no project file.
- Files before 20221002 keep their instance data in `symbol_instances`/`sheet_instances` at the root; the fresh load stores those in the screen's legacy lists and the save drops them.
- A top-level sheet takes the identifier that the project file gives it (`issue23403/top_level_sheet_1` has file identifier `574f…` and sheet identifier `ccc7…`).
- KiCad 10.0.8 does not save these unchanged: files from 10.99 or 10.0.2 (generator version), label fields named "Net Class" (now "Netclass"), files with stale project names, symbols without an instance for the loaded path, sheets that were top-level when saved but are sub-sheets of the project now.
- `qa/data/eeschema/issue22371/issue22371.kicad_sch`: the first oracle run reported "kicad-cli failed" with empty stderr; the next gate run made the oracle output and the file passes.
- One upgrade takes about 10 s. The full oracle run over 354 files took about 1.5 hours.

## What remains

- Editor load fix-ups that run after the file load are outside this stream and not ported: `UpdateSymbolInstanceData` and `UpdateSheetInstanceData` from the legacy lists, `CheckForMissingSymbolInstances`, `PruneOrphaned*Instances`, `FixLegacyPowerSymbolMismatches`, `MigrateSimModels`, `AnnotatePowerSymbols`, page-number repair. The gate shows the file I/O is exact without them; a full editor session needs them.
- The two files newer than KiCad 10 are rejected by design.
