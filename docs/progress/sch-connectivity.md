# Stream sch-connectivity: schematic connectivity and netlists

Branch `t3/schematic-connectivity-netlists`. Build directory `D:/kelvin/target-sch-connectivity`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p xtask` only. Scratch files go to `D:/kelvin/scratch-sch-connectivity`. The `kicad-cli` netlist store is `D:/kelvin/oracle/netlist/<format>/<corpus path>.<format>`, made on private copies under `D:/kelvin/oracle/netlist/work`.

## Done

- `sch/eeschema_helpers.rs`: `EESCHEMA_HELPERS::LoadSchematic` as `kicad-cli` runs it.
  - The top-level sheets come from the project file only when it has a numeric `meta.version`. Without one, `JSON_SETTINGS::LoadFromFile` fails, the default sheet entry is not added, and the root sheet is named "Root".
  - Fix-ups: `UpdateSymbolInstanceData` (before 20221002), `UpdateSheetInstanceData` (the root screen's `(sheet_instances)` pages of files before 20221110; an empty page reads as `#`), `FixLegacyPowerSymbolMismatches` (before 20230221), `CheckForMissingSymbolInstances`, then `SetInitialPageNumbers` or `RepairPageNumbers`.
  - `LoadedSchematic::hierarchy` is `SCHEMATIC::Hierarchy()` after the repair. `schematic.hierarchy` keeps the order before the repair: the final `Recalculate( sheetList )` in LoadSchematic runs on that list.
- `sch/connectivity/`: the connection graph.
  - `connection.rs`: `SCH_CONNECTION`, bus vector and group parsing.
  - `items.rs`: the connectable items of every screen, pins with their library data, `TestSegmentHit`, stacked pin notation, default net names. `kiid_hash` is `boost::uuids::hash_value` of Boost 1.86 (KiCad 10.0.8 links it); it names the nets of unannotated symbols (`Net-(R?-<hash>-Pad1)`).
  - `design.rs`: sheet paths, references, units, flags.
  - `text_vars.rs`: the `SCH_SYMBOL`, `LIB_SYMBOL` (fields and simulation fields), `SCH_SHEET`, `SCHEMATIC`, `TITLE_BLOCK` and `PROJECT` text variable resolvers.
  - `graph.rs`, `drivers.rs` and `propagate.rs`: `CONNECTION_GRAPH::Recalculate` with `updateItemConnectivity`, `TestDanglingEnds` label connections, `buildItemSubGraphs`, `resolveAllDrivers` and `CONNECTION_SUBGRAPH::ResolveDrivers`, `collectAllDriverValues`, `generateGlobalPowerPinSubGraphs`, `generateBusAliasMembers`, `processSubGraphs`, `propagateToNeighbors`, the global name canonicalization and the net code assignment.
  - `rule_area.rs`: `SCH_RULE_AREA::RefreshContainedItemsAndDirectives` with the `SHAPE_POLY_SET` and `SEG` collision tests it calls (point, segment with half the raw stroke width, edge within 5 IU for directive labels, box).
  - `netclass.rs`: `NET_SETTINGS::GetEffectiveNetClass` with the `CTX_NETCLASS` matchers, and the label and rule area net class assignments of `buildConnectionGraph` (`GetNetclassesForDriver`).
  - `tests.rs`: ports of test_bus_parsing.cpp and test_connectivity_algo.cpp.
- `text_eval.rs` (engine root): the numeric part of `EXPRESSION_EVALUATOR` (`@{...}`), called from `ResolveTextVars` in `font/strings.rs`.
- `sch/std_sort.rs`: MSVC `std::sort` and `std::stable_sort`. The Windows build of KiCad sorts with them; elements that compare equal end in their order. Every ported `std::sort` and `std::stable_sort` call with a predicate that may not be a strict weak order uses them.
- `sch/netlist/`:
  - `base.rs`: `NETLIST_EXPORTER_BASE` (`findNextSymbol`, `CreatePinList`, `eraseDuplicatePins`, `findAllUnitsOfSymbol`), and the shared net pin lists.
  - `xnode.rs`: `XNODE::Format` and the `wxXmlDocument::Save` layout.
  - `xml.rs`: `NETLIST_EXPORTER_XML` (KiCad S-expression, KiCad XML, and the python-bom XML with `GNL_OPT_BOM`), with component classes from symbol fields, rule areas and sheets in rule areas.
  - `orcadpcb2.rs`, `cadstar.rs`, `pads.rs`, `allegro.rs`: the PCB netlist exporters. Allegro writes the netlist only, not its `devices/*.txt` files.
  - `mod.rs`: `export_file` (the netlist job) and `export_python_bom` (`JobExportPythonBom`).
