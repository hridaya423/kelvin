# import-eagle

Stream: import-eagle. Branch: `t3/import-eagle`. Brief: `docs/briefs/wave5.md`, section `import-eagle`.

## State

Slice 1 (board) is done and merged into `dev-next` (`64fe198`). Slice 1b (footprint libraries `.lbr` through
`kicad-cli fp upgrade`, and the wxLog messages) is done: see the gate numbers below. Slice 2 (the schematic import,
`LoadSchematicFile`) is done in lane `interchange` (branch `t3/interchange-lane-port`): see "Slice 2" below. Slice 3
(project import as an engine command, `project.import`) is done: see "Slice 3" below.

## Slice 2: the schematic import (2026-11-18, lane interchange)

Files: `sch_io_eagle.rs` (LoadSchematicFile, loadSchematic, loadSheet, loadInstance, addImplicitConnections, the
`UpdateSymbolLinks` that ends the load), `sch_io_eagle_nets.rs` (loadSegments, the plain items, loadLabel,
adjustNetLabels, moveLabels, addBusEntries), `tests_sch.rs` (the QA tests), `xtask/src/import_eagle.rs` (the gate).
The entry is `load_schematic_file(path, project_dir, project_name, log) -> EagleSchematic`: the `Schematic` with one
top-level sheet per Eagle page, the sheet names, the project library `<project>-eagle-import.kicad_sym` (saved and read
back, as the library table reads it), and the `ERCE_BUS_ENTRY_NEEDED` markers by screen.

What the schematic gates check (`import_eagle::check_import`, shared by the Eagle, CADSTAR, PADS Logic, Altium and EasyEDA schematic gates): `kicad-cli` imports no schematic, so each import is checked by Kelvin's write, read, write fixed point, by the item counts of its source, and by a `kicad-cli sch upgrade --force` re-save of each page and a `sym upgrade --force` re-save of the project library. The CADSTAR, PADS and Altium gates take `sch-pdf` to draw each import with `kicad-cli sch export pdf` for a look. The EasyEDA board importers use the shared gate `cargo xtask import-compare`. The PADS gate states that its symbols are embedded in the screens (library nickname `pads_import`), so its project library is empty. The Eagle project gate (`import-eagle project`) is described under "Slice 3".

Gate (`cargo xtask import-eagle sch`) on `7143a95d`, every Eagle schematic of the corpus: 3 pass of 3. Lane tests on the same
head: 1,237 passed, 0 failed, 2 ignored.
- `qa/data/eeschema/io/eagle/eagle-import-testfile.sch`: 2 pages; items per page [symbols, wire and bus lines,
  junctions, labels] = [20, 38, 0, 34] and [4, 16, 0, 14]; 24 and 12 bus entries; no marker.
- `qa/data/eeschema/io/eagle/issue24483_pin_tag.sch`: 1 page, [2, 0, 0, 2].
- `qa/data/pcbnew/plugins/eagle/Adafruit-AHT20-PCB/Adafruit AHT20 Temperature & Humidity.sch`: 1 page, [36, 38, 7, 10].
- Each page: Kelvin's text reads back and re-saves byte-identical; `kicad-cli sch upgrade --force` on a private copy
  re-saves it byte-identical (the `(embedded_fonts no)` line removed from Kelvin's text: KiCad writes it only for the
  first top-level sheet, and the upgrade job saves a fresh sheet); symbols, wire and bus lines, and junctions equal the
  instances, segment wires on layers 91 and 92, and junctions of the Eagle sheet; labels are at least the explicit ones.
- The library: Kelvin's re-save and `kicad-cli sym upgrade --force` are byte-identical.
- The QA tests of `qa/tests/eeschema/test_eagle_plugin.cpp`: `ImportHierarchy`, `LabelsRemainGlobalForFlatNamespace`,
  `PinNameTagStripped`, `DetachedLabelProjectsOntoWire` pass (`cargo test -p kelvin-engine --lib import::eagle`).
  `FindPlugin` has no port: Kelvin has no plugin registry for schematics.
- `cargo xtask import-compare eagle` on the same head: equal 8 of 8 (4 boards, 2 footprint libraries, 2 symbol
  libraries through `kicad-cli sym upgrade`).
- Judged by eye: `kicad-cli sch export pdf` of `eagle-import-testfile_1.kicad_sch` (in
  `D:/kelvin/oracle/import-eagle/eagle-import-testfile.sch/view/page1.pdf`): the drawing is centred on the user page,
  bus entries join the wires to both buses, the detached label sits on its wire.

