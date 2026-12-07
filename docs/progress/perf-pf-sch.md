# Performance lane pf-sch

Branch `t3/pf-sch-schematic-performance`, worktree link `~/Honey/kelvin-wt/pf-sch`, PC build directory `D:/kelvin/build/target-v02-pf-sch`, profile `perf`. Starting commit: the merge of `t3/pf-exports-perf` into `v02` (`40bf0f290`). Baseline binaries of that commit: `D:/kelvin/build/pf-sch-base/{kelvin,xtask}.exe`.

Design under test: `~/kelvin-build/perf/neon2/sch.md` (every number in it unverified until a row below says otherwise).

Scope: `crates/engine/src/sch/` except `plot/` and `netlist/` writers, `crates/render/src/sch/`, schematic parts of `crates/app/src/shell/`, `lib_read.rs`, `annotate.rs`.

## Trace

`KELVIN_OPEN_TRACE=1` prints `trace <ms> cpu <ms> <thread> <label>` lines (`kelvin_engine::trace::mark`): `erc:` and `netlist:` stages are marked.

## Plan and state

| Step | State |
| --- | --- |
| Baseline gates and timings on the starting commit | building |
| Wave 1: `screen_load_trees` clones; `insert_symbol`; `label_dangling` grid; `ids_of_screen`; `Dangling`/`sub_items` cache; `RefDesTracker` index; hash-indexed propagation | in progress (see findings) |
| Wave 2: cached sheet scenes, root-first open, `LibSymbol` sharing | not started |
| Wave 3: maintained graph and ERC (design note first) | not started |

## Findings (lead, verdict, measurement, commit)

| Lead | Verdict | Measurement | Commit |
| --- | --- | --- | --- |

## Gates

## For another lane

## What a reviewer should attack first
