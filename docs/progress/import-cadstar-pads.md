# import-cadstar-pads

Stream: port the KiCad 10.0.8 CADSTAR and PADS importers. Brief: `docs/briefs/wave5.md`, section `import-cadstar-pads`.
Branch `t3/import-cadstar-pads`. Build directory `C:/kelvin-build/target-import-cadstar-pads`. Scratch files are in `D:/kelvin/oracle/import-cadstar-pads/`. The oracle cache of the shared harness is `D:/kelvin/oracle/import-cadstar/`.

## Gates

- `cargo xtask import-compare cadstar` is the shared importer harness from import-eagle (`xtask/src/import_compare.rs`). It runs `kicad-cli pcb import` and `kelvin pcb import` on every corpus file that the plugin reads. It compares the board (uuids masked, children as multisets), `report.json`, stdout, stderr, the exit code and the `.kicad_dru` file. This stream extended the harness in four ways:
  - It strips the `HH:MM:SS: ` time stamps that wxLog writes on stderr.
  - It masks the uuids in group `members` lists and sorts the children of `group` and `members`.
  - It compares render caches apart: their text, angle and polygon sizes are part of the board line, and their points must agree within 0.025 mm.
  - It selects a plugin by its CLI token (`ImportPlugin::token`).
- `cargo xtask import-qa-cadstar` runs the checks of KiCad's QA test `test_cadstar_footprints.cpp`: the library footprints against the `.kicad_mod` reference, by the properties that `KI_TEST::CheckFootprint` checks, and the revision 7 track widths. The PADREASSIGN/VIAREASSIGN unknown-shape test is a unit test in `import/cadstar/pcb_parser.rs`.

## Slice 1 (CADSTAR PCB) — numbers on head 5d62887 (dev-next merged at 21:41)

- `import-compare cadstar`: equal 3 of 3. This count includes the library archive, which both tools refuse with the same message and exit code 2. The largest render-cache point delta seen is 0.0024 mm.
- `import-qa-cadstar`: 0 failures.
- tests (`cargo test -p kelvin-engine -p kelvin-cli -p xtask`): 977 passed, 1 failed. The failure is `geom::tests::test_poly_triangulation::performance_regression`, a timing assertion that failed under machine load ("size 500 scale 196.8") and passes when run alone. This stream does not touch that code.
- `import-compare eagle` after the harness changes: equal 4 of 4.

## Slice 2 (CADSTAR schematic and parts library), in progress

Lane `interchange` (`docs/progress/lane-interchange.md`) since 2026-11-18: branch `t3/interchange-lane-port`, build directory `C:/kelvin-build/target-interchange`.

Corpus: `qa/data/eeschema/io/cadstar/` holds one schematic archive (`issue14447_arc_connection.csa`) and two parts libraries (`dummycadstarlib.lib`, `dummycadstarlibwithheader.lib`, 100 parts each).

