# Progress: app memory at rest and app start (stream `speed-app-memory`, item A23)

Branch `speed/app-memory` from `dev` `f39943dea`. Build directory `D:/kelvin/build/target-speed-rune` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-rune`, run output `D:/kelvin/build/run-speed-rune`.

## Result

| Measurement | Start `f39943dea` | Final `f09d16759` | Target |
| --- | ---: | ---: | ---: |
| Working set at rest 8 s, RTX 4070 Ti | 1,299, 1,296 MB | 1,206, 1,208 MB | under 700 MB: not reached |
| Working set at rest 8 s, UHD 770 | 1,904, 1,904 MB | 1,677, 1,680 MB | under 1,000 MB: not reached |
| Working set 1.5 s after the first frame, RTX 4070 Ti | 1,481, 1,478 MB | 1,208, 1,209 MB | |
| Working set 1.5 s after the first frame, UHD 770 | 2,087, 2,087 MB | 1,863, 1,860 MB | |
| App start without a board, RTX 4070 Ti (median of 3) | 1,611 ms | 239 ms | under 250 ms: reached |
| App start without a board, UHD 770 (median of 4) | 2,109 ms | 145 ms | under 250 ms: reached |
| Board open to the first full frame, RTX 4070 Ti (median of 4) | 4,602 ms | 4,129 ms | not worse |
| Board open to the first full frame, UHD 770 (median of 4) | 5,181 ms | 4,729 ms | not worse |

Memory: `mem.py`, jetson at 1440x900, two runs of each program back to back; 2 to 3 `cargo`/`rustc` processes beside on the RTX runs, 0 on the UHD runs. Start: `start.py`, 0 `cargo`/`rustc` beside. Open: the app's `first full frame` line in a `--snap --first-pixels` run, 0 `cargo`/`rustc` beside.

## Tools

In `C:/kelvin-build/tmp-speed-rune/tools5/`:

- `mem.py <UHD|4070> <rounds>` with `APPS=name=exe,...` and `REST=<s>` (A22's tool): working set from `tasklist`, `REST` seconds after the `first full frame` line, jetson at 1440x900, `--realtime --fps 30`.
- `apply_mprobe.py`, `apply_mprobe2.py`, `apply_mprobe3.py <worktree>`: the memory probe (never committed). A counting global allocator in `kelvin-app`; at 1.5 s and at `KPROBE_REST` (default 8 s) after the first full frame it prints the working set, private bytes and live heap (`K32GetProcessMemoryInfo`), wgpu's allocator report by label (DX12 suballocations), and the scene's vector sizes. With `KPROBE_DROP=1` it drops each holder in turn and prints what each drop frees (heap, working set, private bytes). `KPROBE_COMPACT=1` runs `HeapCompact` first. On the final tree, rename the `BoardScene` arm `"owners"` to `"scene_owners"` and add it to the list in `kprobe.rs` (the `Pcb` arm of the same name hides it).
- `mprobe.py <exe> <UHD|4070>`: runs a probe program on a jetson copy and prints the probe lines.
- `start.py <UHD|4070> <runs>` with `APPS=...`: app start without a board, `--snap --first-pixels`, wall time from the spawn to the `rune-first-pixels` line (as `xtask bench-app`). `PROJ=1` opens jetson and also prints the app's `first full frame` time. `SHOW=1` prints the first-pixels JSON.
- `loop.py` (A22's), `snaps.py` (A22's 14 cases, output `D:/kelvin/build/run-speed-rune/snaps5`), `px2.sh`/`pxall.sh` (A21's 60 `pcb_snap` pictures, start against final, output `D:/kelvin/build/run-speed-rune/px5`), `timing.sh` (pan, zoom, click, drag and open, both adapters, start against final).
- Programs under `D:/kelvin/build/run-speed-rune/`: `m0` (start), `m0p` (start with the probe), `fin` (final, with `pcb_snap`), `finp` (final with the probe), `m7` (final without cut 3), `m1p` to `m6` (steps). Probe logs: `mprobe-m0-4070.txt`, `mprobe-m0-UHD.txt`, `mprobe-fin-4070.txt`, `mprobe-fin-UHD.txt`.

## The memory map, start → final (jetson)

What each drop frees at 14 s after the first full frame, in the order of the drops (later holders lose what an earlier drop shared). The heap is the exact number of bytes. The working set falls by less where freed blocks stay in heap segments, and by nothing for capacity that was never written; on the UHD 770 the same CPU holders give the same heap numbers.

| Holder | Heap MB start → final | Working set MB start → final (RTX) |
| --- | ---: | ---: |
| Board scene of the canvas (CPU side) | 383.4 → 280.9 | 272.9 → 274.4 |
| of which slots (2,318,726) | 176.9 → 99.5 | |
| of which prims, tris (unchanged) | 131.6, 17.4 | |
| of which level of detail, tints, emphasis | 35.4, 17.7, 4.4 → 19.9, 9.9, 2.5 | |
| Board: footprints 87.6, tracks 12.0, zones 12.2, drawings 1.9, zone triangulation cache 79.1 | 192.8 → 192.8 | 217.0 → 230.4 |
| Pick geometry (`PickGeometry`) | 94.0 → 94.0 | 116.3 → 125.6 |
| Snap index (engine, per revision) | 84.6 → 84.6 | 65.6 → 65.6 |
| Pick map (`Pcb::picks`) | 71.4 → 31.4 | 69.5 → 31.4 |
| Hit index of the scene | 59.0 → 59.0 | 39.1 → 35.7 |
| Slot owners of the board painter (`BoardScene::owners`) | 53.9 → 17.7 | 53.1 → 17.7 |
| Item map of the board painter (`BoardScene::items`) | 45.3 → 45.3 | 39.1 → 40.4 |
| Connectivity data | 25.4 → 25.4 | 27.3 → 25.3 |
| Courtyard session (engine, per revision) | 21.7 → 21.7 | 33.7 → 33.1 |
| Uuid map of the board items (engine, per revision) | 16.5 → 16.5 | 16.5 → 16.5 |
| Schematic | 13.4 → 13.4 | 14.1 → 15.0 |
| Footprint owners of `Pcb` | 12.5 → 12.5 | 12.5 → 12.5 |
| Other canvas scenes | 11.6 → 10.5 | 7.2 → 7.2 |
| Render inputs (`Inputs`) | 5.3 → 5.3 | 5.3 → 5.3 |
| Undo history, library tables, sheets, ratsnest, footprint boxes | under 2 each | |
| Live heap at 1.5 s / 14 s | 1,057 / 1,120 (8 s) → 869 / 936 | |
| Left after all drops (program, DX12 driver, Rune) | 25.6 → 21.0 | 289 → 276 |

GPU memory (wgpu's allocator report at 14 s, UHD 770; the RTX numbers are within 1 MB of these). On the UHD 770 it is in the working set; on the RTX 4070 Ti it is not.

| GPU holder | MB start → final |
| --- | ---: |
| Allocated / reserved | 594.3 / 702.3 → 462.6 / 574.8 |
| `kelvin coverage` (array texture, 22 slices) | 202.1 → 138.6 |
| `kelvin prims` (115 buffers) | 183.3 → 152.4 |
| `kelvin lods` | 32.4 (7 renderers) → 19.9 (1) |
| `kelvin tris` | 32.4 → 26.1 |
| `kelvin lean list` | 21.3 → 17.9 |
| `isolated group` (Rune, 18 textures) | 19.3 → 19.3 |
| `kelvin board` (2 textures) | 17.6 → 12.1 |
| `kelvin tints` | 16.4 (7) → 10.0 (1) |
| `readback ring` (headless runs only) | 15.2 → 15.2 |
| `kept instances` (Rune, UHD 770 only) | 11.3 → 11.3 |
| `kelvin palette`, `kelvin rest list` | 7.2 each → 7.2 each |

Checked and not a holder: `HeapCompact` at rest frees nothing (largest free block 9.3 MB, working set unchanged).

## Commits

| Commit | Change | Gain | Files of A21 |
| --- | --- | --- | --- |
| `6c895ef6c` | Scene slot and pool vectors grow by an eighth, not by double. | heap −104 MB, private −167 MB; working set unchanged (the slack was never written) | yes: `crates/render/src/scene.rs`, `crates/render/src/scene/pool.rs` |
| `1d7fcd9c3` | Storage buffers grow by an eighth, not to the next power of two. | GPU −60 MB; UHD 1,905 → 1,840 MB (with the commit above) | yes: `crates/render/src/renderer/buffers.rs` |
| `56c4aee87` | The first coverage textures fit the first size; a later growth keeps its 256-pixel step. | GPU −63 MB; UHD 1,837 → 1,773 MB | yes: `crates/render/src/renderer/frame.rs`, `crates/render/src/renderer/mod.rs` (test expectation) |
| `4d9f822ec` | The pick map is one flat item list with a `(order, start, length)` entry per uuid. | RTX 1,299 → 1,250 MB | yes: `crates/app/src/shell/pcb.rs` (the type of `picks`; `repaint` is not touched) |
| `18b89d5c4` | A canvas gets its board renderer on its first shown frame. | first frame CPU 1,459 → 33 ms; 6 renderers fewer | `crates/app/src/canvas/compositor.rs` (canvas path) |
| `2e399a0b2` | Rune headless: the device and the UI pipelines are made on a thread during the state setup. | start 256 → 236 ms (RTX) | no (`vendor/rune`, recorded in `vendor/rune/KELVIN-CHANGES.md`) |
| `f09d16759` | The owner of each slot of the board painter is one packed `u64` (kind in 4 bits, two indexes of 30 bits; an index over 30 bits panics). | RTX 1,240 → 1,205 MB | yes: `crates/render/src/pcb/mod.rs`, `crates/render/src/pcb/rebuild.rs` |

The commits that touch A21's files are each separate and small; a merge conflict with A21 is resolved by hand per commit.

## Decisions

- **Capacity that was never written is not in the working set.** Commit `6c895ef6c` lowered the heap by 104 MB and private bytes by 167 MB, but not the working set (1,296 against 1,294 MB). It stays: it is commit charge that the page file backs.
- **The coverage array** keeps its 256-pixel step for growth, but the first allocation fits the first size. A window that grows past the first size makes the textures once more: the test `a_resize_drag_makes_the_textures_once_in_two_steps_and_a_shrink_keeps_them` now expects 3 makings for a 700-point growth and 1 for a 700-point shrink, and checks that `target_capacity(None, (1000, 800))` is `(1024, 1024)`.
- **Renderers on first show.** The canvas compositor made a board renderer (its shaders and pipelines, compiled by FXC) for each of the 7 canvases on the first frame. Hidden canvases never draw, so they now never make one.
- **Rune headless GPU.** `gpu_init_ms` of the first-pixels JSON now measures the wait for the device after the state setup, not the whole device setup.

## Frame times, start → final (frame CPU of the headless trace in the gesture windows, `loop.py`, p50 / p95 ms)

| Gesture | RTX 4070 Ti start | RTX final | UHD 770 start | UHD final |
| --- | --- | --- | --- | --- |
| pan (2 rounds) | 6.70 / 8.52, 6.19 / 7.73 | 6.43 / 7.40, 6.70 / 8.07 | 9.20 / 12.00, 8.77 / 12.10 | 8.75 / 11.79, 8.59 / 10.72 |
| zoom step | 1.05 / 1.97, 1.56 / 2.49 | 1.49 / 2.34, 1.19 / 2.14 | median of 9 rounds 2.45 / 4.83 | median of 9 rounds 2.50 / 4.78 |
| click (2 rounds) | 1.90 / 5.81, 1.85 / 5.74 | 1.58 / 5.18, 1.94 / 5.92 | 3.32 / 8.28, 3.32 / 8.27 | 3.04 / 7.45, 3.41 / 8.01 |
| drag of U21 | 9.04 / 15.39, 9.91 / 16.65 | 9.03 / 14.55, 9.00 / 14.83 | median of 6 rounds 11.61 / 18.55 | median of 6 rounds 11.30 / 17.42 |

0 to 3 `cargo`/`rustc` processes beside each run, and another agent's `kelvin-app` (2.3 GB, not mine) beside most UHD runs. The UHD zoom p50 was higher for the final program in the first 6 rounds (mean 2.32 → 2.46 ms, +6 %), where the start program always ran first or the order was reversed (2 rounds). Rounds 7 to 9 ran the final program without commit `56c4aee87` (`m7`) beside both: `m7` 2.49, 2.56, 2.56; final 2.82, 2.53, 2.38; start 2.49, 2.74, 2.45 ms. Over 9 rounds the median p50 is +2.0 % and the median p95 −1 %. I read the difference as noise of the busy machine; it is not proven.

## Proof (final `f09d16759` against the start `f39943dea`)

- Snapshots (`snaps.py`, 14 cases, jetson 1440x900): RTX 4070 Ti 0 different pixels in each of the 14. UHD 770: 0 in 13 of the 14; `drag` 4,084 pixels. The UHD `drag` case is not repeatable: two runs of the final program differ by 3,987 pixels, two runs of the start program by 290, and the second runs of start and final by 193. Files: `D:/kelvin/build/run-speed-rune/snaps5/` (`m0-4070`, `fin-4070`, `m0-UHD`, `fin-UHD`, `m0b-UHD`, `finb-UHD`).
- `px` (`pxall.sh`, 60 `pcb_snap` pictures: 6 variants of 5 pictures on each adapter, final with A21's flags against the start): 0 different pixels in each of the 60. Log `D:/kelvin/build/run-speed-rune/px5.txt`.
- App start picture (`--snap`, no board): 0 different pixels on both adapters.
- `cargo test --profile perf -p kelvin-app --no-fail-fast`: 1,525 passed, 1 failed (the known `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 24 ignored.
- `cargo test --profile perf -p kelvin-render`: 79 passed.
- `cargo test --profile perf -p kelvin-engine --lib core::`: 804 passed, 2 ignored. The branch does not change `crates/engine`.
- `cargo check --profile perf --workspace --all-targets`: passes.
- No new comments in Kelvin's code (the added lines of `git diff f39943dea` have none; `vendor/rune` has none added either).

