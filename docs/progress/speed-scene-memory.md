# Progress: memory of the app at rest (stream `speed-scene-memory`, item A30)

Branch `speed/scene-memory` from `dev` `dc5e92dfa`, worktree `t3-2ae4a37d-2240a93baf910ff6`. Start 2026-11-30 about 19:58, time limit 5 hours. Board: jetson-agx-thor-baseboard from `C:/kelvin-build/bench/boards`, copied for each app run.

Build directory `C:/kelvin-build/target-speed-scene`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-scene/a30`. Run output `D:/kelvin/build/run-scene-memory`.

## Tools (`C:/kelvin-build/tmp-speed-scene/a30/`)

- `b.sh <cargo args>`: the cargo guard (A28's, pointed at this worktree). `bb.sh`: one build of `kelvin-app`, `pcb_bench`, `pcb_snap` and `kelvin`.
- `bin-start/`, `bin-end/`: the four programs of the start commit `dc5e92dfa` and of the end commit `71cb094c1`.
- `mem.py rest <4070|UHD> <tag>` (`APP=<exe>`): working set at rest, jetson at 1440x900.
- `loop.py <pan|zoom|drag|click> <n> <adapter> <tag>` (`APP=<exe>`): frame CPU p50 / p95 in the gesture windows.
- `proof/dg.sh` (`ADS`, `BOARDS`, `END`): scene digests of 6 boards, start against the build directory. `proof/pxall.sh`: the 60 `pcb_snap` pictures (6 variants of 5 pictures on each adapter), start against the build directory.

## Open point of A28, resolved: no loss in the UHD pan

A28 saw UHD pan p50 9.7 → 10.3 to 10.5 ms with its start program always first. Pairs of A28's start program (`60555b3d1`, before the flat hit index) and this start (`dc5e92dfa`, with it), UHD, `loop.py pan 12`:

| Round | First run | Second run |
| --- | --- | --- |
| 1, A28 start first | A28 start 9.65 / 12.74 | this start 10.04 / 14.51 |
| 1, reversed | this start 9.87 / 14.02 | A28 start 10.39 / 18.06 |
| 2, A28 start first | A28 start 14.64 / 31.83 | this start 12.71 / 23.35 |
| 2, reversed | this start 13.18 / 34.07 | A28 start 16.61 / 36.68 |

5 to 22 `cargo`/`rustc` processes of other agents ran beside these runs. In round 1 the second program of a pair was slower in both orders; in round 2 (a busier machine) this start was faster in both orders. The 6 % of A28 is the order effect, not the flat hit index.

## Changes

| Commit | Change | Gain (expected from sizes) |
| --- | --- | --- |
| `66558aa24` | A scene slot keeps no bounds. Slots of more than 64 prims and triangles keep theirs in a map; a smaller slot computes them from its elements when asked. Slot 40 → 20 bytes. | CPU −46 MB |
| `9d12369fb` | Prim record 48 → 40 bytes: a rect keeps its cosine and sine (as bits) in the two words of an arc's centre; the shader reads them with `bitcast`. The scene digest still hashes the 48-byte record. | CPU −22 MB, GPU −25 MB |
| `0cef4c58c` | Level of detail, fade and tint of a slot (12 bytes, CPU and GPU) become one 4-byte index into a table of distinct looks (115 on jetson). The digest hashes the values per slot as before. | CPU −18 MB, GPU −20 MB |
| `0d3400565` | A slot is 8 bytes (layer with a form tag, one start index). 2,314,254 of the 2,316,150 slots of jetson hold one prim or one triangle; a slot of several elements keeps its two ranges in a map. | CPU −28 MB |
| `123701e96` | Hit index: an entry of the first chunk of a slot is one `u32` (slot id with the triangle bit); 3.74 M of the 4.92 M entries. Query results unchanged. | CPU −15 MB |
| `4aef72ae7` | An empty layer buffer (prims, triangles, palette, rest list) uses one shared 64-byte buffer until it gets content; on DX12 each buffer takes at least 64 KB. | GPU about −20 MB (UHD only) |
| `dbf94f7b4` | The lean pass draws instances 0..prim count straight from the prim buffer; the lean index list (4 bytes per segment or edge) is gone. The lean vertex shader already culled every other kind, and the blend is `Max`. | GPU −12.6 MB (UHD only) |

| `71cb094c1` | The first buffer of a layer holds its size plus 1/64 (later growth adds 1/8 as before). | GPU about −13 MB (UHD only) |

## Census of the jetson scene (temporary print, not committed)

items 376,598 (314,660 with one handle, all with contiguous handles at build); slots 2,316,150 (2,314,254 with one element, 885 with more than 64); prims: segment 2,255,126, edge 556,011, disc 46,785, rect 10,220, arc 2,368, cross 1,125; triangles 569,203; looks 115; hit index 185,857 cells, 4,922,750 entries (3,737,561 of a first chunk).

## Set aside

- **Item map of the board painter** (`BoardScene::items`, about 45 MB: 524,288 buckets of 72 bytes plus one heap block per item). A packed `u64` key and `Box<[Handle]>` would save about 13 MB, but the loops of `crates/render/src/pcb/rebuild.rs` (`patched`) destructure `(&item, e)` and index by `ItemId`: A31 works in that file. Next step for whoever owns `rebuild.rs`.
- **Owners** (`BoardScene::owners`, 8 bytes per slot): written per handle in `rebuild.rs` (A31).
- **Drop the CPU prim copy** (task item 1): the board hit test (`shell/pcb.rs`, tools) reads every prim's geometry, and the edit paths, `share_with` and the digest read the copy. Dropping it needs a second hit-test source; not done. The copy is 2.87 M × 40 bytes now (was × 48).
- **Coverage capacity** (256-pixel step: 1536×1024 for a 1440×900 window, 22 slices, about 24 MB on the UHD): an exact first size costs one texture remake on the first resize; A23's trade, left.
- Pick geometry, snap index, zone triangulation cache, board model: other agents' paths (A26, A27, A31).

## Memory at rest per step (`mem.py rest`, jetson 1440x900, 3 to 11 `cargo`/`rustc` of other agents beside)

| Program | RTX 4070 Ti | UHD 770 |
| --- | ---: | ---: |
| start `dc5e92dfa` | 1,228; 1,241 MB | 1,724; 1,741 MB |
| after `66558aa24` | 1,158 MB | |
| after `9d12369fb` | 1,171 MB | 1,679 MB |
| after `0cef4c58c` | 1,161 MB | 1,592 MB |
| target | 700 MB | 1,000 MB |

The spread of one program between runs is about 15 MB.

## Result: memory at rest, start `dc5e92dfa` against end `71cb094c1` (alternating, same session, 7 `cargo`/`rustc` of other agents beside)

| Adapter | Start | End | Change | Target | Met |
| --- | ---: | ---: | ---: | ---: | --- |
| RTX 4070 Ti | 1,202; 1,214 MB | 1,082; 1,066 MB | about −134 MB | 700 MB | no |
| UHD 770 | 1,717; 1,722 MB | 1,473; 1,426 MB | about −270 MB | 1,000 MB | no |

The targets need the holders that this item could not cut (see "Set aside"): the CPU prim copy (115 MB), the item map and owners of the board painter (63 MB, A31's file), the pick geometry (94 MB), the snap index (85 MB), the zone triangulation cache (79 MB) and the board model (114 MB).

## Frames, start against end (`loop.py`, frame CPU p50 / p95 ms; 4 to 13 `cargo`/`rustc` of other agents beside every run)

| Gesture | Pairs (start first, then end first) |
| --- | --- |
| pan RTX | start 9.45 / 17.31, end 6.92 / 9.16; end 6.88 / 9.78, start 7.48 / 11.36 |
| pan UHD (6 pairs) | start p50 12.25, 10.38, 11.34, 13.34, 11.07, 11.68 (median about 11.5); end 10.85, 12.36, 13.90, 10.22, 10.11, 12.02 (median about 11.4); end faster in 3 pairs, slower in 3 |
| zoom RTX | start 2.27 / 5.43, end 2.02 / 5.13; end 2.64 / 6.93, start 2.42 / 6.30 |
| zoom UHD | start 3.20 / 8.07, end 3.28 / 6.39; end 3.51 / 8.76, start 3.84 / 12.05 |
| drag RTX | start 15.94 / 31.44, end 12.31 / 24.85; end 12.10 / 30.54, start 13.03 / 30.73 |
| drag UHD (6 pairs) | start p50 / p95 14.38 / 24.52, 12.98 / 21.22, 13.11 / 23.24, 16.65 / 27.75, 17.28 / 44.45, 11.76 / 19.19; end 14.57 / 30.26, 12.01 / 24.29, 18.17 / 38.86, 14.21 / 30.88, 16.11 / 32.06, 14.92 / 27.65 |

**Open point: UHD drag p95.** The end p95 was higher in 5 of the 6 UHD drag pairs (median 30.5 against 23.9 ms; p50 median 14.6 against 13.8 ms). The renderer alone does not show it: `pcb_bench --zoom 1 --select 60,80,80,100 --move 60,80,80,100` on the UHD, GPU p50 start 10.59 / 13.10 ms, after `0cef4c58c` 10.00 / 10.15, after `4aef72ae7` 9.91 / 9.72, end 9.76 / 9.78 ms (both orders); CPU p50 8.50 to 11.54 ms for all four without order. On the RTX the app drag was faster at the end in both orders, so a CPU-side loss is unlikely. Whole draws: `pcb_bench --pan 40` GPU p50 unchanged on both adapters. Four more pairs (with start against start as a noise check: start 25.85 and 23.86 ms): end p95 29.51, 35.97, 32.84, 43.70 against start 28.23, 28.37, 42.77, 30.90 ms. Over 10 pairs the end p95 was higher in 8.

Experiment: the end tree with items 6 and 8 undone (every layer buffer made up front with 64 items, growth by 1/8; not committed), six rotated rounds of start / experiment / end, UHD drag p95: 47.3 / 49.9 / 54.3, 57.0 / 59.0 / 37.7, 26.4 / 51.2 / 41.9, 37.1 / 46.6 / 50.5, 30.7 / 36.1 / 58.4, 28.7 / 39.8 / 63.3 ms (10 to 16 compilers and 1 to 3 other `kelvin-app` processes beside). The experiment is not closer to the start than the end is, so items 6 and 8 are not the cause. The app trace has no GPU time, so CPU and GPU cannot be separated in the app run.

Not resolved. The spread of one program (start p95 19 to 57 ms) is larger than the difference. Next step on a quiet machine: repeat the UHD drag pairs; if the p95 loss stays, bisect the app at `0cef4c58c`, `0d3400565`, `123701e96`, `dbf94f7b4`.

## Proof (end `71cb094c1` against start `dc5e92dfa`)

| Check | Result |
| --- | --- |
| Scene digests (`proof/dg.sh`, 6 boards, 2 adapters) | 12 of 12 equal |
| px (`proof/pxall.sh`, 60 `pcb_snap` pictures) | 0 different pixels in all 60 (one run of the item-6 check failed once and passed twice on rerun, 0 different pixels) |
| `snaps.py`, RTX | 9 of 9 with 0 different pixels |
| `snaps.py`, UHD | 8 of 9 with 0; `drag` 43 pixels (the known noise of this case: 130 to 4,000 pixels between two runs of one program) |
| Action script end picture (`actions.py`, ten actions) | 0 different pixels on both adapters |
| `kelvin pcb render` (pic_programmer, video) | byte-identical PNG files |
| `cargo test --profile perf -p kelvin-render --lib` | 82 passed |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,527 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 24 ignored |
| `cargo check --profile perf --workspace --all-targets` | passes |
| Comments | no added line of the branch contains `//` (the xtask check was not built: its build compiles the engine once more) |
| Pictures judged by eye | `snaps/end-4070/drag.png` and `snaps/end-UHD/drag.png` (U21 highlighted while dragged), `snaps/end-4070/edit-click-redraw.png` (ratsnest after the drop and edits): board, highlight and panels as at the start |

Run output: `D:/kelvin/build/run-scene-memory/` (`digest/`, `px/`, `px-final.txt`, `snaps/`, `render/`, `work-drag/`, `work-mem/`).
