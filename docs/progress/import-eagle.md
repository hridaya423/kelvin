# import-eagle

Stream: import-eagle. Branch: `t3/import-eagle`. Brief: `docs/briefs/wave5.md`, section `import-eagle`.

## State

Slice 1 (board) is done and merged into `dev-next` (`64fe198`). Slice 1b (footprint libraries `.lbr` through
`kicad-cli fp upgrade`, and the wxLog messages) is done: see the gate numbers below. Slice 2 (schematic and symbol
libraries) has started: `sch_parser.rs` (the schematic part of `eagle_parser.cpp`) is written, not yet registered or built.
Slice 3 (project import as an engine command) follows.

## Gate numbers

Slice 1b, run on `24e08be` (`f61ae38` merged with `dev-next` at 22:05, which brings router-logs, vcs, and zones):

- `cargo xtask import-compare eagle`: equal 6 of 6 (4 boards, 2 libraries). The libraries are every Eagle `.lbr` of the
  corpus: `qa/data/pcbnew/plugins/eagle/lbr/SparkFun-GPS.lbr` and `lbr/user-layers-test.lbr`. Each runs
  `kicad-cli fp upgrade --output <dir>.pretty <file>.lbr` and compares stdout, stderr (with the clock time masked), the
  exit code, the set of `.kicad_mod` files, and each footprint (uuids masked, children as a multiset).
- The first gate run on `24e08be` stopped on a failed copy into its work directory (`os error 3`); the rerun, with no
  change, gave 6 of 6. Cause unknown; a concurrent process may have touched `D:/kelvin/oracle/import-eagle/work`.
- `cargo test -p kelvin-engine --lib import::`: 8 passed. New: `EagleLbrLibImport` (test_eagle_lbr_import.cpp, every
  footprint of SparkFun-GPS.lbr against the gold `SparkFun-GPS.pretty` through a port of `KI_TEST::CheckFootprint`) and
  `UserLayerMapping` (test_eagle_lbr_import.cpp, user-layers-test.lbr).

Slice 1, run on `64fe198`, the merge of `dev-next` (as of 21:05, with pcb-edit slice 1 and drc-rule-editor slice 1) plus the `EdaShape::rotate` signature fix.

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
- The same file has `LIBRARY_PLUGINS` for `kicad-cli fp upgrade` of a foreign library (`JobExportFpUpgrade` and
  `PCB_IO_MGR::ConvertLibrary`). A row is `can_read_library`, `footprint_enumerate(&Path, &mut WxLog)` (it fills KiCad's
  cache, so it logs), and `footprint_load(&Path, &str)` (served from the cache in KiCad, so it does not log).
- `crates/engine/src/import/common/wx_log.rs`: `WxLog`, the lines of `wxLogMessage` and `wxLogError` as kicad-cli prints
  them on stderr (`HH:MM:SS: text`, `HH:MM:SS: Error: text`). `load_board` takes a `&mut WxLog`; the handler writes its
  lines to stderr before the result of the load. The harness masks the clock time on both sides.
- `crates/cli/src/cli/mod.rs` `finish()`: one `.or_else(...)` that calls `pcbnew_jobs_handler::run`.
- `Zone::new` and `Via::new` are now `pub`.

## Files

- `crates/engine/src/import/eagle/xml.rs`: the wxXmlDocument behaviour that the plugin sees (whitespace chunks, node names).
  Hand-written; no new dependency.
- `parser.rs`: `common/io/eagle/eagle_parser.cpp` for the board elements. `xpath.rs`: `XPATH`.
- `pcb_io_eagle.rs` (layers, plain, classes, signals, `load_board`), `pcb_io_eagle_elements.rs` (libraries, elements,
  orientation), `pcb_io_eagle_package.rs` (makeFootprint, package*, transferPad).
- `pcb_io_eagle_library.rs`: `CanReadLibrary`, `cacheLib` (the library-cache mode of the plugin), `FootprintEnumerate`,
  `FootprintLoad`.
- `sch_parser.rs`: the document tree of `eagle_parser.cpp` that the schematic importer reads (`EAGLE_DOC` and below).
  Attributes that no importer reads are still converted where KiCad converts them, so a malformed value fails as in KiCad.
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
- `ESCHEMATIC` gives a duplicate library name an empty name: KiCad calls the static `wxString::Format` on an instance.
  A third duplicate makes KiCad loop forever; Kelvin replaces the empty-named library instead.
- `XPATH::Value` keeps a pointer to a temporary in `loadLibrary` (`pack_ref.ToUTF8()`), so KiCad's error path for a
  package can print freed memory. Kelvin prints the package name.

## Not ported, with reasons

- Net classes, track widths, via sizes, and minimum drill from Eagle classes and rules: they go to the project file,
  which `kicad-cli pcb import` does not write. The clearance matrix is ported (the `.kicad_dru` file).
- The progress reporter and `centerBoard` (only with properties that the CLI does not pass).

## Parity rows

| Row | Status | Evidence or reason |
| --- | --- | --- |
| 08-formats.md:36 Import: Eagle 6.x XML board `.brd` and library `.lbr` | done | import-compare 6 of 6: 4 boards (`pcb import`), 2 libraries (`fp upgrade`); the QA tests of test_eagle_board_import.cpp, test_eagle_lbr_import.cpp, test_eagle_managed_lib_naming.cpp pass. |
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

1. Slice 2: `eeschema/sch_io/eagle/sch_io_eagle.cpp` (schematic and symbol libraries) on `sch_parser.rs`, and
   `bus_entry_needed`. Decision: kicad-cli has no command that reads an Eagle schematic (`EESCHEMA_HELPERS::LoadSchematic`
   picks the legacy plugin for any file name that is not `.kicad_sch`), so no CLI oracle exists. The gate is the port of
   `qa/tests/eeschema/test_eagle_plugin.cpp` (FindPlugin, ImportHierarchy, LabelsRemainGlobalForFlatNamespace,
   PinNameTagStripped, DetachedLabelProjectsOntoWire), KiCad loading Kelvin's saved output (`kicad-cli sch export
   netlist`), and the nets of that netlist against the nets of the board import of the same design.
2. Slice 3: the project import (`kicad/import_proj.cpp`, `import_project.cpp`) as an engine command.
3. The GUI rows above.
