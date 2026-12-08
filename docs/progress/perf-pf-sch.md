# Performance lane pf-sch

Branch `t3/pf-sch-schematic-performance`, worktree link `~/Honey/kelvin-wt/pf-sch`, PC build directory `D:/kelvin/build/target-v02-pf-sch`, profile `perf`. Starting commit: the merge of `t3/pf-exports-perf` into `v02` (`40bf0f290`). Baseline binaries of that commit: `D:/kelvin/build/pf-sch-base/{kelvin,xtask}.exe`. Scratch and scripts on the PC: `D:/kelvin/build/pf-sch-work` (`ab.py` A/B timer, `stages.sh`, `gates.sh`, `run_jobs.py`; copies in `~/kelvin-build/tmp-pf-sch/`).

Design under test: `~/kelvin-build/perf/neon2/sch.md` (every number in it was unverified; verdicts below).

Scope: `crates/engine/src/sch/` except `plot/` and `netlist/` writers, `crates/render/src/sch/`, schematic parts of `crates/app/src/shell/`, `lib_read.rs`, `annotate.rs`. One edit outside it: `crates/engine/src/kiid.rs` (`Display` without the formatter), `crates/engine/src/sim/migrate.rs` (skip of symbols without sim fields; load fix-up).

## Method

- `KELVIN_OPEN_TRACE=1` prints `trace <ms> cpu <ms> <thread> <label>` (`kelvin_engine::trace::mark`). The marks of this lane: `erc:`, `netlist:`, `load:`, `fixups:`, `trees:`, `graph:` and one per ERC check phase. They stay in the code.
- `ab.py A B rounds boards jobs` alternates two binaries, best and median wall of N rounds, CPU, peak working set.
- Sampling profile on the Mac: `sample <pid> 3 1 -file out` on `~/kelvin-build/target-pf-sch/perf/kelvin` (copy named `kelvin-pfsch`, `sample kelvin-pfsch -wait`), summarized with `~/kelvin-build/tmp-pf-sch/incl.py` and `subtree.py` (inclusive samples by function, main and worker threads together).
- The PC is loaded by every lane: times are best of 7 alternating runs; counts and stage shares are the evidence.

## Baseline (starting commit, loaded PC, best of 5 wall / peak MB)

| board | pdf | svg | netlist | bom | erc |
| --- | ---: | ---: | ---: | ---: | ---: |
| vme-wren | 1.92 / 198 | 1.70 / 198 | 1.29 / 277 | 1.27 / 199 | 1.28 / 198 |
| jetson | 0.96 / 109 | 2.77 / 285 | 0.49 / 117 | 0.28 / 108 | 0.33 / 109 |
| video | 0.16 / 45 | 0.22 / 51 | 0.13 / 46 | 0.16 / 42 | 0.19 / 45 |
| pic_programmer | 0.11 / 36 | 0.12 / 32 | 0.08 / 26 | 0.08 / 25 | 0.09 / 26 |
| complex_hierarchy | 0.11 / 35 | 0.13 / 29 | 0.07 / 25 | 0.07 / 24 | 0.08 / 25 |

Gate counts on the starting commit (`gates-base`, PC): `roundtrip` 768 byte-identical, 349 legacy, 3 failed (the three known); `sch-roundtrip` 690 identical, 0 different, 0 error, 2 newer than KiCad 10; `erc-compare`, `oracle erc`, `netlist-compare`: see "Gates" below.

## Profile of `sch erc` on vme-wren (stage times, ms, warm run, loaded PC; start commit then this lane's head)

| stage | start | head3 |
| --- | ---: | ---: |
| parse the 36 files (`load: sheets parsed`) | 444 | 147 |
| load fix-ups (sim migration, instances) | 63 | 30 |
| `changed_symbols` | 23 | 10 |
| `build_items` | 22 | 25 |
| trees (`parsed symbols`, session, `at_load`) | 36 + 2 + 28 = 66 | 6 + 3 + 23 = 32 |
| graph: item connectivity / subgraphs / drivers / power / process / finish | 59 / 17 / 19 / 13 / 43 / 130 | 76 / 19 / 26 / 14 / 38 / 130 |
| `pin_nets` | 75 | 22 |
| ERC checks (conflicts 36, pins ~32, unresolved variables 62, netclasses 51) | 325 | 211 |

## Findings (lead, verdict, measurement, commit)