Decisions of slice 2:
- No `kicad-cli` command imports an Eagle schematic, so no oracle compares the import itself; the gate above replaces
  the netlist plan of "Remaining".
- `addBusEntries` takes the wires and buses in append order; KiCad takes them in R-tree order. The two differ only when
  one wire end touches two buses.
- `moveLabels` searches the label boxes stored when each label was appended: `adjustNetLabels` moves labels without
  `screen->Update`, so KiCad's R-tree keeps the old boxes. The overlap test includes the edges, as the R-tree does.
- `m_connPoints` and `m_wireIntersections` are keyed by the squared norm of the point: `VECTOR2I::operator<` compares
  squared norms, so KiCad's map and binary search treat points of one norm as one point.
- The missing-unit placement at the end of `loadSchematic` and its bookkeeping in `addImplicitConnections` are not
  ported: `entry.units.emplace( i, true )` runs only for a unit already in the map, where `emplace` changes nothing, so
  no unit is ever marked and the placement never runs.
- A module instance (`<moduleinst>`) returns an error: no file of the corpus has one. `loadModuleInstance`, the
  hierarchical labels of module ports, and the module reference prefix are not ported.
- `sheet->AutoplaceFields` is not ported: a top-level sheet's fields are not saved.
- In the horizontal-wire case where the wire end is on a vertical bus and the wire start is to its left, KiCad tests
  the room above twice; the room below is never tried. Kept.
- Bounding boxes take the field, label, and text text as the shown text (unescaped); the corpus has no text variable in
  them.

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
| 08-formats.md:51 Import: Eagle schematic `.sch` and library `.lbr` | done | Slice 2: `import-eagle sch` 3 of 3 (each page and the library re-saved byte-identical by `kicad-cli`, item counts), the four QA tests of test_eagle_plugin.cpp; the `.lbr` symbol libraries through `import-compare eagle` (`sym upgrade`). |
| 07-erc.md:58 `bus_entry_needed` | done | The importer emits the markers (`EagleSchematic::bus_entry_needed`); the ERC row was already done in the erc stream. No corpus file needs one. |
| 02-actions-pcb.md:154 Import Non-KiCad Board File | open | GUI action; the engine part is `pcbnew_jobs_handler`. Needs the app stream. |
| 03-actions-sch.md:158 Import Non-KiCad Schematic | open | GUI action; slice 2 gives the engine part. |
| 11-dialogs.md:48, 138, 185 Import Settings, Choose Project to Import | open | GUI dialogs. |
| 12-programs.md:136, 14-unassigned.md:387 Project import of non-KiCad projects | open | `kicad/import_proj.cpp`: needs the board and schematic importers; after slice 2. |

## Remaining

1. Module instances (`loadModuleInstance`), when a corpus file has one.
2. The GUI rows above: the project manager's "Import Eagle Project Files" and the editors' File > Import entries call
   `project.import` and the loaders; no menu code is in this lane.
3. The project file: `.kicad_pro` keeps the stock file's settings. KiCad's editors write their settings into it on save
   (net classes, design rules of the Eagle board, `meta.filename`); the engine has no writer for them (see Slice 3).

## The project import: what it needs (2026-11-19, lane round 2)

Read for the plan: `kicad/import_project.cpp` (`ImportNonKiCadProject`), `kicad/import_proj.cpp`
(`IMPORT_PROJ_HELPER`), `include/import_proj_properties.h`, `eeschema/files-io.cpp` (`SCH_EDIT_FRAME::importFile`),
`pcbnew/files.cpp` (`OpenProjectFiles` with `KICTL_NONKICAD_ONLY | KICTL_IMPORT_LIB`, `importFile`,
`reconcileImportedFootprintLibraries`), `pcbnew/footprint_import_reconciler.cpp` (400 lines),
`eeschema/sch_footprint_field_reconciler.cpp` (92 lines), `pcbnew/tools/board_editor_control.cpp` (`RepairBoard`).

The KiCad flow, for every importer:
1. `ImportNonKiCadProject` picks the target folder (a fresh `<name>_N` folder when the chosen one has files and the
   user agrees) and calls `CreateNewProject( path, false )`, which writes the default `.kicad_pro`.
2. `ImportFiles` sets the property `import_fp_cache_nickname` = `LIB_ID::FixIllegalChars( <stem>-import-fps )`,
   copies the source files into the target folder for the time of the import, and mails each editor
   `MAIL_IMPORT_FILE`.
3. The schematic editor (`importFile`) loads with the plugin, re-links each symbol's Footprint field to the cache
   nickname (`SCH_FOOTPRINT_FIELD_RECONCILER`), sets an empty drawing sheet (`empty.kicad_wks`), names the first
   top-level sheet `<project>.kicad_sch`, and recalculates connections.