Parts:
- A, done: the parts library (`common/io/cadstar/cadstar_parts_lib_model.h`, `cadstar_parts_lib_grammar.h`, `cadstar_parts_lib_parser.cpp`) in `import/cadstar/parts_lib_model.rs` and `parts_lib_parser.rs`. The QA tests `CheckHeader`, `ReadFile` and `ReadContent` of `test_cadstar_parts_parser.cpp` are ported in `parts_lib_tests.rs` and pass (3 of 3). `AnalyzeGrammar` runs PEGTL's own grammar analysis and has no port.
- B, done: the schematic archive parser (`eeschema/sch_io/cadstar/cadstar_sch_archive_parser.cpp`, 1,280 lines) in `sch_parser.rs` (root, terminal codes, assignments, library, sheets) and `sch_schematic.rs` (symbols, buses, blocks, nets, the `SCHEMATIC` section). The QA test `ParseConnectionWithArc` of `test_issue14447_arc_connection.cpp` is ported in `sch_tests.rs` and passes.
- C1, done: the parts-library route of `sym upgrade`. `sch_io.rs` ports `CanReadLibrary` and `EnumerateSymbolLib` with the `.csa` search of `ensureLoadedLibrary` (`<lib>.csa`, `symbol.csa`, the first `*.csa` of the folder). `sch_loader.rs` ports `LoadPartsLib`, `getSymDefFromName`, and `loadLibPart` up to the symbol lookup. The plugin row is in `SYMBOL_LIBRARY_PLUGINS` before Eagle, in KiCad's registry order.
- C2, done (lane round 2, 2026-11-19): the rest of `loadLibPart` (pin numbers, names and types from the part, the part fields, the footprint and its filters, the SPICE model, the four attribute maps, the hidden pins in a spiral on a 50 mil grid, the other units through `copySymbolItems`) in `sch_loader.rs`, and `loadSymdef` with `loadLibrarySymbolShapeVertices`, the closed figures through `SHAPE::ConvertToPolySet` and `EDA_SHAPE::SetPolyShape` (a figure with a cutout is fractured), `fixUpLibraryPins`, the texts (a multi-line text is split into one text per line), the field locations, `applyTextSettings`, `applyTextCodeIfExists` and the schematic `FixTextPositionNoAlignment` in `sch_loader_symdef.rs`.
- C3, done (lane round 3, 2026-11-19): `Load` and `LoadSchematicFile`. `sch_load.rs` holds `LoadSchematicFile` (`load_schematic_file`: the project library by `CreateLibName`, buffered by name with the later symbol kept, the relink of symbols without a library nickname, `FixupJunctionsAfterImport`), `Load` with `checkDesignLimits`, `loadTextVariables`, the sheet sizing and centring, and `loadItemOntoKiCadSheet`. `sch_load_sheets.rs` holds `loadSheets`, `loadHierarchicalSheetPins`, `loadSheetAndChildSheets`, `loadChildSheets`, `findOrphanSheets`, `getSheetNumber` and `getFigureExtentsKiCad`. `sch_load_symbols.rs` holds `loadPartsLibrary`, `loadSymbolGateAndPartFields`, `loadSchematicSymbolInstances` (components, global-signal power symbols, signal-reference global labels), `loadSchematicSymbol`, `loadSymbolFieldAttribute`, `getComponentOrientation` and `getScaledLibPart`. `sch_load_nets.rs` holds `loadBusses`, `loadNets` (with its lambdas) and `getLocationOfNetElement`. `sch_load_graphics.rs` holds `loadFigures`, `loadTexts`, `loadDocumentationSymbols`, `loadShapeVertices`, `loadFigure`, `getKiCadSchText` and `applyTransform`. `copySymbolItems` now takes `aOverrideFields`. The importer helpers that EasyEDA and CADSTAR share (the symbol from a library symbol, `SCH_SCREEN::Append` of a symbol, the page size in mils, `FixupJunctionsAfterImport`) moved to `import/common/sch_screen.rs`.

