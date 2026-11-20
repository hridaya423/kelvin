# Stream import-misc

Brief: `docs/briefs/wave5.md`, section `import-misc`. Since 2026-11-18 a scope of lane `interchange` (`docs/progress/lane-interchange.md`): branch `t3/interchange-lane-port`, build directory `C:/kelvin-build/target-interchange`. Oracle copies under `D:/kelvin/oracle/import-misc/<format>/` and `D:/kelvin/oracle/import-<slug>/` (the shared harness).

Order: `kicad_legacy` (board, then schematic), `pcad`, `fabmaster`, `allegro`, `geda`, `ltspice`, then `ipc2581`, `odbpp`, `database`, `http_lib`.

Every command: `CARGO_TARGET_DIR=C:/kelvin-build/target-interchange TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`, `-j 4` on builds. The `xtask` alias passes its arguments to the program, so an `xtask` run sets `CARGO_BUILD_JOBS=4` instead of `-j 4`.

## Layout

- `crates/engine/src/import/mod.rs`: one `pub mod <format>;` line per format, as the eagle and altium streams do.
- `crates/engine/src/import/kicad_legacy/`: port of `pcbnew/pcb_io/kicad_legacy/pcb_io_kicad_legacy.cpp` (`board.rs`, `footprint.rs`, the C line helpers in `cline.rs`) and `eeschema/sch_io/kicad_legacy/sch_io_kicad_legacy.cpp` (schematic, in progress). The legacy symbol library reader stays in `engine::sch::legacy_lib` (erc stream).
- `crates/engine/src/import/pcad/`: port of `pcbnew/pcb_io/pcad/` (all 21 source files).
- `xtask/src/import_misc.rs`: the legacy schematic gate `cargo xtask import-misc kicad_legacy_sch [filter]`. The boards go through the shared harness `cargo xtask import-compare <slug>` (`legacy`, `pcad`).

Public API: `kelvin_engine::import::kicad_legacy::board::load_board(source, bytes) -> Result<Board, IoError>`.

## Gate

`cargo xtask import-misc kicad_legacy`: each legacy `.brd` of the corpus (8 boards in `qa/data/pcbnew/plugins/legacy_demos`, plus `qa/data/cli/artwork_generation_regressions/ZoneFill-Legacy.brd`; 10 files), Kelvin's import, saved, against `kicad-cli pcb import --output` on a private copy. The oracles are stored at `D:/kelvin/oracle/import-misc/kicad_legacy/<path under ref/kicad>.kicad_pcb`. Random uuids (items that the legacy format gives no id) are masked in both files; legacy timestamps (`00000000-0000-0000-0000-…`) are compared.

A file is "equal" when the masked texts are equal, and "equal as a set of items" when the sorted lists of top-level items are equal. The second measure is needed: KiCad's writer sorts footprints, drawings, tracks and zones by type and uuid, and breaks ties by pointer address. Legacy boards have many ties (random uuids for tracks; footprints that share one timestamp, such as the 8 `SIM72` in `video.brd`). Two `kicad-cli` runs on `ecc83-pp.brd` gave different track orders, so the text order is not reproducible even by KiCad.

Result on 2026-11-17: equal 0, equal as a set of items 10, different 0, failed 0, no oracle 0.

Since the lane base the shared harness holds this gate, with the item lists that it compares as sets. `cargo xtask import-compare legacy` on `e4e14f71` (2026-11-18): equal 10 of 10 (10 boards: board, report, stdout and stderr). One board, `ZoneFill-Legacy.brd`, first failed only on its cached KiCad `stderr.txt`, which an older harness had stored with a `<time>` mask. The cache directory `D:/kelvin/oracle/import-legacy/kicad/qa/data/cli/artwork_generation_regressions/ZoneFill-Legacy.brd` was deleted, and the rerun was equal.

### P-CAD

`cargo xtask import-compare pcad` on `e4e14f71`: equal 1 of 1 (`qa/data/pcbnew/plugins/pcad/pcad_4layer_glyph_test_ascii.PCB`, the only P-CAD file of the corpus: board, report, stdout and stderr). Every function of the 21 source files has a port. The constructors are the `new` functions. `GetKiCadLayer`, `GetLayerType` and `GetLayerNetNameRef` are `kicad_layer`, `layer_type` and `layer_net_name_ref`. The board outline functions are `add_outline_point` and `board_outline`.

### Legacy schematics

