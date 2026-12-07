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

Script: `~/kelvin-build/tmp-pf-sch/determinism.py <kelvin> <runs> <dirs...>` (netlist and ERC, hash per case, masks dates and uuids).

## Gates

(filled after each wave)

## For another lane

- pf-exports: `load_trees` and `recalculate` run inside every netlist/BOM/PDF/SVG job as well; the parse prefetch helps all of them.

## What a reviewer should attack first

1. `prefetch_descendants` (`hierarchy.rs`): the order in which screens are pushed is still the old depth-first one; the prefetch only fills a map. Test: `the_prefetched_sub_sheets_load_the_same_schematic_as_reading_them_one_after_another` (random uuids masked).
2. `SymbolsBefore`/`changed_symbols`: same comparison as before on a snapshot taken at the same point.
3. `migration_touches`: the list of twelve field names must cover every field that `migrate_sim_model` reads.