Gate of C3: `cargo xtask import-cadstar sch` (`xtask/src/import_cadstar_sch.rs`; `sch-pdf` also draws each import with `kicad-cli sch export pdf`). Each `.csa` of `qa/data/eeschema/io/cadstar` and of `xtask/fixtures/import/cadstar` is imported into a private directory under `D:/kelvin/oracle/import-cadstar-sch`. An import must pass `import_eagle::check_import`: each page re-reads and re-saves byte-identical in Kelvin, `kicad-cli sch upgrade --force` re-saves a private copy byte-identical (the copy has the import's `.kicad_pro` beside it, because KiCad writes the open project's name into the root page's instances), and the project library re-saves byte-identical through `kicad-cli sym upgrade --force`. The total item counts must be at least the archive's counts (wires, junctions, labels), with the symbols equal. Three archives must be refused with KiCad's message: `issue14447_arc_connection.csa`, `c2lib.csa` and `c2v8.csa` have no `SHEETS` section, so `loadSheets` throws "The CADSTAR schematic might be corrupt: there is no root sheet." The two C3 fixtures are hand-written (coordinates in hundredths of a micron, 2,540 to the mil):
- `c3.csa`: two sheets in a hierarchy (a child block with a figure and a terminal on the top sheet, a parent block on the child sheet), a resistor part and a two-gate part (pin names and types from the part, `(PartDefinitionNameStem)` and `(PartDescription)`), a part whose symbol is missing (warning), a symbol rotated by 270 degrees and mirrored, a global-signal power symbol, a rotated signal reference (input shape), a bus with a label and a bus terminal, named and unnamed nets, junctions with and without a label, danglers, a wire with an anticlockwise arc into the sheet edge, an open, an outline and a solid figure with a cutout, texts on one sheet and on all sheets, and a documentation symbol rotated by 30 degrees, scaled by 3/2 and mirrored.
- `c3multi.csa`: two sheets that no block links, which `loadSheets` places as two sheet symbols on the root.

Gate of C3 on `6254add0` (2026-11-19): `cargo xtask import-cadstar sch`: 2 pass, 3 refused with KiCad's message, 0 failed. `c3.csa`: 2 pages, items per page (symbols, wires and buses, junctions, labels) [3, 22, 1, 4] and [2, 5, 1, 4], 3 library symbols (`RES_0805`, `DUAL_BUF`, the power symbol `GND`), 1 text variable, bus alias `DATA`, 3 log lines. `c3multi.csa`: 3 pages, [0, 0, 0, 0], [1, 1, 0, 1], [1, 1, 0, 1], 2 library symbols. `import-eagle sch` with the shared `check_import`: 3 pass, 0 failed. After the run, `git -C D:/kelvin/ref/kicad status --short --ignored` printed nothing. The drawings of `sch-pdf` (`D:/kelvin/oracle/import-cadstar-sch/c3.csa/c3.kicad_sch.pdf`, `.../c3multi.csa/c3multi.kicad_sch.pdf`) were judged by eye: every item of the list above is drawn where the archive puts it. The fields of a symbol without an `ATTRLOC` sit at the design origin, as in KiCad, which calls `loadSymbolFieldAttribute` without a location check. The page is the size of the items plus 3 %, so KiCad's drawing sheet overlaps the items, as it does after KiCad's own import. In `c3multi` the root and the first sheet both have page number 1 (KiCad's `Load` numbers the root 1 and `getSheetNumber` counts the sheets from 1), so KiCad's PDF lists the second sheet before the first.

Decisions of part C3:
- The root page is `<project>.kicad_sch`: `SCH_EDIT_FRAME::importFile` renames the root screen after `LoadSchematicFile`, and the gate saves what the editor saves.
- The project's bus aliases are the bus names with empty member lists: `SCHEMATIC::AddBusAlias` copies the alias into the project when `loadBusses` adds it, before `loadNets` adds the members, and nothing copies it again. The text variables go into the project without replacing one that exists.
- `std::map::at` on a missing key throws `std::out_of_range`; Kelvin returns an error with MSVC's message "invalid map<K, T> key" at the same place. A figure without vertices gives "invalid vector subscript" (`std::vector::at`).
- A screen grid of 0 makes KiCad divide by zero in `Load`; Kelvin returns the error "Integer division by zero".
- `wxCHECK( pins.size() == 1, /*void*/ )` of a global-signal symbol returns from `loadSchematicSymbolInstances`; the rest of `Load` runs. Kept.
- `loadItemOntoKiCadSheet` with `ALL_SHEETS` duplicates the item with a new uuid; only texts, lines and arcs reach it. An item for `NO_SHEET` or an unknown sheet is dropped, as KiCad deletes it after its `wxFAIL`.
- Kelvin's symbol fields hold their drawn position. `applyTextSettings` of a placed symbol's field works on the position that KiCad's `EDA_TEXT` holds, through `field_text_pos` and `field_drawn_pos`.

