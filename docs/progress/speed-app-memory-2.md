# Progress: memory of the app at rest, second pass (stream `speed-app-memory-2`, item A36)

Branch `speed/app-memory-2` from `dev` `0e0c23400`, worktree `t3-f4117d0a-c60cb31e103c1f46`. Start 2026-11-30 23:41, time limit 5 hours. Board: jetson-agx-thor-baseboard from `C:/kelvin-build/bench/boards`, copied for each app run.

Build directory `C:/kelvin-build/target-speed-scene`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-scene/a36`. Run output `D:/kelvin/build/run-app-memory-2`.

## Tools (`C:/kelvin-build/tmp-speed-scene/a36/`)

- `b.sh <cargo args>`: the cargo guard (A30's, pointed at this worktree). `bb.sh`: one build of `kelvin-app`, `pcb_bench`, `pcb_snap` and `kelvin`. A build of the app takes 10 to 12 minutes under the other agents' load: `bgbuild.sh` runs `bb.sh` detached and writes `bg.exit`.
- `bin-start/`, `bin-end/`: the four programs of the start commit `0e0c23400` and of the end commit `2c27f982f`. The step programs (`bin-snap`, `bin-zi`, `bin-ti`) and A30's `a30/bin-start`, `a30/bin-end` were removed at the end to keep the scratch folder under 500 MB; rebuild them from their commits (A30's: `dc5e92dfa`, `71cb094c1`).
- `drccmp.sh <tagA> <tagB>`: `kelvin pcb drc --severity-all --schematic-parity` on 6 boards with both programs, reports compared without the date lines.
- `frames.sh <adapter> <tagA> <tagB> [gestures]`: `loop.py` pan 12, zoom 24, drag 240, click 20, in the order A, B, B, A.
- `probe.py <worktree>` and `probe.patch`: the memory probe for the current tree (never committed). A counting global allocator in `kelvin-app`; at 1.5 s and at `KPROBE_REST` s after the first full frame it prints working set, private bytes, live heap and heap blocks, wgpu's allocator report by label, and with `KPROBE_DROP=1` what each dropped holder frees. `mprobe.py <exe> <UHD|4070>` runs it on a jetson copy.
- `mem.py rest <4070|UHD> <tag>` (`APP=<exe>`): working set at rest (19 s after the first full frame), jetson at 1440x900. `pairs.sh <tagA> <tagB> <rounds>`: alternating rounds of both programs on both adapters.
- `snapsweep.py <kelvin.exe> <out>`: 11,736 `board.snap` queries through `kelvin mcp` on jetson (a 60x50 grid over the board at 40 µm pixels, a 38x24 grid around U21 at 4 µm pixels; three argument sets: F.Cu; B.Cu and In1.Cu with magnetic pads and tracks; all layers without grid). Start output `D:/kelvin/build/run-app-memory-2/snap-start.jsonl`.
- `loop.py`, `actions.py`, `proof/dg.sh`, `proof/pxall.sh`, `proof/snaps.py`: A30's tools with this stream's paths.

## The fresh map (start `0e0c23400`, probe, UHD 770, 20 s after the first full frame)

Working set 1,360.6 MB. What each drop frees, in the order of the drops:

| Holder | Owner | Working set MB | Heap MB |
| --- | --- | ---: | ---: |
| Canvas board scene (prims 109.7, tris 17.4, slots 19.9 of capacity) | render `Scene` | 144.7 | 159.6 |
| Pick geometry | app `shell/pcb.rs` (A35) | 99.5 | 94.0 |
| Board footprints | engine board model | 99.5 | 87.6 |
| Connectivity (with the zone layers) | engine connectivity | 77.0 | 56.3 |
| Snap index | engine `pcb_snap.rs` | 65.6 | 84.6 |
| Item map of the board painter (367,573 heap blocks) | render `pcb/mod.rs` | 57.1 | 45.3 |
| Pick map | app `shell/pcb.rs` | 31.4 | 31.4 |
| Hit index (both scenes) | render `scene` | 27.6 | 29.6 |
| Other canvas scenes | render | 25.4 | 9.7 |
| Zone triangulation cache | engine `connectivity/algo.rs` | 23.6 | 29.1 |
| Courtyard session | engine | 19.0 | 21.7 |
| Slot owners of the board painter | render `pcb/mod.rs` | 17.7 | 17.7 |
| Uuid map of the board items | engine | 16.5 | 16.5 |
| Board zones, tracks | engine board model | 15.4, 13.7 | 12.2, 12.0 |
| Footprint owners of `Pcb` | app | 12.5 | 12.5 |
| Schematic | engine | 11.0 | 13.4 |
| Render inputs, engine rest | | 5.3, 5.4 | |
| Sum of the named holders | | 767.9 | |
| Left after every drop | GPU allocations 383.2 MB (coverage 138.6, prims 120.2, tris 19.1, Rune isolated groups 19.3, readback ring 15.2 of the headless run, board textures 12.1, kept instances 11.3, look ids 10.1, images 7.9, rest list 3.4), the program, the DX12 driver, Rune and fonts | 592.6 | 23.4 |

The named holders explain 56 % of the working set; with the GPU allocations (which are in the working set on the UHD) 84 %; the rest (about 210 MB) is the program image, the driver and Rune: what is left with no holder and only 23.4 MB of heap. On the RTX 4070 Ti the CPU holders are the same; the GPU allocations are not in the working set, and the rest is 296 MB. Logs: `probe0-4070.txt`, `probe0-UHD.txt`.

Memory at rest of the start (`mem.py`, 19 s): RTX 1,098, 1,105, 1,068 MB; UHD 1,427, 1,459, 1,461 MB.

## Steps

| Commit | Change | RTX at rest | UHD at rest | Proof |
| --- | --- | --- | --- | --- |
| `b1e65e8e4` | Snap index: a packed box index (normalized corners, the overlap test of `Box2I::intersects`) replaces the R-tree and the box list; layer sets read at the query; the uuid map holds `u32`. | 1,075, 1,027, 1,031 (start 1,105, 1,068, 1,098) | 1,426, 1,397, 1,420 (start 1,459, 1,461, 1,427) | snap sweep identical |
| `66378c1e0` | Connectivity `ZoneLayer` holds the `Arc` of the cached triangulated fill set and the indexes of its triangulated polygons, not clones of its outline and triangles. | with the next row: 1,017, 987 (previous step 1,032, 1,038) | with the next row: 1,360, 1,391 (previous 1,391, 1,397) | DRC reports of 6 boards identical (`drccmp.sh`; jetson 578 violations, 0 unconnected pads) |
| `9540d7d29` | Board painter item map: key `Owner` (8 bytes) in place of `ItemId` (24), one handle kept inline (`Handles::One`) in place of a heap `Vec`. | see above | see above | scene digests 12 of 12 equal (6 boards, both adapters) |
| `2c27f982f` | Connectivity triangle index: no stored leaf boxes; the leaf test computes the box from the triangle (`bbox(0)`, as at the build). | 985, 1,019 (previous 1,025, 1,033) | 1,345, 1,348 (previous 1,388, 1,391) | DRC 6 boards identical, snap sweep identical; **connectivity time under suspicion, see below** |

## Result: memory at rest, start `0e0c23400` against end `2c27f982f` (`pairs.sh`, alternating, 7 or 8 `cargo`/`rustc` of other agents beside)

| Adapter | Start | End | Change (medians) | Target | Met |
| --- | ---: | ---: | ---: | ---: | --- |
| RTX 4070 Ti | 1,065; 1,101; 1,079 MB | 987; 1,016; 982 MB | −92 MB | 700 MB | no |
| UHD 770 | 1,432; 1,425; 1,431 MB | 1,379; 1,348; 1,362 MB | −69 MB | 1,000 MB | no |

The targets need the holders of "Set aside" below: on the RTX the CPU prim copy (110 MB) and the pick geometry, pick map and footprint owners (143 MB, A35's code) together are about the 290 MB still over the target; on the UHD also the GPU coverage and prim buffers (259 MB in system memory there).

## The map at the end (probe on `2c27f982f`, UHD 770, 20 s; logs `probe1-UHD.txt`, `probe1-4070.txt`)

Working set 1,360.6 → 1,285.0 MB; live heap 768.5 → 682.5 MB (−86.0); heap blocks 1,085,240 → 767,282. RTX probe at 20 s: working set 950.5 MB, heap 680.8 MB.

| Holder | Heap MB start → end | Working set MB start → end (UHD) |
| --- | ---: | ---: |
| Snap index | 84.6 → 39.1 | 65.6 → 29.9 |
| Item map of the board painter (heap blocks 367,573 → 52,913) | 45.3 → 32.1 | 57.1 → 43.9 |
| Zone triangulation cache + connectivity (the zone layers share the cached set; the cache drop frees less, the connectivity drop the rest) | 29.1 + 56.3 = 85.4 → 4.0 + 54.0 = 58.0 | 23.6 + 77.0 = 100.6 → 16.7 + 58.3 = 75.0 |
| Every other holder | unchanged (heap equal to 0.1 MB) | within the run-to-run spread |

The heap sum of the three rows (−86.1 MB) is the whole change of the live heap.

## Tests and checks at the end

| Check | Result |
| --- | --- |
| `cargo check --profile perf --workspace --all-targets` | passes |
| `cargo test --profile perf -p kelvin-render --lib` | 82 passed |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,528 passed, 2 failed, 26 ignored: the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, and `the_board_draws_the_drawing_sheet_that_the_project_names_with_the_file_name_variable` with os error 32 (a file held by another process; that open took 26.9 s in the full parallel run). Alone the second one passes (1 passed). |
| `cargo test --profile perf -p kelvin-engine --lib connectivity` | 33 passed |
| `cargo test --profile perf -p kelvin-engine --lib pcb_snap` | 5 passed |
| Comments | no added line of the branch contains `//` (the xtask check was not built: its build compiles the engine once more) |