- xtask: `cargo xtask netlist-compare [format] [filter]`, `netlist-oracle`, `netlist-write <format> <file>`. The format `pythonbom` compares `kicad-cli sch export python-bom`.

## Gate numbers

`cargo xtask netlist-compare <format>` on 241 project roots (2 are files newer than KiCad 10 that `kicad-cli` rejects: `issue24543`, `issue24544`):

| format | equal | different | kicad failed | kelvin failed | measured on |
| --- | --- | --- | --- | --- | --- |
| kicadsexpr | 209 | 30 | 2 | 0 | rule area commit |
| kicadxml | 210 | 29 | 2 | 0 | rule area commit |
| orcadpcb2 | 238 | 1 | 2 | 0 | rule area commit |
| cadstar | 238 | 1 | 2 | 0 | rule area commit |
| pads | 238 | 1 | 2 | 0 | rule area commit |
| allegro | 234 | 5 | 2 | 0 | rule area commit |
| pythonbom (`sch export python-bom`) | 210 | 29 | 2 | 0 | python-bom commit |
| spice, spicemodel | not ported | | | | |

Before this commit (128ba62): kicadsexpr 197 equal, 42 different; Allegro 233 equal, 6 different. Every remaining difference is listed below with its cause.

`cargo test -j 4 -p kelvin-engine -p xtask` (commit 42a707a): 198 passed, 0 failed, no warnings. It includes the six ported tests of `sch/connectivity/tests.rs`.

`cargo xtask sch-roundtrip` (commit ca2e6fd): identical 689, different 0, error 0, rejected as newer than KiCad 10: 2.

## Open differences, with their causes

- 21 files (kicadsexpr, kicadxml, pythonbom): the order of the `tstamps` of a multi-unit symbol. `makeSymbols` visits `Items().OfType( SCH_SYMBOL_T )`, which iterates KiCad's R-tree (`EE_RTREE`, a 3-D `RTree<SCH_ITEM*, int, 3, double>` keyed by item type and bounding box); the extra units keep that visit order. Kelvin visits in file order. A port needs the R-tree, every item's bounding box as it was when the item was inserted (a symbol is inserted before its library symbol is linked), field text extents, and every later tree update during loading.
- 1 file (kicadsexpr, kicadxml): `nested_groups`, the order of the groups and of their members. The groups come from the same R-tree; the members come from a `std::unordered_set<EDA_ITEM*>`, ordered by pointer hash.
- 8 files (kicadsexpr, kicadxml, pythonbom), 5 files (allegro), `legacy_sources` (orcadpcb2, cadstar, pads): legacy simulation fields (`Spice_Primitive`, `Spice_Model`, `Spice_Node_Sequence`, `Spice_Lib_File`, `Spice_Netlist_Enabled`). `SCH_SCREEN::MigrateSimModels` (sim_model.cpp `MigrateSimModel`) is not ported: it needs `SIM_LIB_MGR` to open the SPICE library and find the model, the model's pin names (`SIM_MODEL_NGSPICE` tables, subcircuit ports) for `Sim.Pins`, and `SIM_MODEL_SOURCE` with `SIM_VALUE` notation conversion for the source parameters. The SPICE exporters need the same subsystem.

## Item order after load

This stream owns the state of a schematic after `LoadSchematic`: the item order per screen, the intersheet references and the cleanup (orchestrator note, 2026-11-17).

