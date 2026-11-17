# Stream sch-io: schematic and symbol-library I/O

Branch `t3/schematic-io-parser-writer`. Build directory `D:/kelvin/target-sch-io`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p xtask` only. Scratch files go to `D:/kelvin/scratch-sch-io`.

## Done

- `crates/engine/src/sch/` model files, not compiled yet (`sch/mod.rs` does not declare them):
  - `format.rs`: number formatting (`FormatInternalUnits`, `FormatAngle`, `FormatDouble2Str`, `%g`) and `KiROUND`.
  - `common.rs`: colour, stroke, fill, `EdaText`, `LibId`, `KiidPath`, `KIID::Increment`.
  - `shape.rs`: `SCH_SHAPE`/`EDA_SHAPE` with arc geometry, `CalcArcCenter`, `EDA_SHAPE::Compare`.
  - `field.rs`: `SCH_FIELD` ids, names, ordinals, netclass-name translations.
  - `text.rs`: `SCH_TEXT`, `SCH_TEXTBOX`, table cell.
  - `lib_symbol.rs`: `LIB_SYMBOL`, `SCH_PIN` (library pins), draw-item ordering (`SCH_ITEM::operator<` and overrides), `StrNumCmp`.
  - `embedded.rs`: `EMBEDDED_FILES` parse and write.
  - `read.rs`: reader helpers, `parseKIID` deduplication, `parseEDA_TEXT`, stroke, fill, `ConvertToNewOverbarNotation`.

## Next

1. `sch/mod.rs`: `SchError`, version constants, public API.
2. Library reader (`ParseLib`, `parseLibSymbol` and draw items) and writer (`SCH_IO_KICAD_SEXPR_LIB_CACHE::SaveSymbol`).
3. `xtask/src/sch.rs` with `sch-roundtrip`; first run on the stock libraries `D:/KiCad/share/kicad/symbols` (all version 20251024, so each must be byte-identical).
4. Schematic model, reader, writer, hierarchy loader.
5. Upgrade oracle for files in older formats.

## Decisions

- Library draw items get the nil KIID. KiCad gives them random ones, which only break ties between geometrically identical shapes; nil keeps file order for those ties.
- Embedded-file checksum validation and the SHA-256 to MurmurHash3 rehash are not ported. They need zstd, and no corpus file has a checksum that needs them.

## Oracle facts (from a probe in `D:/kelvin/oracle/upgrade-probe/pic_programmer`)

- `kicad-cli` on Windows writes CRLF. Normalize to LF before a comparison.
- `kicad-cli sch upgrade` of a root sheet drops the final `(embedded_fonts no)`: the job reloads the root into a sheet that is not the first top-level sheet.
- An upgrade of a current-version file prints "Schematic file was not updated"; `--force` saves it anyway.
- One upgrade takes about 10 s.

## Gate numbers

None yet.