| Lead | Verdict | Measurement | Commit |
| --- | --- | --- | --- |
| `screen_load_trees` costs 236 ms (second `Schematic::clone`, second `session_for`, `RTree::clone`) | refuted as stated | `Schematic::clone` is 0.2 ms (`Shared<Screen>` is copy on write); `session_for` is 2 ms; the whole of `trees:` is 66 ms on vme-wren, 20 ms on jetson | |
| the clone of the schematic made for `parsed_symbols` | changed: the clone is free, but it makes every later fix-up mutation deep-copy each screen (copy on write with two owners): 63 ms of fix-ups and 23 ms of `changed_symbols` | replaced by a snapshot of the symbols only (`SymbolsBefore`): fix-ups 30 ms, `changed_symbols` 10 ms | `28cf990e2` |
| parse of sub-sheets one parent at a time (recursion) | confirmed, larger than the design said | `load: sheets parsed` 444 ms to 147 ms; `ab.py` 7 rounds: vme-wren erc 0.886 to 0.667 s, netlist 0.885 to 0.671 s; jetson unchanged (flat hierarchy) | `28cf990e2` |
| `insert_symbol` is O(N^2) | confirmed, small | stock libraries only; no corpus schematic path; kept (10 lines) | `890d9de2a` |
| `label_dangling` scans every line | too small as a total: grid and scan equal on 91 corpus sheets; 83 ms against 85 ms for all 73 sheets of vme-wren in the debug build (`render::sch::dangling` test) | the design's 192x was one label on one sheet; kept for hover, see below | `e4e9c05a9` |
| `graph_nets` filters all items per sheet | confirmed in principle (73 x items); measured with the app only | | `9c542ab29` |
| `sub_items` linear search per pin | confirmed in principle | | `4ea9b7352` |
| `Dangling` recomputed on every hover | confirmed by reading; cached per engine revision in `Sheets::dangling_at` | not timed (needs the app) | `4ea9b7352` |
| `RefDesTracker` rebuilds a map per symbol | confirmed in principle: maintained prefix index, equal to the scan in every debug test (`assert_eq` in `find_first_unused_reference`) | no annotate benchmark yet | `c58159939` |
| `migrate_sim_models` builds the pin list of every symbol | confirmed: symbols without a sim field are skipped | part of fix-ups 63 to 30 ms | `28cf990e2` |
| uuid `Display` through `write!` (16 calls) | confirmed on the Mac profile: 25 of 270 samples in the ERC report | | `1d422b989` |
| `recache_name`, `test_assertion`, `at_load` clones | confirmed on the Mac profile | | `1d422b989` |
| `unescape_string` and variable expansion run on every field | confirmed, small | vme-wren erc 353.6 to 343.1 ms (best of 9, Mac) | `ff6b8e125` |
| candidate subgraphs of a sheet scanned for every connection (1,145,771 pairs on vme-wren) | confirmed ("hash-indexed propagation") | process stage vme-wren 21.1 to 12.7 ms, video 6.9 to 3.1 ms; whole erc 351 to 341 ms; debug assertion index equal to scan on 424 corpus schematics, 0 mismatches | `32f39cc5e` |
| `child_sheet`/`parent_sheet` linear scans, hash index | too small | not visible in the sample profile on vme-wren (73 instances) | |
| per-edit net rebuild in the app (`sheet_nets` for every instance after each schematic edit) | confirmed, the target of wave 3 | vme-wren 164 ms on the Mac (graph 110, classes 4, per item 45, drop 10), jetson 88 ms, video 35 ms | |
| sheet switch (`build_sheet_scene`) | measured for wave 2 | per sheet median / max: vme-wren 1.9 / 10.8 ms, jetson 9.2 / 19.0 ms, video 5.0 / 8.6 ms; `Dangling::compute` median 0.06 to 0.21 ms | |
| netclass and style resolved for every item in `sheet_nets` | confirmed | per-item pass vme-wren 71.1 to 12.2 ms, video 6.0 to 1.8 ms; net data equal on four projects | `6c403ab5e` |
| `canonical_name` allocation per field in the undefined netclass check | refuted: no gain (15.8 ms before, 17.3 ms after) | reverted | |
| connection clone copies every string through a temporary (the "bus member clone cascade" of the finish stage) | confirmed, partly | finish vme-wren 43.9 to 35.5 ms, graph 104.8 to 97.4 ms; jetson finish 21.4 to 18.5 ms; netlist and ERC equal to base in all 386 corpus cases | this commit |
| every connection object owns copies of its net's strings (138,177 connections and 557,736 strings on vme-wren, about 70 MB of a 198 MB footprint) | confirmed: the nine strings are shared `Arc<str>` | peak footprint vme-wren erc 184.3 to 162.7 MB, netlist 273.9 to 245.3 MB (best of 3, Mac); finish stage 43.5/46.8 to 35.2/34.3 ms, graph 125/131 to 117/112 ms; jetson and video footprint unchanged within noise; outputs equal to base on 193 corpus roots | this commit |
| sim migration skip test builds every field's display name twelve times per symbol | confirmed (the first version of the skip was itself the cost) | load fix-up vme-wren 22.5 to 2.6 ms, jetson 9.1 to 1.2 ms (Mac) | `6fcb5a11d` |
| neighbour lists of the graph in a hash map keyed by (item, sheet), one `<NO NET>` string per connection | confirmed: lists indexed by item, one shared string | item connectivity jetson 27.2 to 17.9 ms, vme-wren 38.8 to 37.2 ms (Mac); memory unchanged; netlist and ERC equal to base on 193 corpus roots | `fb08e9053` |
| ERC checks in parallel | refuted by reading: every marker is inserted into the screen's R-tree, which later checks walk, so a check's item order depends on all markers before it (KiCad does the same) | no code | |
| `LibSymbol` sharing between screens (wave 2) | too small | one extra copy of every screen's `lib_symbols` costs 13 MB of a 260 MB peak on vme-wren, 1 MB on video; sharing duplicates saves about 7 MB (3 %), against a type change at 222 use sites. Not done. | |

## Determinism of saved net names (orchestrator order, 2026-12-07)

Report of pf-ux: two saves of `complex_hierarchy` differ at line 22296 (`Net-(Q201-E)` against `Net-(Q204-E)`).

Verdict: not a net-name fault, not in the schematic graph. It is the order of the teardrop zones, and KiCad 10.0.8 writes them in the same random order.

