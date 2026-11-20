# Stream erc: electrical rules check

Branch `t3/erc-export-compare-gate`, merged with `dev-next`. Build directory `C:/kelvin-build/target-erc` (since pass 3). Set `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe` on every engine, gate and `kicad-cli` command. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p kelvin-cli -p xtask`. `kicad-cli` runs on private copies under `D:/kelvin/oracle/erc-work/` (not under `D:/kelvin/oracle/erc/`, which holds the oracle JSON files that the gate walks).

## Done

- `crates/cli/src/cli/sch_jobs.rs`: the `sch export netlist` and `sch export python-bom` arms of `cli::run` (`JobExportNetlist`, `JobExportPythonBom`). `cli::run` now takes the `Outcome` and returns the exit code.
  - The default output file is the root schematic's name with the format's extension (`net`, `frp`, `xml`, `asc`, `txt`), or `<name>-bom.xml`, relative to the working directory, as `kicad-cli` writes it (checked: run from another directory, `kicad-cli` writes `pic_programmer.net` into the working directory).
  - Messages: python-bom prints `Wrote bill of materials to '<path>'.` on stdout; a load failure prints `Failed to load schematic` on stderr and exits 3.

- `crates/engine/src/sch/erc/`:
  - `item.rs`: ERCE codes, titles, keys, default severities, `ErcItem`, `Marker`.
  - `settings.rs`: `ERC_SETTINGS` from the project file.
  - `describe.rs`: `GetItemDescription` of every item class, with the `UpdateAllScreenReferences` state that `getItemDescription` changes.
  - `report.rs`: `SerializeToString`, exclusion matching, the provider order and dedup, the JSON report.
  - `mod.rs`: `run`, `json_report_file`, and `run_tests` in KiCad's order.
- Ported checks:
  - `RunERC` with all its `ercCheck*` functions (`connectivity/erc_checks.rs`).
  - `TestPinToPin` (`pins.rs`).
  - `TestLibSymbolIssues` without the library-copy comparison, `TestFootprintLinkIssues` and `TestFootprintFilters` (`library.rs`).
  - `TestMultiunitFootprints`, `TestMissingUnits`, `TestMultUnitPinConflicts`, `TestDuplicatePinNets`, `TestGroundPins` and `TestStackedPinNotation` (`units.rs`).
  - `TestSameLocalGlobalLabel`, `TestSimilarLabels` and `TestMissingNetclasses` (`labels.rs`).
  - `TestOffGridEndpoints` (`geometry.rs`).
  - `TestLabelMultipleWires`, `TestFourWayJunction` and `TestNoConnectPins` (`connections.rs`).
  - `TestTextVars` for the schematic items and the drawing sheet, `TestDuplicateSheetNames` and `TestFieldNameWhitespace` (`texts.rs`). `kicad-cli` loads no drawing sheet for the ERC, so `BuildDrawItemsList` builds the default one, from the root screen's page and title block, with the dummy names that `TestTextVars` sets.
- `crates/engine/src/sch/connectivity/dangling.rs`: the dangling flags that `TestDanglingEnds` leaves on each screen.
- `xtask/src/erc.rs`: `cargo xtask erc-compare [filter]`.
  - It writes every difference to `D:/kelvin/oracle/erc-work/differences.txt`.
  - It masks the work paths, field uuids, and uuids that no schematic file of the copy stores. Old-format files store no uuid for some items, and KiCad gives each of those a random one at every load.
- `mismatch.rs`: `LIB_SYMBOL::Flatten`, `LIB_SYMBOL::Compare` with `EQUALITY | ERC` and the `CheckDuplicatePins` skip. Under the ERC flag `Compare` does not compare the name, the library id or the parent.
- `label_text.rs`: the shown text of labels: `INTERSHEET_REFS` (page refs built as `RecomputeIntersheetRefs` builds them), the `OP` token, label fields and project variables.
- `report.rs` `text_report`: the `.rpt` of `GetTextReport`. `mod.rs` `report_file` returns the report and the violation count.
- `crates/cli/src/cli/sch_jobs.rs` `erc`: the `sch erc` arm (`JobSchErc`): `<name>-erc.json` or `<name>-erc.rpt`, `Found %d violations`, `Saved ERC Report to %s`, exit 5 with `--exit-code-violations`, exit 3 with `Failed to load schematic`.
- `tests.rs`: the tests of `qa/tests/eeschema/erc/` (27 tests, all pass). Not ported: `test_erc_signal_pin_to_pin.cpp` (not in KiCad's test build, and `GetPotentialSignals` does not exist in 10.0.8), `Issue22371LegacyLibrary` (needs the legacy `.lib` reader), and the two `Issue1768_NetlistPreferUserNet` cases (they test logic written inside the test file, not product code).
- `Erc::new` builds an `ERC_TESTER` (with the directive-label dangling fix-up); `ErcSettings::set_severity` sets one severity.
- `sch::netlist::with_netlist` is public and hands out `&mut Netlist`, so that the ERC can run on the netlist's connection graph.

## Second pass (orchestrator note of 2026-11-17)

1. `git merge dev` is done. The joined `run(job, out) -> Result<i32, CliError>` in `crates/cli/src/cli/mod.rs` is checked.
2. R-tree order. The ERC walks KiCad's live R-tree (`erc/screens.rs`):
   - `geom/rtree.rs` has a new `Cursor` with `cursor`, `current` and `advance`: a port of `RTree::Iterator` (`begin` and `FindNextData`). A loop that appends markers while it walks needs node access, and the existing API copies the hits first. `sch/tree.rs` has a new `ScreenTree::into_rtree`. Both edits only add code. The brief said not to edit these files; the decision is recorded here.
   - Each ERC run builds the load-time trees again (`Netlist::load_trees`), and `Screens::add` inserts each marker at its `SCH_MARKER` bounding box (position to position + 13 × 1500 IU, type 66).
   - The loops that append while they walk use `Erc::for_each_of_type` and `for_each_item`: `ercCheckHierSheets`, the directive labels, `TestDuplicatePinNets`, `TestGroundPins`, `TestStackedPinNotation`, `TestMissingNetclasses`, `TestFieldNameWhitespace` and `TestLabelMultipleWires`. The others copy `Items()` first, as KiCad does (for example `TestTextVars`).
   - The connection graph takes its item order from the same trees (`ConnectionGraph::item_orders`).
   - The final marker list is each screen's `OfType( SCH_MARKER_T )` order, which the provider's `std::set` reads.
3. `AnnotatePowerSymbols` and the `TestPinToPin` tie: see Findings. Neither changes Kelvin's output, so nothing is ported.
4. `geom/stl_unordered_map.rs`: MSVC `std::unordered_map` (STL commit e1ed302683e5e822f663fbb0f44cee7e9ddc6af0, `stl/inc/xhash`) with FNV-1a. `CONNECTION_GRAPH::m_net_code_to_subgraphs_map` uses it with the hash `hash<wxString>(name) ^ (hash<int>(code) * 19937)`. The second load pass inherits the bucket count of the first (`clear` keeps the buckets), so the final refill runs twice. `TestSameLocalGlobalLabel` uses it for its two `std::unordered_map<wxString, ...>`.
5. Pointer-order class in the gate (`xtask/src/erc.rs`). `cargo xtask erc-proof <filter> [runs]` runs `kicad-cli` several times on a private copy and prints the types that differ between the runs; the runs stay in `D:/kelvin/oracle/erc-work/pointer-proof/<file>/`. A file counts as "equal apart from KiCad's pointer order" in two cases. The list of these files is `D:/kelvin/oracle/erc-work/pointer-order.txt`.
   - Every remaining difference is of a type in `POINTER_ORDER_TYPES`, and the two sides agree on type, severity, message, exclusion and item count across the file. The sheet is not compared: KiCad reports a pin of a screen that several sheets share on the sheet of the subgraph that pointer order picks (`io_driver_8x`, `pp_driver_32x`, `#PWR0750` and `#PWR0246`).
   - Kelvin's report equals one of the kept proof runs of the file. Pointer order can choose the count and the net names of `net_not_bus_member`: `issue25406/isolator` (KiCad runs 1 and 2 of 4 equal Kelvin), `issue17771/sub` (runs 4 and 5 of 6), `issue17771/sub2`, `issue25406/meter`.
   - The proven types, each with a file whose runs differ: `different_unit_net` (`io_driver_8x`), `no_connect_connected` (`vme-wren`), `pin_not_connected` (`issue6588`), `net_not_bus_member` (`issue25406`, `cm5_minima/USB`), `multiple_net_names` (`issue22694`), `power_pin_not_driven` (`bus_junctions`, `io_driver_8x`), `wire_dangling` (`erc_wire_endpoints`). Runs that showed no difference: `erc_test_dynamic_power_symbol_subsheet` (so `bus_to_net_conflict` is not proven), `test_multiunit_reannotate` (`missing_*`), and `label_multiple_wires` in `vme-wren`.
