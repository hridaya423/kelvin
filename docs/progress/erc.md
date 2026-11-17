# Stream erc: electrical rules check

Branch `t3/erc-export-compare-gate`. Build directory `D:/kelvin/target-erc`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p kelvin-cli -p xtask`. `kicad-cli` runs on private copies under `D:/kelvin/oracle/erc-work/` (not under `D:/kelvin/oracle/erc/`, which holds the oracle JSON files that the gate walks).

## Done

- `crates/cli/src/cli/sch_jobs.rs`: the `sch export netlist` and `sch export python-bom` arms of `cli::run` (`JobExportNetlist`, `JobExportPythonBom`). `cli::run` now takes the `Outcome` and returns the exit code.
  - The default output file is the root schematic's name with the format's extension (`net`, `frp`, `xml`, `asc`, `txt`), or `<name>-bom.xml`, relative to the working directory, as `kicad-cli` writes it (checked: run from another directory, `kicad-cli` writes `pic_programmer.net` into the working directory).
  - Messages: python-bom prints `Wrote bill of materials to '<path>'.` on stdout; a load failure prints `Failed to load schematic` on stderr and exits 3.

- `crates/engine/src/sch/erc/`: `item.rs` (ERCE codes, titles, keys, default severities, `ErcItem`, `Marker`), `settings.rs` (`ERC_SETTINGS` from the project file), `describe.rs` (`GetItemDescription` of every item class with the `UpdateAllScreenReferences` state that `getItemDescription` changes), `report.rs` (`SerializeToString`, exclusion matching, the provider order and dedup, the JSON report), `mod.rs` (`run`, `json_report_file`). Ported checks: `RunERC` with all its `ercCheck*` functions (`connectivity/erc_checks.rs`), `TestPinToPin` (`pins.rs`), `TestLibSymbolIssues` without the library-copy comparison and `TestFootprintLinkIssues` (`library.rs`), the unit and pin tests (`units.rs`), `TestSameLocalGlobalLabel` and `TestSimilarLabels` (`labels.rs`), `TestOffGridEndpoints` (`geometry.rs`).
- `crates/engine/src/sch/connectivity/dangling.rs`: the dangling flags that `TestDanglingEnds` leaves on each screen.
- `xtask/src/erc.rs`: `cargo xtask erc-compare [filter]`.
- `sch::netlist::with_netlist` is public and hands out `&mut Netlist`, so that the ERC can run on the netlist's connection graph.

## Remaining

- The two warnings of both export jobs (`CheckAnnotation`, `TestDuplicateSheetNames`) need the ERC annotation code.
- Everything of the ERC brief.

## Gate numbers

- After RunERC, TestPinToPin and the library tests: equal 243, different 178.
- Baseline before any check: `erc-compare` equal 24 (the files without violations), different 397, oracle unreadable 1 (`dcdc.json`), no oracle 2. A full dev-profile run takes 11.5 minutes.

## Findings

- `kicad-cli` is not deterministic where KiCad picks the first item of a `std::set<SCH_ITEM*>` (ordered by heap address). Three runs on `qa/data/eeschema/issue6588.kicad_sch` reported `pin_not_connected` once on `U1 Pin 1` and twice on `U1 Hidden pin 4`; three runs on `NoConnectPinsConnectedByLine.kicad_sch` reported `no_connect_connected` twice on `TP1` and once on `TP2`. Kelvin's choice is one of KiCad's.
- `ercCheckHierSheets` appends markers to a screen while it iterates `Items().OfType( SCH_HIER_LABEL_T )` of that screen. KiCad's own comment in `TestTextVars` says this can reorder the R-tree and skip items. The oracle misses exactly one "in root sheet" hierarchical label per affected file (23 files).
- A footprint-table row whose `.pretty` folder does not exist gets no `footprint_link_issues` report (`cm5_minima`: `CM5IO` row, folder not copied).
- A directive label that sits on a rule-area edge is not dangling (`SCH_DIRECTIVE_LABEL::IsDangling`).

- `kicad-cli` reads the project library tables only when the schematic has its own `.kicad_pro`: `pic_sockets.kicad_sch`, opened alone, reports every symbol library as missing although `sym-lib-table` is in its directory.

## Oracle store notes

- `D:/kelvin/oracle/erc/demos/jetson-agx-thor-baseboard/dcdc.json` is truncated (it ends inside a uuid string); it has to be re-made.
