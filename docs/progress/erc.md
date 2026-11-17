# Stream erc: electrical rules check

Branch `t3/erc-export-compare-gate`. Build directory `D:/kelvin/target-erc`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p kelvin-cli -p xtask`. `kicad-cli` runs on private copies under `D:/kelvin/oracle/erc-work/` (not under `D:/kelvin/oracle/erc/`, which holds the oracle JSON files that the gate walks).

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
  - `TestTextVars` for the schematic items, `TestDuplicateSheetNames` and `TestFieldNameWhitespace` (`texts.rs`).
- `crates/engine/src/sch/connectivity/dangling.rs`: the dangling flags that `TestDanglingEnds` leaves on each screen.
- `xtask/src/erc.rs`: `cargo xtask erc-compare [filter]`.
  - It writes every difference to `D:/kelvin/oracle/erc-work/differences.txt`.
  - It masks the work paths, field uuids, and uuids that no schematic file of the copy stores. Old-format files store no uuid for some items, and KiCad gives each of those a random one at every load.
- `mismatch.rs`: `LIB_SYMBOL::Flatten`, `LIB_SYMBOL::Compare` with `EQUALITY | ERC` and the `CheckDuplicatePins` skip. Under the ERC flag `Compare` does not compare the name, the library id or the parent.
- `label_text.rs`: the shown text of labels: `INTERSHEET_REFS` (page refs built as `RecomputeIntersheetRefs` builds them), the `OP` token, label fields and project variables.
- `report.rs` `text_report`: the `.rpt` of `GetTextReport`. `mod.rs` `report_file` returns the report and the violation count.
- `crates/cli/src/cli/sch_jobs.rs` `erc`: the `sch erc` arm (`JobSchErc`): `<name>-erc.json` or `<name>-erc.rpt`, `Found %d violations`, `Saved ERC Report to %s`, exit 5 with `--exit-code-violations`, exit 3 with `Failed to load schematic`.
- `sch::netlist::with_netlist` is public and hands out `&mut Netlist`, so that the ERC can run on the netlist's connection graph.

## Remaining

- `TestTextVars` for the drawing sheet (12 oracle reports) and for the text items inside library symbols.
- The tests of `qa/tests/eeschema/erc/`.
- Legacy `.lib` symbol libraries (`complex_hierarchy` reports every symbol as not found in Kelvin).
- The order of `different_unit_net` (89 paired differences) comes from `CONNECTION_GRAPH::m_nets`, a `std::unordered_map` with MSVC's FNV-1a hash of the name xor `hash<int>(code) * 19937`. Not emulated.
- The two warnings of both export jobs (`CheckAnnotation`, `TestDuplicateSheetNames`) need the ERC annotation code.

## Gate numbers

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

## Oracle store notes

- `demos/jetson-agx-thor-baseboard/dcdc.json` was truncated and `demos/cm5_minima/CM5_MINIMA_3.json` was stale. Both were moved to `D:/kelvin/oracle/erc-work/stale/` and re-made with `cargo xtask oracle erc` on 2026-11-17.