Gate of C2 on `b5e470f8` (2026-11-19): `cargo xtask import-compare cadstarschematicarchive` equal 14 of 14 (14 symbol libraries: library byte for byte, stdout, stderr, exit code). The 12 corpus libraries as in C1, and two hand-written fixtures in `xtask/fixtures/import/cadstar/`, because the corpus archive has no `LIBRARY` section: `c2lib.csa` (format version 9, angles in thousandths of a degree) and `c2v8.csa` (version 8, tenths), each beside a parts library of four parts. Both tools load `RES/0805` (one unit: pin lines that `fixUpLibraryPins` turns into pin lengths, a dashed outline, arcs and semicircles of an open shape, rotated, mirrored, overbarred and multi-line texts, text and attribute locations, the part fields, ten hidden pins) and `DUALGATE` (two units from `GATE` and `GATE (ALT)`, a solid figure with an arc and a cutout, a hatched figure, pins hidden by `*NPV`), and refuse `MISSING` ("Unable to find symbol NOSUCH ...") and `WRONGPINS` ("Inconsistent pin numbers ..."). The import harness reads `xtask/fixtures/import` beside the corpus (shared edit in `xtask/src/import_compare.rs`).

Gate of C1 on `ecdc6c83` (2026-11-18): `cargo xtask import-compare cadstarschematicarchive` equal 12 of 12 (12 symbol libraries: library, stdout, stderr, exit code).
- `dummycadstarlib.lib`, `dummycadstarlibwithheader.lib`: the folder has no `<lib>.csa` and no `symbol.csa`, so both tools load `issue14447_arc_connection.csa`, which has no `LIBRARY` section. Each of the 100 parts logs "Unable to find symbol SymbolN, referenced by part PartNameN. The part was not loaded." and the output library is empty.
- 10 SPICE model files (`demos/simulation/...`, `qa/data/eeschema/VDMOS_models.lib`, `qa/data/eeschema/spice_netlists/...`): a first line that starts with `.` passes the parts-library header check, so both tools hand them to the CADSTAR plugin. Their folders have no `.csa` file; both tools print "Unable to convert library" and exit with 2.

Gate plan (C1, kept for the record). `kicad-cli` imports no schematic. The schematic gets the gate of the Eagle and EasyEDA schematics: Kelvin's import re-reads and re-saves byte-identical, `kicad-cli sch upgrade --force` re-saves it byte-identical, and the item counts match the source. The parts libraries get `kicad-cli sym upgrade <lib> --output <dir>`: `SCH_IO_CADSTAR_ARCHIVE::ensureLoadedLibrary` takes the first `.csa` file of the library's folder when no `<lib>.csa` or `symbol.csa` exists, so the corpus libraries load with `issue14447_arc_connection.csa`.

Decisions of part C2:
- `getAngle` of the schematic loader reads tenths of a degree up to format version 8 and thousandths after it. In the version 8 fixture, `ORIENT 90000` is 9000 degrees, which `applyTextSettings` turns into 0; this first looked like a fault of KiCad's library writer, until the version check showed the cause.
- `loadSymdef` keeps no cache (`m_symDefMap`, `m_symDefTerminalsMap`): each symbol of a part loads its definition again, with the same result.
- A missing line code, text code or attribute name takes the fallback value of KiCad's `wxCHECK` (6 mil line, solid style, the default text code, the identifier as the name); kicad-cli's assert message is not reproduced.
- `copySymbolItems` is ported without `aOverrideFields`, which only `loadSymbolGateAndPartFields` (part C3) sets.
- `EDA_TEXT::SetBold` is ported for a text that is not bold yet; no symbol definition text or field starts bold. The unbold branch comes with C3 if a part field needs it.
- An open shape without vertices makes `std::vector::at` throw in KiCad, which ends `ConvertLibrary`; Kelvin returns an error at the same place.
- `LIB_SYMBOL::GetPinCount` counts stacked pins; a pin number of a symbol definition is a terminal number, so each pin counts once.
- KiCad splits a multi-line text with the original CADSTAR string, so the overbar marks of the second and later lines are not converted. Kept.