## Still large, and why it stays

| Holder | Size | Reason |
| --- | --- | --- |
| Scene prims (CPU copy of the GPU prims) | 131.6 MB | The hit test, the chunk boxes of the hit index, the rewrite of edited items and the rebuild comparison read them. Without them each needs a GPU readback. |
| Scene slots | 99.5 MB capacity, 92.7 MB written | 40 bytes for each of 2.3 million slots; the bounds (20 bytes) feed the hit index and the damage of edits. |
| Board model | 113.7 MB | E2's item; the footprint drawings (330,000 line shapes in one footprint) are most of it. |
| Zone triangulation cache in the board | 79.1 MB | The connectivity data holds the same triangulated polygons (`Arc`), as KiCad keeps them in the zone fill. |
| Pick geometry | 94 MB | Two polygon sets for each footprint text (`rendered` and `text_covers`), filled at open so that a click does not render texts (A12). Not cut: a lazy fill moves the work onto the click. |
| Snap index | 84.6 MB | Built at open on a thread so that the first press of the move tool does not wait (A12's measured 169 ms). |
| GPU coverage, prims, tris | 138.6, 152.4, 26.1 MB | The renderer's design: one byte per visible layer per pixel, and the GPU copy of the prims. On the UHD 770 they are in the working set. |
| The program, the DX12 driver and Rune | about 276 MB | What is left with every holder dropped. |

The targets of 700 MB (RTX) and 1,000 MB (UHD) need a second scene representation (prims without a CPU copy, or 32-bit slots without bounds) or a smaller board model; each is larger than this item's time.
