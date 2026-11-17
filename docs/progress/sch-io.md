# Stream sch-io: schematic and symbol-library I/O

Branch `t3/schematic-io-parser-writer`. Build directory `D:/kelvin/target-sch-io`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p xtask` only. Scratch files go to `D:/kelvin/scratch-sch-io`.

## Done

- `crates/engine/src/sch/` shared model and helpers:
  - `format.rs`: number formatting (`FormatInternalUnits`, `FormatAngle`, `FormatDouble2Str`, `%g`) and `KiROUND`.
  - `common.rs`: colour, stroke, fill, `EdaText`, `LibId`, `KiidPath`, `KIID::Increment`, `UnescapeString`.
  - `shape.rs`: `SCH_SHAPE`/`EDA_SHAPE` with arc geometry, `CalcArcCenter`, `EDA_SHAPE::Compare`.
  - `field.rs`: `SCH_FIELD` ids, names, ordinals, netclass-name translations.
  - `text.rs`: `SCH_TEXT`, `SCH_TEXTBOX`, table cell.
  - `lib_symbol.rs`: `LIB_SYMBOL`, `SCH_PIN` (library pins), draw-item ordering (`SCH_ITEM::operator<` and overrides), `StrNumCmp`.
  - `embedded.rs`: `EMBEDDED_FILES` parse and write.
  - `read.rs`: reader helpers, `parseKIID` deduplication, `parseEDA_TEXT`, stroke, fill, `ConvertToNewOverbarNotation`.
  - `write.rs`: stroke, fill, effects, shape writers.
- Symbol library reader (`lib_read.rs`, port of `ParseLib`/`parseLibSymbol`) and writer (`lib_write.rs`, port of `SCH_IO_KICAD_SEXPR_LIB_CACHE::Save`/`SaveSymbol`). Public API: `sch::parse_symbol_lib`, `sch::write_symbol_lib`.
- `cargo xtask sch-roundtrip [filter]` in `xtask/src/sch.rs`. Libraries pass.

## Next

1. Schematic model (`screen.rs`, `symbol.rs`, `sheet.rs`, `label.rs`, `items.rs`), reader, writer.
2. Hierarchy loader (`Schematic`, sheet paths) and the save context (ordinal path, orphan pruning, project name, embedded data on the first top-level sheet).
3. Gate for schematics: current-version files against the source; older files against `kicad-cli sch upgrade` on a mirror of the corpus under `D:/kelvin/oracle/upgrade/work`.
4. Release-build timing for the stock libraries.

## Decisions

- Library draw items get the nil KIID. KiCad gives them random ones, which only break ties between geometrically identical shapes; nil keeps file order for those ties.
- Embedded-file checksum validation and the SHA-256 to MurmurHash3 rehash are not ported. They need zstd, and no corpus file has a checksum that needs them.
- The reference for a stock library is `kicad-cli sym upgrade --force`, not the installed file. The installed files list derived symbols in name order among the roots; KiCad's `Save` writes roots first (inheritance depth, then name). With the installed file as reference, 163 of 223 differed only in that order.

## Oracle facts (from a probe in `D:/kelvin/oracle/upgrade-probe/pic_programmer`)

- `kicad-cli` on Windows writes CRLF. Normalize to LF before a comparison.
- `kicad-cli sch upgrade` loads the hierarchy once (`EESCHEMA_HELPERS::LoadSchematic`), then loads the file again with `LoadSchematicFile` into a new root sheet and saves that sheet. The new sheet is not the first top-level sheet, so the save writes no `embedded_fonts` and no `embedded_files`. Its screen is not in the hierarchy, so `GetOrdinalPath` fails and each symbol takes unit and reference from `instances[0]`.
- An upgrade of a current-version file prints "Schematic file was not updated"; `--force` saves it anyway.
- `kicad-cli` rewrites a read-only copy anyway; the xtask clears the read-only flag on its copy.
- One upgrade takes about 10 s.

## Gate numbers

`cargo xtask sch-roundtrip .kicad_sym` (2026-11-17): identical 267, different 0, error 0, rejected 0. That is 44 corpus libraries (1 current-version file against its source, 43 against `sym upgrade`) and 223 stock libraries against `sym upgrade --force`. Debug build: 223 stock libraries read and written in 38.8 s.