Decisions of parts B and C1:
- `CONNECTION_SCH` declares its own `GroupID` and `ReuseBlockRef`, which hide those of `CONNECTION`. `CONNECTION::ParseSubNode` runs first and takes `GROUPREF` and `REUSEBLOCKREF`, so the hiding fields stay empty, and the loader reads neither. The port keeps only the fields of `CONNECTION`.
- `SIGNALREFERENCELINK::Parse` reads the text of `SIGREFTEXT` from attribute 0 of the `SIGNALREFERENCELINK` node (its text code), not from the child. Kept.
- `CADSTAR_SCHEMATIC::AttributeValues` is never parsed and never read: not ported.
- `BLOCK::Type`, `SYMBOLVARIANT::Type` and `TERMINAL_SHAPE::ShapeType` have no initial value in KiCad. The port starts them at `Clone`, `GlobalSignal` and `Undefined`.
- `SIGLOC` adds nothing to `ATTRIBUTE_LOCATION`: `parse_sig_loc` fills an `AttributeLocation`.
- `getSymDefFromName` keeps a cache; the port searches the definitions on each call, with the same result. `wxString::Lower` is `str::to_lowercase`; the corpus names are ASCII.
- `wxDir::FindFirst` lists a folder in NTFS order; the port sorts the names in upper case.
- `CheckNoNextNodes` is now `archive::check_no_next_nodes(parent, index, log)`, shared by the PCB and schematic parsers. The wxLog forwarder `wx_log_lines` moved from `pcb_io.rs` to `archive.rs`.
- When the archive parser fails, the warnings it logged before are lost, as for the PCB (see "Decisions").
- The harness `import-compare` takes the name of a symbol-library plugin that has no board plugin (`cadstarschematicarchive`), and stages the `.csa` files of a symbol library's folder with it.

Decisions of part A:
- PEGTL is replaced by a small PEG matcher in `parts_lib_parser.rs`, not by a free-form parser. KiCad's actions change the parser state as soon as a sub-rule matches, and PEGTL does not undo them when an enclosing rule fails. Some states depend on that (for example, a failed `SYMBOL_ENTRY` attempt on a hidden-pin line leaves its name in the current symbol, and a `READONLY` match of a failed attribute line stays set). The matcher keeps that timing; rules inside `not_at` run no action, as in PEGTL.
- `helperStringToLong` reads into a `long`, which is 32 bits with MSVC, and `operator>>` stores `LONG_MAX` on overflow. The port saturates at `i32::MAX`.
- The parsed strings are the file's bytes as UTF-8, lossy. Every delimiter of the grammar is ASCII, so a segment never splits a UTF-8 sequence.
- `readCadstarHelper` prints a parse error on `std::cerr`. `read_content` returns that text with the model, which holds the parts read before the error. The name in a `must` error message follows PEGTL's `demangle`; no corpus file or test reaches it.

## Done

- CADSTAR PCB archive as a footprint library (lane round 2, 2026-11-19): `PCB_IO_CADSTAR_ARCHIVE` reads a `.cpa` file as a library too (`CanReadLibrary` is the extension and header check of `CanReadBoard`; `FootprintEnumerate` and `FootprintLoad` go through `ensureLoadedLibrary` and `LoadLibrary`). Its row in `LIBRARY_PLUGINS` comes before Eagle, in registry order. `pcb_io::load_library` now sends the loader's wxLog messages to a log, as `ensureLoadedLibrary` does on its first load, and no longer fills render caches: `ConvertLibrary` fills them as each footprint is saved. `cargo xtask import-compare cadstar` on `bc2fd3ad`: equal 6 of 6 (3 boards; 3 libraries: `lib/footprint-with-thermal-pad.cpa` gives its 1 footprint, and the two `route_offset` board archives fail to convert in both tools with "Unable to convert library" on stdout and exit code 2). `import-qa-cadstar` 0 failures.
- CADSTAR PCB: the archive parser (`archive*.rs`, `pcb_parser.rs`, `pcb_layout.rs`), the board loader (`pcb_loader.rs` for the stackup, layers, rules and getters, plus `pcb_loader_draw.rs`, `pcb_loader_layout.rs`, `pcb_loader_footprints.rs`, `pcb_loader_nets.rs`), and the plugin entry `pcb_io.rs`.
- The shared importer table (`import/common/pcbnew_jobs_handler.rs`) has a CADSTAR row. `ImportPlugin::load_board` now also takes a sink for wxLog lines, which the job prints on stderr as kicad-cli does. The Eagle row passes through `load_eagle`, which logs nothing.
- `FoundFont::name` in `font/fontconfig.rs`, for the substitution message.