## Open point of A30 (UHD drag p95): not repeated

No quiet window came: 4 to 15 `cargo`/`rustc` processes of other agents ran during every measurement of this session (each `loop.py` line records the count). The comparison of `dc5e92dfa` and `71cb094c1` and the bisect at `0cef4c58c`, `0d3400565`, `123701e96`, `dbf94f7b4` still wait for one. This branch's own UHD drag: start p50 / p95 11.73 / 16.95 and 17.95 / 33.26 ms, end 12.23 / 18.57 and 12.24 / 19.26 ms (one pair each order).

## Proof of `2c27f982f` against the start `0e0c23400`

| Check | Result |
| --- | --- |
| px (`proof/pxall.sh`, 60 `pcb_snap` pictures, both adapters) | 0 different pixels in all 60 |
| Scene digests (`proof/dg.sh`, 6 boards, 2 adapters) | 12 of 12 equal (run on `9540d7d29`; the later commit changes only the engine's connectivity) |
| `snaps.py`, RTX | 9 of 9 with 0 different pixels |
| `snaps.py`, UHD | 7 of 9 with 0; `drag` 43 pixels (the known noise); `edit-click` 3,397 pixels: three more runs of each program all equal (0 pixels); the odd picture was the first run of the start program (the known race of A33) |
| Action script end picture | 0 different pixels on both adapters |
| Snap sweep (11,736 queries) | identical |
| DRC reports (6 boards) | identical |
| `kelvin pcb render` (pic_programmer, video) | byte-identical PNG files |
| Pictures judged by eye | `snaps/end-UHD/edit-click-redraw.png` (ratsnest after the drop and edits), `snaps/end-4070/drag.png` (U21 highlighted while dragged): as at the start |

## Frame times, start against end `2c27f982f` (`loop.py`, frame CPU p50 / p95 ms; 4 to 15 `cargo`/`rustc` of other agents beside every run)

| Gesture | Runs (start first, end, end, start) |
| --- | --- |
| pan RTX | start 8.54 / 16.29, end 8.15 / 12.67; end 9.51 / 19.02, start 10.21 / 17.97 |
| zoom RTX | start 2.02 / 4.91, end 1.84 / 4.32; end 2.71 / 7.14, start 2.21 / 4.95 |
| drag RTX | start 11.99 / 18.90, end 9.46 / 13.58; end 9.68 / 12.43, start 9.17 / 12.70 |
| click RTX | start 2.23 / 9.01, end 2.12 / 8.84; end 2.25 / 9.02, start 2.23 / 10.19 |
| pan UHD (6 pairs) | start p50 12.11, 10.48, 12.12, 11.48, 14.89, 11.13 (median 11.8); end 12.97, 11.78, 12.19, 11.22, 11.19, 10.44 (median 11.5) |
| zoom UHD | start 2.63 / 4.78, end 2.52 / 4.46; end 2.63 / 4.45, start 2.59 / 5.08 |
| drag UHD | start 11.73 / 16.95, end 12.23 / 18.57; end 12.24 / 19.26, start 17.95 / 33.26 |
| click UHD (6 pairs) | start p50 5.02, 4.84, 9.98, 5.00, 5.15, 5.12 (median 5.06); end 5.72, 5.04, 5.04, 5.18, 7.16, 6.09 (median 5.45; another agent's `kelvin-app` beside the last two pairs) |

## Open: connectivity time after an edit

The action script's `headless rebuild wait` was longer for the end program (RTX 1,047 / 1,307 / 1,257 ms against 417 / 390 / 0 ms for some actions; UHD flip 6,459 against 205 ms). The rebuild thread builds the whole connectivity (`spawn_connectivity`) and waits for it. The app's `kelvin: connectivity` lines of those runs: start UHD 186 to 561 ms, end UHD 351 to 3,158 ms. A second series on the RTX with every step (4 to 9 compilers beside) gave no order: start 237 to 1,890 ms, `zi` 321 to 1,546, `ti` 263 to 969.

Direct timings:

- `board_mem` (one whole connectivity build of jetson per run, 0 to 2 compilers beside), `zi` (before the triangle index commit) against `ti` (after), 14 runs alternating: wall 0.506 to 1.475 s for both; minimum `zi` 0.506 s, `ti` 0.509 s. No measurable loss from the triangle index.
- `pcb_bench --rebuild U21,1.27,-0.635` (the board painter's `patched`, the other part of the rebuild thread), 0 to 2 compilers: move patch start 216, 199, 158 ms against end 136, 129, 117 ms; delete patch start 212, 334, 119 against end 143, 110, 106 ms; copy held by a thread start 100 to 121 against end 44 to 70 ms (first value of each run). The end is faster.
- Action script again in a quieter window (2 to 7 compilers), two runs of each program per adapter: RTX connectivity per edit start 182 to 461 ms, end 178 to 697 ms; UHD start medians about 220 ms, end about 225 ms with two spikes (583, 1,127 ms) while the compilers rose to 6 and 7. UHD rebuild waits of the last three actions: start 22/157/23 and 96/273/45 ms, end 53/294/331 and 68/191/183 ms.

Reading: no consistent loss in either part of the rebuild; the first large waits were the busy machine (8 to 15 compilers). Not proven on a quiet machine: the UHD waits of the delete and undo actions were higher for the end in both quiet runs. Next step for a quiet window: 10 alternating action runs on the UHD.

## Set aside, with the reason

| Holder | Size (UHD working set) | Reason |
| --- | ---: | --- |
| CPU copy of the scene prims | 110 MB of capacity | Every GPU upload, the hit test, the moving path and the digest read it. A compact CPU form (a 28-byte core record and a side table for the 60,000 rects, discs and arcs that use `p2` and `i1`, expanded on upload) would save about 34 MB; it touches every reader and writer of `Pool<GpuPrim>` and the uploads. Not started: more than the time left, with a risk to pixels and frames. |
| Pick geometry, pick map, footprint owners of `Pcb` | 99.5, 31.4, 12.5 MB | `shell/pcb.rs` and `pcb_select_point.rs` are A35's live work (the pick fill). Left as the brief allows. |
| Board footprints | 99.5 MB | 330,081 footprint shapes of 224 bytes (`board_mem sizes`: `Drawing` 232, `Shape` 224, `BoardTrack` 320 because `Via` is 320 and `Track` 68). No capacity slack (spare 0.0 MB), strings 0.2 MB, so `shrink_to_fit` and interning at the parse gain nothing. Smaller `EdaShape` fields or a boxed `Via` change public types that A32's edit commands construct. |
| Courtyard session | 19 MB | Prepared at open so that the first move does not wait; a lazy build moves the work onto the first press. |
| Uuid map of the board items | 16.5 MB | A32's board lists. |
| Slot owners of the board painter | 17.7 MB | A `u32` dense item number per slot and a table of keys would save about 6 MB. Not done: small gain for a change in the remap of `patched`. |
| Zone cache source outlines | about 5 MB | The staleness check compares the points exactly; a fingerprint would not be exact. |
| GPU coverage (UHD) | 138.6 MB | A23's 256-pixel growth step; a tighter first size costs a texture remake on a resize. |
| Rune isolated-group targets, kept instances | 19.3, 11.3 MB | Rune's retained layers, which make the frames cheap. |
