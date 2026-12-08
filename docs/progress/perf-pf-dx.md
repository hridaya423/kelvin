# Lane pf-dx: developer loop (campaign of 2026-12-06)

## Closing (2026-12-07, lane closed by the orchestrator)

**Action still open: the incremental gain reaches no lane yet.** `~/kelvin-build/pc-sh` (line 45) and `~/kelvin-build/lane-cargo` (line 41) still export `CARGO_INCREMENTAL=0`. On the PC a lane can opt in today by starting its command with `export CARGO_INCREMENTAL=1;`. On the Mac `lane-cargo` overwrites the variable; `CARGO_INCREMENTAL=${CARGO_INCREMENTAL:-0}` would allow the same.

### Achieved

| What | Before | After | State |
| --- | ---: | ---: | --- |
| one small engine edit to a focused test, PC, CPU | 362 s | 37 to 47 s | measured with incremental on; not on by default (above) |
| cold `cargo check --workspace --all-targets`, CPU | 1,639 s | 870 to 1,049 s | needs the held workspace-hack and `opt-level` changes |
| link of the engine test program (no `.pdb`) | 39.7 s | 3.5 s | in `v02` (`6544c697f`) |
| `cargo metadata` under a cold cargo home | 442 s wall | 3.3 s warm | `warm-cargo-home.py` runs in `pc-sh` |
| lane lock and build queue across the two Git installs | second call took the lock | refused | in `pc-sh` and the cargo wrapper |
| a new lane seeded by hard links | 381 units, 870 CPU s | 21 units, 323 CPU s, 448 MB own disk | script only; no wrapper calls it |
| name-and-age pruning of build folders | deleted live files | removed from `pc-sh` | `lane-cargo` still runs `prune-targets` |

Not reached: engine edit to test in 10 s, app edit in 20 s, engine suite 60 s, app suite 120 s, build directory under 3 GB.

### The floor and what breaks it

With the engine as one crate, one small edit costs 37 to 47 CPU s incremental. Real commits cost more (below). Only a smaller crate lowers that. `scripts/engine-graph.py` with `scripts/engine-cut.txt` shows that the investigator's 43-crate cut is one cycle (886 upward references in 52 crate pairs), mostly the command crates using `Engine` and `impl Engine` blocks outside it. Below the main cycle, counted at two-level module granularity, lie 107 K of 482 K lines and 13.8 of 56 MB of generated code. `geom` is 25 K lines and 2.7 MB of that. No other module group there exceeds 2 % of the engine's lines; by code the largest are the closed parts of `pcb` (4.1 %) and `settings` (2.4 %). The cut moves to after the campaign. Order: the types of `core/mod.rs` down, the `impl Engine` methods to free functions inside the engine, the `pcb` back references, then crates.

Unfinished start: `t3/pf-dx-split` (`ad88c53fa`) moves `geom` into `crates/geom` on `v02` `c6d20372d` and makes the engine source hash cover path dependencies. Not compiled. `t3/pf-dx-leaf` (older base) moved `geom` and `zint`; there `check -p kelvin-engine --all-targets` passed and `kelvin-geom` ran 284 tests, 0 failed. No before and after edit-loop time was obtained: the Mac baseline was stopped during its second round (one non-incremental engine test rebuild took 200 CPU s, 383 s wall, load 44).

### The DLL limit

The engine's rlib alone defines 266,123 public symbols on the PC; a DLL exports at most 65,535. That is an upper bound on a DLL's exports, and the real `--crate-type dylib` link was never run. Dropped.

### Incremental replay, stopped at 13 of 50 edits

`cargo test -p kelvin-engine --lib --no-run`, `CARGO_INCREMENTAL=1`, one commit of `t3/drc-candidate` after another, all builds green.

| | value |
| --- | ---: |
| cold build, CPU | 1,242 s |
| per commit, CPU: min / median / max | 118 / 161 / 241 s |
| `incremental` folder after edit 1 to 13 | 3.15 to 3.29 GB |
| whole build directory | 4.0 to 4.15 GB |

The folder is flat from the first edit on. The same commits without incremental were not measured, so the saving on real commits is unknown; the 362 to 40 CPU s figure is for one-line edits. Proposal: incremental on for the lanes in an engine edit loop, about 3.3 GB each (twelve lanes: 40 GB; drive D had 16 to 64 GB free on 2026-12-07), off for gate runners.

### Branches

- `t3/pf-dx-merge`: the part to merge, on `v02` `02a3921c7`: wgpu's Vulkan backend on Linux only (`cargo tree -i ash`: gone for the Windows target, present for Linux, `Cargo.lock` unchanged; `check -p kelvin-render -p kelvin-app --all-targets` passed on the Mac; not compiled on Windows at this head), `docs/building.md`, the measuring scripts and this file. `seed-target.py`, `test-seed-links.py` and `hack-gen.py` stay behind: nothing calls them.
- `t3/perf-dx-build-loop`: the full record, including the held changes (workspace-hack, host `opt-level`, portable `.cargo/config.toml` with `scripts/machines/windows-pc.toml`) and `scripts/prune-target.py`, which deletes live files and must not be installed.

Scope: build scripts, `.cargo/config.toml`, root `Cargo.toml`, test plumbing, build docs. Machine: Windows PC (i9-13900K, 32 logical processors, loaded by up to 9 cargo processes: wall times are indicative, CPU seconds come from `scripts/cpu-time.py`, a job-object meter). Disk for every number: build directory on drive D (hard disk) unless stated.

## Method

- `scripts/cpu-time.py -- <command>` prints wall, user+kernel CPU seconds of the whole process tree and peak job memory, and appends a JSON line to `$KELVIN_CPU_LOG`.
- Long runs: `pc-sh` call in a local background shell (a `nohup` job on the PC dies when the ssh session ends: rustc children fail with `STATUS_DLL_INIT_FAILED`).

## Baseline (head 616d03d6b)

Cold `cargo check --workspace --all-targets --timings`, empty build directory on drive D, `CARGO_INCREMENTAL=0` (the setting of `pc-sh`), PC loaded by other lanes (wall is indicative):

