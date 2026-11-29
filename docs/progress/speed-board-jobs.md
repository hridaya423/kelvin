# Speed: board jobs (B7)

Branch `speed/board-jobs`, worktree `t3-0f5b2767-c6d66bf914885b16`, build directory `C:/kelvin-build/target-speed-board`, profile `perf`, scratch `C:/kelvin-build/tmp-speed-board`.

Item B7 of `docs/speed/ranked.md`: board load, `pcb export pdf`, `svg`, `dxf`, `gerbers`, `pcb upgrade --force`, `pcb export step` on the small and middle bench boards (pic_programmer, kit-dev-coldfire-xilinx_5213, video).

The branch merged `dev` at `46ff6f2bc` (with `speed/connectivity`, B2) before the second build. The "after" numbers below include B2's changes to the connectivity build; the "before" binary is `dev` `b85177d42`, before B2.

## The split before any change (2026-11-29, `dev` b85177d42)

Temporary stage timers (`KELVIN_STAGES=1`, removed before the commits), `perf` build, 32 logical processors, 7 to 9 other agents compiled at the same time. Three runs each; the table gives the range in ms.

`pcb export pdf -l F.Cu,Edge.Cuts`:

| stage | video | kit-dev-coldfire | pic_programmer |
| --- | --- | --- | --- |
| process start to `main`, arguments, project files | about 1 | about 1 | about 1.5 |
| file read | 2.5 | 1.5 | 0.5 |
| parse to model | 42 to 76 | 19 to 31 | 8 to 10 |
| text variables, properties, project file | 3 | 2 | 2 |
| connectivity: zone layers (fill triangulation, island R-trees) | 426 to 620 | 85 to 107 | 57 to 78 |
| connectivity: items | 11 to 15 | 4 to 5 | 1 |
| connectivity: ratsnest and net propagation | 36 to 45 | 17 to 22 | 2 to 4 |
| drawing sheet, local settings | 0.4 | 0.3 | 0.3 |
| plot parameters and plotter start (the stroke font) | 32 to 55 | 32 to 36 | 36 to 52 |
| plot of the layers | 65 to 120 | 24 to 33 | 8 to 9 |
| PDF end (zlib level 9 of the page stream) | 76 to 108 | 29 to 31 | 6 |
| file write | 0.5 | 0.5 | 0.5 |

Inside the zone layers of `video` (two zones, one inner layer each, so two jobs for the pool): per 57,000 to 61,000-point fill outline, `fracture` (split of collinear outlines, Clipper2 union, hole bridges) 287 ms, `split_self_touching_outlines` 57 to 66 ms, partition into 10 mm cells (two Clipper2 intersections) 220 to 229 ms, earcut 25 ms, island R-trees 31 to 33 ms.

Other jobs (stages in ms, one run): `pcb upgrade --force` on video: parse 66, zone layers 629, ratsnest 54, `write_board` 232, line ends 6, file write 4. `pcb export gerbers` on video: 21 layers plotted one after the other, 4 to 110 ms each. `pcb export step` on pic_programmer: load and connectivity 90, model cache 11, shape build 1,537 (of which the component models about 1,500: the run with `--no-components` takes 193 ms of 1,881 ms), STEP text 593.

Findings:
- The connectivity build of the load is the largest cost of every job, and the base of the board-load row. KiCad's `LoadBoard` builds connectivity too, and triangulates the fills at load.
- The plotter start costs 32 to 55 ms on every board: the parse of all 2.4 MB of the stroke font (`newstroke_font.txt`) at the first text.
- `pcb export gerbers` plots independent layers in series.
- The DXF plotter formats each coordinate with `format!("{:.16}")`: the formatter's exact path for 16 decimals (0.67 µs a number). The top copper DXF of video is 12 MB.
- STEP loads the 19 component models of pic_programmer one after the other.
- `pcb export drill` and `pos` do not build connectivity: 0.03 to 0.10 s whole process.

## What changed