4. The board editor loads with the plugin, takes the plugin's cached library footprints, runs `BuildListOfNets`,
   `repairBoard` (new random uuids for duplicates, orphaned nets) and `rehatchShapes`, then
   `FOOTPRINT_IMPORT_RECONCILER` writes the footprints that no source library holds into `<cache>.pretty`, adds a
   project `fp-lib-table` row with the option `kicad_import_cache=1`, and re-points each footprint's library nickname.
5. Nothing is saved: the user saves each editor, and the save writes the board and schematic settings into the
   `.kicad_pro` (`SaveProjectSettings`).

Decision of 2026-11-19 (superseded by Slice 3, below): the project import waits. Steps 1 and 5 write the project file from KiCad's defaults (`CreateNewProject`,
`PROJECT_FILE` and the editors' `SaveProjectSettings`), and the engine has no writer for a new project file: it reads
and re-writes existing ones only (`project/project_file.rs`). New Project belongs to lane `shell`
(`05-actions-apps.md` row 51). The need is in the lane report. The reconcilers are not ported ahead of it, because
nothing else calls them. No `kicad-cli` command runs the project import, so its gate will be self-consistency: each
written file re-saves byte-identical through `kicad-cli`, every board footprint and every symbol Footprint field
resolves through the project tables, and `kicad-cli pcb drc --schematic-parity` finds no footprint link issue.

Module instances (`loadModuleInstance`) stay unported: no corpus file has one.

## Slice 3: the project import (2026-11-19, lane interchange)

`project.import` (`core/project_import.rs`, entry in `PROJECT_OPS`; arguments `format` = `eagle`, `input`, `path`,
`create_folder`) ports `ImportNonKiCadProject` and `IMPORT_PROJ_HELPER` for Eagle, with `importFile` of both editors and
both reconcilers. `create_new_project( file, false )` makes the project, the cache nickname is
`FixIllegalChars( <project>-import-fps )`, and the sch and brd files of the input's name import.

Decisions:
- KiCad saves nothing at import: the editors hold the result and the user saves. The command writes what the saves leave:
  the pages, `<project>.kicad_pcb`, the project library, both tables, and `schematic.top_level_sheets` in the `.kicad_pro`.
  The `.kicad_pro` keeps the stock file otherwise: no writer exists for the editor settings, so the net classes and design
  rules of the Eagle board are not stored (the same decision as the CADSTAR import).
- The first top-level sheet is renamed `<project>.kicad_sch`; the other pages keep `<stem>_<n>.kicad_sch`. `clean_up`
  (`SCHEMATIC::CleanUp`, the `GLOBAL_CLEANUP` of `RecalculateConnections`) runs on every screen of the hierarchy through a
  `Commit` on a `Design` made for the schematic.
- Every Eagle footprint has an empty library nickname (`LIB_ID::Parse( package )`, with `:` already replaced) and the
  Eagle import has no source libraries, so `resolveSource` finds nothing and every named footprint is bound to the cache.
  The reconciler's source-library lookup is therefore not ported.
- The definitions are the package templates (`GetImportedCachedLibraryFootprints`, new accessor
  `load_board_with_templates`). A footprint without a template (an Eagle hole, `dummyfp<n>`) keeps its first placed copy.
  The warning for same-name placed copies that differ (`placedSignature`) is not ported: it reaches no file.
- `BuildListOfNets`, `repairBoard` and `rehatchShapes` are not ported: the Eagle loader gives each footprint a new
  identifier and builds the nets itself, and the three change no saved text.
- The board file is copied to `<project>.brd` for the time of the load, as KiCad copies it into the target folder, so that
  a `.kicad_dru` lands at `<project>.kicad_dru`.
- With no board, the schematic's footprint fields still point to the cache nickname, as KiCad's reconciler makes them (it
  only tests that the nickname is not empty). The cache library does not exist then.

Surprises, with evidence:
- KiCad's own import output is not a fixed point of its reload. `kicad-cli pcb import` of `eagle-import-testfile.brd`,
  then `pcb upgrade --force`, changes the order of the tracks and the nets of two of them. `kicad-cli pcb import` of the
  Adafruit board writes 16 items on the layer `UNDEFINED` (a source layer that is not active), which `kicad-cli` refuses
  to read ("found on undefined layers"); the GUI offers to rescue them to `Cmts.User`. Both are KiCad's behaviour and are
  kept. The gate therefore compares the board with `kicad-cli pcb import`, not with a re-save.