`cargo xtask import-misc kicad_legacy_sch [filter]`: each legacy `.sch` root of the corpus (a legacy file that no other file of its directory names as a sheet), loaded by Kelvin, against `kicad-cli` on a private copy of its directory. Oracles: `D:/kelvin/oracle/import-misc/kicad_legacy_sch/<path>/svg/*.svg` and `erc.json`.

`kicad-cli sch upgrade` cannot upgrade a legacy `.sch` in KiCad 10.0.8: `JobUpgrade` loads the file with the legacy reader, then loads it a second time with the S-expression reader, which fails with "Expecting '(' … line 1, offset 1" (exit 2). The gate therefore compares what reads the loaded schematic: the SVG plot of every sheet (with `plot::compare_file`) and the ERC report as a set of violations without uuids (a legacy file stores none). For the violation types whose items KiCad picks by heap address (`erc::POINTER_ORDER_TYPES`), only the item count is compared.

In `kicad-cli` a legacy symbol has no library symbol: `LoadSchematic` links symbols only to the screen's cached library symbols, which a legacy file does not have. The netlist has no components, the plot draws no symbol bodies, and the ERC ignores symbols. The plot draws a symbol's fields only where its dummy box overlaps another symbol (`SCH_SCREEN::Plot` overplot). The symbol parse is pinned by the unit test `schematic_symbol::tests`.