## Slice 3, part A: PADS board (2026-11-19)

- Files in `crates/engine/src/import/pads/`: the ASCII parser (`parser*.rs`, `parser_types.rs`, with the `istringstream` emulation in `stream.rs`), `unit_converter.rs`, `layer_mapper.rs`, `common.rs`, and the plugin (`pcb_io_pads.rs`, `pcb_io_pads_footprints.rs`, `pcb_io_pads_routes.rs`). The PLUGINS row `PADS` is last in `import/common/pcbnew_jobs_handler.rs`, as in `PCB_IO_MGR`.
- Gate: `cargo xtask import-compare pads`: equal 35 of 35 (the 35 boards of `qa/data/pcbnew/plugins/pads`). `cargo check -j 4 -p kelvin-engine -p xtask --all-targets` is clean.
- Decision: `pcb_io_pads_binary.cpp` and `pads_binary_parser.cpp` are not ported. `PCB_IO_PADS_BINARY` is not in `PCB_IO_MGR` (QA tests only), so `kicad-cli` cannot reach it.
- In `kicad-cli` a plugin has no reporter (`io_base.h:228`), so every `if( m_reporter )` report of `pcb_io_pads.cpp` is a no-op. Only the parser's wxLog warnings appear.
- Board design settings (minimum clearance, net classes, via lists) live in the project. A board file holds only the solder mask expansion and the stackup, and those are ported.
- Surprise: `SHAPE_LINE_CHAIN::SetClosed` merges a repeated first and last point, but `Append` on an already closed chain keeps it. A PADS pour repeats its first point, so KiCad's zone outline keeps the duplicate. `model_chain` therefore sets the closed flag before it copies the points.

## Slice 3, part B: PADS Logic schematic (2026-11-19)

