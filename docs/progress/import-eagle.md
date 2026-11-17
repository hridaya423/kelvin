# import-eagle

Stream: import-eagle. Branch: `t3/import-eagle`. Brief: `docs/briefs/wave5.md`, section `import-eagle`.

## State

Slice 1 (board) is done. Slice 2 (schematic and libraries) is not started.

## Paused 2026-11-17 20:52 (orchestrator: memory limit)

- Last: slice 1 committed (gate 4 of 4, 6 tests pass on `3b0a627`); `git merge dev-next` hit a conflict in `xtask/src/main.rs` (subcommand arms), and I aborted the merge.
- Next: merge `dev-next`, keep both sides' arms in `xtask/src/main.rs`, then build, test, and run the gate on the merged head, and write the numbers here.
- First command: `git merge dev-next`, then `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe CARGO_TARGET_DIR=C:/kelvin-build/target-import-eagle cargo test -j 4 -p kelvin-engine --lib import::`.

## Gate numbers

Run on the head named in the last commit of this file.

- `cargo xtask import-compare eagle`: equal 4 of 4. The four files are every Eagle board of the corpus:
  `qa/data/pcbnew/plugins/eagle/Adafruit-AHT20-PCB/Adafruit AHT20 Temperature & Humidity.brd`,
  `qa/data/pcbnew/plugins/eagle/issue18515_managed_lib.brd`, `qa/data/pcbnew/plugins/eagle/test_eagle_23016/test_eagle.brd`,
  `qa/data/eeschema/io/eagle/eagle-import-testfile.brd`. Each comparison checks the saved board, the JSON report, stdout,
  stderr, the exit code, and the `.kicad_dru` file that an import writes beside its input.
- `cargo test -p kelvin-engine --lib import::`: 6 passed. Three are the ported KiCad QA tests:
  `ViaNetAssignment` and `TextJustification` (test_eagle_board_import.cpp), `FootprintNamesHaveNoUrnSuffix`
  (test_eagle_managed_lib_naming.cpp).
- Manual checks against `kicad-cli pcb import` on private copies, all equal: `--report-format text`; `--format auto` with
  no `-o` (default output path); a missing input file (exit 3); a non-Eagle `.brd` (exit 2, `No plugin found for file type
  'UNKNOWN (18)'`); a missing required attribute (exit 2, the message with its `@ eagle.drawing.board.plain.wire` path);
  a truncated XML file (exit 2); an element whose package is missing (exit 2).

## The harness

`xtask/src/import_compare.rs`, subcommand `cargo xtask import-compare <format> [filter]`. It is shared by every importer
stream. It finds the corpus files with the plugin's `can_read_board`, so a new format needs only its row in
`PLUGINS` (see below). KiCad's output is cached under `$KELVIN_ORACLE/import-<format>/kicad/<relative path>/`. Kelvin's
output goes to `.../kelvin/`, and the canonical forms of a differing board go to `.../diff/`. KiCad gives each imported
item a random uuid, and the board writer orders footprints, zones, and graphics by uuid; the harness therefore masks
uuids and compares the children of the board and of each footprint as multisets. The console of kicad-cli on Windows
ends its lines with CR LF; the harness reads them as LF.

Decision: the brief names `xtask/src/import_eagle.rs`. The harness serves all importer streams, so its name is
`import_compare.rs`. No Eagle-only harness code exists.

## Shared code (for the other importer streams)

- `crates/engine/src/import/mod.rs`: one `pub mod <format>;` line per format, plus `pub mod common;`.
- `crates/engine/src/import/common/pcbnew_jobs_handler.rs`: port of `PCBNEW_JOBS_HANDLER::JobImport` and
  `PCB_IO_MGR::FindPluginTypeFromBoardPath`. `PLUGINS` is the plugin registry in KiCad's order. A new importer adds one
  row: format, name as `PCB_IO_MGR::ShowType` prints it, `can_read_board`, `load_board(&Path) -> Result<Board, String>`.
  The error string is `IO_ERROR::What()`; the handler prints `Error during import: <it>`. `run(job)` returns `None` for a
  job whose explicit format has no row, so the CLI falls through to its old path.
- `crates/engine/src/import/common/string_utils.rs`: `ReplaceIllegalFileNameChars`, `UnescapeHTML`, `RemoveHTMLTags`.
- `crates/cli/src/cli/mod.rs` `finish()`: one `.or_else(...)` that calls `pcbnew_jobs_handler::run`.
- `Zone::new` and `Via::new` are now `pub`.

## Files

