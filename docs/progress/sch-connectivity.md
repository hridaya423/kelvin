# Stream sch-connectivity: schematic connectivity and netlists

Branch `t3/schematic-connectivity-netlists`. Build directory `D:/kelvin/target-sch-connectivity`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p kelvin-cli -p xtask` only. Scratch files go to `D:/kelvin/scratch-sch-connectivity`. The `kicad-cli` netlist store is `D:/kelvin/oracle/netlist/<format>/<corpus path>.<format>`, made on private copies under `D:/kelvin/oracle/netlist/work`.

## Done

- `sch/eeschema_helpers.rs`: `EESCHEMA_HELPERS::LoadSchematic` as `kicad-cli` runs it.
  - The top-level sheets come from the project file only when it has a numeric `meta.version`. Without one, `JSON_SETTINGS::LoadFromFile` fails, the default sheet entry is not added, and the root sheet is named "Root".
  - Fix-ups: `UpdateSymbolInstanceData` (before 20221002), `FixLegacyPowerSymbolMismatches` (before 20230221), `CheckForMissingSymbolInstances`, then `SetInitialPageNumbers` or `RepairPageNumbers`.
  - `LoadedSchematic::hierarchy` is `SCHEMATIC::Hierarchy()` after the repair. `schematic.hierarchy` keeps the order before the repair: the final `Recalculate( sheetList )` in LoadSchematic runs on that list.
- `sch/connectivity/`: the connection graph.
  - `connection.rs`: `SCH_CONNECTION`, bus vector and group parsing.
  - `items.rs`: the connectable items of every screen, pins with their library data, `TestSegmentHit`, stacked pin notation, default net names.
  - `design.rs`: sheet paths, references, units, flags.
  - `text_vars.rs`: the `SCH_SYMBOL`, `SCH_SHEET`, `SCHEMATIC`, `TITLE_BLOCK` and `PROJECT` text variable resolvers.
  - `graph.rs` and `propagate.rs`: `CONNECTION_GRAPH::Recalculate` with `updateItemConnectivity`, `TestDanglingEnds` label connections, `buildItemSubGraphs`, `resolveAllDrivers`, `collectAllDriverValues`, `generateGlobalPowerPinSubGraphs`, `generateBusAliasMembers`, `processSubGraphs`, `propagateToNeighbors`, the global name canonicalization and the net code assignment.
  - `netclass.rs`: `NET_SETTINGS::GetEffectiveNetClass` with the `CTX_NETCLASS` matchers, and the label net class assignments of `buildConnectionGraph`.
- `sch/std_sort.rs`: MSVC `std::sort`. The Windows build of KiCad sorts with it, and elements that compare equal end in its order. Every ported `std::sort` call uses it.
- `sch/netlist/`: `xnode.rs` (`XNODE::Format`), `xml.rs` (`NETLIST_EXPORTER_XML`: design header, components, groups, variants, library parts, libraries, nets), `mod.rs` (`export_file`, the netlist job).
- xtask: `cargo xtask netlist-compare [format] [filter]`, `netlist-oracle`, `netlist-write <format> <file>`.

## Gate numbers

`cargo xtask netlist-compare kicadsexpr` (2026-11-17, commit 561e88e): equal 191, different 48, KiCad failed 2 (`issue24543`, `issue24544`: files newer than KiCad 10), Kelvin failed 0. The other formats are not ported yet.

Oracle store: kicadsexpr, kicadxml, orcadpcb2, cadstar, pads, allegro: 239 stored, 2 failed each. spice, spicemodel: 235 stored, 6 failed each.

`cargo xtask sch-roundtrip` has not been re-run since the edits to `sch/symbol.rs`, `sch/sch_read.rs` and `sch/lib_symbol.rs`.

## Open kicadsexpr differences (48 files)

- 24 files: the order of the `tstamps` of a multi-unit symbol. It follows `Items().OfType( SCH_SYMBOL_T )`, which iterates KiCad's R-tree (`EE_RTREE`, a 3-D `RTree<SCH_ITEM*, int, 3, double>` keyed by type and bounding box). Kelvin iterates in file order. A port needs the R-tree and exact item bounding boxes, including field text extents.
- 8 files: `Spice_Primitive` and other legacy simulation fields. `SCH_SCREEN::MigrateSimModels` (sim_model.cpp `MigrateSimModel`) is not ported.
- 7 files: net classes (`royalblue54L_feather`, `issue22854`, `issue25223`, `multinetclasses`, `issue21482`, `length_calculations`, `time_calculations`). Rule area net classes and bus member propagation still to check.
- 3 files: names `Net-(X?-<uuid>-PadN)` of unannotated symbols pick a different symbol.
- 2 files: sheet order (`group_bus_matching`, `test_hier_renaming`).
- 1 file each: `nested_groups` (group order), `component_classes` (rule area component classes), `issue23962` and `issue24044` (net codes; `issue24044` needs the `@{}` expression evaluator).

## Decisions

- Unordered containers are modelled by insertion order, pointer-ordered sets by item or subgraph index.
- `std::stable_sort` calls use Rust's stable sort. `std::sort` calls use `std_sort::sort_by`.
- A top-level sheet's `Sheetfile` is relative to the project directory. Without a project, `kicad-cli` relates it to its working directory; the oracle runs with a working directory on another drive, so the path stays absolute, and Kelvin writes it absolute.
- Net class patterns use the `regex` crate for the anchored regular expression. wxRegEx rejects a quantifier without an operand (`^+5V$`, `^*FOO$`), and the regex crate accepts it, so such a pattern gets no regular-expression matcher, as in KiCad. The wildcard matcher is a direct glob match.
- The date is written in UTC.
- `GetRefCount` is approximated by the number of hierarchy paths that use the screen.

## Not ported yet

- The other exporters: KiCad XML, OrcadPCB2, CADSTAR, PADS, Allegro, SPICE, SPICE model.
- The CLI connection in `crates/cli`.
- `SCHEMATIC::CleanUp` (wire merging, junction removal) before connectivity.
- Text variables: operating points, cross-references (`REF:FIELD`), template field names, the pin functions (`NET_NAME(...)` and others), the `@{}` expression evaluator.
- Rule areas: exclusion flags, component classes, net classes.
- The KiCad tests: test_bus_parsing.cpp, test_connectivity_algo.cpp, the netlist tests, the test_issue* tests.
- The rows of docs/parity/14-unassigned.md for this stream: python-bom export, BOM plugin scripts, next and previous net item actions.

## Public API for the ERC and board-update streams

- `sch::eeschema_helpers::load_schematic(&Path) -> Result<LoadedSchematic, LoadError>`.
- `sch::connectivity::design::Design::new(&Schematic, top_names, text_vars)`.
- `sch::connectivity::items::build_items(&Design, wire_width, bus_width) -> ItemTable`.
- `sch::connectivity::graph::ConnectionGraph::recalculate(&Design, ItemTable, bus_aliases)`: `subgraphs`, `driver_subgraphs`, `net_map` (keyed by net name and code), `conns`, `item(id)`.
- `sch::connectivity::netclass::{NetClasses, label_assignments}`: `NetClasses::new(&NetSettings, label_assignments(&graph)).effective_name(net)`.
- `sch::netlist::export_file(&Path, SchNetlistFormat) -> Result<String, String>`.