- Files in `crates/engine/src/import/pads/`: `sch_types.rs` (the data model of `pads_sch_parser.h`), `sch_parser.rs` and `sch_parser_parts.rs` (the parser), `sch_symbol_builder.rs` and `sch_symbol_power.rs` (the library symbols and the power symbols), `sch_io.rs` (the plugin entry and the symbol library), `sch_attribute_mapper.rs`, `sch_schematic_builder.rs`, and `sch_load.rs` with `sch_load_items.rs` (`LoadSchematicFile`). The library plugin is a row of `SYMBOL_LIBRARY_PLUGINS` in `eeschema_jobs_handler.rs`.
- Library gate: `cargo xtask import-compare padslogic`: equal 11 of 11 (the 11 files of `qa/data/eeschema/plugins/pads`).
- Schematic gate: `cargo xtask import-pads sch`: 11 pass, 0 failed. `kicad-cli` has no schematic import, so there is no KiCad oracle. Each import must re-save byte-identical in Kelvin and through `kicad-cli sch upgrade --force`, and its line and junction counts must equal the counts of the source (`xtask/src/import_pads_sch.rs`). The symbols live in each screen's `lib_symbols` under the nickname `pads_import`, so the project library is empty.
- Drawings (`import-pads sch-pdf`, which runs `kicad-cli sch export pdf`) of `parts_schematic.txt` and `multisheet_connectivity.txt` judged by eye: the symbols stand at their PADS positions, the sheet symbols sit on a grid on the root page, wires, global labels and power symbols meet, and the border lines of the drawing sheet draw. The field offsets of `parts_schematic.txt` are far from their symbols because the fixture gives absolute attribute positions and the loader reads offsets, as KiCad does.
- Decisions:
  - Only the members of `PADS_SCH_SCHEMATIC_BUILDER` that `LoadSchematicFile` calls are ported (`CreateHierarchicalSheet`, `CalculateSheetPosition`, `ApplyPartAttributes`, `ApplyFieldSettings`, `CreateCustomFields`, `CreateNetLabels`, `CreateNetLabel`, `computeLabelOrientation`, `CreateTitleBlock`). `CreateWires`, `CreateJunctions`, `CreateBusWires`, `IsBusSignal`, `CreateSheetPin`, `CreateHierLabel`, `IsGlobalSignal` and `chooseLabelPosition` have no caller. `NextFreePowerOrdinal` has none either: `aAppendToMe` is null in an import, so the power ordinal starts at 1.
  - `m_SubpartIdSeparator` and `m_SubpartFirstId` belong to the schematic settings, which Kelvin's schematic model does not hold. `load_schematic_file` returns the separator in `LoadedSchematic::subpart_id_separator`; whoever writes the project must store it.
  - The loader sends the "symbol not found" warning to the `WxLog`, as `m_errorMessages` would reach a reporter in the editor. `kicad-cli` has no reporter.
  - The root screen has page number `1`, as the CADSTAR and Eagle loaders set it after `importFile` has run.
  - `FixupJunctionsAfterImport` is not called: `LoadSchematicFile` of PADS does not call it (CADSTAR, EasyEDA Pro and LTspice do).
- Surprises:
  - `schIUScale.MilsToIU( int )` takes an int. A double argument truncates toward zero before the multiplication. The symbol builder and the schematic builder pass doubles (`toKiCadUnits`), and the first library gate run showed circle radii of 0.8987 mm against 0.889 mm. The port truncates; the calls with `KiROUND` are exact.
  - `SCH_SYMBOL::SetRef` writes the reference field only when the symbol has a `Schematic()` and the sheet is the current sheet. The loader's symbols have no parent before `Append`, so the field text comes from `AddHierarchicalReference` of the first instance. `ApplyPartAttributes` calls `SetRef( &CurrentSheet(), ... )`, which is the root path: on a sub-sheet it adds an instance that no sheet path matches, and the writer drops it.
  - The loader gives each primary unit the identifier of its base reference. `parts_schematic.txt` has `U1` and `U1.A`, so two symbols share an identifier, and both KiCad's and Kelvin's readers renumber the second. The gate reads such a page once before it checks the fixed point.
  - `issue23420_codepage_schematic.txt` has a part type `CAP\POL-V-OP`. A backslash is no legal character of a `LIB_ID`, so KiCad cannot read the page that its own importer writes. Kelvin and KiCad refuse it with the same two messages, and the gate counts that as a pass.
  - `SCH_SYMBOL::SetLibSymbol` copies no fields from the library symbol (only `UpdatePins`), so the PADS loader builds its symbols with `Symbol::new()` and `update_pins`, not with the shared `new_symbol`.

## Public API

- `kelvin_engine::import::cadstar::pcb_io::{FORMAT_NAME, can_read_board, load_board, load_library}`.
  `load_board(path, &mut wx_log) -> Result<Board, String>`. `load_library(path) -> Result<Vec<Footprint>, IoError>`.

## Remaining

