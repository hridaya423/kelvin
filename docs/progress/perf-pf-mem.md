# Performance lane `pf-mem`: memory of the app at rest

Brief: `docs/briefs/perf-lanes.md`. Task: `~/kelvin-build/perf/tasks/memory.md`. Branch `t3/pf-mem-ledger-compact-picks`, symlink `~/Honey/kelvin-wt/pf-mem`. Builds through `~/kelvin-build/pc-sh pf-mem '...'` (build dir `D:/kelvin/build/target-v02-pf-mem`, a hard disk).

The user: "memory cant be this shit. Make memory AS EFFICIENT as possible." Target: under 600 MB at rest with jetson open. Baseline (indicative, loaded PC): 1,857 MB working set on the PC (Intel UHD 770 default adapter, `--size 1440x900 --scale 2`), 2,411 MB on the Mac (1,031 MB graphics). KiCad 10: 595 MB (PC, no view), 539 MB (Mac, no view), 1,638 MB with its board window (Mac).

## State

Started. Nothing is done yet.

## Corrections to the brief (what the code shows)

- `PickGeometry` and its `fill` are in `crates/engine/src/core/pcb_select_point.rs` (engine), not in `crates/app/src/shell/pcb_select_point.rs` (no such file). It is not in any other lane's list: this lane edits it. The app side is `Pcb::geometry`, `spawn_pick_fill` and `spawn_pick_warm` in `crates/app/src/shell/pcb/tables.rs` and `shell/tools/board.rs`.
- The 330,081 footprint shapes of jetson are not in one footprint: the biggest holds 10,797; 267 instances of `C_0402_1005Metric` hold 183,162 (686 each). `census_jetson.py` (`~/kelvin-build/perf/memory/`): 1,125 footprints from 73 library parts; after removing at, uuid, properties, nets and texts, 194 distinct geometries; 79.0 % of the shapes (319,284 of the 1,124 normal footprints become 66,945) and 51.9 % of the pads repeat.

## Tools (committed)

- `crates/app/src/kprobe.rs`, feature `mem-probe` of `kelvin-app` (`--features mem-probe`): a counting global allocator (live bytes, blocks, peak, log2 size classes), a byte-sampled stack census of the live heap (mean gap `KPROBE_RATE`, default 128 KiB; a live block of size s carries weight s / (1 - exp(-s/rate))), a 20 ms timeline of the live heap with the census kept at the highest peak, wgpu's allocator report (names and sizes of GPU allocations), and on Windows the working set split by region type and by module (`VirtualQuery`, `QueryWorkingSetEx`). `KPROBE_REST=<s>` writes the report that many seconds after the first full frame to `KPROBE_OUT` (stderr if unset); `KPROBE_EXIT=1` exits after it.
- `tools/mem/ledger.py`: reads a report and prints the ledger (owners of the heap by rule, GPU by name, the rest by region).
- `crates/app/src/shell/pick_pin_tests.rs`: picks of pic_programmer, video and jetson at a grid of points, cold against complete, and a digest per board.

`unsafe`: the probe's `GlobalAlloc` forwards each call to `System` with the same layout and pointer, and updates counters around it. Its obligation is that `dealloc` and `realloc` see the layout and pointer that `System` returned; the probe adds no allocation of its own to the user's block. Test: `kprobe::tests::live_bytes_follow_a_large_block_and_the_census_names_its_stack` (feature `mem-probe`). The `VirtualQuery` and `QueryWorkingSetEx` calls pass buffers of the sizes they are told.