- Reproduction (Mac, `kelvin pcb upgrade --force` on six copies of `demos/complex_hierarchy`, one process each): 5 of 5 files differ from the first in 1,318 to 1,331 lines. With `(uuid ...)` and `(priority ...)` masked, the diff still shows 1,161 lines, first at line 22297 (`Net-(Q204-E)` against `-VAA` against `HT`).
- With the lines sorted (uuid masked), all six files are equal to each other and to the demo file: `sort` of the saved file equals `sort` of the source. So every net name is written exactly as often as in KiCad's file; only the order of blocks differs.
- Cause: KiCad writes a teardrop zone without a uuid (`PCB_IO_KICAD_SEXPR::format` of a zone with `IsTeardropArea()`), every load gives it a random uuid, and the writer sorts zones with `BOARD_ITEM::ptr_cmp` (`pcbnew/board_item.cpp:364`: type, layer set, then `m_Uuid`). The same is written down in `docs/progress/pcb-edit.md` (section 5, "Teardrop zones"). Kelvin reproduces it as ported. A teardrop zone takes the net of its track, so the line `(net ...)` after `(zone` is the net of a different zone from run to run.
- The first line that differs is therefore chosen by chance among about 167 teardrop zones with nets such as `HT`, `-VAA`, `Net-(Q201-E)`. No code picks a driver or a name from a hash order here.
- Decision needed from the orchestrator (not mine to take): a deterministic uuid for teardrop zones (for example derived from the uuid of the track, the pad or the via that causes them) would make the save reproducible and is a deviation: KiCad's file has no teardrop uuid and a re-save in KiCad is random. `docs/deviations.md` entry and an owner for `pcb/teardrop/mod.rs` are needed; the board lane owns that file, not pf-sch.

Schematic side, checked with the same question:

| Check | Result |
| --- | --- |
| `kelvin sch export netlist --format kicadxml` on every schematic of the corpus (193 roots), 10 fresh processes each, hashes of the output with dates masked | 0 of 193 differ |
| `kelvin sch erc --format json --severity-all`, same roots, 10 processes each | 15 of 193 differ by uuids only: a file without uuids (old format) gets random ones; with uuids masked 0 of 77 roots in the three directories that hold the 15 differ |
| clippy `iter_over_hash_type` over `kelvin-engine` | 11 sites; in `sch/`: `connectivity/propagate.rs:391` only |
| grep of `.values()`, `.keys()`, `.iter()` on every `HashMap`/`HashSet` of `sch/` (not caught by the lint when chained) | `propagate.rs:376` and `erc/labels.rs:163` |

Verdicts per site in `sch/`:

| Site | Container | Verdict |
| --- | --- | --- |
| `connectivity/propagate.rs:376`, `:391` (`canonicalize_global_names`) | `name_to_sgs`, `root` | order cannot reach the output: the merge keeps the maximum under (driver priority, name) for each group, which does not depend on the order of unions, and `clone_from` runs only when two names differ, writes only the non-representative connection, and no representative is ever written. Kept. A test that runs the function with the map keys in both orders is not possible without changing the type; the corpus run above shows equal output on every board with global labels. |
| `erc/labels.rs:163` | `general.keys()` | collected then sorted with `wx_cmp` before use. Safe. |
| `connectivity/graph.rs:682` `by_code` | lookup only | safe |
| `connection.rs:74` `aliases`, `graph.rs:96..106` maps, `grid.rs`, `dangling.rs:172`, `erc_checks.rs:24`, `xref.rs` | lookup only (`get`, `entry`, `contains`) | safe |
| `netclass.rs:268` | `BTreeMap` | ordered |

Other sites of the lint, outside this lane's files, for the owners: `core/design.rs:424` (values_mut, order-free write), `pcb/connectivity/algo.rs:1022` (push of a constant 0 per island, order-free), `pcb/connectivity/topo_match.rs:253` (inserts into a set), `import/allegro/zones.rs:113`, `pcb/model3d/step/assembly.rs:112,141`, `step/colours.rs:96`, `viewer/board_adapter.rs:558`, `project/platform.rs:191`, `core/circuit_routing.rs:57` (not read).

The wave 1 item "hash-indexed propagation" will use `Vec` indexes by `SgId`/`usize` or `BTreeMap`, and iterate only in index order.

Script: `~/kelvin-build/tmp-pf-sch/determinism.py <kelvin> <runs> <scratch> <dirs...>`. It copies the schematic files into the scratch folder and runs only there. The first version ran `kelvin` on `~/kelvin-ref` in place and left 193 `.kicad_prl` files there (the orchestrator removed them): never run `kelvin` on a project inside a reference.

The 15 ERC cases that differ from run to run, by name: `eeschema/netlists/{bus_junctions, complex_hierarchy, group_bus_matching, issue24330, noconnects, prefix_bus_alias, test_global_promotion, test_global_promotion_2, test_hier_renaming, video, weak_vector_bus_disambiguation}`, `libraries/test_project`, `pcbnew/{custom_fields, issue19325/issue19325, tracks_arcs_vias}`. Cause, the same for all: the files carry no uuid for the root sheet (the empty and 2021 files: only `uuid_path` moves) or none for some items (the 2020 files: `uuid` and `uuid_path` move); the load makes a random one, as KiCad's does. Every moving uuid is absent from every source file. With only those generated uuids renamed by order of first appearance, 10 of 10 runs are equal in all 386 cases, so there is no order difference. The base binary gives the same 15 and the same 0. Base and head outputs are equal in all 386 cases (netlist `kicadxml` and ERC JSON, 193 roots, head `32f39cc5e`).

## Wave 3 design note: maintained connection graph and ERC (written before the code)