Plot fixes this gate needed (the plot stream's files, smallest edits):
- `sch/plot/symbol.rs`: `plot_overlapping_symbol` returned early without a library symbol; KiCad still plots the fields (and the DNP cross on the dummy body).
- `sch/plot/resolve.rs`: `path_human_readable` wrote the root file's stem (`PathHumanReadable( false )`); every KiCad caller uses the default short root name `/`. This also failed the `.kicad_sch` plot gate: `plot-compare svg default demos/ecc83` went from Different 2 to Equal 2; `demos/complex_hierarchy` gives Equal 1, Order 2.

The legacy reader also needed `sch::legacy_lib::helpers` public, and `sch/hierarchy.rs` picks the reader as `EESCHEMA_HELPERS::LoadSchematic` does (a root that is not `.kicad_sch` and starts with `EESchema` goes to the legacy reader; its sub-sheet files take the extension `.sch`).

Result on `e4e14f71` (2026-11-18): 15 roots; both reject 1; SVG Equal 26, Order 3; ERC equal 13, different 1. Before the fixes below (lane head `fbb64134`): SVG Equal 24, Order 3, Different 2; ERC equal 12, different 2.

Fixes of this slice:
- `From_UTF8` (`sch::legacy_lib::helpers::from_utf8`, the erc stream's file, smallest edit) decoded invalid UTF-8 with replacement characters. KiCad falls back to the locale conversion and then to `From8BitData`. Three corpus files hold Latin-1 bytes (`electric.sch`, `pic_sockets.sch`, `muxdata.sch`). All of these bytes are in 0xA0 to 0xFF, where the Windows code page 1252 and Latin-1 agree. The port reads each byte as its own code point, as `From8BitData` does. The board reader's copy in `cline.rs` is now a re-export. The text of a `Text` item (`loadText`) goes through it. The `L` line of a symbol uses `wxString::FromUTF8`, which gives an empty string on invalid UTF-8. `electric.svg` went from Different to Equal.
- `SCHEMATIC_SETTINGS` migration 0 to 1 (`schematic_settings.cpp`): a project whose `schematic.meta.version` is 0 gets `label_size_ratio` from `text_offset_ratio`. `ProjectFile::schematic_drawing` (project file, smallest edit) applies it. `test_global_promotion_2.kicad_pro` has `text_offset_ratio` 0.3 and version 0, so its global label text moved by 0.075 × 50 mils. `test_global_promotion_2.svg` went from Different to Equal. `DrawingSettings::from_project` (`sch/bounding_box.rs`, used by `core`) reads the keys directly and does not apply the migration; no gate reaches it.
- Gate: `TestSameLocalGlobalLabel` keeps the label with the lowest uuid for each name, and the legacy reader gives every label a random uuid. Thus KiCad's own pick changes from run to run. For `same_local_global_label` the gate compares the item descriptions without positions. `flat_hierarchy.sch` went from different to equal.
- Gate: on an ERC difference, Kelvin's report is written next to the oracle as `erc.json.ours`.

Open, each in the code of another lane:
- `electric.sch` ERC (lane `checks`, `sch/erc/report.rs`). The file gives two groups of symbols the same timestamp (`4162F2EE`: ED32 and ED13; `4162F2D8`: ED33, ED31 and ED14). KiCad's report names each item through `SCH_SHEET_LIST::FillItemMap`. That function iterates `SCH_SCREEN::Items()` in R-tree order, after the ERC markers are appended, so the last symbol in R-tree order names all violations of that uuid: ED32 and ED33. Kelvin's `item_map` iterates the items in file order and names ED13 and ED14. Five `footprint_link_issues` violations differ only in the symbol that they name.
- `complex_hierarchy.sch` SVG Order on all 3 pages (the plot model of a screen that two sheets show, `sch/tree.rs`). On the root page KiCad plots sheet `ampli_ht_horizontal` before `ampli_ht_vertical`, and Kelvin plots them in the reverse order. The sub-pages differ in item order. The S-expression copy of the same project fails the plot gate too (`plot-compare svg default qa/data/eeschema/netlists/complex_hierarchy/`: Style 3; `demos/complex_hierarchy`: Order 2).

### Fabmaster

`crates/engine/src/import/fabmaster/` ports `pcbnew/pcb_io/fabmaster/pcb_io_fabmaster.cpp` (`mod.rs`) and `import_fabmaster.cpp` / `.h`: `model.rs` (the header's types), `read.rs` (`Read`, `detectType`, `Process` and the number readers), `layers.rs` (the padstack and layer sections, `assignLayers`), `graphics.rs` (`processGraphic` and its shapes), `sections.rs` (the other section readers), `board.rs` (`LoadBoard` and its loaders), `footprints.rs` (`loadFootprints`). `orderZones` calls `pcb::zone_utils::auto_assign_zone_priorities`, which came with `dev-next`. The plugin row sits after EasyEDA Pro and before P-Cad, as in KiCad's registry.

`cargo xtask import-compare fabmaster` on `b25e1413` (2026-11-19): equal 4 of 4 (the 4 boards of `qa/data/pcbnew/plugins/fabmaster`: board, report, stdout, stderr, exit code). `cds2f_14066-20316FBRD.txt` writes the 16 warnings `No user layer to put layer ...` in both tools. Tests: the 6 cases of `qa/tests/pcbnew/pcb_io/fabmaster/test_fabmaster_import.cpp` (`import::fabmaster::tests`, `KELVIN_REF=D:/kelvin/ref`) pass.

Decisions:
- A cell is bytes, as `std::string` holds it; `Read` uppercases ASCII only. Every string that reaches the board or a log goes through `model::wx`: UTF-8 is kept and invalid UTF-8 gives an empty string, as the `std::string` to `wxString` conversion does. The oracle shows it: 8 `gr_text` items of `cds2f_14066-20316FBRD.txt` hold Latin-1 bytes and come out empty in both tools.
- The fields that KiCad reads from a row and never uses (part numbers, test points, component classes and others) are not stored.
- Kept KiCad bugs: `loadShapePolySet` and the custom pad outline never update `last_subseq`, so each segment of a nonzero subsequence starts a new hole; `processLayers` keys a layer with a subclass by an empty name.
- `processPolygon`: the centre becomes integer by truncation, as `VECTOR2I( VECTOR2D )` converts it (KiCad's `KiROUND` is not called there). The first gate run differed by 1 nm on an octagon until this was fixed.
- A zone's name for the hole message is the board name of `F_Cu`: `BOARD_ITEM::GetLayerName` reads `m_layer`, which a `ZONE` leaves at `F_Cu`.
- Unconnected vias, tracks and zones get net 0, as KiCad's orphaned net item has code 0; `AutoAssignZonePriorities` compares net codes.

Shared edits of this slice (all in this lane's scopes):
- `import/common/board.rs` (new): `set_layer_name` (`BOARD::SetLayerName`) and `line_thickness` (`GetLineThickness` with the default values). The copies in `easyeda/pcb.rs`, `easyedapro/pcb_board.rs` and `eagle/pcb_io_eagle.rs` are gone.
- `import/common/wx_log.rs`: a message that ends with a line feed gets no second one (`wxMessageOutputStderr`). No caller passed one before; Fabmaster's `Unable to locate padstack` message does.
- After these edits: `import-compare` altium 7 of 7, cadstar 3 of 3, eagle 8 of 8, easyedajlcedastd 3 of 3, easyedajlcedapro 4 of 4, legacy 10 of 10, pcad 1 of 1.

## Decisions

- A via without a drill in the file (`-1`) gets the drill of the default net class (the `ViaDrill` / `MicroViaDrill` of `$SETUP`) at load. KiCad keeps the drill undefined and writes `GetDrillValue()`, which reads the same default net class; the saved file is the same.
- Kept KiCad bug: a zone's net is set (`ZInfo`) before its layer (`ZLayer`), so `SetNetCode` sees a zone off copper and stores net 0. KiCad 10 writes legacy zones without a net.
- Kept KiCad bug: the sort and de-duplication of the track width and via size lists in `loadSETUP` sit after the loop's only exit and never run. They do not reach the board file.
- Kept KiCad bug: `is_leg_copperlayer_valid` gets new layer ids for blind vias, as in `loadTrackList`.
- Dimension height: `UpdateHeight( crossBarF, crossBarO )` takes the crossbar's far point as its start. The `double` to `int` assignment of `m_height` truncates.

## Done

- Legacy board reader: all sections of `pcb_io_kicad_legacy.cpp` (`$GENERAL`, `$SHEETDESCR`, `$SETUP`, `$EQUIPOT`, `$CLASS`, `$MODULE` with pads, shapes, texts and 3D, `$DRAWSEGMENT`, `$TEXTPCB`, `$TRACK`, `$ZONE`, `$CZONE_OUTLINE`, `$COTATION`, `$PCB_TARGET`). Gate passes on 10 of 10 files.
- Legacy schematic reader: `sch_io_kicad_legacy.cpp` (load side). Gate: SVG Equal 26 of 29 and ERC equal 13 of 14. The 4 differences are in the plot and ERC code of other lanes (see "Legacy schematics").
- P-CAD board importer: `import-compare pcad` 1 of 1.
- Fabmaster board importer: `import-compare fabmaster` 4 of 4, and the 6 QA tests (see "Fabmaster").

## Remaining

- Legacy schematic: the two open differences of the gate, in lane `checks` and in the plot model (see "Legacy schematics").
- Legacy schematic writer (`Format`, `save*` of `sch_io_kicad_legacy.cpp`): open; no KiCad 10 job writes a legacy schematic.
- Legacy hierarchy: KiCad's legacy reader has no ancestor check (a sheet that names an ancestor's file reuses that screen); Kelvin's shared loader reports the recursion. No corpus file shows it.
- Bus-to-bus entries (`Entry Bus Bus`) load as wire entries: Kelvin's model has one bus entry kind. No corpus file has one.
- Legacy footprint library (`.mod`, `LP_CACHE`): not yet ported.
- allegro, ipc2581, odbpp, database, http_lib.

## gEDA board (2026-11-20)

Done: `import/geda_pcb/` (`parameters.rs`: the line reader, `parseParameters`, `parseInt`, `testFlags`; `board.rs`: `LoadBoard` and the parsers), plugin "gEDA / Lepton EDA" in `PLUGINS` between Fabmaster and P-Cad (format `auto`: `kicad-cli pcb import` has no `geda` format name). `cargo xtask import-compare gedaleptoneda`: equal 6 of 6 (the six boards of `qa/data/pcbnew/io/geda`; `non_geda.pcb` is rejected). The 18 tests of `test_geda_pcb_import.cpp` pass. Two behaviours came from the oracle: `FOOTPRINT::Add` defaults to `ADD_MODE::INSERT`, so footprint pads and drawings go to the front of their lists (the first pad with a number in the netlist is the last one created); `SetLocalSolderMaskMargin` sets the front and the back margin (a flipped footprint prints it). KiCad's `Polygon` parser never reads a point (a point line starts with `[`, and `parseParameters` returns at once for a line that starts with a bracket), so no zone is made; Kelvin keeps that. Deviations: a byte above 0x7F in a file becomes the Latin-1 character of that byte (wxString::Append(char) rules on the oracle machine are not known); `GetImportedCachedLibraryFootprints` is `LoadedGedaBoard::cached_footprints` (the GUI import uses it; no Kelvin caller yet). The `.fp` footprint folder is done too (`library.rs`, `GPCB_FPL_CACHE`): the harness has no folder libraries, so a hand-made folder (12 elements of `scsi2sd.pcb`, one old-style `(` file, one `mm`-unit file with a zero-sized pad) went through `kicad-cli fp upgrade` and `kelvin fp upgrade`: 14 of 14 `.kicad_mod` files equal (UUIDs masked), the same 15 log lines, and a folder with an unknown token, an empty file and a short `Pad` fails alike (exit 2, "Unable to convert library"). Messages print the folder in native form followed by `/` and the file name, as KiCad does. A directory named `x.fp` inside the folder is not read (KiCad would try it and fail). Open: none.

## LTspice schematic (2026-11-20)

Done: `import/ltspice/` (`asc_parser.rs`, `schematic.rs`, `sch_parser.rs`, `sym_fields.rs`, `text_util.rs`, `model.rs`), behind `project.import_schematic` format `ltspice`. KiCad has no test or data for this importer, so `tests.rs` holds 9 fixture tests (two pages from a BLOCK symbol, references and simulation fields, ground and global labels, `.tran`, the `_X1` reference suffix, hierarchical labels, a missing symbol file, a bad number, the extension test). Engine tests 1515 pass (1506 before).

Deviations from KiCad, kept on purpose: directory listings are sorted; Mac library paths are skipped; the cases that are undefined behaviour in C++ are errors; the intersheet-refs fixup is skipped; the bus entry position takes no origin offset (as KiCad). Open: no oracle and no real LTspice file in the corpus, so a drawing difference may remain.

## gEDA schematic (2026-11-20)

Done: `import/geda/` (see the report in `lane-interchange.md`). 62 QA tests pass; `import-project-sch .sch` 34 pass, 0 failed. Open: PNG-only pictures (no mirror or rotation), empty child page for a missing `source=` file. The gEDA board and footprint importer (`pcbnew/pcb_io/geda/pcb_io_geda.cpp`) is not started.
- `pcb import` CLI job (shared with the eagle and altium streams).
- Parity rows: 08-formats.md rows 25–28, 44, 45, 48, 56, 58; 12-programs.md rows 186, 196; 14-unassigned.md rows 349, 538–542, 606, 607, 610, 613, 615. All open until each format lands. Done: 08-formats.md row 46 and 14-unassigned.md row 608 (P-CAD).

## Allegro `.brd` (2026-11-20)

Done: `import/allegro/` ports `pcbnew/pcb_io/allegro/pcb_io_allegro.cpp`, `allegro_builder.cpp` and `convert/allegro_parser.cpp`: `stream.rs`, `structs.rs`, `header.rs`, `block_types.rs`, `blocks.rs` (the block parsers), `db.rs` (string table, read loop with the V18 zero-gap rule), `layers.rs` (`LAYER_MAPPER`), `builder.rs`, `walker.rs`, `tracks.rs`, `shapes.rs`, `pads.rs`, `zones.rs`, `footprints.rs`, `tests.rs`. Plugin "Allegro" sits after Legacy in `PLUGINS`.

Gate: `cargo xtask import-compare allegro` equal 15 of 15 (board, report, stdout, stderr and exit code; the 15 boards of `qa/data/pcbnew/plugins/allegro/boards` and `qa/data/fuzz/pcb/allegro`; log `D:/kelvin/tmp/ic-gate-allegro.log`). The first run gave 2 of 15. Four faults, all found through the gate: block 0x2E read seven words after `next` where the struct has six (it shifted every later block, and eleven boards stopped with "Do not have parser for block"); the PCB_TEXT of `buildPcbText` is built with a `BOARD_ITEM_CONTAINER*` parent, so it takes the `PCB_TEXT(BOARD_ITEM*)` constructor and keeps `keep_upright` off even inside a footprint (the writer prints `(unlocked yes)`); `VECTOR2I / 2` rounds (`KiROUND`), where the drill-marker rectangle used integer division; and `MakeRegularPolygonPoints` (the 15th board, `CutiePi_V2_3_v166/CutiePi_V2_3.brd`, one hexagon vertex, `117.690906 -73.712584` in KiCad, `-73.712585` in Kelvin).

The hexagon vertex: `MakeRegularPolygonPoints( aCenter, aN, aPt0 )` calls `GetRotated( pt0FromC, angle )` with a `VECTOR2D`. `trigo.h` has no `VECTOR2D` overload of `GetRotated`, so the argument converts to `VECTOR2I` and the rotation is the integer `RotatePoint`, which rounds the rotated point with `KiROUND` before `+ aCenter`. The port rotated in double and rounded after the centre was added, and the vertex sat on a tie (`r = 325005`, `-r * cos(240 deg) = 162502.50000000015`, centre `-73875087`, sum `-73712584.5`). Experiment of 2026-11-20 with `math.fma` in all four contraction orders: every order gives `-73712585`, because the product with `p.x = 0` is exact, so an FMA contraction in the oracle's compiler is not the cause. `rotate_point_d` is unchanged. `make_regular_polygon_points` now rotates the integer vector (`get_rotated`); Allegro 15 of 15 and Fabmaster 4 of 4 (the other caller) hold.

The three net-class passes (`applyConstraintSets`, `applyNetConstraints`, `applyMatchGroups`) write only `NetSettings`, which `import-compare` does not see; they are skipped. Unordered-map iteration order (user-layer numbering) follows insertion order and the gate agrees. The 6 QA tests of `tests.rs` (refdes, pre-V16 refusal, rects zone, copper text, track widths, header test) pass; the other 40 QA cases of `test_allegro_import.cpp` and `test_allegro_boards.cpp` are not ported, because the gate compares the whole board with KiCad's.

## Database library `.kicad_dbl` and HTTP library `.kicad_httplib` (2026-11-20, plan before code)

What the corpus holds.

- `.kicad_dbl`: `qa/data/dblib/qa_dblib.kicad_dbl` (two tables, `Resistors` and `Capacitors`, 17 mapped fields, one `properties` block) and `qa/data/dblib/qa_dblib_field_description.kicad_dbl` (Description through a field mapping). Both name `source.type` `odbc` and the connection string `Driver={SQLite3};Database=${CWD}/database.sqlite`. The database is `qa/data/dblib/database.sqlite` (147,456 bytes): `Resistors` 581 rows, `Capacitors` 3 rows, and `GeneratedTest`, which has a `VIRTUAL` generated column (`FullDesc = Value || ' - ' || Resistance`). Tests: `qa/tests/common/test_database.cpp` (2 cases: `Connect`, `GeneratedColumns`), `qa/tests/eeschema/sch_io/database/test_sch_io_database.cpp` (2) and `test_sch_io_database_cycle.cpp` (2).
- `.kicad_httplib`: `qa/data/eeschema/test_http_lib.kicad_httplib` (root `http://fake.test/`) and `qa/tests/eeschema/http_test.kicad_httplib` (`http://localhost:8000/`). Tests: `test_http_lib_connection.cpp`, `test_http_lib_plugin.cpp`, `test_issue23023_http_fields.cpp`, `test_issue24297_http_migrate.cpp`, `test_issue24477_http_network_loss.cpp`. They talk to `http_lib_fake_server.cpp`, an in-process fake of the REST API (the fake replaces the curl transport; `http_lib_test_server.py` is the same API as a real server).

Which driver the QA data needs: the ODBC SQLite3 driver (`Driver={SQLite3}`). This machine has no such driver (`Get-OdbcDriver` lists SQL Server, PostgreSQL, Access, Excel, text and dBase drivers only), and KiCad's own test skips when it is missing. The `GeneratedColumns` case also needs a real SQL engine: the generated column is computed by SQLite, not stored in the file.

How the gate works without a server.

- Database: the connection string names the driver. For `Driver={SQLite3}` Kelvin opens the file with an embedded SQLite (`rusqlite`, feature `bundled`, MIT licence; a SQL engine is what `GeneratedColumns` needs and the standard library cannot do it). The catalogue calls (`find_tables`, `find_columns`) and the quote character map to `sqlite_master` and `PRAGMA table_info`, which is what the ODBC SQLite driver does too (it hides generated columns, so the "trust the required columns" rule of `CacheTableInfo` applies unchanged). Other drivers and DSNs need the platform ODBC manager; see "Open" below. The gate is the six QA cases, ported as engine tests, plus the 581-row table read through the plugin.
- HTTP: the test starts a `TcpListener` on port 0, serves the fake REST API from a thread, writes the port into `root_url`, and the plugin talks to `http://127.0.0.1:<port>/`. No outside address is ever opened. The client is HTTP/1.1 over `std::net::TcpStream`. `https://` needs TLS, which the standard library lacks: see "Open".

Decisions: `DatabaseConnection` caches as KiCad does (`SelectOne`, `SelectAll`, `max_size`, `max_age`); KiCad's background refresh thread becomes a refresh on access when the cache is older than `max_age` (same visible result: data at most `max_age` seconds old, no thread). A `.kicad_dbl` row in `sym-lib-table` has type `Database`; an `.kicad_httplib` row has type `HTTP`.

Open: ODBC for other drivers (the platform manager through FFI: `odbc32` on Windows, `libodbc` elsewhere) and TLS for `https://`. Neither can be checked by the QA data; the local ODBC drivers for text and Excel files could test the first.

### Done (2026-11-20)

Ported as `database/` (`lib_settings.rs`, `connection.rs`, `sch_io_database.rs`) and `http_lib/` (`settings.rs`, `transport.rs`, `connection.rs`, `sch_io_http_lib.rs`). `SymbolLibrary::load` dispatches the `Database` and `HTTP` rows of `sym-lib-table`. Tests: 9 in `database::` (the 2 cases of `test_database.cpp`, 4 of `test_sch_io_database*.cpp`, a field-mapping case, and a library-manager case that reads 584 symbols and resolves the `Device:R` source symbols) and about 30 in `http_lib::` (the connection, plugin, issue 23023 and issue 24477 cases with an injected retriever, the `sym upgrade` refusal of issue 24297, and two cases against a local `TcpListener` on port 0 with redirects and a chunked body). `cargo test --release -p kelvin-engine --lib -- database:: http_lib:: library::`: 62 passed, 0 failed.

Kept deviations: the background refresh threads become a refresh on access when the cache is older than `max_age` (HTTP: the larger of `timeout_categories` and `timeout_parts`, at least 1 s); `m_autoAdded` is not modelled; the manager is synchronous, so the pending-library logic is dropped; a thread-local in-progress set stops the cycle through the library manager (KiCad's `s_inProgressLoads`).

Open: ODBC drivers other than SQLite3 (no binding to the platform ODBC manager); `https://` reaches `native-tls` but only its refusal path is tested; the column-type mapping of the Windows SQLite3 ODBC driver is approximated (declared numeric types print with `%G`).

## ODBC for drivers other than SQLite3 (2026-11-20, plan before code)

Order of the orchestrator (09:15): KiCad reaches any ODBC source; parity needs the binding to the platform ODBC manager. Plan it as a slice, test it with the text or Excel driver of this machine, and never change a system setting or a data source of the user.

What this machine has: 32 and 64-bit driver names in `Get-OdbcDriver`, among them `Microsoft Text Driver (*.txt; *.csv)`, `Microsoft Excel Driver (*.xls)`, `Microsoft Access Driver (*.mdb)`, `Microsoft dBase Driver (*.dbf)`, `SQL Server`, `ODBC Driver 17 for SQL Server` and `PostgreSQL ODBC Driver(ANSI)`. A DSN-less connection string (`Driver={Microsoft Text Driver (*.txt; *.csv)};Dbq=<folder>;Extensions=asc,csv,tab,txt;`) names the driver and the folder itself, so no data source is created and no registry key is written. The test folder is a scratch copy under `D:/kelvin/tmp`; the text driver reads each `.csv` file as a table and `schema.ini` is its optional column description (a file in the same scratch folder, never in the user's).

Design.
- `database/odbc.rs`: the platform binding. A hand-written `extern "system"` block of the 16 functions that `database_connection.cpp` uses (`SQLAllocHandle`, `SQLSetEnvAttr`, `SQLDriverConnectW`, `SQLDisconnect`, `SQLFreeHandle`, `SQLExecDirectW`, `SQLPrepareW` and `SQLBindParameter` for `SelectOne`, `SQLFetch`, `SQLGetData`, `SQLNumResultCols`, `SQLDescribeColW`, `SQLColumnsW`, `SQLTablesW`, `SQLGetInfoW` for the quote character, `SQLGetDiagRecW`). No new crate: the lock file has no `odbc-sys`, and the block is small. Windows links `odbc32`; Linux and macOS would link `odbc` (unixODBC), which is untested here (no such machine), so those builds keep the SQLite3 path only until someone can run them.
- `DatabaseConnection` gets a back end enum with two arms: `Sqlite` (today) and `Odbc`. `Driver={SQLite3}` keeps the embedded engine, because it is the only way to run the QA data without the ODBC SQLite driver, and it needs no driver on the machine; every other driver name, and every DSN, goes to the manager. A machine that has the SQLite3 ODBC driver still takes the embedded path (same result; KiCad's own test is the oracle).
- Type mapping as KiCad: `SQLDescribeColW` gives the SQL type; `SQL_VARCHAR` family, `SQL_NUMERIC`/`DECIMAL`/`REAL`/`FLOAT`/`DOUBLE` formatted with `%G`, integers as decimal, `SQL_BIT` as `0`/`1`, everything else as text through `SQL_C_WCHAR`. This also replaces the approximated declared-type mapping of the SQLite path for real ODBC sources.
- Errors: `SQLGetDiagRecW` text goes to `last_error()`, as KiCad's `m_lastError`.
- No system change: the code never calls `SQLConfigDataSource`, `SQLWritePrivateProfileString` or the `odbcad32` tools. A test that needs a driver skips with a printed reason when the driver is absent (as KiCad's `Connect` test does for SQLite3).

Gate. Engine tests with the text driver on a scratch folder of three `.csv` files: connect and disconnect, `find_tables`, `find_columns`, `SelectOne` and `SelectAll` with the cache, a numeric column formatted as KiCad does, an unknown driver name (error text), a broken connection string. One plugin test: a `.kicad_dbl` whose `source` names the text driver loads the symbols of the rows. If the 64-bit text driver is not installed (only the 32-bit one is listed on some machines), the test prints the reason and does not fail; the report says so.

Order: after the Allegro net-class passes decision and the Altium project import, unless the orchestrator moves it up.

### ODBC slice done (2026-11-20)

`database/odbc.rs` binds the Windows ODBC manager with 16 hand-written declarations (no new crate); `DatabaseConnection` has two back ends (`Sqlite`, `Odbc`), and `with_dsn` and `new` take the user, the password and the timeout of `source` as KiCad's constructors do. `Driver={SQLite3}` stays on the embedded SQLite; every other driver name and every data source name goes to the manager. Tests (`database/tests_odbc.rs`, Windows only, skip with a printed reason when the driver is absent): rows read through the `Microsoft Access Text Driver (*.txt, *.csv)` of this machine on a scratch folder (the 32-bit `Microsoft Text Driver` cannot load into a 64-bit process), `SelectOne` and `SelectAll`, a number printed as `%G`, an empty number as an empty string, a missing table, a broken folder with the driver's message, and a `.kicad_dbl` whose connection string names the text driver (3 symbols). `cargo test --release -p kelvin-engine --lib -- database::`: 13 passed.

Two findings: (1) the text driver returns the table `Parts.csv` for the pattern `Parts#csv` too, and `SelectOne` needs the name that the catalogue returned, as in KiCad (`m_tables[key]`). (2) The Access text driver stops the process when two threads use it at once, so one lock covers every call of the manager (a deadlock in the first version came from the destructor taking that lock while `connect` held it; the failing path now frees its handles itself). Nothing changed any ODBC setting or data source; the scratch folders are under the system temp directory and are deleted.

Open: Linux and macOS (no binding; the call returns a message), drivers other than the text driver (no source to test), data source names (the `SQLConnectW` path is written and not run), a statement timeout (KiCad sets none either).

## Drawing sheet after a non-KiCad schematic import (2026-11-20, order of the round 25 verdict)

Finding: the scene `import-non-kicad-done` showed two title blocks on the root page: the default drawing sheet of Kelvin, and the title block that the Altium importer made from the template (`ParseTemplate` puts the template lines and texts on the sheet as graphic items; it makes no symbol).

KiCad does not show the overlap. `SCH_EDIT_FRAME::importFile` (`eeschema/files-io.cpp:1596` to `1600`) runs, after every non-KiCad schematic import, `DS_DATA_MODEL::GetTheInstance().SetEmptyLayout()` and sets `BASE_SCREEN::m_DrawingSheetFileName` to `"empty.kicad_wks"`. The empty layout is `emptyDrawingSheet` (`common/drawing_sheet/drawing_sheet_default_description.cpp`: one line of length 0). `SCH_EDIT_FRAME::SaveProject` and the Schematic Setup dialog later write `empty.kicad_wks` beside the project and `schematic.page_layout_descr_file` (`eeschema/eeschema_config.cpp:180` and following). So an imported page shows its own frame and title block only.

Port: `project.import_schematic` (`core/project_import_sch.rs`) writes `empty.kicad_wks` (the text of `EMPTY_DRAWING_SHEET`) beside the project and sets `schematic.page_layout_descr_file` to that name. Deviation: KiCad holds the layout in memory after the import and writes the file at the next save; Kelvin has no such in-memory state between the command and the reload, so it writes both at the import. The result for the user is the same. Gate: `cargo run -q -j 4 --release -p xtask -- import-project-sch`: two new checks (the file exists with the empty layout; the project names it).

Judged by eye: `D:/kelvin/snaps/interchange-vcs4/import-sheet.png` (Schematic view of the imported `1_cover.SchDoc`, root page of 8): one title block, the one of the Altium template; no Kelvin frame over it. Text such as `${AUTHOR}` in that block stays unexpanded: the name is no title-block variable of KiCad, so KiCad prints it as typed too. The scene `import-non-kicad-done` itself returns to the Board tab after the project reload on this build; the picture above comes from the imported project opened with the scene `sheet-plain`.

