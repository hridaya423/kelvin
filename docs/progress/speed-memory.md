# Speed item E2: memory and the board parse

Branch `speed/memory` from `dev` `02f644287`. Build directory `C:/kelvin-build/target-speed-mem` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-mem`.

## Tools

- `crates/engine/examples/board_mem.rs`: a counting global allocator around the board parse. `board_mem sizes` prints `size_of` of the model types. `board_mem <board> <runs>` prints the parse time, the text size, the heap peak during the parse, the model size, the allocation count, the connectivity build, and the bytes that each part of the model frees when it is dropped. Build: `cargo build --profile perf -p kelvin-engine --example board_mem`.
- `C:/kelvin-build/tmp-speed-mem/jobs.sh <perf dir> [filter]`: runs the jobs on jetson and vme-wren and prints the wall time and the peak working set of the process (`peak.ps1`, `K32GetProcessMemoryInfo`).

## Before (dev `02f644287`, 2026-11-30)

### Struct sizes (bytes)

| Type | Size |
| --- | ---: |
| Board | 2432 |
| Footprint | 656 |
| Pad | 400 |
| Padstack | 224 |
| CopperLayerProps | 120 |
| Field | 264 |
| Text | 232 |
| EdaText | 208 |
| Drawing | 440 |
| Shape | 224 |
| BoardTrack | 320 |
| Track | 68 |
| Via | 320 |
| Zone | 256 |
| ZoneFill | 48 |
| LineChain | 80 |

### The loaded board (heap bytes, counting allocator)

| Part | jetson | vme-wren |
| --- | ---: | ---: |
| File text (alive during the parse) | 80.9 MB | 66.4 MB |
| Heap peak during the parse (text + model + spare) | 354.9 MB | 222.0 MB |
| Model after the parse | 272.7 MB | 153.0 MB |
| Allocations during the parse | 3,798,011 | 3,148,424 |
| Parse time (one thread, quiet) | 0.60 s | 0.41 to 0.44 s |
| Footprint drawings | 219.8 MB (333,501 items, 330,081 shapes; 763 polygon chains) | 15.3 MB (28,335) |
| of which spare capacity of footprint vectors | 82.3 MB | 13.1 MB |
| Footprint embedded files | 0.0 MB | 26.8 MB |
| Board rest (board embedded files and settings) | 0.0 MB | 21.1 MB |
| Footprint fields | 4.2 MB | 25.3 MB |
| Pads (4,862 / 6,883): copper_props maps | 6.5 MB | 9.0 MB |
| Pads: the rest | 3.6 MB | 6.3 MB |
| Tracks and vias (22,151 + 3,235 / 26,650 + 4,374) | 14.3 MB | 17.0 MB |
| of which BoardTrack inline (320 bytes per item) | 10.0 MB | 10.0 MB |
| Zone fills (523,351 / 928,318 points) | 19.4 MB | 28.2 MB |
| Board drawings, nets, groups, generators | 2.4 MB | 1.1 MB |
| Connectivity build: heap peak over the model | 182.4 MB | 289.7 MB |
| Connectivity data after the build | 89.8 MB | 145.4 MB |
| Zone triangulation cache after the build | 37.0 MB | 65.4 MB |

One footprint of jetson holds about 330,000 line shapes: each is a `Drawing` of 440 bytes (the size of the largest variant), and its vector holds about 194,000 empty slots after the parse.

### Process peaks (peak working set; KiCad from `docs/speed/scoreboard.json` of 2026-11-30 01:36)

| Job | Board | Kelvin before | KiCad 10.0.8 |
| --- | --- | ---: | ---: |
| bench-phases (load, connectivity, DRC, fill) | jetson | 960 MB | 916 MB |
| bench-phases | vme-wren | 1,269 MB | 1,157 MB |
| pcb export ipc2581 | jetson | 1,998 MB | timeout (600 s) |
| pcb export ipc2581 | vme-wren | 1,150 MB | 1,304 MB |
| pcb drc | jetson | 954 MB | 980 MB |
| pcb drc | vme-wren | 1,043 MB | 1,189 MB |
| pcb export odb | jetson | 985 MB | 1,165 MB |
| pcb export odb | vme-wren | 544 MB | 836 MB |
| pcb upgrade --force | jetson | 541 MB | 773 MB |
| pcb upgrade --force | vme-wren | 459 MB | 820 MB |

### What is alive at the job peaks

- IPC-2581: the board, the connectivity data, the XML tree (`pcb/export/ipc2581/xml.rs`: one `Node` of 88 bytes per element with a heap `String` name, a `Vec<(String, String)>` of attributes that allocates 4 slots of 48 bytes at its first push, and two heap strings per attribute), and the output text at the end.
- IPC-2581 stages on jetson (counting allocator, after the arena of cut 1): board 180 MB, connectivity 127 MB more, the step section adds 462 MB of tree, the text adds 216 MB; before the cut, the text was built while the board and the connectivity were still alive.
- DRC (probes at each provider, vme-wren): load 372 MB; the second connectivity build kept the first one alive (peak 522 MB); with one thread the providers peak at 643 MB (vme-wren) and 726 MB (jetson: `silk_clearance` adds 235 MB for a moment); with all threads the providers overlap and the peak is 1,035 MB (vme-wren). `connection_width` keeps 148 MB of copper R-trees until the run ends.

## Cuts (in the order of gain)

1. IPC-2581 XML tree (`pcb/export/ipc2581/xml.rs`, private types): interned element and attribute names; one shared, paged text buffer for attribute values; attributes of 16 bytes in a linked list; children as a linked list (first, last, previous, next) in place of a vector per node; nodes and attributes in pages of 65,536 entries, so no vector doubles and copies; the output text is reserved at its exact length (a first pass counts it). `write_ipc2581` returns the tree (`Ipc2581Xml`, new public type), and the job drops the board and the connectivity data before it writes the text.
2. Vectors shrink after the parse: the drawings, pads and fields of each footprint, the board's footprints, tracks, drawings and zones, and the point and shape vectors of each zone fill outline.
3. `Drawing` (public enum, `pcb/item.rs`): `Dimension` and `TextBox` are boxed (`Drawing::Dimension(Box<Dimension>)`, `Drawing::TextBox(Box<TextBox>)`). `Drawing` falls from 440 to 240 bytes; 17 places that build these variants changed (engine, `crates/api`), 3 tests. No change in `crates/app` or `crates/render`.
4. R-tree (`geom/rtree.rs`, private types): a node is KiCad's fixed array of 8 branches with a count, as in `thirdparty/rtree/geometry/rtree.h`, in place of two vectors per node (`branch` and `stale`); a child link is a `u32`. The array keeps the stale slots that KiCad's iterator reads, so the separate `stale` copy is gone. A branch of the DRC and connectivity trees falls from 32 to 24 bytes and no node allocates.
5. DRC: `DrcBoard::rebuild_connectivity` drops the old connectivity data before it builds the new one.
6. Zone triangulation cache (`pcb/connectivity/algo.rs`, private type): the cache key keeps the points and the closed flag of each outline (the only inputs of `fill_outlines_poly_set`) in place of a full copy of the fill (points, arc shapes, arcs).
7. Parser: `Parser::keyword()` returns a `Keyword` (new public type in `pcb/parser.rs`) that holds keywords of up to 30 bytes on the stack; the keyword loops of shapes, tracks, vias, pads, pad stacks, texts, footprints, zones, dimensions and the board use it in place of a `String` for each keyword. `parse_pcb_shape` matches its keyword without two strings.

## After (head `a5995049e`, 2026-11-30; other agents' builds ran beside every measurement)

### Struct sizes

`Drawing` 440 → 232 bytes. The other sizes of the table above did not change.

### The loaded board (counting allocator)

| Part | jetson before | jetson after | vme-wren before | vme-wren after |
| --- | ---: | ---: | ---: | ---: |
| Model after the parse | 272.7 MB | 114.0 MB | 153.0 MB | 125.8 MB |
| Heap peak during the parse | 354.9 MB | 197.9 MB | 222.0 MB | 194.8 MB |
| Allocations during the parse | 3,798,011 | 1,482,577 | 3,148,424 | 2,223,114 |
| Footprint drawings | 219.8 MB | 73.8 MB | 15.3 MB | 6.3 MB |
| Connectivity data | 89.8 MB | 75.2 MB | 145.4 MB | 128.0 MB |
| Zone triangulation cache | 37.0 MB | 29.1 MB | 65.4 MB | 51.3 MB |

### Process peaks (peak working set, `jobs.sh`, one run each)

| Job | Board | Kelvin before | Kelvin after | KiCad 10.0.8 |
| --- | --- | ---: | ---: | ---: |
| bench-phases (load, connectivity, DRC, fill) | jetson | 960 MB | 753 MB | 916 MB |
| bench-phases | vme-wren | 1,269 MB | 1,106 MB | 1,157 MB |
| pcb export ipc2581 | jetson | 1,998 MB | 535 MB | timeout (600 s) |
| pcb export ipc2581 | vme-wren | 1,150 MB | 474 MB | 1,304 MB |
| pcb drc | jetson | 954 MB | 756 MB | 980 MB |
| pcb drc | vme-wren | 1,043 MB | 977 MB | 1,189 MB |
| pcb export odb | jetson | 985 MB | 860 MB | 1,165 MB |
| pcb export odb | vme-wren | 544 MB | 483 MB | 836 MB |
| pcb upgrade --force | jetson | 535 MB | 432 MB | 773 MB |
| pcb upgrade --force | vme-wren | 460 MB | 431 MB | 820 MB |

The parallel DRC peak varies by about 50 MB from run to run (the overlap of the providers changes).

### Parse time

Back to back, `xtask bench-phases`, dev binary against this head, 3 runs each, the machine busy: jetson board-load (parse and connectivity) 1.18, 1.19, 1.17 s against 0.88, 1.07, 1.15 s; vme-wren 1.29, 1.44, 1.63 s against 1.45, 1.30, 1.60 s (no measurable change). The allocations of the jetson parse fell by 61 %.

## Proof

- `xtask roundtrip`: byte-identical 768, legacy format 349, failed 3 (the 3 known failures).
- `xtask pcb-roundtrip`: identical 602 (3 up to KiCad's heap order), re-save only 47, rejected by both 3, different 0, error 0 (the record).
- Output files (`C:/kelvin-build/tmp-speed-mem/proof.sh` and `compare.py`): gerbers, drill, svg, pdf, pos, step, ipc2581, odb (the zip entries), `pcb drc` JSON and text report and the logs, on the 6 bench boards and 20 boards of `qa/data/pcbnew` (copies; among them the boards with dimensions and text boxes), dev `02f644287` against this head: all threads 3,799 same, 0 different; `RAYON_NUM_THREADS=1` 3,799 same, 0 different. The comparison removes dates, the ODB `CREATION_DATE` and `SAVE_DATE`, and the output folder name. The DRC report of issue4257 (format 20200119) differs only in random UUIDs of items that have none in the file; dev against dev differs in the same lines.
- `xtask drc-compare`: equal 301, different 0, no oracle 6, errors 0.
- `xtask zones-digest`: 26 of 26 digests equal to `C:/kelvin-build/tmp-speed-zones/runs/b2.txt`.
- Engine unit tests (`perf`): 2,803 passed, 0 failed, 16 ignored.
- `cargo check --profile perf --workspace --all-targets`: exit 0 on the tree before the temporary probes were removed. After that removal, `cargo build --profile perf` of the engine, the CLI, xtask and the example, and `cargo test --no-run` of the engine library passed; drive C was at 20.0 GB (under the 21 GB start floor of the brief) at the end, so the workspace check did not run again.
- `xtask comments`: 0.

## What remains

- DRC on vme-wren: 977 MB against the target of 736 MB. With one thread the providers peak at about 640 MB; the rest is the overlap of the providers in the parallel run (`run_units` in `drc/provider.rs` runs every provider at once). A cure: run the memory-heavy providers (`connection_width`, `copper_clearance`, `silk_clearance`) with less overlap, or build the `connection_width` polygons per key in the units in place of all keys at once. Not done for lack of time.
- Board-load at half of today's time: not reached. The parse is one thread; a parallel parse (split at top-level parentheses, parse footprints, tracks and zones on all cores, join in file order, assign net codes in order) is the next step. The bench row of board-load on jetson and vme-wren is already 0.06 to 0.10 against KiCad.
- The load of vme-wren and jetson under 700 MB: `bench-phases` peaks at 753 MB (jetson) and 1,106 MB (vme-wren), and the peak is in the zone fill and the DRC of that process, not in the load (the load and connectivity alone peak at about 420 MB on vme-wren, the DRC probe after the load).
- vme-wren keeps 48 MB of embedded files as base64 text (`EmbeddedFile::compressed_encoded_data`); decoding them would save a quarter but changes a public field.
