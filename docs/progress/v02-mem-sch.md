# v0.2 lane `mem-sch`: schematic load peak memory (2026-12-08)

Goal: the jetson schematic peak of v0.2 at 32 threads goes back to v0.1's or lower, with no output change. Branch `t3/reduce-schematic-load-memory`, from `v02` `23f40ce34`. PC worktree `C:/kelvin-build/wt/v02-mem-sch`, build dir `C:/kelvin-build/target-v02-mem-sch`, scratch `C:/kelvin-build/tmp-v02-mem-sch` (`peak.py`: peak working set and commit, 3 runs, median; `same.py`: output comparison of two binaries over the corpus; `bin/`: the measured binaries).

## Cause

`crates/engine/src/sch/sch_read_items.rs:61` calls `bitmap_base::loads_in_kicad`, which ran `wx_image::decode` (a full decode to RGB and alpha buffers) only to answer yes or no. Added by `9c7aa1a22` (2026-12-08 14:09). Each of the 15 loaded jetson sheets holds a 1200x1200 and a 1200x381 PNG, and the sheets parse in parallel, so the peak held one decoded picture per busy thread (about 11 MB for the large one: 5.8 MB filtered frame, 4.3 MB RGB, 1.4 MB alpha).

Bisect, `sch erc` at 32 threads: `5f4439333` (the `perf-bin` programs of 12-06) 101 MB, `a57e99597` 102, `28cf990e2` (sub-sheet prefetch) 102, `v02` 178 to 187. The parallel prefetch is not the cause.

## Fix

1. `wx_image::decodes`: the same accept and refuse answers as `decode` without the pixels. PNG reads row by row (same filter, zlib and checksum steps as `next_frame`); JPEG reads one scanline buffer. An indexed PNG whose palette does not cover every index of its bit depth, GIF and BMP still go through `decode`. Test: every fixture, cut and byte-flipped, gives the same answer both ways.
2. `sexpr.rs`: list items collect on one shared stack and each closed list takes an allocation of its exact length (before: `Vec` growth, at least 4 slots per list).

Parallelism is unchanged.

## Decisions

- No thread cap and no image cache: the pixels are never needed on the load path, so not building them removes the cost for equal and for different pictures.
- The second change goes beyond the cause: after the first, load and ERC were still 3 and 5 MB over v0.1 at 32 threads.

## State: done

Code: `926f90d1c` (picture check), `53229d81c` (parser). Nothing remains in this lane.

## Peak working set, jetson, PC (i9-13900K), `perf` build, MB, median of 3 (`peak.py`, one run of all three programs)

`v01` is `release-pkg` v0.1.0-preview.1, `v02` is `23f40ce34`, `fix` is `53229d81c`. `load` is `kelvin sch upgrade`, `erc` is `sch erc`, `netlist` is `sch export netlist`.

| Job | Threads | v01 | v02 | fix |
| --- | ---: | ---: | ---: | ---: |
| load | 32 | 103 | 169 | 87 |
| load | 16 | 102 | 170 | 85 |
| load | 4 | 56 | 72 | 48 |
| load | 2 | 40 | 57 | 39 |
| load | 1 | 35 | 46 | 36 |
| erc | 32 | 102 | 171 | 92 |
| erc | 16 | 101 | 172 | 91 |
| erc | 4 | 84 | 84 | 85 |
| erc | 2 | 82 | 82 | 84 |
| erc | 1 | 82 | 81 | 83 |
| netlist | 32 | 112 | 175 | 95 |
| netlist | 16 | 111 | 176 | 94 |
| netlist | 4 | 108 | 86 | 87 |
| netlist | 2 | 107 | 85 | 87 |
| netlist | 1 | 107 | 85 | 86 |

After the picture check alone (`926f90d1c`), at 32 threads: load 105, erc 105, netlist 104. ERC at 4 threads and fewer is 1 to 2 MB over v01 and v02. The v01 load figure at 32 threads varies between series (71 in the first, 102 to 103 in the later two).

Wall time, same job, `v02` against `fix`, median of 9 alternating runs, machine loaded (indicative): load 108 to 71 ms at 32 threads, 328 to 158 ms at 1; ERC 230 to 206, 422 to 297; netlist 237 to 214, 468 to 335.

## Output equality, `v02` against `fix`

`same.py`, the 193 corpus roots that have a project file: netlist (kicadxml) 193 byte-equal; ERC JSON 178 byte-equal and 15 equal with random UUIDs masked; `sch upgrade --force` 176 byte-equal and 17 with the same lines in another order with UUIDs masked; 0 other differences. `v02` against itself gives the same counts.

## Gates on `53229d81c`

| Gate | Result |
| --- | --- |
| comments | 0 forbidden |
| sch-roundtrip | 689 identical, 0 different, 0 error, 2 newer than KiCad 10 |
| erc-compare | 360 equal, 61 pointer order, 0 different, 1 known |
| netlist-compare | orcadpcb2, cadstar, pads, allegro 239 equal; spice, spicemodel 235 equal; kicadsexpr, kicadxml 204 equal, 35 different; pythonbom 205 equal, 34 different; the same counts and the same 104 diff lines on `23f40ce34` |
| roundtrip | 767 identical, 351 legacy, 1 failed (`fakeboard.kicad_pcb`), the same on `23f40ce34` |
| `cargo te` | 3,459 passed, 1 failed, 38 ignored; the failure also on `23f40ce34` |

Not run: `cargo check --workspace --all-targets` (no public signature changed; one function added), app tests.

## Failures on `v02` that this lane found and did not touch

- `netlist-compare` exits 1: Kelvin writes `Sheetfile` as the bare file name where the oracle has a path under the corpus root. The batch of 2026-12-08 11:06 passed this gate.
- `core::symbol_edit::tests::a_name_cycle_in_a_hand_edited_library_never_reports_the_root_as_its_own_descendant`: `derived_symbol_names` returns `[]`, the test wants `["B"]`.