- R-tree item order (`EE_RTREE`): not ported on this branch. No function here gives KiCad's order; `LoadedSchematic::schematic.screens[i].screen.items` is in file order. The netlist gate needs the order: the 21 `tstamps` files and the group order of `nested_groups` differ only because of it. The plot branch `t3/implement-schematic-plotters` already ports it (commits dffe1db, 673ea8e): `geom/rtree.rs` (on dev since e9ef4c0), `sch/plot/bbox.rs` (the item bounding boxes) and `sch/plot/tree.rs` (`ScreenTree`, the inserts of `ParseSchematic`, `LoadSchematic` and `UpdateAllScreenReferences`; `ScreenTree::items()` returns the item indices in KiCad's order). To keep one port: after both branches merge, move `bbox.rs` and `tree.rs` from `sch/plot/` to `sch/`, give `ScreenTree` a constructor for the state at the end of `LoadSchematic`, and make `Netlist::sheet_symbols` and the group loop of `XmlExporter::make_groups` follow `ScreenTree::items()`.
- `nested_groups` also needs the member order of `SCH_GROUP::GetItems()`, a `std::unordered_set<EDA_ITEM*>`. Not ported.
- `SCHEMATIC::RecomputeIntersheetRefs`: not ported. No netlist format shows intersheet references.
- `RecalculateConnections( GLOBAL_CLEANUP )`: the connectivity is ported (`ConnectionGraph::recalculate`). The rule area refresh (`UpdateRuleAreasInScreens`) is ported as `rule_area::screen_rule_areas`; it returns each area with its directive labels and tests containment when asked, instead of a cache on every item. `SchematicCleanUp` (wires broken at junctions, collinear wires merged, duplicate junctions and zero-length wires removed) is not ported. It changes the items and their tree order; no netlist difference in the corpus comes from it.

## Decisions