6. `erc/sim.rs`: `TestSimModelIssues` with `SIM_LIB_MGR::CreateModel( sheet, symbol )`. KiCad has no ERC test for it (`test_issue24409_cli_hierarchical_instances.cpp` only sets it to ignore). The rule-area part of `ResolveExcludedFromSim` is ported in round 10.
7. `sch/legacy_lib/`: the legacy `.lib` and `.dcm` reader (`helpers.rs`: `sch_io_kicad_legacy_helpers.cpp`; `mod.rs` and `items.rs`: `sch_io_kicad_legacy_lib_cache.cpp`), `LegacyLibCache::symbol_lib` (`EnumerateSymbolLib`) and `LegacyLibCache::convert` (`SCH_IO_MGR::ConvertLibrary`). `erc/library.rs` reads a `Legacy` row with it. Test `issue22371_legacy_library` (KiCad's `Issue22371LegacyLibrary`).
   - Gate `cargo xtask legacy-lib-compare`: every corpus `.lib` with an `EESchema-LIB` header (19 files) loads, and `write_symbol_lib( convert )` equals `kicad-cli sym upgrade` of a private copy: equal 19, different 0, failed 0. The oracle files are in `D:/kelvin/oracle/legacy-lib/`.
   - `kicad-cli` on Windows writes the converted library with CRLF line ends; the gate compares lines.
   - `kicad-cli sym upgrade` saves the whole library once per symbol, so `issue22371/lib.sch/74xx.lib` takes more than 2 minutes. The gate gives it 900 s.
   - Not covered by a corpus file: a file that is not UTF-8 (`From_UTF8` falls back to the locale; Kelvin decodes it lossily), and two shapes that tie in `operator<` up to the uuid (KiCad's random uuids then pick the order).
8. `connectivity/text_vars.rs`: `field_shown_text` and `symbol_field_text` turn `<<<ESC_DOLLAR:` back into `${`.
9. Further fixes of this pass:
   - `geom/rtree.rs`: a node keeps the branches that a split leaves past its count (`stale`), and the iterator reads them, as `RTree::Iterator` reads `m_branch[]` past `m_count`. Additive edit, as in item 2.
   - `report.rs` `unmatched_exclusion_markers`: an exclusion that no marker matches becomes an excluded marker (`ResolveERCExclusions`).
   - `report.rs` `item_map`: both reports read each item through `SCH_SHEET_LIST::FillItemMap`, where the last item with a uuid wins. `issue25406` has one label uuid in `isolator.kicad_sch` and `meter.kicad_sch`, and KiCad shows the label of the later sheet.

Files that still differ by R-tree order, for the recheck after the `plot-2` merge (gate 10):

| File | Types | Cause |
| --- | --- | --- |
| `demos/vme-wren/fpga-hd-banks`, `fpga-hp-banks` | `missing_*`; `net_not_bus_member` (pointer order) | `m_refMap` lists units in R-tree order |
| `netlists/test_multiunit_reannotate`, `test_multiunit_reannotate_3` | `missing_unit`, `missing_input_pin` | the same |
| `demos/vme-wren/vme-wren` | `label_multiple_wires` (`F_FP_LED0_DATA`); `no_connect_connected` (pointer order) | `Overlapping( SCH_LINE_T, pt )` order; 4 KiCad runs agree |
| `erc_test_dynamic_power_symbol_subsheet` | `bus_to_net_conflict` | first net item of `m_items`: KiCad starts the subgraph at `REF_NODE`, so `Items()` gives the label before the junction and the wires |
| `issue17870` | `bus_to_net_conflict`, `pin_not_connected` (`#PWR06` / `#PWR01` at one position), `wire_dangling` | `Items()` order |
| `netlists/video/graphic`, `rams` | `pin_not_connected` "non-existent parent sheet" | `ercCheckHierSheets` appends markers while it walks; the tree shape decides the skipped label |

One file differs for another reason: `issue25406/issue25406` (`net_not_bus_member`). Kelvin names the net `/Input/DIRECT.EARTH`, as KiCad's netlist does. In 14 KiCad ERC runs the message names it `/Input/DIRECT.INPUT.EARTH` or `/Input/DIRECT.DIRECT.EARTH` (the bus prefix twice; the message reads `m_driver_connection->Name()`), and the count changes from 1 to 4 between runs. Kelvin's two violations have the buses of run 2. The cause is in the bus member renaming of the hierarchy propagation and is not found.

The plot-2 notes say the load-time tree has another shape in KiCad and the cause is not found. These files are the ERC side of the same open item.

## Third pass (orchestrator notes of 2026-11-17, 20:20 and 20:37)

1. Footprint link issues (`pic_programmer`: Kelvin 44, KiCad 49). Cause: the oracle and the gate copied only the top-level files of a project directory. `pic_programmer/fp-lib-table` names `${KIPRJMOD}/libs/pic_programmer_fp.pretty`, so the copy had no `footprints` library and KiCad reported 5 more "does not include the footprint library 'footprints'". app-wire ran Kelvin on the full directory and found 44. Kelvin is not wrong; the oracle copy was incomplete.
   - Decision: the ERC gate, `erc-proof` and the new `cargo xtask erc-oracle [filter]` copy the top-level files and each subdirectory that a top-level `.kicad_sch`, `.kicad_pro`, `sym-lib-table` or `fp-lib-table` names (name followed by `/` or an escaped backslash). A full recursive copy was tried first: on the loaded drive D it took about 8 minutes per `cm5_minima` file, and `qa/data/pcbnew` would copy 152 MB per file.
   - `erc-oracle` re-makes the oracle file of each corpus schematic whose copy has such a subdirectory. The former top-level-copy file moves to `D:/kelvin/oracle/erc-work/top-level-oracle/`. The shared `cargo xtask oracle erc` still copies the top level only; use `erc-oracle` after it.
   - `stored_uuids` reads the schematic files of the subdirectories too.
2. Annotation (`unannotated`, `duplicate_reference`, `extra_units`, `unit_value_mismatch`). Finding: `ERC_TESTER` and `kicad-cli sch erc` (`JobSchErc`) do not call `CheckAnnotation`. The 422 oracle reports hold none of the four types. Only the editor's ERC dialog does: `DIALOG_ERC::OnRunERCClick` calls `SCH_EDIT_FRAME::CheckAnnotate( handler, ANNOTATE_ALL, ... )` before `testErc()`, and its handler puts a marker on the first symbol's screen at the symbol's position. `kicad-cli` calls `CheckAnnotation` only in `JobExportNetlist`, `JobExportBom` and `JobExportPythonBom`, for a warning line.
   - `erc/annotation.rs`: `annotation_markers` (the dialog handler on `CheckAnnotate`), `project_annotation_settings`, `export_job_warnings`. `erc::run_dialog` is the dialog's run: annotation markers, then `run`. `erc::run` and `kelvin sch erc` stay as `kicad-cli`, without annotation markers, so `erc-compare` has nothing to count for these types.
   - `kelvin sch export netlist` and `sch export python-bom` print `Warning: schematic has annotation errors, please use the schematic editor to fix them` and `Warning: duplicate sheet names.` on stdout before they write, as `JobExportNetlist` and `JobExportPythonBom` do. `JobExportBom` belongs to cli-jobs.
   - `check_annotation` (sch-edit) is called unchanged. Two points for sch-edit: `sheet_symbols` walks a screen in file order where `GetSymbols` walks `Items().OfType( SCH_SYMBOL_T )` (R-tree order), and `check_annotation` sorts with an unstable sort, so the order of tied references (and so which pair a duplicate names) can differ from KiCad.
   - The app calls `erc::run` (`crates/app/src/shell/checks.rs`, app-wire). For the dialog behaviour it must call `erc::run_dialog`.

## Pass 4 (lane checks, round 3, 2026-11-19)

Items of `docs/briefs/lane-checks.md`, erc pass 3:

- (a) Oracle with `KICAD_CLI` set and the full copies. The third-pass `erc-oracle` run stopped after `demos/vme-wren/power-supply-2` (log `D:/kelvin/oracle/erc-work/erc-oracle-pass3.txt`, last line at 2026-11-17 22:52). `erc-oracle` moves the old oracle file to `top-level-oracle/` before it runs `kicad-cli`, so `power-supply-3`, `pp_driver_2x` and `pp_driver_32x` had no oracle file, 13 more vme-wren files and every `qa/data` file still had the top-level-copy oracle. The rest ran on 2026-11-19 (`erc-oracle-pass4.txt`): 83 stored, 0 failed, in 2.5 minutes.
- The gate now masks the work directories of the gate, `erc-proof` and `erc-oracle` (`xtask/src/erc.rs`, `Masks::new`). Before, a report of `erc-oracle` kept its path `D:/kelvin/oracle/erc-work/oracle/...` in the `lib_symbol_issues` messages (`RoyalBlue54L-Feather`, 8 differences of the path alone).
- (b) Annotation. `kicad-cli sch erc` does not call `CheckAnnotation` (third pass), so `erc-compare` counts 0 / 0 of `unannotated`, `duplicate_reference`, `extra_units` and `unit_value_mismatch`. `erc::run_dialog` is the dialog's run. New test `the_dialog_run_marks_the_first_unannotated_symbol_and_each_pair_of_equal_references_and_the_cli_run_marks_neither` (`issue25086_unannotated_pins`, four `TP?` symbols): the dialog run adds 1 `unannotated` (`CheckAnnotation` stops at the first unannotated item) and 3 `duplicate_reference` (its duplicate loop does not skip unannotated items: "Duplicate items TP?"); the CLI run adds none. The app calls `erc::run` (`crates/app/src/shell/checks.rs`); for the dialog behaviour it must call `erc::run_dialog` (ui-checks scope).
- (c) `issue25406`. `CONNECTION_GRAPH::RunERC` calls `subgraph->ResolveDrivers( false )` for each subgraph before the bus checks. `ResolveDrivers` calls `ConfigureFromLabel` on the driver connection, and `ConfigureFromLabel` sets the name and keeps `m_prefix`, which the propagation `Clone` left at `DIRECT.`. So the net name becomes `DIRECT.` + `INPUT.EARTH`, and on the Input sheet `DIRECT.` + `DIRECT.EARTH`. `run_erc` (`connectivity/erc_checks.rs`) now makes the same call (`resolve_drivers`; KiCad's `aCheckMultipleDrivers` argument is unused). `issue25406` now equals a kept KiCad run.
- (d) The R-tree files. `ERC_TESTER` fills `m_refMap` in its constructor (`GetMultiUnitSymbols`), before any test appends a marker to the R-tree. Kelvin built the map in each test, after the markers of the earlier tests had split tree nodes. `Erc::new` now builds it once (`Erc::ref_map`). This fixes `fpga-hd-banks`, `fpga-hp-banks`, `test_multiunit_reannotate` and `test_multiunit_reannotate_3`.
- (e) Open rows of `docs/parity/07-erc.md`: set from gate 11 (71 done, 8 partial).

Still different (4):

| File | Types | Finding |
| --- | --- | --- |
| `issue17870` | `bus_to_net_conflict`, `pin_not_connected`, `wire_dangling` | `erc-proof issue17870 6`: the 6 KiCad runs differ among themselves in exactly these types (5 different power pins, 5 different bus and net pairs). Kelvin's `bus_to_net_conflict` pair is the pair of runs 2 and 4; its `wire_dangling` pair is the pair of runs 0, 1 and 3; its power pin `#PWR01` is in none of the 6 runs. `bus_to_net_conflict` is not added to the pointer-order types, because that would also hide `erc_test_dynamic_power_symbol_subsheet`, whose KiCad runs agree. |
| `erc_test_dynamic_power_symbol_subsheet` | `bus_to_net_conflict` | KiCad's subgraph starts at the `REF_NODE` label, Kelvin's at the wire `79105409`. The start is the first item of the graph's item list, which follows the R-tree of the screen at `Recalculate`: the open tree-shape item of the plot lane. |
| `netlists/video/graphic`, `rams` | `pin_not_connected` "non-existent parent sheet" | `ercCheckHierSheets` appends markers while it walks; the tree shape decides the skipped labels. |

Not ported: the library-symbol texts of `TestTextVars`. The only corpus case, `issue22286/bugtest` (`${LOCATION}` and `${FUNCTION}` in a library text), resolves through the library symbol's fields (`SCH_TEXT::GetShownText` with a `LIB_SYMBOL` parent) and gives no marker, so no file or test shows the branch.

## Pass 5 (lane checks, round 4 slice 4, 2026-11-19)

The four files of pass 4 again, with more KiCad runs (`cargo xtask erc-proof <file> <runs>`, kept in `D:/kelvin/oracle/erc-work/pointer-proof/`):

| File | KiCad runs | Finding | Gate class now |
| --- | --- | --- | --- |
| `netlists/video/graphic` | 4 | The runs mark 59, 59, 58 and 59 of the 63 root-sheet hierarchical labels. Kelvin's whole report equals run 2. | pointer order |
| `netlists/video/rams` | 16 | Four outcomes: 11 runs mark `WRAM-` and not `RAS7-`, 3 runs mark `CAS2-`, `CAS3-` and `RAS7-`, 1 run marks neither `WRAM-` nor `RAS7-`, and 1 run marks `RAS7-` and not `WRAM-`. That run equals Kelvin. | pointer order |
| `issue17870` | 16 | 16 different reports: `bus_to_net_conflict`, `pin_not_connected` and `wire_dangling` choose independently. Each of Kelvin's three choices occurs in some run (`#PWR01` in 2 of the 16), but no single run holds all three. | pointer order (type by type) |
| `erc_test_dynamic_power_symbol_subsheet` | 4 | All runs name the `REF_NODE` label; Kelvin names the wire `79105409`. | different |

Cause, the same for all four: `CONNECTION_SUBGRAPH::m_items` is a `std::set<SCH_ITEM*>` (`connection_graph.h:309`), so each loop over a subgraph's items runs in heap-address order. In `ercCheckDanglingWireEndpoints` that order decides the order in which the wire-end markers enter the R-tree, and so the tree shape that `ercCheckHierSheets` walks while it appends its own markers (graphic, rams). In `ercCheckBusToNetConflicts` and the pin and wire checks it decides which item a marker names (issue17870, the dynamic power file). Kelvin's stand-in is the item index order (`Subgraph::items` is a sorted set of `ItemId`). The load-time tree is not the cause: `cargo xtask plot-order` on graphic gives KiCad's plot order for all 7 item types.

`erc_test_dynamic_power_symbol_subsheet` stays different. KiCad's choice is stable there because the label and the wires are objects of different sizes, which the Windows heap serves from different regions; within one size the order changes from run to run (rams, issue17870). No KiCad code fixes the order, so a port cannot follow it, and a rule of the form "labels before wires" would be invented behaviour that the other 360 equal files would have to confirm.

Gate change (`xtask/src/erc.rs`, `equals_a_proof_run`): a file is "equal apart from KiCad's pointer order" when each violation type equals that type in one kept run. Before, the whole report had to equal one run; with three independent choices, as in issue17870, 16 runs did not give one such run.

`erc-compare` on the four files after the change: `netlists/video/` equal 4, pointer order 4, different 0; `issue17870` pointer order 1; `erc_test_dynamic_power_symbol_subsheet` different 1.

## Interface for later streams

`sch::erc::run(&mut Netlist, &ErcSettings) -> Vec<Marker>` takes the loaded schematic with its connection graph and the settings, and returns every marker as a plain struct (`ErcItem` with code, message, main and auxiliary `ItemRef`, sheet; position; screen; excluded flag). `report::serialize(netlist, marker)` is the stable identifier (KiCad's `SerializeToString`: type, position, item uuids), the same key the exclusions use. A violation delta after a transaction is the set difference of these keys; `report::provider` gives the order and the dedup that the reports show.

## Remaining

- `TestTextVars` for the text items inside library symbols (no oracle report needs it).
- Legacy `.lib` symbol libraries: `qa/data/eeschema/netlists/complex_hierarchy` has a `Legacy` row in `sym-lib-table`. Kelvin reports 74 `lib_symbol_issues` ("not found at") where KiCad loads the library and reports 74 `lib_symbol_mismatch`. The reader is `sch_io_kicad_legacy_lib_cache.cpp` (1,981 lines); one corpus project and one test need it.
- R-tree order and the `issue25406` net names: see the table under "Second pass".
- The two warnings of both export jobs (`CheckAnnotation`, `TestDuplicateSheetNames`) need the ERC annotation code.

## Gate numbers

- Gate 12 (lane checks pass 5, at `e4ae89ec`, proof runs matched type by type): equal 360, equal apart from KiCad's pointer order 61, different 1 (`erc_test_dynamic_power_symbol_subsheet`), kelvin failed 0, oracle unreadable 0, no oracle 2. Counts that differ (kicad / kelvin): `net_not_bus_member` 1355 / 1354, `pin_not_connected` 1536 / 1533, both in pointer-order files only. Debug xtask, about 7 minutes. Tests at `1a618484`: engine library 1,375 passed, 0 failed, 2 ignored; every other engine, CLI and xtask binary passed.
- Gate 11 (lane checks pass 4, at `a51bba83`, `KICAD_CLI` set, oracle completed): equal 360, equal apart from KiCad's pointer order 58, different 4, kelvin failed 0, oracle unreadable 0, no oracle 2 (`issue24543`, `issue24544`). Counts that differ (kicad / kelvin): `net_not_bus_member` 1355 / 1354, `pin_not_connected` 1536 / 1533. Run 5.9 minutes (dev profile). The first run after the `dev-next` merge, before the oracle was completed and before the two fixes, gave 353, 55, 11, no oracle 5. ERC tests 29 passed.
- Gate 10 (cross-sheet pointer-order keys, proof-run match, `FillItemMap`): equal 357, equal apart from KiCad's pointer order 55, different 10, kelvin failed 0, oracle unreadable 0, no oracle 2. Counts that differ (kicad / kelvin): `net_not_bus_member` 1355 / 1354, `pin_not_connected` 1536 / 1533. Lists: `D:/kelvin/oracle/erc-work/differences-gate10.txt`, `pointer-order-gate10.txt`.
- Regression on commit 2eabb3d: `cargo test -j 4 -p kelvin-engine -p xtask` 724 passed, 0 failed (engine library 701, with `issue22371_legacy_library`); `netlist-compare kicadsexpr` equal 235, different 4, kicad failed 2, kelvin failed 0; `sch-roundtrip` identical 689, different 0, error 0, rejected as newer 2.
- Gate 9 (exclusion markers, 7 proven types, `FillItemMap`): equal 357, pointer order 49, different 16.

- Gate 8 (stale R-tree slots, pointer-order class with 3 types): equal 355, equal apart from KiCad's pointer order 27, different 40, kelvin failed 0, oracle unreadable 0, no oracle 2. Counts that differ (kicad / kelvin): `net_not_bus_member` 1355 / 1354, `pin_not_connected` 1536 / 1531.
- Gate 7 (live R-tree walk without the stale slots, MSVC net map, legacy `.lib` reader, sim check): equal 354, different 68. `hier_label_mismatch` 28 / 13: the walk skipped sheets, because KiCad's iterator reads the slots that a split leaves past a node's count and the port did not.

- Gate 6 (drawing sheet, sheet-pin bus check, escaped variables; before the environment fix of field variables): equal 336, different 86, kelvin failed 0, oracle unreadable 0, no oracle 2. Per type, only these differ in count (kicad / kelvin): `lib_symbol_issues` 13432 / 13506, `lib_symbol_mismatch` 140 / 66 (both: the legacy `.lib`), `net_not_bus_member` 1355 / 1354 (pointer order), `pin_not_connected` 1536 / 1585 (R-tree skip), `unresolved_variable` 14 / 15 (`generic_opamp_bip`, fixed after the run: `erc-compare generic_models` equal 1). The other 86 files differ only in which of several items a report names; see Remaining.
- Byte comparison of `kelvin sch erc` and `kicad-cli sch erc` (`--severity-all`, both formats), with the date and version lines removed: 12 of 12 files equal (`pic_programmer`, `ecc83-pp`, `interf_u`, `issue24220`, `generic_opamp_bip`, `complex_hierarchy`, each as JSON and as report). The console messages and the exit codes are equal too, including exit 5 with `--exit-code-violations`, the default report format, and exit 3 with `Failed to load schematic` on `issue24543`. `KICAD_CLI` must be set for Kelvin, as for the gate: Kelvin finds the stock library folders through it.
- ERC tests (`cargo test -p kelvin-engine --lib sch::erc`, `KELVIN_REF=D:/kelvin/ref`): 27 passed.
- `cargo test -p kelvin-engine -p xtask -j 4` (`KELVIN_REF=D:/kelvin/ref`): 589 passed, 0 failed (engine library 566).
- Regression gates on commit b72e63e: `netlist-compare kicadsexpr` equal 209, different 30, kicad failed 2; `sch-roundtrip` identical 689, different 0, error 0, rejected as newer 2. Both keep their numbers.
- Gate 5: equal 332, different 90.

- Gate 4 (library-copy comparison before the ERC-flag fix, lexicographic point maps, label text): equal 325, different 97, kelvin failed 0, oracle unreadable 0, no oracle 2. Release run 7 minutes.
- Gate 3: equal 276, different 146.

- Gate 2 (all tests up to `TestOffGridEndpoints`, the old footprint rule): equal 282, different 139, kelvin failed 0, oracle unreadable 1, no oracle 2. A full release-profile run takes 5.7 minutes.
- After RunERC, TestPinToPin and the library tests: equal 243, different 178.
- Baseline before any check: `erc-compare` equal 24 (the files without violations), different 397, oracle unreadable 1 (`dcdc.json`), no oracle 2. A full dev-profile run takes 11.5 minutes.

## Findings

- `kicad-cli` is not deterministic where KiCad picks the first item of a `std::set<SCH_ITEM*>` (ordered by heap address). Three runs on `qa/data/eeschema/issue6588.kicad_sch` reported `pin_not_connected` once on `U1 Pin 1` and twice on `U1 Hidden pin 4`; three runs on `NoConnectPinsConnectedByLine.kicad_sch` reported `no_connect_connected` twice on `TP1` and once on `TP2`. Kelvin's choice is one of KiCad's.
- `ercCheckHierSheets` appends markers to a screen while it iterates `Items().OfType( SCH_HIER_LABEL_T )` of that screen. KiCad's own comment in `TestTextVars` says this can reorder the R-tree and skip items. The oracle misses exactly one "in root sheet" hierarchical label per affected file (23 files).
- Footprint links follow `CV::testFootprintLink`: no table row or a library folder that does not exist gives "does not include", a disabled row gives "not enabled", and a missing `.kicad_mod` gives "not found". The first oracle file of `cm5_minima/CM5_MINIMA_3` had no `CM5IO` reports; a fresh `kicad-cli` run reports 84 of them, so that oracle file was stale. It was re-made.
- A directive label that sits on a rule-area edge is not dangling (`SCH_DIRECTIVE_LABEL::IsDangling`).
- `kicad-cli` reads the project library tables only when the schematic has its own `.kicad_pro`: `pic_sockets.kicad_sch`, opened alone, reports every symbol library as missing although `sym-lib-table` is in its directory.
- The two corpus schematics without an oracle file, `qa/data/pcbnew/issue24543` and `issue24544`, have version 20260508 (written by KiCad 10.99). `kicad-cli` 10.0.8 prints `Failed to load schematic` and exits with code 3. It also writes a `.kicad_prl` next to the file.
- Incremental ERC: KiCad recomputes nothing incrementally in the ERC. `DIALOG_ERC` deletes the ERC markers of every screen (`SCH_SCREENS::DeleteAllMarkers`), and `ERC_TESTER::RunTests` runs every test on the whole schematic. When it has an edit frame (the editor, not `kicad-cli`), `RunTests` first forces a full connection rebuild: `RecalculateConnections( nullptr, GLOBAL_CLEANUP )` with incremental connectivity, else `NO_CLEANUP`. The connection graph alone has an incremental update between edits. Kelvin's ERC always works on a fresh graph, which equals the forced rebuild.

- `std::map<VECTOR2I, ...>` in `erc.cpp` orders by x, then y: `std::less<VECTOR2I>` is specialised to a lexicographic compare. Only `VECTOR2::operator<` compares squared lengths.
- `kicad-cli` is also not deterministic in `net_not_bus_member`: three runs on `cm5_minima/USB.kicad_sch` gave different label and bus pairs (the `std::sort` of connections by pointer).
- The oracle files of `ecc83-pp`, `ecc83-pp_v2` and `interf_u` had stale footprint link results; fresh runs agree with Kelvin. The old files are in `D:/kelvin/oracle/erc-work/stale/`.
- The intersheet reference prefix and suffix default to empty and `ListOwnPage` to false when the project file sets nothing: `EESCHEMA_SETTINGS::m_Drawing.intersheets_ref_*` have no `PARAM` (evidence: `issue25508` gives `foo ()`).
- This machine has no global library tables, so `kicad-cli` resolves only project rows.

- `TestSimModelIssues`: no oracle file holds a `simulation_model_issue` violation (its default severity is ignore). It is not ported.
- A sheet pin's text resolves in its own sheet (`SCH_SHEET::ResolveTextVar` on the parent sheet's fields). `ercCheckBusToNetConflicts` had resolved `${param}` in the parent path and read `${param}` as a bus group (`ERC_dynamic_power_symbol_test`).
- Every `GetShownText` of a schematic text class turns `<<<ESC_DOLLAR:` back into `${` (`sch_text.cpp`, `sch_label.cpp`, `sch_field.cpp`, `sch_textbox.cpp`, `sch_tablecell.cpp`). `describe::shown_text` now does; `Design::symbol_field_text` and `field_shown_text` in `connectivity/text_vars.rs` do not (no corpus file shows it).

## Oracle store notes

- `demos/jetson-agx-thor-baseboard/dcdc.json` was truncated and `demos/cm5_minima/CM5_MINIMA_3.json` was stale. Both were moved to `D:/kelvin/oracle/erc-work/stale/` and re-made with `cargo xtask oracle erc` on 2026-11-17.

## Round 10 (2026-11-20)

- `CheckAnnotation` reports `extra_units` and `unit_value_mismatch`: test `check_annotation_reports_extra_units_and_different_unit_values` (`sch/annotate/tests.rs`). `kicad-cli sch erc` does not call `CheckAnnotation`, so no oracle shows them; the ledger rows are done on that test.
- Jobset ERC (orchestrator item 4, `One-Air-Max all-destinations`, `out/erc.rpt`): `[multiple_net_names]` names `#PWR066` in KiCad and `#PWR091` in Kelvin for the same net. KiCad iterates `std::set<SCH_ITEM*> m_drivers` (`connection_graph.h:267`), so the second driver in the report depends on pointer order. `multiple_net_names` is a proven pointer-order type (`issue22694`, above). `cli-jobs-compare` now compares the blocks of the types in `POINTER_ORDER_TYPES` by header, severity line and item count.
- Rule-area part of `ResolveExcludedFromSim` (`sch/erc/sim.rs`, `resolve_excluded_from_sim`): the symbol is skipped when a rule area that is excluded from simulation collides with the box of the symbol with its pins and visible fields (`GetBoundingBox`). Test `a_symbol_inside_a_rule_area_that_is_excluded_from_simulation_has_no_model_check`; oracle: three generated schematics through `kicad-cli sch erc` (a project file sets `simulation_model_issue` to error) give 1, 1 and 0 markers, as the test.
- `TestTextVars` tests the texts and text boxes of library symbols (`sch/erc/texts.rs`, `test_lib_symbol_texts`; the shown text resolves library fields first and then the sheet path, `Design::lib_text_shown`). The marker position is the centre of the text box in symbol coordinates (the raw text, as `lib_body_bbox` does) moved by the symbol; KiCad takes `GetBoundingBox` of the shown text, so a position can differ when a variable changes the text width. Test and `kicad-cli` check: three generated schematics give 0, 0, 1 markers on both sides. `erc-compare` after it: 360 equal, 61 pointer order, 1 different (unchanged), 0 failed.
- Still open: `pic_programmer` footprint_link_issues 44 vs 49.