| Measure | Value | Source |
| --- | ---: | --- |
| wall | 359 s | `cpu-time.py` |
| CPU (user 1508 + kernel 131) | 1,639 s | `cpu-time.py` job object |
| processes started | 871 | same |
| peak memory of the whole job | 10.4 GB | same |
| units | 582 (381 crate versions) | `cargo-timing.html` |
| `kelvin-engine` check, lib / lib test | 118.8 s / 165.2 s (one thread each: rustc front end) | timings |
| `kelvin-app` check, bin / bin test | 34.1 s / 57.1 s | timings |
| host-only crates (proc macros, build dependencies) compiled in full | 61 crates, 1,057 s of unit time | timings, `syn` x3 = 277 s |
| build script compiles / runs | 63 / 63 units, 227 s / 241 s | timings |

## Findings

### F1 host crates compile at opt-level 2 with debug assertions (measured)

`[profile.dev.package."*"] opt-level = 2` also applies to proc macros, build scripts and their dependencies, and `[profile.dev.build-override]` does not beat it: a probe with `build-override opt-level = 0` still printed `opt-level=2` for `syn`, `proc_macro2` and `regex_syntax` (`cargo check -p kelvin-api -v` on the PC, probe script in this lane's history). 61 host-only crates took 1,057 s of the 2,896 s of unit time of the cold check.

### F2 the engine module graph is one cycle (computed)

Analysis of `use crate::<module>` in non-test code: 29 of 53 top-level modules (487,420 of 541,410 lines, 90 %) form one strongly connected component (`core`, `pcb`, `import`, `sch`, `router`, `sim`, `project`, `vcs`, `properties`, `plot`, `specctra`, `ax`, `settings`, `calc`, `fab`, `parts`, `import_gfx`, `gerber`, `jobs`, `action`, ...). The acyclic rest is 50,357 lines in 24 modules (`geom` 29 K, `zint` 3.9 K, `sexpr`, `font`, `libeval`, `text_eval`, ...). A split along module boundaries can lift out at most 9 % of the lines (`geom` first); the other 90 % need the cycles cut (`core` -> `pcb` 1,028 references and `pcb` -> `core` 7, `pcb` <-> `sch`, `import` -> `core` 22) before any crate boundary exists. The front end of the engine is 119 s (lib) and 165 s (lib test) on one thread, so a real split would pay (about 4 x on the wall of a non-incremental build), but it is a refactor of the model, not a lane-sized change. Plan only.

### F3 `pdf-extract` is not test-only (refuted)

`crates/engine/src/parts/datasheet/text.rs` uses it in the datasheet reader that `kelvin-plugins` calls.

### F4 `#[global_allocator]` in one example (refuted for DX)

`crates/engine/examples/board_mem.rs` is the memory probe's counting allocator; no product binary sets one (memory lane's matter).

### F5 the lane scripts build the engine without incremental compilation (measured)

`pc-sh` and `lane-cargo` export `CARGO_INCREMENTAL=0` (to save disk). Engine edit (one `pub fn` appended to `geom/mod.rs`) to the result of `cargo test -p kelvin-engine --lib -- geom::tests::test_circle`, PC loaded, drive D:

| Mode | wall | CPU | peak memory |
| --- | ---: | ---: | ---: |
| `CARGO_INCREMENTAL=0` (what every lane pays today) | 283 s, 461 s | 362 s, 362 s | 9.0 GB |
| `CARGO_INCREMENTAL=1`, edit 1/2/3 | 81 s, 91 s, 77 s | 45 s, 54 s, 55 s | 6.3 GB |
| test run alone (nothing to build) | 1.7 s | 1.4 s | 0.09 GB |

The cold test build of the engine lib (`--no-run`, no incremental): 554 s wall, 1,074 CPU s, 8.2 GB. The incremental directory of the engine test variant is 2.9 GB.

### F6 where an incremental engine edit goes (measured, `-Ztime-passes`, RUSTC_BOOTSTRAP=1, body edit in `kiid.rs`, PC loaded)

Total 127.6 s of rustc wall: `run_linker` 39.7 s (MSVC `link.exe`; the exe and its pdb), `codegen_crate` 24.3 s (LLVM passes 14.9 s), `macro_expand_crate` 21.2 s (not incremental), `incr_comp_garbage_collect_session_directories` 9.0 s, `serialize_dep_graph` 7.3 s, `incr_comp_persist_result_cache` 6.3 s, the rest under 5 s each (type check 2.6 s, borrow check 1.3 s). CPU of the whole `cargo rustc` is 43 s.

### F7 one feature set per crate: `kelvin-workspace-hack` (measured)

`cargo test -p kelvin-engine`, `cargo check -p kelvin-app` and `cargo check --workspace` gave the dependencies of the engine different features (computed from `cargo build --unit-graph`, 14 crates in the closure of the engine alone: `bytemuck`, `image` (`ico`, `webp`), `log`, `num-traits`, `read-fonts`, `regex-automata`, `slotmap`, `smallvec`, `syn`, `windows-sys`, `zerocopy`, ...). Cargo hashes the features of every dependency into the metadata of the crate, so the engine (547 MB `.rlib` in debug) was built once per selection: three copies in one build directory, 1.64 GB, and a full engine build whenever a lane alternates between `-p kelvin-engine` and a build of the app. `resolver.feature-unification = "workspace"` is still unstable in cargo 1.99.1 (`-Zfeature-unification`), so the stable answer is the one `cargo-hakari` generates: a crate that lists each diverging dependency with the union of its features and that every member depends on.

`crates/workspace-hack` (29 crates, generated by `scripts/hack-gen.py`; `--check` exits 1 and names the crate when a new dependency makes a selection diverge; it checks 8 members x build/test x Windows, macOS and Linux targets, Windows natively and the other two through `--target`).

Proof: after the cold check of the workspace, `cargo check -p kelvin-engine`, `-p kelvin-render`, `-p kelvin-app --all-targets` and `-p kelvin-engine --tests` each printed 0 `Checking` lines (fresh), 0.8 to 1.2 CPU s. Before, each of those selections recompiled the engine.