1. **Stroke font glyphs on first use** (`font/stroke.rs`, shared font code). The font keeps the 2.4 MB of glyph lines and parses a glyph when a text first uses it (`OnceLock` per glyph). The glyphs are the same; the plotter start goes from 32 to 55 ms to 5 to 7 ms. Every job that draws text gains (also the schematic jobs).
2. **Gerber layers on all cores** (`pcb/plot/jobs.rs`, `job_export_gerbers`). The layer plans (plot options, file names, job file entries, messages of the options) are made in layer order; the layers plot and write on rayon; the messages ("Plotted to", "Failed to plot") go to the reporter afterwards in layer order.
3. **Fill partition on two threads** (`geom/shape_poly_set/triangulate.rs`, shared geometry). `partition_poly_into_regular_cell_grid` computes the odd and the even cell set (each an intersection and a fracture) on two scoped threads when the outline has 4,096 points or more. Each half is the same sequential code. Scoped OS threads, not rayon: no task stealing inside the rayon jobs of the connectivity build. 220 to 229 ms to 110 to 132 ms on video.
4. **Earcut of the partition cells on up to 8 threads** (same file, `triangulate_partitions`). Each cell is tessellated alone; the results join in cell order with KiCad's rule (an empty previous result is dropped). If any cell fails, the sequential `triangulate` (with its simplify and retry) runs from the start, so the result is always the sequential one.
5. **Board writer in parallel** (`pcb/out.rs` `format_in_parallel`, `pcb/board.rs` `format_board`, `sexpr.rs`, shared S-expression layer). Footprints (16 per task), tracks (512 per task) and zones (1 per task) are formatted in parallel into their own writers with the same settings; `Writer::append` joins them in order with the separator that the sequential writer puts. `prettify` of a file of 1 MB or more splits the text at top-level items (256 KB or more apart), prettifies the parts in parallel and joins them; each part's end state must be "between top-level items" (depth 1, outside a quote, no open multi-line list, no pending backslash), else the sequential pass runs. Test: `sexpr::tests::parallel_prettify_equals_the_sequential_pass`.
6. **Exact fixed-point formatting** (`plot/fmt.rs` `fixed`, `f6`, the decimals of `general`; `plot/dxf.rs` `format_coord`; shared plotter code). The value is converted exactly: mantissa times 10^precision in `u128`, shifted by the binary exponent, rounded half to even on the exact remainder (the rule of Rust's formatter). NaN, infinities, subnormals and values over 2^62 use `format!` as before. Test: `plot::fmt::tests::exact_fixed_equals_the_formatter` (200,000 values times 7 precisions and the edge values equal `format!`); a standalone check matched 1.69 million values at 16 decimals. 0.67 µs to 0.16 µs a number.
7. **STEP model prefetch** (`pcb/model3d/cache.rs` `ModelCache::prefetch`, `pcb/export/step/component.rs` `prefetch_models`, `collect.rs`). Before the shape build, the model file of each shown model is resolved with the same rule as the component loop (`model_source`, the VRML substitution included), and the files load on rayon into the cache with their modification time. The component loop then finds them in the cache. IDF files (`.idf`, `.emn`) are not prefetched: their loader keeps a colour counter, so they load in order as before.

New dependency of `kelvin-engine`: none (`rayon` came with `dev`'s B2 merge).

## Numbers

Whole process, `perf`, median of 7 runs (STEP 5), the `dev` b85177d42 binary and this branch's head binary run in turn (A, B, A, B, ...), machine loaded by other agents (2026-11-29 22:10). "After, scaled" = the scoreboard's Kelvin time times (after / before) of this run; ratio = against KiCad 10.0.8 of `docs/speed/scoreboard.md`.

| row | KiCad | Kelvin before (scoreboard) | before / after, this run | after, scaled | ratio before | ratio after |
| --- | --- | --- | --- | --- | --- | --- |
| board-load pic_programmer | 0.06 s | 0.05 s | 0.096 / 0.067 s | 0.035 s | 0.81 | 0.58 |
| board-load video | 0.58 s | 0.43 s | 0.666 / 0.470 s | 0.30 s | 0.75 | 0.52 |
| board-load kit-dev-coldfire | 0.15 s | 0.11 s | 0.200 / 0.130 s | 0.072 s | 0.74 | 0.48 |
| `pcb export pdf` video | 0.85 s | 0.62 s | 0.879 / 0.613 s | 0.43 s | 0.73 | 0.51 |
| `pcb export pdf` kit-dev | 0.42 s | 0.23 s | 0.256 / 0.167 s | 0.15 s | 0.54 | 0.36 |
| `pcb export dxf` video | 0.93 s | 0.68 s | 1.303 / 0.967 s | 0.50 s | 0.73 | 0.54 |
| `pcb export dxf` kit-dev | 0.42 s | 0.25 s | 0.314 / 0.231 s | 0.18 s | 0.59 | 0.44 |
| `pcb export svg` video | 0.74 s | 0.50 s | 0.936 / 0.662 s | 0.35 s | 0.67 | 0.48 |
| `pcb export gerbers` video | 1.23 s | 0.67 s | 1.163 / 0.703 s | 0.40 s | 0.55 | 0.33 |
| `pcb upgrade --force` video | 1.03 s | 0.70 s | 1.247 / 0.972 s | 0.55 s | 0.68 | 0.53 |
| `pcb export step` pic_programmer | 1.42 s | 1.09 s | 2.067 / 1.240 s | 0.65 s | 0.77 | 0.46 |

The rows that were already under 0.5 also gain (this run): pic_programmer pdf 0.135 / 0.083 s, svg 0.118 / 0.068, dxf 0.152 / 0.098, gerbers 0.155 / 0.084, upgrade 0.083 / 0.062; kit-dev svg 0.227 / 0.135, gerbers 0.299 / 0.152, upgrade 0.225 / 0.145. Board-load rows: `xtask bench-phases pcb`, 5 runs each, same binaries.

The scaled numbers are estimates: the bench (`cargo xtask bench`, quiet machine) must measure the merged `dev` again.

### Rows still over 0.5 (estimate), and why

- **board-load pic_programmer 0.58, video 0.52; `pcb export pdf` video 0.51; `pcb export dxf` video 0.54; `pcb upgrade --force` video 0.53.** The first triangulation of the zone fills is the rest: on video, one 57,000 to 61,000-point outline per inner layer, and `fracture` (split of collinear outlines with `is_exterior_waist`, the Clipper2 union, the hole bridges) and `split_self_touching_outlines` run in series on it, about 350 ms under load. That is shared geometry code where the connectivity (B2) and zone-fill (B1) lanes work (`geom/shape_poly_set/split.rs`, `fracture.rs`, the Clipper2 port); B2's notes list the cures (an exact y-bucket index for `point_inside` of `is_exterior_waist`, a faster Clipper2 union). pic_programmer's load is 35 ms in all; its 9,750-point fill is most of it.
- DXF on video also spends time in the plot of the 12 MB top copper file; the coordinate formatting is now 4 times faster.

## Proof

- **Identical output.** `C:/kelvin-build/tmp-speed-board/proof2.sh` runs gerbers, drill, svg (single and `--mode-multi`), pdf (single and `--mode-separate`), dxf, pos, step and `upgrade --force` on 37 boards: the 5 bench boards, 12 more demos (`corpus/`), 20 `qa/data/pcbnew` boards of file versions 20200829 to 20260206. `compare.py` compares byte for byte; it removes only date lines, the "Export time" line, the label of the output folder in messages, and UUIDs that are new in an upgraded board (KiCad and Kelvin make random UUIDs for items that have none). Two upgraded boards (complex_hierarchy, issue25580) order teardrop zones by those random UUIDs; they equal as sorted top-level items. Two baseline runs differ only there. Results against the baseline of b85177d42: head `54678a388` with all threads: same 2,032, different 0; with `RAYON_NUM_THREADS=1`: same 2,032, different 0. The same holds for each earlier commit of the branch.
- **`cargo xtask roundtrip`** (head of the writer change, 24 s): byte-identical 768, legacy format 349, failed 3 (the known three: `RoyalBlue54L-Feather` FFC footprint, `plugins/fakeboard`, `teardrop_offcenter_two_segment`). Recorded on `dev`: 767 identical, the same 3 failed (the corpus has one file more).
- **`pcb-roundtrip`** (64 s): identical 602 (3 up to KiCad's heap order), re-save only 47, rejected 3, different 0, error 0. Recorded: identical 602 (4), 47, 3, 0, 0.
- **`board-plot-compare`** (whole corpus, stored KiCad output; 645 s on the writer head, 468 s on the formatter head): 15 cases, 4,210 files equal, 0 different, 0 KiCad failed, on both heads. Recorded: the same 4,210.
- **`gerber-export-roundtrip`** (34 s): 4 boards, 40 layers, 0 failed. Recorded: the same.
- **Tests:** `kelvin-engine` lib, `perf` profile: 2,801 passed, 0 failed, 16 ignored (two new tests). `cargo check --workspace --all-targets`: exit 0.
- `cargo xtask comments`: 0. `network-check`: 0 attempts. `kicad-cli-check`: 1 place, the known `xtask/fixtures/savecopy/savecopy-oracle.cmd:31` (older than the speed phase).
- STEP: the plot gates do not cover it; the 37-board proof does (one STEP per board, all equal).

## For the orchestrator

- Shared code touched: `font/stroke.rs` (stroke font), `geom/shape_poly_set/triangulate.rs` (partition and earcut), `sexpr.rs` (prettify, `Writer::append`), `plot/fmt.rs` and `plot/dxf.rs` (plotter number formatting). Each change keeps the result of the old code exactly.
- `sh C:/kelvin-build/user-files-check` reports the user's `kicad_common.json` with a write time of 2026-11-24 22:24:35 against a baseline of 2026-11-21 14:45:02. That time is five days before this session (2026-11-29 19:05 to 22:20). This session started `kicad-cli` only through `cargo xtask` (`gerber-export-roundtrip`, 16 child processes, private settings folder); no direct call. The file was not repaired.
- Binaries for a re-measure: `C:/kelvin-build/tmp-speed-board/base/` (`dev` b85177d42) and `cand3/` (head `54678a388`); `timing2.py <exe,exe> <runs> <jobs> [boards]` runs them in turn.

## Merge with dev (2026-11-29, `dev` 2999a56ba)

Merge commit `bcf21f1dc`. Two files conflicted.

- `geom/shape_poly_set/triangulate.rs`: both sides stay. The partitioned path of `cache_triangulation` (the connectivity build, through `Board::zone_triangulations`) keeps this branch's code: the cell grid splits on two scoped threads, and `triangulate_partitions` earcuts the cells on up to 8 threads. The unpartitioned path (the 3D render) keeps dev's `triangulate_each_outline` on rayon. One call takes one path only, so no pool runs inside the other.
- `pcb/model3d/cache.rs`: dev's version (`ModelCache::preload`, `is_stale`, `load`, `loads_alone`). This branch's `ModelCache::prefetch` and its two helpers are gone. `prefetch_models` of the STEP export (`pcb/export/step/component.rs`) passes its resolved file names to `preload` with an empty base path, the same call that the component loop makes in `get_model`. Each model loads once. A model already in the cache with the same modification time is not loaded again.
- `crates/engine/Cargo.toml`: one `rayon` line.

Proof, `perf` binaries (`C:/kelvin-build/tmp-speed-board/merged/`):

- 37-board proof (`proof-merge.sh`, baseline the branch head binary `cand3/`): all threads 2,032 same, 0 different; `RAYON_NUM_THREADS=1` 2,032 same, 0 different (the known teardrop zone order of two upgraded boards counts as same).
- 3D render (`render-proof.sh`, references `C:/kelvin-build/tmp-bench/rt/ref`): 57 of 57 byte-identical, with all threads and with `RAYON_NUM_THREADS=1`.
- `connectivity-digest` on the six bench boards: the merged hashes equal those of the branch head binary, which carries dev's connectivity code (B2); also with `RAYON_NUM_THREADS=1`. No binary of `dev` after B2 recorded its digests, so the branch head stands for dev here.
- Engine lib tests (`perf`): 2,802 passed, 0 failed, 16 ignored (the geometry, plot, model3d, S-expression and board writer filters: 375 passed). `cargo check --profile perf --workspace --all-targets`: exit 0. `xtask comments`: 0.

Time, whole process, median, three binaries in turn (branch head `cand3/`, dev `2999a56ba` `devbin/`, merged), machine loaded by other agents (5 `rustc` processes):

| row | runs | branch | dev | merged |
| --- | --- | --- | --- | --- |
| `pcb export pdf` video | 11 | 0.645 s | 0.845 s | 0.660 s |
| `pcb export gerbers` video | 11 | 0.605 s | 0.958 s | 0.622 s |
| `pcb export step` pic_programmer | 7 | 1.401 s | 1.403 s | 1.242 s |
| `pcb render` kit-dev-coldfire | 5 | 6.274 s | 1.568 s | 1.406 s |

The video rows are within the noise of the machine: an alternating run of 20 (`abba.py`) gave pdf 0.854 s branch against 0.834 s merged, gerbers 0.505 s against 0.514 s; the first connectivity build of video (the only shared code that the merge touched on that path) measured 0.317 to 0.461 s branch and 0.325 to 0.399 s merged in six alternating runs.