- `crates/engine/src/import/eagle/xml.rs`: the wxXmlDocument behaviour that the plugin sees (whitespace chunks, node names).
  Hand-written; no new dependency.
- `parser.rs`: `common/io/eagle/eagle_parser.cpp` for the board elements. `xpath.rs`: `XPATH`.
- `pcb_io_eagle.rs` (layers, plain, classes, signals, `load_board`), `pcb_io_eagle_elements.rs` (libraries, elements,
  orientation), `pcb_io_eagle_package.rs` (makeFootprint, package*, transferPad).
- `tests.rs`: the ported QA tests.

## Kept KiCad behaviour that looks wrong

- The copper layers of the board get no names from Eagle: `m_layer_map` is empty while `loadLayerDefs` runs.
- An Eagle layer with no KiCad mapping maps to `UNSELECTED_LAYER`; its items are saved on layer `UNDEFINED`.
- `transferPad` computes the solder mask margin from the default pad size (60 mil), before the pad gets its size.
- Dimension text is formatted when the text size and thickness are set, before the units become millimetres, so it reads
  in inches with two decimals.
- An auto-detected file that no plugin reads gives `No plugin found for file type 'UNKNOWN (18)'`, not `Unable to
  determine file format`: `FindPluginTypeFromBoardPath` returns `FILE_TYPE_NONE`, and `JobImport` tests for
  `PCB_FILE_UNKNOWN`.
- `XPATH::Value` keeps a pointer to a temporary in `loadLibrary` (`pack_ref.ToUTF8()`), so KiCad's error path for a
  package can print freed memory. Kelvin prints the package name.

## Not ported, with reasons

- `wxLogMessage` and `wxLogError` lines. kicad-cli prints only the error lines, with a clock time (`20:32:17: Error: XML
  parsing error ...`), which no comparison can match. The CLI result after the line is equal.
- Net classes, track widths, via sizes, and minimum drill from Eagle classes and rules: they go to the project file,
  which `kicad-cli pcb import` does not write. The clearance matrix is ported (the `.kicad_dru` file).
- The progress reporter and `centerBoard` (only with properties that the CLI does not pass).

## Parity rows

| Row | Status | Evidence or reason |
| --- | --- | --- |
| 08-formats.md:36 Import: Eagle 6.x XML board `.brd` and library `.lbr` | partial | Board done: import-compare 4 of 4. Library `.lbr` (FootprintEnumerate, FootprintLoad) is slice 2. |
| 01-cli.md:32 `kicad-cli pcb import` | partial | Command, report, and messages done for Eagle; the other formats are the streams import-altium, import-easyeda, import-cadstar-pads, import-misc. |
| 08-formats.md:49 automatic format detection and layer mapping dialog | partial | Auto detection follows KiCad's registry order over the ported plugins; checked on an Eagle board and a non-Eagle `.brd`. KiCad's own format (`KICAD_SEXP`, `LEGACY`) as an import source is open. The dialog is GUI. |
| 08-formats.md:50 Import report `--report-format json\|text` | done | JSON in every import-compare run; text checked by hand, equal. |
| 08-formats.md:51 Import: Eagle schematic `.sch` and library `.lbr` | open | Slice 2. |
| 07-erc.md:58 `bus_entry_needed` | open | Emitted by the schematic importer; slice 2. |
| 02-actions-pcb.md:154 Import Non-KiCad Board File | open | GUI action; the engine part is `pcbnew_jobs_handler`. Needs the app stream. |
| 03-actions-sch.md:158 Import Non-KiCad Schematic | open | GUI action; slice 2 gives the engine part. |
| 11-dialogs.md:48, 138, 185 Import Settings, Choose Project to Import | open | GUI dialogs. |
| 12-programs.md:136, 14-unassigned.md:387 Project import of non-KiCad projects | open | `kicad/import_proj.cpp`: needs the board and schematic importers; after slice 2. |

## Remaining

1. Slice 2: `eeschema/sch_io/eagle/sch_io_eagle.cpp` (schematic and symbol libraries), the schematic structs of
   `eagle_parser.cpp`, `bus_entry_needed`; gate against `kicad-cli sch upgrade` where the CLI reads Eagle.
2. Footprint libraries (`.lbr`): `cacheLib`, `FootprintEnumerate`, `FootprintLoad`; port `test_eagle_lbr_import.cpp`
   (against `qa/data/pcbnew/plugins/eagle/lbr/SparkFun-GPS.pretty`) and the `UserLayerMapping` test case.
3. The GUI and project-import rows above.
