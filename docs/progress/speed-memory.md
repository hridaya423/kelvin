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