What an edit costs today: the app rebuilds `Sheets` after a schematic edit (`fresh_sheets` to `Sheets::new` to `sheet_nets`, `shell/mod.rs:1392` and `shell/engine_away.rs:149`): one full `ConnectionGraph::recalculate` over every sheet instance plus `SheetNets` for every instance. On vme-wren (Mac, perf) the graph stages are about 110 ms (item connectivity 27, subgraphs 8, drivers 11, power pins 4, process 13, finish 47), trees and item table 13 ms. ERC is a second full build plus about 110 ms of checks. All of it follows the size of the design, none of it the size of the edit.

KiCad 10.0.8 does not do this: `IncrementalConnectivity` is on by default (`common/advanced_config.cpp:292`). `SCHEMATIC::RecalculateConnections` collects the changed connectable items, `CONNECTION_GRAPH::ExtractAffectedItems` removes every subgraph that can be reached from them (all subgraphs with the same net name, each followed to its hierarchical root and down, plus bus neighbours and bus parents), a new graph is built over only those items with the last net, bus and subgraph codes carried over, and `Merge` puts it back. That is the closure to port.

Plan, in order, each step gated and measured by itself:

1. The test first. `maintained_equals_fresh`: on corpus schematics (pic_programmer, complex_hierarchy, video, vme-wren, jetson, and the bus and hierarchy cases of `qa/data/eeschema/netlists`), random sequences of edits through the engine's own commands (move, delete, add wire, add and rename label, delete and add symbol, sheet pin, bus entry), then undo and redo of the whole sequence; after every step compare the maintained graph with a fresh build in observable values: for every (sheet instance, item) the connection type, name, local name, net class and bus members; the set of net names with their items; the ERC markers in order. Net codes and subgraph codes are not compared (KiCad's incremental pass keeps old codes; every output that shows a code builds a fresh graph).
2. A graph that outlives the edit: `ConnectionGraph` borrows `Design` today. Split the owned state (item table, connections, subgraphs, name maps) from the borrowed design so that it can be held across revisions. No behaviour change; roundtrip, netlist and ERC gates.
3. Item table and per-screen adjacency cached by screen identity (`Shared<Screen>` is copy on write, so an unchanged screen is the same allocation). This removes the work of the first stage for every unedited sheet.
4. The closure: `extract_affected_items`, rebuild over the closure, `merge`, as in KiCad. Where the property test shows a difference from a fresh build (KiCad's closure is known to be narrower than a full pass for weak-driver suffixes `_1`, `_2`), widen the closure to all subgraphs with the same base name; if equality cannot be reached for a class of edit, that class takes the full path.
5. `SheetNets` for the instances whose nets changed only; the others keep their value.
6. ERC: checks that are a function of one sheet instance (pin and wire local checks, off grid, field names, unresolved variables) keep their markers per instance; net checks (pin conflicts, driver conflicts, no-connect) keep them per net and recompute the nets of the closure; design-wide checks (similar labels, global labels, duplicate references, netclasses) keep an index and recompute the keys that the edit touched. Marker order is the order of a fresh run, so the markers are kept with their sort key and merged.

Expected: cost per edit follows the closure and the edited sheet: for a wire move on one sheet of vme-wren a few ms in place of about 130 ms. The floor is the largest net's closure (power nets span every sheet: an edit that touches GND rebuilds its items on all 73 instances).

Hash order: all kept maps are looked up, never iterated for output; ordered output comes from sheet, item and subgraph indexes.

### Wave 3: closure sizes measured before the code (2026-12-07)

For every item instance of a fresh graph: its net name. For every editable object (symbol, label, wire and so on) the items KiCad's closure would rebuild = all item instances of all nets that the object touches (hierarchy and bus neighbours not counted, so a lower bound).

| project | item instances | median | p75 | p90 | p99 | objects with a closure over 10 % of all | largest nets |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| vme-wren (73 sheets) | 25,276 | 40 | 1,776 | 4,634 | 6,410 | 22 % | GND 4,634, P3V3 1,776 |
| jetson (15) | 14,756 | 28 | 3,496 | 3,496 | 3,717 | 26 % | GND 3,496, +3V3 596 |
| video (8) | 6,593 | 27 | 122 | 831 | 1,330 | 15 % | GND 831, +5V 499 |
| pic_programmer (2) | 660 | 33 | 57 | 116 | 201 | 23 % | GND 116 |

Consequence: "about 1 ms per edit" can hold for the median edit only. One edit in four to five touches a power net and rebuilds a quarter of the design with KiCad's closure; for those the bound is that rebuild. A narrower closure for global-driver nets (their name is fixed by the global driver, so only the touched subgraphs change) is the structure that would move it; it needs its own proof and test.

### Wave 3: measured cost of KiCad's closure with the present graph code (2026-12-07)

Tool: `~/kelvin-build/tmp-pf-sch/closure_cost.rs` (an engine example, not committed; it needs a temporary `recalculate_only` that runs the item pass over a given set of screen items per sheet instance). For every editable object of every sheet instance it ports `ExtractAffectedItems` over a fresh graph (all subgraphs of the object's net names, each followed to its hierarchical root and down, bus neighbours and parents), then times a rebuild over the closure of the object at p50, p75, p95 and the largest. Not in the number: KiCad's `Merge`, `SheetNets` of the touched instances, and the work that a real edit adds beside the closure. Mac, perf, load average 16 to 22 (indicative), best of 7, drop not counted. "Full" is item table plus graph.

| | vme-wren: closure, ms, factor | jetson: closure, ms, factor | video: closure, ms, factor |
| --- | --- | --- | --- |
| full rebuild | 25,276 instances, 100 | 14,756, 78 | 6,593, 27 |
| fixed cost (rebuild over nothing: item table, grids) | 6.3 | 8.2 | 0.9 |
| p50 edit | 174 on 4 sheets, 17.9, 5.6 | 54 on 4, 6.4, 12 | 40 on 3, 8.8, 3.1 |
| p75 | 1,776 on 59, 48.1, 2.1 | 3,496 on 15, 30.3, 2.6 | 307 on 3, 9.7, 2.8 |
| p95 | 4,634 on 68, 56.5, 1.8 | 3,496 on 15, 33.6, 2.3 | 831 on 8, 20.3, 1.3 |
| largest | 7,710 on 71, 82.3, 1.2 | 4,750 on 15, 36.0, 2.2 | 3,210 on 8, 23.2, 1.2 |

Extraction itself is 0.5 ms at most. A second run gave 47 to 57 ms for the vme-wren p95.

The times are upper bounds: the timed rebuild took whole symbols, so it processed more item instances than the closure has (vme-wren p50 434 against 174, p75 4,167 against 1,776, p95 8,108 against 4,634; jetson p75 and p95 5,554 against 3,496). The factors against the full rebuild are lower bounds. No part of the full build's time has been attributed to power nets by this run.

Orchestrator's ruling (2026-12-07): no identity rewrite; make the full rebuild itself cheap instead (target vme-wren under 20 ms).

In the app the net rebuild runs off the frame thread (`engine_away.rs` `Shown::prepare`), so what it buys is the time until net names, colours and dangling markers follow an edit: today `sheet_nets` (graph, classes, per item) plus the sheet scene.

Stable identity across edits, needed before any of this: the graph names an item by its index in a table built from the screen order (`ItemId`), and `Subgraph::items`, `drivers`, `connected` hold those indexes. A maintained graph must key them by (screen, uuid, sub) with a free list, so that an edit changes only the entries of the edited items. That changes `items.rs`, `graph.rs`, `propagate.rs`, `drivers.rs`, `erc_checks.rs` and every reader of `ItemId`.

## Wave 2: sheet scenes kept for a revisit (2026-12-07)

`shell/sheets/visited.rs`: a sheet reached by navigation (`go_to_sheet`, back, forward) is kept as it was built (the scene shares its buffers, `SheetLayers::reissue` gives each revisit a new scene id), with the item, sub-item and group tables. Key: sheet instance, engine revision, build zoom, colours, `EeschemaSettings`. Every other `rebuild_sheet` call (edit, marker, highlight, operating point, preference) forgets all of them, and a new `Sheets` starts empty. At most 200,000 primitives are kept, the most recent first.

One change of behaviour: a sheet reached by navigation is now painted for the zoom of its fit view, not for the zoom of the sheet that was left (page limit line, highlight shadows, group tabs, operating point text follow the build zoom). That also removes the second build that a sheet with a named group had after each navigation.

| Measure | before | after |
| --- | --- | --- |
| PC, debug app test, jetson (15 sheets), `go_to_sheet` median / max | 152.8 / 246.0 ms (build) | 2.8 / 5.7 ms (revisit) |
| same, vme-wren (73) | 25.4 / 138.8 ms | 0.95 / 4.7 ms |
| same, pic_programmer (2), complex_hierarchy (3), median | 50.0, 23.9 ms | 0.35, 1.3 ms |
| Mac, perf, `build_sheet_scene` against a scene clone, median / max (render only) | vme-wren 2.4 / 12.4, jetson 11.3 / 23.3 ms | 0.01 / 0.05 ms |
| memory if every sheet were kept (Mac footprint) | | vme-wren +43 MB (1.03 M primitives), jetson +122 MB (0.54 M), video +12 MB |

The limit of 200,000 primitives holds about 5 jetson sheets (about 45 MB, estimated from the line above) or about 14 vme-wren sheets (about 9 MB). The release-profile app time of a revisit was not measured.

Gates: app test `a_revisited_sheet_is_the_sheet_that_a_build_gives_and_an_edit_or_a_rebuild_forgets_it` (every sheet of the four projects: drawn digest, handle tables, sub-items, page size and build zoom of a revisit equal those of a build; after a delete the shown sheet equals a build). Whole app suite on the PC: 1,895 passed, 36 ignored, 1 failed, the known `board_display_tests::the_board_draws_the_drawing_sheet_that_the_project_names_with_the_file_name_variable` (os error 32), which passes alone.

## Wave 2: root sheet first at open (measured 2026-12-07, not built)

A project with a board opens on the board view (`shell/mod.rs` `install`: `View::Board` when a board is drawn), so no sheet is on screen at open. The schematic load runs beside the board load in `Engine::open_early` and ends long before it. Mac, perf, loaded (load average about 20), `open_times open` with `KELVIN_OPEN_TRACE=1`, times from `engine open: start`:

| project | schematic loaded | board parsed | engine open done |
| --- | ---: | ---: | ---: |
| vme-wren | 180 ms | 262 ms | 934 ms |
| jetson | 56 ms | 188 ms | 544 ms |

`Sheets::new` runs in the early hook beside the board connectivity, and the first sheet scene is built beside the board upload. PC, release app of `5f4439333`, three runs each: first sheet scene 41 to 83 ms against board scene 55 to 95 ms (jetson), 45 to 56 ms against 258 to 321 ms (vme-wren). Loading the sub-sheets after the root would take 0 ms off the open of either project. It could only matter for a schematic opened without a board, where the app would have to show a document whose hierarchy is not complete (navigation, nets, ERC and cross-probe all read it). Not built.

## Sheet painter zoom (orchestrator ruling 2, `71498a2a2`)

The app gave the painter `1 / (zoom * 100)` for the schematic units of one pixel; the sheet scene's world unit is the schematic internal unit, so the value was 100 times too small. It is now `1 / (zoom * pixels_per_point)`: units per device pixel, which is what KiCad's `GetScreenWorldMatrix().GetScale()` holds (`m_screenSize = GetNativePixelSize()`). Checked against KiCad's source (no KiCad window is possible here, and `kicad-cli` draws no selection, group or operating point): `getShadowWidth`, the group name size and `getOperatingPointTextSize` of `eeschema/sch_painter.cpp` are the formulas that Kelvin's painter ports; the defaults 3 and 2 mils match `eeschema_settings.cpp`. At the fit view of an A4 sheet at 1400x900 (2,450 units per pixel): selection shadow 0.81 mm (was 0.08), group name 1.18 mm (was 0.2), operating point text 1.57 mm (was 0.43). The page border is `DS_PAINTER::DrawBorder` with the default pen width 0, a hairline at every zoom (was a width of one pixel at the build zoom). A highlighted net now counts as zoom dependent, so its shadows repaint when the zoom settles.

Snapshots (Mac, `~/kelvin-build/tmp-pf-sch/snaps/`, before = old value, after = new): `pair-groups.png` (the name of the group appears in its tab), `pair-gnd.png` (highlight shadows on the GND junctions), `pic-before.png` / `pic-after.png` (operating point text on every wire and pin at the fit view). Made with a temporary switch in `sch_snap`.

## Sheet switch keeps the view as KiCad does (ruling 3, `71498a2a2`)

KiCad 10.0.8 (`SCH_NAVIGATE_TOOL::changeSheet`, `SCH_EDIT_FRAME::DisplayCurrentSheet`): the zoom is stored in the screen that is left, the scroll center on every paint; a screen not seen before is fitted, a seen one comes back with its zoom and center. The view belongs to the screen (the file), so two instances of one file share it. Kelvin fitted on every switch; it now does what KiCad does (`Sheets::views`, keyed by the screen's file, carried over an edit). A sheet switch no longer moves the board view when it happens while the board is shown. The kept scene is used at any zoom unless the sheet is zoom dependent, then only at the zoom it was painted for; the view lands the same with or without it.

## Attempt 1 on the full rebuild (`418b45c2c`)

Shared name pointers are copied only when they differ (the finish stage copies every driver connection into every item twice), no pin list per default net name, driver names borrowed in the candidate sort, library names kept per symbol (the lookup built a key string each time), no copy of the item set of each subgraph, bus parsers return at once without `[` or `{`. Mac, load average about 50, `/usr/bin/time -l`, per rebuild (item table plus graph, 20 rebuilds minus 1, best of 3):

| board | instructions M | cycles M | best wall ms |
| --- | --- | --- | --- |
| vme-wren | 1,033 to 853 | 323 to 292 | 163 to 145 |
| jetson | 602 to 480 | 191 to 160 | 137 to 73 (load noise, read the cycles) |
| video | 242 to 194 | 70 to 62 | 30 to 26 |

So 10 to 16 % of the cycles. Netlist (`kicadxml`) and ERC (JSON) of 193 corpus roots equal to the base binary, 386 of 386, with the same scratch path for both. The orchestrator's interned name ids were not done: they change the type of every connection name at about 300 readers, and what they would save beyond this is not measured.

The target of 20 ms is not reached and is not in reach of this kind of change.

## Review fixes (critic c-sch on `1823a2306`, `f68d108de`)

Review: `~/kelvin-build/critic/pf-sch.md`. Each fix has a test in `sheets/visited_tests.rs`.

| Finding | Fix |
| --- | --- |
| Operating-point voltages drawn on short wires when zoomed out | `SCH_LINE::ViewGetLOD` ported: a wire with a height shows only if 5 mm / height < view scale, a horizontal one if 15 mm / width < view scale, a zero length one never, all others when printing. View scale = 1 / (units per pixel x 91 dpi x 1e-7 / 0.0254). KiCad also multiplies by `appearance.zoom_correction_factor` (default 1); no Kelvin canvas applies it, this one neither |
| A sheet left during a camera flight came back mid-flight | the stored view is the destination of the flight |
| A display scale change did not repaint a zoom-dependent sheet | the repaint check compares the scale too |
| Open sheet removed (undo): the root took its view | the root gets its own stored view, or is fitted |
| A zoom repaint dropped every kept sheet scene | a zoom repaint no longer forgets them; every other rebuild still does |

Snapshot, operating points on pic_programmer root, before above and after below: `~/kelvin-build/tmp-pf-sch/snaps/pair-op-lod.png`.

## An edit shows its sheet before the net rebuild (branch `t3/pf-sch-edit-first-frame`)

An edit on the command thread built the nets of every sheet (`Sheets::new`) before the new sheet scene. Now the net build runs on a second thread (same stack size), and meanwhile the command thread paints the open sheet with the nets, highlight, operating points and markers that it had, applies the selection, sends that scene to the frame thread and wakes it. The settled scene is built as before, from the new nets, and replaces it. Rune holds all input and views while the engine is away, and still draws the canvas. No early scene when the open sheet is not at the same place in the hierarchy, or on the board view, or with an agent proposal open. Items that are new in the edit have the default net style until the nets land.

PC, optimized (`perf`) test build, headless runtime, rotate of one symbol on the busiest sheet, 9 times, median ms from the key to the new sheet scene on the canvas (one frame of presentation not included). The machine was shared with other builds and the two builds ran 70 minutes apart, so read the ratios, not the digits:

| board | before: first new frame = settled | after: first new frame | after: settled | rotate command itself |
| --- | --- | --- | --- | --- |
| vme-wren | 326.6 | 26.6 | 242.8 | about 20 |
| jetson | 280.4 | 151.7 | 294.1 | about 120 |
| video | 125.8 | 63.3 | 113.2 | about 45 |
| complex_hierarchy | 16.2 | 8.2 | 12.9 | about 1.5 |

Before, vme-wren spent about 280 ms in `fresh_sheets` (the net build) of its 320 ms; jetson about 135 ms, and 120 ms in the command. A drag-move already showed the moved items at once (preview); for it the new part is the wires.

Next lever: the command itself on jetson (about 120 ms) and video (about 45 ms) is now most of the wait. Not profiled.

Test: `a_schematic_edit_shows_its_sheet_before_the_nets_and_ends_as_a_full_rebuild` (jetson, pic_programmer, complex_hierarchy: rotate, mirror, undo, delete, undo; the early scene differs from the one before, equals the settled one for rotate and mirror, and the settled one equals a full rebuild). Focused run on the PC, 2026-12-08: `engine_away_tests`, `sheets::visited`, `sheet_zoom_tests` 18 passed, 0 failed; comments 0 forbidden; reference tree clean. Not covered by the test: a drag-move with its preview, and a netclass-coloured net. No whole-corpus gate (rule "Gate tiers"); the change is in `crates/app` only.

## Closed

Lane closed on 2026-12-08 under the wind-down rule (`eecbc1090`). The painter zoom, the KiCad sheet view and the review fixes are in `v02` (`71498a2a2`, `f68d108de`). What is left is under "Later" and the row below.

## Rows for other work

| Row | Owner | State |
| --- | --- | --- |
| `appearance.zoom_correction_factor` is read and shown in Preferences but no canvas applies it (KiCad multiplies the world scale by it; the default 1.0 gives KiCad's output). Seen at the operating-point level of detail | settings work | not code now (orchestrator, 2026-12-08); no deviation entry |

## Where the time is now, and what remains

`sch erc` on vme-wren, Mac, quiet: about 340 ms against 351 to 440 ms for the start commit on the same machine; on the PC the stage sum fell from 1,321 to 811 ms (head3). Stages: parse about 47 ms (all files in parallel), load fix-ups 20, graph about 112, ERC checks about 110, report.

## Later (rule "When to stop")

| Item | Measured gain | Size of the change |
| --- | --- | --- |
| Item connectivity of the sheets in parallel (attempt 2) | at most about 20 ms of a 90 ms rebuild on vme-wren (the stage is 27 ms and its writes to connections, neighbour lists and item order must stay serial); the rebuild runs off the frame thread | the item pass split into a read part and an apply part, about 200 lines in `graph.rs`; not contained |
| Maintained graph with stable item identity (wave 3) | 2 to 3 times on a power net edit, 3 to 12 on the median | every `ItemId` user in items, graph, propagate, drivers, erc, plus KiCad's `Merge`; ruled out by the orchestrator |
| Interned connection names | not measured | the name type at about 300 readers |
| Power net edit: full connection rebuild on vme-wren under 20 ms (ruling 1) | about 100 ms engine time today, off the frame thread; the sheet now shows before it | the maintained graph above, or interned names plus a parallel item pass |
| The rotate command itself on jetson and video | about 120 and 45 ms of the wait for the first frame | not profiled |
| Root sheet first at open | 0 ms on a project with a board | a document with an incomplete hierarchy in the app |
| Scenes of sheets not yet visited built ahead | a first visit costs 2 to 23 ms (perf), above 16 ms only on the largest jetson sheets | a background builder with its own invalidation |
| 100 times on ERC or netlist from a one-shot process | the process must parse 21 MB (47 ms on all cores) and build the graph once | a session that keeps the graph |

## Gates

Pixels (Mac, `sch_snap --nets --intersheet-refs`, 1200x850, base `40bf0f290` against head `d35040d02`): every sheet of complex_hierarchy, pic_programmer, video, jetson and vme-wren, 101 renders, 0 differ, 0 failed (the PNG files are byte-identical).

Netlist (`kicadxml`) and ERC (JSON), 193 corpus roots, head `d35040d02` against base: 386 of 386 equal (generated uuids renamed).

PC gates (2026-12-07). `d8b3a1471` is the merged head with `v02`; `6fcb5a11d` is the last code commit. Corpus note: between 17:12 and 17:50 the old untracked entries `demos/interf_u/probe/` and `demos/pic_programmer/Blocks.kicad_blocks/` left the PC reference, so one schematic fewer is counted after that (the base binary gives 767/349/3 and 689/0/0/2 on the same day, proven by `gates-base-today`).

| gate | base `40bf0f290` | `1d422b989` | `d8b3a1471` | `6fcb5a11d` |
| --- | --- | --- | --- | --- |
| roundtrip (identical / legacy / failed) | 768/349/3 | 768/349/3 | 767/349/3 | |
| sch-roundtrip (identical / different / error / newer) | 690/0/0/2 | 690/0/0/2 | 689/0/0/2 | 689/0/0/2 |
| erc-compare (equal / pointer order / different / known) | 361/61/0/1 | 361/61/0/1 | 361/61/0/1 | 360/61/0/1 |
| oracle erc (stored / refused / failed) | 423/2/0 | 423/2/0 | | |
| netlist-compare, kicadsexpr (equal / different) | 240/0 | 240/0 | 240/0 | 239/0 |
| netlist-compare, spice | 236/0 | 236/0 | 236/0 | 235/0 |
| plot-compare svg | 433 equal | 433 equal | 433 equal | |
| cli-jobs-compare "sch erc" (equal / order only / different, of 78) | 61/2/15 | 76/2/0 | 76/2/0 | |
| cli-jobs-compare "sch export" (equal / different, of 351) | 291/60 | 351/0 | 351/0 | |
| comments | 0 forbidden | 0 forbidden | 0 forbidden | 0 forbidden |

The 15 and 60 differences of the base run in the CLI job gates are not explained by this lane's code (the base ran while other lanes shared the folder); later runs have 0.

Mac: `cargo test -p kelvin-engine --lib -- sim:: sch::` 263 passed, 0 failed. `cargo check -p kelvin-app` passed on the PC at `1d422b989`.

PC A/B, base against `6fcb5a11d`, 9 alternating rounds, 2 to 4 rustc processes on the machine (best wall seconds / peak MB):

| board | erc | netlist | bom | pdf | svg |
| --- | --- | --- | --- | --- | --- |
| vme-wren | 0.630 / 198 to 0.432 / 179 | 0.632 / 276 to 0.536 / 262 | 0.740 / 199 to 0.636 / 180 | 0.904 / 198 to 0.776 / 180 | 0.786 to 0.714 (re-run; 1.122 to 0.975) |
| jetson | 0.295 to 0.262 | 0.295 to 0.266 | 0.305 to 0.276 | 0.721 to 0.668 | 0.613 to 0.564 |
| video | 0.105 to 0.099 | 0.101 to 0.098 | 0.077 to 0.073 | 0.146 to 0.134 | 0.140 to 0.141 |
| complex_hierarchy | 0.035 to 0.034 | 0.034 to 0.031 | 0.073 to 0.071 | 0.061 to 0.059 | 0.056 to 0.055 |

Outputs of the five jobs on five projects, base against `6fcb5a11d`: 121 files equal, 0 different.

Later heads. `86f6982f9` (merge of `v02`, wave 2 sheet cache) and `418b45c2c` (painter zoom, sheet view, attempt 1), PC, 2026-12-07 and 2026-12-08:

| gate | `86f6982f9` | `418b45c2c` |
| --- | --- | --- |
| roundtrip | 767/349/3 | not run (no file writer changed) |
| sch-roundtrip | 689/0/0/2 | 689/0/0/2 |
| erc-compare | 360/61/0/1 | 360/61/0/1 |
| netlist-compare, all formats (spice) | 239/0 (235/0) | 239/0 (235/0) |
| plot-compare svg | 433 equal | 433 equal |
| cli-jobs-compare "sch erc" (of 78) | 76/2/0 | 76/2/0 |
| cli-jobs-compare "sch export" (of 351) | 351/0 | 351/0 |
| comments | 0 forbidden | 0 forbidden |
| `kelvin-engine` `sim:: sch::` tests | | 263 passed, 0 failed |
| app suite | 1,932 passed, 0 failed, 40 ignored | at `71498a2a2`: 1,933 passed, 1 failed (`a_save_that_finds_the_backup_still_running_says_so_and_saves_when_it_is_ready`, a timing test; it passed alone) |

`f68d108de` (review fixes), 2026-12-08: app suite 1,935 passed, 4 failed, 40 ignored (PC); the four (two `attach` tests with a Windows file lock at cleanup, two backup timeouts) passed run alone, 4 of 4. plot-compare svg 433 equal; comments 0 forbidden; Mac sheet renders against `1823a2306`, 101 sheets by path, 0 differ, 0 failed, 101 distinct images. The plot gate ran with the `xtask` binary of `418b45c2c`: no source of `engine` or `xtask` changed since. Netlist, ERC, sch-roundtrip and CLI job gates not re-run for the same reason.

Reference tree clean after both. Mac sheet renders, 101 of 101 equal, at `86f6982f9` and again with the hairline page border of `71498a2a2`.

## For another lane

- pf-exports: `load_trees` and `recalculate` run inside every netlist/BOM/PDF/SVG job as well; the parse prefetch helps all of them.

## What a reviewer should attack first

1. `prefetch_descendants` (`hierarchy.rs`): the order in which screens are pushed is still the old depth-first one; the prefetch only fills a map. Test: `the_prefetched_sub_sheets_load_the_same_schematic_as_reading_them_one_after_another` (random uuids masked).
2. `SymbolsBefore`/`changed_symbols`: same comparison as before on a snapshot taken at the same point.
3. `migration_touches`: the list of twelve field names must cover every field that `migrate_sim_model` reads.
4. `Sheets::keep_visit`/`revisit` (`sheets/visited.rs`): everything that a sheet scene depends on must be in `VisitKey` or call `forget_visits`.
5. `Design::lib_symbol` (`design.rs`): the kept library names are keyed by the address of the symbol; the design borrows the schematic, so a symbol cannot move while the map lives.
6. `update_item_connections` (`propagate.rs`): the item set of the subgraph is taken out and put back; nothing in between may read it.
7. `arrive_at_sheet`: the painter zoom and the stored view of a screen that two sheet instances share.