- Unordered containers are modelled by insertion order, pointer-ordered sets by item or subgraph index.
- `std::stable_sort` uses `std_sort::stable_sort_by` where the predicate may be inconsistent (Allegro's `CompareSymbolRef`), Rust's stable sort elsewhere. Its final merge of the two halves is a plain stable merge; Microsoft's skips the sorted prefix and suffix first, which differs only for an inconsistent predicate.
- A top-level sheet's `Sheetfile` is relative to the project directory. Without a project, `kicad-cli` relates it to its working directory; the oracle runs with a working directory on another drive, so the path stays absolute, and Kelvin writes it absolute.
- Net class patterns use the `regex` crate for the anchored regular expression. wxRegEx rejects a quantifier without an operand (`^+5V$`, `^*FOO$`), and the regex crate accepts it, so such a pattern gets no regular-expression matcher, as in KiCad. The wildcard matcher is a direct glob match.
- The project's `netclass_assignments` are discarded: LoadSchematic's `Recalculate( ..., true )` runs `buildConnectionGraph` unconditionally, which keeps only the label and rule area assignments.
- Rule area component classes test a symbol by the box of its position and pin positions, and a sheet by its body. KiCad's `GetBoundingBox` also covers the symbol body, pin texts and fields, and the sheet fields. The two agree for every corpus symbol and sheet, which lie wholly inside or outside their rule areas.
- Rule area exclusion flags (`ResolveExcludedFromBOM`, `ResolveExcludedFromBoard`) are not read: no corpus rule area sets one.
- The date is written in UTC.
- `GetRefCount` is approximated by the number of hierarchy paths that use the screen.
- `@{}`: only numbers, `+ - * / % ^`, comparisons and parentheses are ported. An expression with a string, a variable, a function, a unit or an SI prefix stays as written, where KiCad evaluates it. The corpus uses arithmetic only.
- Allegro `formatText` and `formatDevice` replace each UTF-8 byte of a non-ASCII character: the oracle shows `±10%` as `??10%`.
- Shared files edited with the smallest change: `crates/engine/src/lib.rs` (`pub mod text_eval;`), `crates/engine/src/font/strings.rs` (`ResolveTextVars` calls the evaluator), `crates/engine/src/font/outline.rs` (`point_inside` is `pub(crate)`; rule areas reuse it as `SHAPE_LINE_CHAIN::PointInside`).
- The KiCad issue tests that load a corpus file and check net names, net classes or netlist text (`test_issue*`, `test_netlist_exporter_*`) are covered by the netlist gate, which compares the whole netlist of the same files. test_bus_parsing.cpp and test_connectivity_algo.cpp are ported as unit tests; the `PrintBusForUI` cases of test_bus_parsing.cpp are left out because `SCH_CONNECTION::PrintBusForUI` is a UI function.

## Not ported yet

- SPICE and SPICE model exporters, `MigrateSimModels`, and the simulation model subsystem they need (eeschema/sim: `SIM_VALUE`, `SIM_MODEL` and its types, `SIM_LIB_MGR`, the SPICE library and model parsers, the serializers). This is a stream-sized port.
- The R-tree item order, intersheet references and `SchematicCleanUp` (see Item order after load).
- Allegro device files (`devices/<type>.txt`). The oracle cannot check them: `kicad-cli` writes them into a directory that every schematic of a folder shares.
- The CLI connection in `crates/cli`. `cli::run` returns `NotImplemented` for every job; the netlist arm calls `kelvin_engine::sch::netlist::export_file( &job.filename, job.format )` and writes the text to the output path. Not added here: the latest instruction builds `-p kelvin-engine -p xtask` only, so a CLI edit could not be compiled.
- `SCHEMATIC::CleanUp` (wire merging, junction removal) before connectivity.
- LoadSchematic steps without a visible effect on the netlists so far: `LoadVariants`, `PruneOrphanedSymbolInstances`, `PruneOrphanedSheetInstances`, `AnnotatePowerSymbols`.
- Text variables: operating points, cross-references (`REF:FIELD`), template field names, the pin functions (`NET_NAME(...)` and others), the non-numeric `@{}` features, the `LIB_SYMBOL` tokens other than fields and simulation fields.
- `EDA_TEXT` shown text is unescaped before text variables resolve. `Design::symbol_text` does not unescape; the XML exporter unescapes after it. No corpus file shows the difference.
- ERC: `CONNECTION_GRAPH::RunERC` and all 11 checks (`ercCheckMultipleDrivers`, `ercCheckBusToNetConflicts`, `ercCheckBusToBusConflicts`, `ercCheckBusToBusEntryConflicts`, `ercCheckNoConnects`, `ercCheckDanglingWireEndpoints`, `ercCheckFloatingWires`, `ercCheckLabels`, `ercCheckSingleGlobalLabel`, `ercCheckDirectiveLabels`, `ercCheckHierSheets`).
- Parity rows of docs/parity/14-unassigned.md for this stream: the python-bom export is ported in the engine (`export_python_bom`); the BOM plugin scripts (eeschema/python_scripts, run by an external Python) and the next and previous net item actions (UI) are not.

## Public API for the ERC and sch-edit streams

- `sch::eeschema_helpers::load_schematic(&Path) -> Result<LoadedSchematic, LoadError>`.
- `sch::connectivity::design::Design::new(&Schematic, top_names, text_vars)`.
- `sch::connectivity::items::build_items(&Design, wire_width, bus_width) -> ItemTable`.
- `sch::connectivity::graph::ConnectionGraph::recalculate(&Design, ItemTable, bus_aliases)`: `subgraphs`, `driver_subgraphs`, `net_map` (keyed by net name and code), `conns`, `item(id)`, `connection(item, sheet)`.
- `sch::connectivity::rule_area::{RuleArea, screen_rule_areas}`: `contains(item, screen items)`, `collides_box(min, max)`, `directives`.
- `sch::connectivity::netclass::{NetClasses, label_assignments}`: `NetClasses::new(&NetSettings, label_assignments(&graph, &rule_areas)).effective_name(net)`.
- `sch::netlist::Netlist::new(&LoadedSchematic, &Design)`: `graph`, `rule_areas`, `hierarchy()`, `sheet_symbols(sheet)`, `reference(symbol, sheet)`, `create_pin_list(symbol, sheet)`, `net_class(net)`, `write(format)`.
- `sch::netlist::export_file(&Path, SchNetlistFormat) -> Result<String, String>` and `sch::netlist::export_python_bom(&Path)`.
