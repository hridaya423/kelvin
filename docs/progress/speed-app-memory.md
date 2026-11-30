# Progress: app memory at rest and app start (stream `speed-app-memory`, item A23)

Branch `speed/app-memory` from `dev` `f39943dea`. Build directory `D:/kelvin/build/target-speed-rune` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-rune`, run output `D:/kelvin/build/run-speed-rune`.

## Tools

In `C:/kelvin-build/tmp-speed-rune/tools5/`:

- `mem.py <UHD|4070> <rounds>` with `APPS=name=exe,...` and `REST=<s>` (A22's tool): working set from `tasklist`, `REST` seconds after the `first full frame` line, jetson at 1440x900, `--realtime --fps 30`.
- `apply_mprobe.py`, `apply_mprobe2.py`, `apply_mprobe3.py <worktree>`: the memory probe (never committed). A counting global allocator in `kelvin-app`; at 1.5 s and at `KPROBE_REST` (default 8 s) after the first full frame it prints the working set, private bytes and live heap (`K32GetProcessMemoryInfo`), wgpu's allocator report by label (DX12 suballocations), the scene's vector sizes, and with `KPROBE_DROP=1` it drops each holder in turn and prints what each drop frees (heap, working set, private bytes). `KPROBE_COMPACT=1` runs `HeapCompact` first.
- `mprobe.py <exe> <UHD|4070>`: runs a probe program on a jetson copy and prints the probe lines.
- `start.py <UHD|4070> <runs>` with `APPS=...`: app start without a board, `--snap --first-pixels`, wall time from the spawn to the `rune-first-pixels` line (as `xtask bench-app`); `SHOW=1` prints the first-pixels JSON.
- Programs under `D:/kelvin/build/run-speed-rune/`: `m0` (start `f39943dea`), `m0p` (start with the probe), `m3` (cuts 1 to 4), `m4` (cut 5), `m5` (cut 6), `m*p` with the probe.

## The memory map (jetson, RTX 4070 Ti, start program with the probe)

Working set 1,294 MB and live heap 1,120 MB at 8 s; working set 1,300 MB at 14 s (the pick fill thread ends at 9.4 to 9.9 s on the busy machine). The UHD 770 adds the GPU memory: 1,897 to 1,905 MB.

What each drop frees, in the order of the drops (later holders lose what an earlier drop shared). Heap is the exact number of bytes; the working set falls by less where the freed blocks stay in heap segments, and by nothing for capacity that was never written.

| Holder | Heap MB | Working set MB (14 s run) |
| --- | ---: | ---: |
| Board scene of the canvas (CPU side): prims 131.6, slots 176.9 (2,318,726 slots, capacity doubled), level of detail 35.4, tints 17.7, tris 17.4, emphasis 4.4 | 383.4 | 272.9 |
| Board (the last holder): footprints 87.6, tracks 12.0, zones 12.2, drawings 1.9, the rest 79.1 (the zone triangulation cache of `ZoneTriangulations`, shared with the connectivity data) | 192.8 | 217.0 |
| Pick geometry (`PickGeometry`: footprint hulls, rendered texts, text covers) | 94.0 | 116.3 |
| Snap index (engine, per revision) | 84.6 | 65.6 |
| Pick map (`Pcb::picks`, one `Vec` per board item) | 71.4 | 69.5 |
| Hit index of the scene | 59.0 | 39.1 |
| Board painter's slot owners (`BoardScene::owners`, one `Option<ItemId>` of 24 bytes per slot) | 53.9 | 53.1 |
| Board painter's item map (`BoardScene::items`) | 45.3 | 39.1 |
| Connectivity data | 25.4 | 27.3 |
| Courtyard session (engine, per revision) | 21.7 | 33.7 |
| Uuid map of the board items (engine, per revision) | 16.5 | 16.5 |
| Schematic | 13.4 | 14.1 |
| Footprint owners of `Pcb` | 12.5 | 12.5 |
| Other canvas scenes | 11.6 | 7.2 |
| Render inputs (`Inputs`) | 5.3 | 5.3 |
| Undo history, library tables, sheets, ratsnest, footprint boxes | under 2 each | |
| Left after all drops | 25.6 | 289 |

The 289 MB left are the program, the DX12 driver and Rune: about the working set of the app without a board.

GPU memory (wgpu's allocator report, 8 s): 581.1 MB allocated, 701.5 MB reserved in 17 blocks. On the UHD 770 it is in the working set; on the RTX 4070 Ti it is not.

| GPU holder | MB |
| --- | ---: |
| `kelvin coverage` (1 array texture, 22 slices, the canvas size plus 256 pixels on each axis) | 201.2 |
| `kelvin prims` (115 buffers, each grown to a power of two) | 183.3 |
| `kelvin lods` (7 renderers) | 32.4 |
| `kelvin tris` | 32.4 |
| `kelvin lean list` | 21.3 |
| `isolated group` (Rune, 18 textures) | 19.0 |
| `kelvin board` (2 textures) | 17.5 |
| `kelvin tints` | 16.4 |
| `readback ring` (headless runs only) | 15.2 |
| `kelvin palette`, `kelvin rest list` | 7.2 each |
| kept regions, offscreen target, readback | 5.6, 5.6, 5.1 |

Checked and not a holder: `HeapCompact` at rest frees nothing (the allocator keeps no large free blocks); the 1.5 s working set is no longer above the 8 s one (1,292 against 1,294 MB on the RTX card).

## Decisions

- **Capacity that was never written is not in the working set.** Cut 1 lowered the heap by 104 MB and private bytes by 167 MB, but not the working set of the RTX card (1,296 against 1,294 MB). It stays: it is commit charge that the page file must back.
- **The coverage array** keeps its 256-pixel step for growth, but the first allocation fits the first size. A window that grows past the first size makes the textures once more (the test `a_resize_drag_makes_the_textures_once_in_two_steps_and_a_shrink_keeps_them` now expects 3 makings for a 700-point growth, and 1 for a 700-point shrink).
- **Renderers on first show.** The canvas compositor made a board renderer (its shaders and pipelines) for each of the 7 canvases on the first frame. A canvas now gets its renderer on the first frame that shows it.
- **Rune headless GPU.** A headless run made the device after the app state; it now makes the device and the UI renderer on a thread from the start of the run. `gpu_init_ms` now measures the wait after the state.

## Commits

| Commit | Change | Files of A21 |
| --- | --- | --- |
| `6c895ef6c` | Scene slot and pool vectors grow by an eighth, not by double. | yes: `crates/render/src/scene.rs`, `scene/pool.rs` |
| `1d7fcd9c3` | Storage buffers grow by an eighth, not to the next power of two. | yes: `crates/render/src/renderer/buffers.rs` |
| `56c4aee87` | The first coverage textures fit the first size. | yes: `crates/render/src/renderer/frame.rs`, `renderer/mod.rs` (test) |
| `4d9f822ec` | The pick map is one flat item list. | yes: `crates/app/src/shell/pcb.rs` (type of `picks`, not `repaint`) |
| `18b89d5c4` | A canvas gets its renderer on its first shown frame. | `crates/app/src/canvas/compositor.rs` |
| `2e399a0b2` | Rune headless: device and pipelines on a thread during the state setup. | no (`vendor/rune`) |

## Numbers so far (back to back)

| Measurement | Start | Now | `cargo`/`rustc` beside |
| --- | --- | --- | --- |
| RTX working set at 8 s | 1,296, 1,296 (`m0p`) | 1,249, 1,251 (`m3p`) | 2 |
| UHD working set at 8 s | 1,905, 1,902 (`m0p`) | 1,773, 1,773 (`m2p`, before cut 4) | 2 to 8 |
| App start, RTX, median of 3 | 1,611 ms | 239 ms (`m5`) | 0 |
| App start, UHD 770, median of 4 | 2,109 ms | 145 ms (`m5`) | 0 |
| Start picture | | 0 different pixels on both adapters | |

## What remains

Cuts on the largest touched holders, the open time and frame times, and the whole proof at the end.