- Split the files over 1,000 lines: `archive_items.rs`, `archive_parser.rs`, `pcb_layout.rs`, `pcb_parser.rs`.
- Slice 2: CADSTAR schematic archive, part C3: `Load` and the schematic (see "Slice 2").
- Wire the schematic loaders of CADSTAR, Eagle and PADS Logic to the editor's File > Import (see "For the orchestrator" in `lane-interchange.md`): the entry for PADS is `import::pads::sch_load::load_schematic_file`.
- Row 55 of `08-formats.md` carries the note that the CADSTAR schematic has no KiCad oracle and what its gate is (done 2026-11-19).

## Decisions

- Kelvin's wxLog lines carry the local time, as kicad-cli's do (`import/common/wx_log.rs`, since the lane base). The harness masks the clock in both.
- When the archive parser fails, the warnings it logged before the error are lost, because `CadstarPcbArchive::parse` returns no log with its error. No corpus file shows this case.
- The importer runs without a project, as `kicad-cli pcb import` does, so `loadTextVariables` always logs its "no project loaded" error.
- Net classes and design rules other than the minimum clearance are project data. A board file does not hold them, so they are not stored. `getRouteCode` serves only the route-code net classes of `getKiCadNet`, and `kicad-cli pcb import` writes no project, so `get_route_code` was removed (lane interchange, 2026-11-18). It comes back with the net classes, when a project write needs them.
- A track whose CADSTAR net is empty gets net 0, which is KiCad's orphaned net.
- The render caches of outline-font texts are filled after the load by the shared `import/common/render_cache.rs` (since 2026-11-18; before, by a copy in `pcb_io`). KiCad's writer builds them; Kelvin's writer saves only a cache that the item holds. `import-compare cadstar` on `feaef499`: equal 3 of 3.
- `calculateZonePriorities` sorts with `std::sort` and a comparator that is not a strict weak ordering. The port uses an insertion sort. The corpus has no templates, so no file pins this down.

## Surprises

- kicad-cli 10.0.8 prints the "Unable to convert library" of `sym upgrade` on stdout, although `JobSymUpgrade` reports it with `RPT_SEVERITY_ERROR` and `CLI_REPORTER` writes errors on stderr. The other errors of the job go to stderr. Experiments in `D:/kelvin/oracle/import-cadstar-pads/streams/` (2026-11-18): a SPICE `.lib` (a), a CADSTAR parts library without a `.csa` (c) and a broken Eagle `.lbr` (d) print it on stdout; an existing output path (b) and a broken `.kicad_sym` (f, "Unable to load library") print on stderr. Kelvin's `job_sym_upgrade` prints it on stdout. The cause (found 2026-11-19 in lane interchange): the job passes a bare `"..."` literal, and `REPORTER::Report( const char* aText, SEVERITY aSeverity )` (`common/reporter.cpp` line 77) calls `Report( From_UTF8( aText ) )` without the severity. `JobExportFpUpgrade` does the same.
- SPICE model files named `*.lib` whose first line starts with `.` pass `CADSTAR_PARTS_LIB_PARSER::CheckFileHeader`, which reads the line as a part header. `sym upgrade` gives them to the CADSTAR plugin.

- `LSET::AllLayersMask` sets all 128 bits, including the even ids above `In30_Cu`, which name no layer. `LSET::ClearCopperLayers` clears every even id. Kelvin's `Lset::all_cu()` covers only the 32 copper ids, so a port that enables `AllLayersMask` must clear the even ids itself. `CadstarPcbArchiveLoader::set_copper_layer_count` does that.

## KiCad behaviour kept

- `getJunctionSize` computes `std::max( INT_MAX, s )`, so a junction that another routed connection meets keeps `INT_MAX`.
- `intersectionAreaOfZoneOutlines` inflates zone A twice and never uses zone B.
- `loadNets` tests `PadID - 1 > Pads().size()`, which is off by one. `getPadReference` then fails, as it does in KiCad.
- `addAttribute` for a "Value" attribute copies the old Value field, with its VALUE id, into a second field.
- In `getKiCadPad`, `SetRoundRectCornerRadius` runs before `SetSize` for ROUNDED_RECT pads, so the radius ratio uses the default pad size.