- A closed polygon of a cache footprint loses its last point when KiCad (and Kelvin) reload it, so `fp upgrade --force`
  changes 6 of the 6 footprint files of `test_eagle`. This is information in the gate, not a check.
- The Eagle sample project's schematic and board do not agree (4 extra footprints, 9 value and 3 field mismatches, 30
  net conflicts by DRC parity): the source files differ, not the import.

Gate: `cargo xtask import-eagle project` (`xtask/src/import_eagle_project.rs`), the five projects of the corpus, run on
the import of this commit: **5 pass, 0 failed.**
- Schematic pages and the project library re-save byte-identical through `kicad-cli sch|sym upgrade --force`.
- The board equals the board of `kicad-cli pcb import --format eagle` as a multiset of its children, uuids masked and the
  cache nickname removed: 4 of 4 boards.
- Every board footprint (20, 19, 2, 13) and every footprint assignment (20, 22, 1) resolves through the project's
  `fp-lib-table` to a file of the cache folder. Kelvin opens each project with no load error (the `UNDEFINED` boards give
  their expected error).
- `kicad-cli pcb drc --schematic-parity` on `eagle-import-testfile`: no `lib_footprint_issues` and no
  `footprint_link_issues`. The other boards hold items on `UNDEFINED`, which `kicad-cli` refuses.
- `cargo xtask import-compare eagle`: equal 8 of 8 (unchanged by `load_board_with_templates`).

## Slice 4: CADSTAR, PADS and Altium through the project import, and the import into an open project (2026-11-19)

Code: `core/project_import_sch.rs` (the schematic half of `importFile`, now for the three formats `eagle`, `cadstar`, `pads`), `core/project_import.rs` (`import_project`, the board half stays Eagle only), `core/project.rs` (the op `project.import_schematic`, and `cadstar` and `pads` in `project.import`), `import/pads/common.rs` (`DetectPadsFileType`, `FindRelatedPadsFiles`, with a unit test).

- `project.import` for `cadstar` takes the `.csa` of the input's name; for `pads` the Logic schematic that `FindRelatedPadsFiles` finds (the input itself, or the one beside a PADS PCB file). Both import the schematic only: the board half needs `GetImportedCachedLibraryFootprints` of the CADSTAR and PADS board plugins, which the loaders do not return yet. Open.
- The result of CADSTAR's loader beyond the pages goes to the project file as KiCad's `Prj()` holds it after the import: text variables (merged), bus aliases (merged) and, for PADS, `schematic.subpart_id_separator`. The CADSTAR project library is written as for Eagle; PADS embeds its symbols, so it has none.
- `project.import_schematic` passes an empty footprint cache name, as the editor's menu does (`IMPORT_PROJ_PROPS::ReadFootprintProps` finds none, and `SCH_FOOTPRINT_FIELD_RECONCILER` returns at once). It writes into the open project's folder, and the root page replaces `<project>.kicad_sch`.
- Gate `cargo xtask import-project-sch` (`xtask/src/import_project_sch.rs`), on 26 corpus files (CADSTAR `.csa`: the 3 of the QA folder and the 2 fixtures; PADS Logic: the files of the QA folder and the fixtures; the 10 Altium `.SchDoc` files of the `import-altium sch` corpus): 23 pass, 3 refused as KiCad's loader refuses (`EXPECTED_ERRORS`), 0 failed. Per file: every page and the library re-save byte-identical through `kicad-cli sch|sym upgrade --force`; the project lists `top_level_sheets`; Kelvin opens the project without a load error; the import into a project made by `project.new` writes the same page count and log length and a root page `open.kicad_sch`. Two files are special by design: `parts_schematic.txt` shares a uuid between the units of one part (the readers renumber it, see `import-pads sch`), so its page is not re-saved; `issue23420_codepage_schematic.txt` holds a symbol name with a backslash that the readers refuse (`KICAD_REFUSES_ITS_OUTPUT`), so its load error is expected.
- Format `altium` loads a `.SchDoc` with its sheets (`source_files`: the input itself). A sheet whose file is missing keeps its Altium file text and no page is written for its empty screen, so Kelvin reports "cannot find the file" for it (the gate accepts that when the log names a signal harness). Pages with a parameter named like a mandatory field (`aliased fields` of `import-altium sch`) are not re-saved by the gate, as they are not a fixed point of save and read.
- The formats other than Eagle import no board here, so their footprint fields are not relinked to a cache that this command never writes (KiCad relinks, because its project import also writes the board and its cache).
- `import-eagle project`: 5 pass, 0 failed after the change.