### F8 host crates at opt-level 0 and `strip = "debuginfo"` (measured)

61 host-only crates (proc macros and build dependencies that no target unit uses; list from the timing report, version-qualified for `toml_edit`, `hashbrown`, `itertools`, `foldhash`, `unicode-width`) get `opt-level = 0` through `[profile.dev.package]`. They never run in a shipped program. `[profile.dev] strip = "debuginfo"` does NOT drop the `.pdb` (measured: 82 MB `.pdb` next to the test exe after the change); `.cargo/config.toml` now passes `-C link-arg=/DEBUG:NONE` for `x86_64-pc-windows-msvc` instead (C2: no `.pdb` in `debug/deps`, build directory 4.75 GB with the incremental data). `strip` stays in the profile (harmless, and it is what removes symbols on Linux and macOS). Debug symbols for a crash: `RUSTFLAGS=" " cargo build` (an environment `RUSTFLAGS` replaces the config's flags).

| Cold run, same machine, empty build directory | before | after |
| --- | ---: | ---: |
| `cargo check --workspace --all-targets` CPU | 1,639 s | 1,049 s |
| same, wall (PC loaded) | 359 s | 396 s |
| same, peak memory | 10.4 GB | 9.7 GB |
| `cargo test -p kelvin-engine --lib --no-run` CPU | 1,074 s | 936 s (C1, F8 without the link flag) / 984 s (C2) |
| `cargo check --workspace --all-targets` CPU with F8 and `/DEBUG:NONE` (C2) | 1,639 s | 881 s (wall 292 s) |

Wall did not fall because the other lanes loaded the PC more during the second run; CPU is the number to compare. The check target is 820 CPU s (half) and, since 2026-12-06 14:55, 16 CPU s.

### F9 link: `/DEBUG:NONE` and `rust-lld` (measured, `-Ztime-passes`, engine test exe)

| Linker | `run_linker` | note |
| --- | ---: | --- |
| `link.exe`, `/DEBUG` (today, 84 MB `.pdb` per test exe) | 39.7 s | PC loaded, D: is a hard disk |
| `link.exe` `/DEBUG:NONE` | 3.5 s | no `.pdb` |
| `rust-lld` as `lld-link` (`-C linker=rust-lld.exe -C linker-flavor=lld-link`, `LIB` set by hand) | 5.4 s | needs the MSVC and SDK library paths in `LIB` |

`rust-lld` is not better than `link.exe` without a `.pdb` and needs machine paths, so it is not adopted. The engine test exe is 116 MB, the `.pdb` 83 to 93 MB; the whole build directory held 1.9 GB of `.pdb` files.

## For the orchestrator

1. `~/kelvin-build/pc-sh` (and `lane-cargo`): delete `CARGO_INCREMENTAL=0` from the exported line (`export CARGO_BUILD_JOBS=16 CARGO_INCREMENTAL=0 CARGO_HOME=...` becomes `export CARGO_BUILD_JOBS=16 CARGO_HOME=...`). The profile already says `incremental = true`. Every lane then pays 45 to 55 CPU s for an engine edit in place of 362 CPU s (measured: 283 s and 461 s wall against 77 to 91 s wall, same PC, same load).
2. Disk: I measured the *peak memory* of the rustc job (6.3 GB with incremental against 9.0 GB without: the incremental session holds only the changed part of the query graph, the whole-crate build holds all of it); that is RAM, not disk. Disk is what incremental adds: the engine test variant's incremental directory is 2.9 GB (measured with `du` after three edits), a second one for the engine lib and one for the app. The merge of F7 lowers the count of engine variants from three to one, F8 removes 1.9 GB of `.pdb`, so the net cost of incremental per lane build directory is small (see the table at the end of this file).
3. `prune-target-dir.py` and the build guard keep 2 engine incremental variants: with F7 only one exists, so the guard's limit stays safe.
4. Land order: F7 and F8 are in this lane's commits (Cargo.toml, `crates/workspace-hack`, `Cargo.lock` gains the one package, no version changes). Merge them before the scripts change, or at the same time.

## The cycle of the engine and the plan to break it (computed from `use crate::<module>` in non-test code; 53 top-level modules)

Greedy minimum feedback arc set (Eades, Lin, Smyth) over the module graph, weights = number of references. Order, users first and leaves last: `core`, `specctra`, `fab`, `ax`, `gerber`, `import`, `import_gfx`, `properties`, `router`, `action`, `parts`, `pcb`, `calc`, `vcs`, `sch`, `library`, `plot`, `sim`, `remote_provider`, `oauth`, `jobs`, `drawing_sheet`, `http_lib`, `database`, `design_block`, `settings`, `project`, `offline`, `font`, `text_eval`, `libeval`, `sexpr`, `atomic_file`, `geom`, `kiid`, ... With that order 49 module pairs point backwards (367 references in all). They are the edges to cut before any crate boundary can follow the order. The 12 heaviest hold 63 % of the references:

| Back edge (user -> used) | refs | what is used | cut |
| --- | ---: | --- | --- |
| `vcs` -> `pcb` | 55 | `Board`, `Drawing`, `Footprint`, `Zone`, `Pad`, `BoardTrack` (9 files) | `vcs` sits above `pcb` in the order: it is a user of the model. The edge is a forward edge if `vcs` is placed above `pcb` (the greedy order put `vcs` below `pcb` because `pcb` -> `vcs` is not an edge: the 55 are not a back edge once `vcs` is a service crate). Re-run with the layers fixed below. |
| `pcb` -> `properties` | 48 | `properties::ItemRef` x33 and `units::*` helpers (44 files) | move `ItemRef` and the unit-string helpers into the model crate, leave the property tables in `properties` |
| `sim` -> `sch` | 33 | `netlist::spice`, sort helpers, `lib_symbol::str_num_cmp_ignore_case` | `sim` is a service above `sch`; fix by layer, not by moving code |
| `ax` -> `core` | 23 | `Engine`, `Design`, `ArgDef` | `ax` becomes part of the top crate with `core` |
| `import` -> `core` | 22 | `pcb_item::move_footprint`, `pcb_transform::flip_item`, `sch_item::move_item` | move those editing primitives (about 1,000 lines) down into the model crate |
| `jobs` -> `pcb`, `jobs` -> `sch` | 28 | `export::jobs`, `Reporter`, `Footprint`, `build_connectivity` | `jobs` is a service above the model |
| `library` -> `pcb`/`sch`/`import` | 36 | `FieldId`, `FP_SMD`, `Pad`, `parse_footprint` | service above the model |
| `project` -> `settings` | 13 | `new_common_settings`, `new_kicad_settings`, `KELVIN_CONFIG_DIR` | one crate for `settings` and `project` |
| `sch` -> `pcb` | 9 | `overbar::convert_to_new_overbar_notation`, `point_editor`, `polyline::LineChain`, `shape::ArcMidData` | move `overbar`, `point_editor` shared types and `LineChain` to the base crate |
| `pcb` -> `core` | 7 | `pcb_item::move_footprint`, `move_text_box`, `pcb_transform::rotate_text_box`, `ReadScope`, `Args` | same primitives as `import` -> `core` |

Reading: the 29-module cycle is made of one model (`pcb`, `sch`, `settings`, `project`, about 155 K lines) and services that were written on top of it (`import` 78 K, `sim` 23 K, `router` 29 K, `vcs` 10 K, `properties` 9 K, `plot`, `fab`, `jobs`, `parts`, `library`, ...), plus `core` (107 K) that uses all of them. The services only look cyclic because five small groups of editing primitives and unit helpers (`move_*`, `flip_item`, `ItemRef`, `units`, `overbar`, `LineChain`) live in the wrong module. Moving about 3,000 lines of such primitives down turns the graph into four layers: base (`geom`, `sexpr`, `kiid`, `font`, `libeval`, `text_eval`, `zint`, ... 50 K) / model (`pcb`, `sch`, `settings`, `project`, ... 160 K) / services (`import`, `sim`, `router`, `vcs`, `properties`, `plot`, `fab`, `jobs`, `parts`, `library`, ... 230 K, one crate per service) / top (`core`, `ax` 115 K).

Bound on what it buys (measured scale, `-Ztime-passes`, incremental, body edit): the fixed part of an edit is the macro expansion of the crate (8 s CPU for 541 K lines, so about 15 ms per 1 K lines), the dependency graph and result cache serialization (13 s, about 25 ms per 1 K lines), codegen of the changed units and the link. An edit in a 10 K-line service crate then costs about 0.4 s of expansion and serialization plus its own codegen plus the link of the test exe; the link of a 116 MB test exe with `/DEBUG:NONE` is 3.5 s, so even a perfect split stops near 4 s until the test exe is smaller: tests of a service link only the crates below it (`import`'s tests: base + model + `import`, 40 MB). 0.5 s therefore needs: the small crate, no `.pdb`, `rust-lld` or an incremental link, and a test exe that is under about 10 MB. The measured floor of the crate that exists today for that purpose is in the table "Floor" below.

### F10 `.cargo/config.toml` is portable; machine paths moved out (measured)

The committed file holds only `KELVIN_OFFLINE`, the link flag and the aliases. Before: `target-dir` pointed to a file on drive C (a checkout on macOS or Linux got a folder named `C:` in the repository), `KELVIN_KICAD_CONFIG` and the other `[env]` entries gave a Mac a Windows path. The PC's values are in `scripts/machines/windows-pc.toml`, installed as `D:/kelvin/build/.cargo/config.toml`, the parent folder of every PC checkout (`v02-<lane>`): cargo reads the config of every parent folder. Proof (C2 run, committed config without the paths): `cargo test -p kelvin-engine --lib -- core::project_import_settings_tests` passed 12 tests that read `KELVIN_REF` (`test result: ok. 12 passed`). A Mac sets its values in `lane-cargo` as before (`KELVIN_REF`, `KICAD_CLI`, `KELVIN_ORACLE`, ...).

### F11 build scripts

`crates/engine/build.rs` hashed all of `src` (23 MB, 1,923 files) and started the Python build guard on every source edit (6.9 s in the cold check, `kelvin-engine build-script (run)`). It now reruns only when `src/pcb/model3d`, `src/geom`, `Cargo.lock`, `build.rs`, `Cargo.toml` or `KELVIN_BUILD_GUARD` change. The hash only keys the 3D mesh cache, so an edit elsewhere in the engine no longer invalidates the cache, which is a decision: the cache holds meshes made by `pcb/model3d` and `geom`. Consequence: the guard (`C:/kelvin-build/build-guard.py`: disk floor, slot count, stale-variant pruning) no longer runs before every engine build; `pc-sh` checks the same floors before every command. `crates/app/build.rs` declared nothing, so it ran on every edit of the app and started the guard; it now reruns on `build.rs` and `KELVIN_BUILD_GUARD` only. `crates/ax/build.rs` reruns on every commit (the commit hash is in the version text): left as is.

Ruling of 2026-12-07: the narrower engine hash is rejected and reverted; the build scripts on this branch are `v02`'s again (only the `.pdb` flag landed, `6544c697f`). Reason: `pcb/model3d/cache.rs` keys its disk cache on `KELVIN_ENGINE_SOURCE_HASH`, and the model loaders import `import/eagle/xml`, `pcb/export/idf_common` and `pcb/export/vrml`, which the three listed paths do not hold, so a loader change would have served stale meshes. My claim that the three paths cover what the cache depends on was wrong: I did not check the imports.

### F12 edit loop after F7 to F11 (measured, C2 run, PC loaded, `CARGO_INCREMENTAL=1`)

| Engine edit, then `cargo test -p kelvin-engine --lib -- geom::tests::test_circle` | wall | CPU |
| --- | ---: | ---: |
| start of the campaign, `CARGO_INCREMENTAL=0` | 283 s, 461 s | 362 s |
| incremental, before F7 to F11 (item added in `geom`) | 77 to 91 s | 45 to 55 s |
| incremental, after (item added in `geom`: reruns the build script) | 59 s, 94 s, 100 s | 38 s, 46 s, 37 s |
| incremental, after (body edit in `rc_tree.rs`) | 80 s, 85 s, 68 s | 47 s, 43 s, 36 s |

The link is gone from the CPU column (3.5 s), the rest is rustc itself: macro expansion of the whole crate (8 s CPU), query-graph serialization (up to 13 s), codegen of the changed units. That is the floor of one 541 K-line crate: about 40 CPU s per edit, whatever the linker. The 0.5 s target needs the crate to be split (see the plan above); nothing in a config file reaches it.

## Disk (orchestrator request of 2026-12-06 21:05)

### Part 1: what this lane owned, deleted (measured with `df`, drive D)

| | free on D | free on C |
| --- | ---: | ---: |
| before (my `target-v02-pf-dx`, three checkouts, `tmp-v02-pf-dx`) | 14,052 MB | 19,021 MB |
| after | 25,318 MB | 19,021 MB |

11.3 GB back on drive D. Nothing outside `pf-dx` names was touched.

### Part 2: every Kelvin build folder, from the real folders (`inspect_targets.py`, 2026-12-06 21:10, MB)

Every lane builds with `CARGO_INCREMENTAL=0`, so no folder holds an `incremental` directory today. "Older" is the part of `deps` that is not the newest artifact of its crate and kind.

| Folder | total | debug | perf | rlib + rmeta | exe + pdb + dll | build scripts | older in `deps` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| C: `target-v02-p014` | 5,706 | 4,146 | 1,555 | 4,539 | 1,076 | 75 | 1,429 |
| C: `target-v02-pf-ax` | 712 | 709 | 0 | 568 | 117 | 24 | 126 |
| C: `target-v02-pf-drc` | 1,947 | 0 | 1,942 | 1,555 | 362 | 24 | 332 |
| C: `target-v02-pf-edit` | 6,613 | 2,417 | 4,185 | 5,429 | 1,087 | 85 | 1,909 |
| C: `target-v02-pf-fill` | 2,963 | 728 | 2,226 | 2,280 | 624 | 49 | 543 |
| C: `target-v02-pf-open` | 5,794 | 0 | 5,790 | 4,893 | 829 | 63 | 3,204 |
| C: `target-v02-pf-router` | 3,771 | 1,948 | 1,813 | 2,991 | 721 | 49 | 582 |
| D: `target-v02-pf-ax` | 4,573 | 4,566 | 0 | 3,451 | 1,085 | 25 | 1,668 |
| D: `target-v02-pf-exports` | 3,338 | 347 | 2,981 | 2,625 | 664 | 40 | 1,129 |
| D: `target-v02-pf-fill2` | 658 | 654 | 0 | 438 | 191 | 25 | 80 |
| D: `target-v02-pf-mem` | 4,855 | 0 | 4,850 | 3,983 | 800 | 60 | 2,357 |
| D: `target-v02-pf-ux` | 4,398 | 4,391 | 0 | 3,232 | 1,099 | 60 | 1,009 |
| sum (12 folders) | 45,327 | 19,905 | 25,341 | 35,984 (79 %) | 8,655 (19 %) | 579 | 14,368 (32 %) |

Reading: `.rlib` + `.rmeta` are 79 % of the bytes. The `perf` profile is 56 % of the total, and in `pf-open` it is the only profile that exists (5.8 GB, 3.2 GB of it older variants of the same crates). 32 % of all bytes are older variants of a crate that a rebuild replaced and that cargo never deletes. The test and bin executables with their `.pdb` are 19 % (1.9 GB of `.pdb`, removed at the source by F8).

What a lane target must hold at rest: one profile (the one the lane's last command used; the second profile only if the lane alternates, and then only while it is in use), per crate the newest `.rlib` and `.rmeta` (the engine alone is 547 MB), the newest test program of each test target without `.pdb`, the build script outputs of the newest run, and the `incremental` directory of the profile in use (2.9 GB for the engine test variant; see Part 3). Nothing in `examples`, nothing from an idle profile.

### What `prune-target-dir.py` leaves behind

The script on the PC (`D:/kelvin/build/prune-target-dir.py`, run by `pc-sh` after every command) keeps the four newest files per crate and extension in `deps` and removes nothing else: it never touches an idle profile, `incremental`, `build` or `examples`, and it keeps four copies of every executable. On the 12 folders it leaves 14.4 GB of "older" files in `deps` (above), all of `perf` while a lane builds `debug`, and every test program and `.pdb`.

`scripts/prune-target.py` (this lane, replaces it; `prune-target.py <dir> [--dry-run] [--profile-hours 6] [--window-minutes 30]`): removes a profile directory idle for 6 h; in `deps` keeps per crate and kind the newest artifact plus those within 30 minutes of it (one cargo run writes every variant it needs inside that window), test programs, `.pdb`, `.dll`, `.lib` only the newest; per crate the newest `incremental` session and `build` output and those within the window; empties `examples`; counts hard links once. A removed artifact costs the rebuild of its unit and never a wrong result: cargo decides from `.fingerprint`.

Dry run of the fixed script on the folders as they were at 22:00 (nothing removed; sizes moved since 21:30 because the lanes kept building):

| Folder | before | after |
| --- | ---: | ---: |
| C: `p014` | 6.12 GB | 4.86 GB |
| C: `pf-edit` | 6.61 GB | 3.63 GB |
| C: `pf-open` | 5.63 GB | 3.35 GB |
| C: `pf-router` | 3.77 GB | 0.00 GB (both profiles idle for more than 6 h) |
| D: `pf-ax` | 4.55 GB | 4.15 GB |
| D: `pf-mem` | 5.33 GB | 2.64 GB |
| D: `pf-ux` | 4.51 GB | 3.56 GB |
| sum | 36.52 GB | 22.19 GB (14.3 GB back, 39 %) |

Correction (2026-12-07, measured on the Mac lanes `pf-exports` and `pf-open`): no rule built from file names and ages alone is safe. After a lane settled (`cargo check -p kelvin-engine` printed 0 recompiled crates, three times), `scripts/prune-target.py` removed live artifacts and the next check recompiled 13 crates; the old `prune-targets` of the Mac's `lane-cargo` (2 newest per name and extension) made it recompile 45, and through `lane-cargo` a lane never settles (63, 46, 32 crates compiled on three identical runs; run directly: 22, 0, 0). Live crates built hours apart share a name (`syn` 1/2/3, `thiserror` 1/2, host and target variants), so "newest" and "within 30 minutes" both delete live files. The 14.3 GB above is therefore an upper bound that contains live files, not a safe number.

What is safe: the live set comes from cargo. `cargo check --message-format=json` on a settled lane prints every artifact file of the selection (249, all `fresh`) in under a second. A pruner keeps the union of those lists for the lane's usual selections (check, test --no-run, build) and removes the rest of `deps` that is older than a few hours. Not built yet. Two errors of the first version that the PC test found are fixed in `prune-target.py` (a proc-macro `.dll` is not a program; `build/` and `examples/` hold live files of the units): they are the reason for this test, not proof of safety.

The old script removes 28 MB on the same folders (dry run of `items[4:]`). Change for the orchestrator: none yet; do not install `scripts/prune-target.py` (see the correction above). Profile settings in this lane's commits that shrink a folder at the source: workspace-hack (one engine variant per profile instead of three, 1.1 GB each), `/DEBUG:NONE` (no `.pdb`), Vulkan gated to Linux (`ash` and `wgpu-hal`'s Vulkan backend are not built on Windows or macOS; see the cold check below). The user's rule is `[profile.dev] debug = "line-tables-only"` with `[profile.dev.package."*"] debug = false`. The root file has `[profile.dev] debug = false` (no line tables for the workspace crates either), which is smaller than the rule and is what every number above was measured with; the cost of `line-tables-only` on the workspace crates is not yet measured (open item below).

### Part 3: incremental compilation, time gain beside disk cost (for the orchestrator's ruling)

| | `CARGO_INCREMENTAL=0` (today) | incremental on | source |
| --- | ---: | ---: | --- |
| engine edit to a focused test, CPU | 362 s | 37 to 47 s (F12) | `edit-loop.sh`, 3 edits each |
| same, wall (PC loaded) | 283 to 461 s | 59 to 100 s | same |
| same, peak memory of the rustc job | 9.0 GB (RAM) | 6.3 GB (RAM) | `cpu-time.py` |
| cold `cargo check --workspace --all-targets`, CPU | 881 s (C2, wall 292 s) | 1,019 s (V1, wall 1,031 s, PC loaded) | `cpu-time.py` |
| disk of that cold check | about 0.75 GB (`deps` only) | 2,775 MB: `deps` 747 + `incremental` 1,937 + `build` 87 | `du` of `target-v02-pf-dx` after V1 |
| disk of the engine test variant | 0 | +2.9 GB `incremental` (after three edits) | F5 |

Cost per lane build directory: +1.9 GB for a workspace check, +2.9 GB when the lane also builds the engine tests; only workspace members are incremental, so third-party crates add nothing. A lane that alternates `check`, `test` and `build --bin` holds about +5 GB at most. Against that, the same lane directories lose: the second and third engine variant (workspace-hack, 1.1 GB per profile), the `.pdb` files (1.9 GB over the 12 folders, `/DEBUG:NONE`) and, with `prune-target.py`, 40 % of what is left in the folders that exist today (14.3 GB of 35.7 GB). The measured size of one lane folder before and after is in the "Net" line below. Time gain: every engine edit of every lane pays 325 CPU s less (362 to about 40), which is the largest single item of the campaign; the 16 % more CPU of a cold check only occurs on a build directory that was empty.

Recommendation: incremental on, with `prune-target.py` in `pc-sh` and the floor of 15 GB on drive D unchanged. If drive C or D is short, a lane that holds no edit loop (a gate runner) may keep `CARGO_INCREMENTAL=0` per command; whether switching the flag rebuilds the workspace crates is not measured.

## The PC as the bottleneck (orchestrator request of 2026-12-07 07:01)

Measured at 06:58 and 07:21 with `Get-Counter` and a process snapshot: drive D (hard disk) average queue length 14.8 and 18.4 (max 28.8), % disk time 1,480 to 1,840, CPU 41 to 50 %, 23 to 27 GB RAM free, 41 rustc processes in 13 cargo trees; the oldest trees had used 8 to 59 CPU seconds in 90 to 115 minutes.

Package-cache lock: `$CARGO_HOME/.package-cache` was held exclusively (probed with `LockFileEx`); cargo holds it while it resolves. `cargo metadata --offline` that did not wait for any lock: 442 s wall, 2.5 CPU s. Resolution is only waiting for small files on the saturated disk. After reading those 1,337 files (39 MB, 107 s) the same command took 14.9 s, then 3.3 s. `scripts/warm-cargo-home.py` does that read before cargo, outside the lock (1.1 s, then 0.3 s when warm).

Slots: the disk is the limit, not CPU or RAM, so more builds at once add seek time. Recommended while builds are on D: 2 slots and `CARGO_BUILD_JOBS=8`; `run`, `xtask`, `ti`, `to` must take a slot too (`cargo xtask comments` ran 16 rustc outside the slots). A cold check alone against 1, 3 and 7 neighbours was not measurable: the machine never was quiet.

Lane lock: `kill -0` sees a bash of another ssh session of the same install (tested), `ps` lists processes from before the 06:06 change of the PortableGit folder. A real hole: between `mkdir $lock` and the write of `$lock/pid` a second call reads an empty owner, deletes the lock and takes it. The fix (as in the cargo slot wrapper: an owner-less lock younger than 2 minutes is held) is in `~/kelvin-build/pc-sh.pfdx.diff`.

Old PC prune: `D:/kelvin/build/prune-target-dir.py` (4 newest per name and extension) removed a live `libhashbrown-2e7d8cc84ecb2fec.rmeta` from this lane's target (fingerprint directory present, file gone), which made every lane seeded from it recompile it. The diff removes the prune from the `pc-sh` trailer.

### Fewer writes on drive D (orchestrator, 2026-12-07 08:50)

| Command | bytes for the engine |
| --- | --- |
| `cargo check -p kelvin-engine` | `rmeta` 62 MB (78 MB second variant) |
| `cargo build` | `rlib` 547 MB plus the object files |
| `cargo test --lib` | 116 MB program, `.pdb` 83 to 93 MB |

The `.pdb` is dropped by the build scripts now (`cargo:rustc-link-arg=/DEBUG:NONE` for msvc debug builds), not by `rustflags`: a `rustflags` change rebuilds every third-party unit of every lane, the build script does not. Verified on a throwaway crate on the PC (two `.pdb` files before, none after); the real workspace is not built with it yet. The same commit on top of `v02` is `c7819586d` (branch `t3/pf-dx-nopdb`). Merge the workspace-hack and the host `opt-level` changes only when the disk is quiet: each of them rebuilds dependencies once in every lane.

### Lane lock and slot queue across the two Git installs (2026-12-07 16:53)

The PC has two MSYS installs (`C:/PortableGit-2.56.1`, which `ssh win-pc` uses, and `C:/Program Files/Git`). Each has its own pid table: `kill -0` of a bash of the other install reports it dead (tested both directions; `tasklist` by Windows pid from `/proc/$$/winpid` sees both). Reproduction with the blocks cut out of the scripts, holder from the other install: old lane lock, second call exit 0 (takes the lock), new exit 76; old slot wrapper with one slot, second build started 13 s into the first, new started after it ended. A second hole, from reading: between `mkdir` and the pid write the lock has no owner and the old code takes it. Diffs: `~/kelvin-build/pc-sh.pfdx.diff`, `~/kelvin-build/pc-cargo-wrapper.pfdx.diff`. Which script of the 06:00 incident ran from which install is not known.

Also found: a Python `subprocess` call of `cargo` on the PC finds `cargo.exe` and not the bash wrapper, so it passes the queue (my own `cpu-time.py -- cargo` measurements did, until this day). `xtask` or a script that starts cargo from a program does too.

### Shared dependency cache by hard links (measured 2026-12-07 17:11 to 17:40, PC loaded)

`scripts/seed-target.py seed <base> <lane>` links third-party `.rlib .rmeta .dll .lib .exp`, copies `.d`, `.fingerprint` and `build`. Same `check --workspace --all-targets`, same hour:

| | units compiled | CPU | wall (includes the wait for a build slot) |
| --- | ---: | ---: | ---: |
| base, every unit rebuilt (a rustflags change had dirtied it) | 381 | 870 s | 727 s |
| fresh seeded lane with one engine edit | 21 | 323 s | 874 s |

The 21: nine workspace crates, the vendored path crates (`skrifa`, `wgpu-hal`, `earcut`, `rune`, `rune-kit`) and what depends on them. Disk of the lane: 2,531 MB, of which 448 MB are its own and the rest links into the base. Base after the lane: 1,548 files checked by sha256, 0 differ. Seeding took 2.5 minutes on the busy disk. `scripts/test-seed-links.py` on the PC: with `.d` copied, no build step writes through a link (edits of a library, a proc macro, a build script and a binary); with `.d` linked, the `.d` files do. A base must never be pruned by name: the old `prune-target-dir.py` removed 10 live `.rmeta` from it.

Not done: no `pc-sh` call seeds a lane yet; somebody must own a base per drive and refresh it after merges. Command for a new lane, run in its checkout before its first build: `python scripts/seed-target.py seed <base target> $CARGO_TARGET_DIR`.

### Verdicts on the investigator's design (`neon2/dx.md`), only what was tested

| Claim | Verdict | Number |
| --- | --- | --- |
| hard-link seeding from a base | changed | works; the seeded lane compiles 21 units and 323 CPU s, not 10 to 15 CPU s, because the engine and the vendored crates rebuild |
| `rustc` on Windows replaces `.rlib`/`.rmeta` rather than writing in place (its open point) | confirmed | link test, 5 edits |
| link all of `deps/*` | refuted for `.d` | dep-info is written in place |
| `unseed-dirty.py` is needed | refuted | no workspace artifact is shared, and rebuilt files are new files |
| under 0.5 GB of own bytes per lane | confirmed for a check | 448 MB, without incremental |
| `debug = false` does not remove the `.pdb`; `/DEBUG:NONE` does | confirmed | F9 |
| 43-crate split, dynamic test linking, LNK1189, opt-level inversion, `vtk` and `prost` cuts, test host | not tested | |

Toolchain pin: no `rust-toolchain.toml` in the repository; PC and Mac both run `rustc 1.99.1 (58cf8f9c3)` (the Mac also has a `stable` toolchain installed). Nothing changed.

Still open from the orchestrator's first order of work: gate run times under other profiles, incremental size after a day of edits, the engine split proof (LNK1189 link, test host prototype, waves).

## Round 2 (orchestrator rulings of 2026-12-07)

### (a) the four failing app tests on plain `v02` (`8f01300a1`, PC, debug, `cargo test`, 2026-12-07 18:13 to 19:39)

Alone (`--exact`, twice each): all four pass. Full suite (`cargo test -p kelvin-app --bin kelvin-app`): 1,891 passed, 2 failed, 36 ignored, 1,447 s on the loaded PC.

| Test | alone | suite on `v02` | cause | owner's fix |
| --- | --- | --- | --- | --- |
| `agentbar::tests::a_stand_in_agent_proposes_...` | pass | pass | not a bug: line 211 asserts that `CARGO_PKG_NAME` is set; my `test-times.py` ran the test program without cargo | none (mine) |
| `attach::tests::an_attached_search_covers_the_script_api_and_the_shell` | pass | pass | in my earlier run: Windows error 32 at the cleanup `remove_dir_all(..).unwrap()`, `attach.rs:734` (a file still open) | intermittent: do not unwrap the cleanup (7 such lines in `attach.rs`) |
| `board_display_tests::the_board_draws_the_drawing_sheet_...` | pass | pass | the same error 32 at `board_display_tests.rs:238` | the same |
| `saving::tests::a_save_that_finds_the_backup_still_running_...` | pass (16 s and 26 s) | **FAIL** | `saving.rs:289` "the backup did not end": a 20 s limit on a git backup on a hard disk under load | longer limit |
| `saving::tests::a_quit_without_edits_waits_for_a_running_backup_in_a_live_window` | not run alone | **FAIL** | `saving.rs:262`, the same 20 s limit | the same |

### Measurement boundary

The PC's cargo wrapper changed at 21:35 on 2026-12-07 (3 ordered build slots in place of 2 unordered; `v02` `4c29cd656`). Wall times of the replay before and after that time are not comparable; CPU seconds and folder sizes are.

### (c) the split, checked against the real references (`scripts/engine-graph.py`, `scripts/engine-cut.txt`, `v02` `8f01300a1`)

The investigator's 43-crate cut, file by file, against every `crate::` and `super::` path in non-test code (1,651 files; a lower bound, see the script's header): **not acyclic**. 886 references in 52 crate pairs point to a higher layer, and all 43 crates form one cycle.

| Group | references | what it takes |
| --- | ---: | --- |
| the `cmd-*` crates and `ax` use `Engine`, `CommandError`, `CommandDef`, `QueryDef` from `core/mod.rs`, `commands.rs`, `queries.rs` | about 750 | move those types into `core-types` |
| `impl Engine` blocks: 22 files hold one, 21 outside `core/mod.rs` (68 methods in those 21, up to 538 call sites by name); the cut leaves 2 of them in `core-types` and puts 19 in other crates | compile error E0116 | each method becomes a free function or an extension trait: not a move of a file |
| `geom`'s share of `pcb/` (`polyline`, `shape`, `out`, ...) uses `Board` and the parser | 19 | those files stay in `pcb-model` |
| `pcb-model` uses `drc`, `core`, `connectivity`, `plot`, `length`, `expr`; `sch-model` uses `sch-plot`, `sch-connectivity` | about 50 | item by item |
| `calc`, `plot`, `project`, `base` use higher layers | about 40 | item by item |

So the investigator's "about 30 helpers, no trait objects, nothing but moves" is refuted for the `core` part, which is where its sub-second numbers for command files come from.

What can be split today with no change of code (modules whose references stay below them): 41,406 of 481,673 non-test-file lines (9 %): `geom` 25 K, `zint` 3.9 K, `libeval` 3.9 K, `font` 3.1 K, `text_eval` 2.0 K, `json_schema`, `sexpr` and ten small ones. The other 33 modules are one block behind cycles. Of the 50 replayed commits, **none** touched only modules below that block (touched: `ax` 30, `pcb` 28, `core` 19, `libeval` 2). A leaf split therefore saves at most the leaf share of the front end for a lane like this one; the 10 s target needs `pcb`, `core` and `ax` to be cut.

Prototype `t3/pf-dx-leaf` (throwaway, on `v02`): `geom` and `zint` as crates, re-exported by the engine under their old names. `check -p kelvin-engine --all-targets` passes with no caller changed; 153 renames, 57 with small edits (`crate::geom::` to `crate::`, 12 `pub(crate)` to `pub`), so a lane rebases over it by rename detection. Note for the real split: the engine's source hash keys the 3D mesh cache, so a crate moved out of `crates/engine/src` leaves that key and must be added to it.

Tests of the split crates on the Mac (`lane-cargo pf-dx test --offline -p kelvin-zint -p kelvin-geom`, 2026-12-07): `kelvin-geom` 284 passed, 0 failed, 11.74 s; `kelvin-zint` has no unit test of its own. The edit loop of a leaf is therefore measured on `geom`.

Waves, if the user wants the split at all: (1) leaves, one commit each, mechanical (about 9 %, little effect on the edit loop); (2) `core/mod.rs` types down into `core-types` and the `impl Engine` methods (68 outside `core/mod.rs`) to free functions, in place, inside the engine, before any crate boundary; (3) the `pcb-model` back references; (4) only then crates for `ax`, the command groups and `drc`. Waves 2 and 3 are refactors of hot files that open lanes edit; they need a quiet window.

### (c) the DLL export limit

A Windows DLL exports at most 65,535 symbols. The engine's own rlib (debug, no dependencies counted) defines 266,123 public symbols on the PC (`dumpbin /LINKERMEMBER:1`, `target-v02-pf-sch`) and 264,533 on the Mac (`nm -gU`, `target-pf-ux`): 4 times the limit. This is an upper bound on what rustc would export, so the real `--crate-type dylib` link is still to be run after the replay frees my PC slot.

### The mesh cache key (ruling 2 of round 1): not worth a change

The engine's build script that hashes the 1,920 source files takes 361 to 443 ms on the PC (three runs, 2026-12-07), and the build guard 73 ms. A narrower key could save at most that, on a loop whose measured floor is 37 to 47 CPU s. I propose no change.

## Proposed text for `AGENTS.md` (not edited, by the rules of this lane)

Replace the first bullets of "This machine" that give Windows build rules (`CARGO_TARGET_DIR=C:/kelvin-build/target-<stream>`, "8 cargo jobs", the cargo command that fails without `CARGO_TARGET_DIR`) with:

- Build and test commands, the environment variables and the measured loop are in `docs/building.md`. `.cargo/config.toml` holds no machine path; each machine sets `CARGO_TARGET_DIR`, `KELVIN_REF`, `KELVIN_ORACLE`, `KICAD_CLI` (by its script or by a config file in a parent folder of the checkouts: `scripts/machines/`). Incremental compilation stays on (the dev profile says so); a script that sets `CARGO_INCREMENTAL=0` makes an engine edit cost 362 CPU s instead of 40.
- A change of a dependency or of its features is followed by `python scripts/hack-gen.py --check` (exit 0). Every crate depends on `kelvin-workspace-hack`; without it the engine is built once per cargo selection.

Stale statements found while reading (read, not measured): "Fifteen lanes" and "Prototype mode" describe the Windows-only orchestration of November; `docs/briefs/v02.md` says the Mac builds with `lane-cargo` while `docs/briefs/v02-fix-lanes.md` and `perf-lanes.md` say `pc-sh`; the sentence "A cargo command without `CARGO_TARGET_DIR` fails at once" is false on a Mac (it creates a folder named `C:` in the repository) and is no longer true after F10.
