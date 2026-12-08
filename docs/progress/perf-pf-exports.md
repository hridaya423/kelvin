# Performance lane pf-exports

Branch `t3/pf-exports-perf`, worktree link `~/Honey/kelvin-wt/pf-exports`, PC build directory `D:/kelvin/build/target-v02-pf-exports`, profile `perf`. Scratch on the PC: `C:/kelvin-build/tmp-perf-pf-exports` (`measure.py`, `run_jobs.py`, `cmp_dirs.py`, `gates.sh`, `stages.sh`; copies of the same files are in `~/kelvin-build/tmp-pf-exports/`).

Scope: `plot/`, `fab/`, `pcb/export/`, `pcb/plot/`, `sch/` (graph, ERC, netlist, `sch/plot/`), `crates/render/src/sch/`, `crates/app/src/shell/sheets.rs`.

## Method

- The "before" binary is `C:/kelvin-build/perf-bin/kelvin.exe` (v02 `5f4439333`), copied to `base-kelvin.exe`; its outputs of the five boards (jetson, vme-wren, video, pic_programmer, kit-dev-coldfire) are in `base/` on the PC. `cmp_dirs.py A B` compares two output trees (zip and tgz members by content, dates masked).
- `KELVIN_STAGES=1` prints the time of each stage (module `crates/engine/src/stage_trace.rs`; temporary, removed in the last commit of the lane).
- The PC is loaded by 10 to 15 other lanes (rustc count 15 to 49): wall times are indicative; the stage times below were taken in one quiet minute. Peak memory is the peak working set of the process (`measure.py`).

## Baseline (before the first edit, loaded PC, best of 3, wall seconds / peak MB)

| board | gerbers | ipc2581 | odb zip | render | sch pdf | sch erc | step |
| --- | --- | --- | --- | --- | --- | --- | --- |
| jetson | 2.20 / 301 | 10.06 / 533 | 11.59 / 857 | 5.81 / 893 | 2.06 / 97 | 1.11 / 92 | 1.78 / 281 |
| vme-wren | 5.55 / 408 | 4.28 / 424 | 4.14 / 433 | 5.41 / 1305 | 2.51 / 195 | 2.21 / 198 | 4.04 / 488 |
| video | 0.41 / 85 | 0.54 / 89 | 0.62 / 103 | 1.61 / 323 | 0.42 / 43 | 0.30 / 45 | 2.61 / 264 |

Scoreboard (quiet machine, 2026-11-30): odb jetson 5.86 s / 874 MB, gerbers vme-wren 3.43 s, render vme-wren 3.10 s.

## Profile (stage times, ms, jetson / vme-wren, build with the first changes)

- `pcb export odb`: get_board 326 / 137, connectivity 184 / 287 (not mine: pf-open, pf-drc), make_layer_entity 46 / 15, init_eda_data 489 / 154, layer features 137 / 22, text 12 / 17, archive 1213 / 614.
- `pcb export ipc2581`: get_board 117 / 145, connectivity 172 / 287, components 450 / 98, layer_features 1281 / 587, bom 151 / 51, xml text 277 / 167.
- `pcb export gerbers`: get_board 263 / 560 (not mine), plot of all layers 307 / 63. The layers already plot on all cores; nothing in the plot is left to gain beyond the load.
- `sch export pdf` vme-wren: load 130, plot_connectivity recalculate 222, items 29, pdf pages 471, end_plot 208.
- `sch erc` vme-wren: load 115, recalculate 198, Erc::new 236, checks about 210 in total.

## Findings (lead, verdict, gain, commit)

Numbers: loaded PC, best of 3 wall seconds / peak MB, before = v02 binary (`base`), after = the lane's binary of the commit. Outputs of all jobs below are equal to `base/` (`cmp_dirs.py`: 587 files for the PCB jobs, 141 for the schematic and IPC/ODB jobs of build 5, dates masked, zip and tgz members by content).

| lead | verdict | before | after | commit |
| --- | --- | --- | --- | --- |
| ODB: a heap string per coordinate; layers on one thread; package clones; package per pad | confirmed | jetson 11.59 s / 857 MB, vme-wren 4.14 s / 433 MB | 1.18 s / 367 MB, 0.92 s / 436 MB | 376866402 |
| ZIP: entries and big entries deflate one after another | confirmed | (in the ODB figure) | odb tgz jetson 2.72 s, vme-wren 1.55 s | 07b4dce81 |
| IPC-2581: per-coordinate strings, package keys, BOM clones | confirmed | jetson 10.06 s / 533 MB, vme-wren 4.28 s / 424 MB | 6.81 s / 693 MB (memory worse: the 226 MB output string) | c5eb094a5 |
| IPC-2581: the whole XML is built as one string | confirmed | 693 MB | jetson 2.67 s / 446 MB, ipc2581z 3.98 s / 437 MB (deflate bound: 8.9 s of CPU), vme-wren 1.33 s / 443 MB | 69385eada |
| PDF: level 9 deflate inline in the page loop | confirmed | sch pdf jetson 2.06 s, vme-wren 2.51 s | 1.40 s, 1.11 s | cff1c1210 |
| schematic plot connectivity: all items scanned for each sheet | confirmed | recalculate 222 ms (vme-wren) | grouped by screen | 376866402 |
| gerbers | too small: the plot is 63 to 307 ms on all cores; the rest is board load | | | |

## Findings added after the first table

| lead | verdict | before | after | commit |
| --- | --- | --- | --- | --- |
| schematic graph: every line lookup scans all wires; bus entries by pairs | confirmed | sch erc vme-wren 2.21 s, jetson 1.11 s | 0.69 s, 0.53 s (best of 3) | 269fea98d |
| ERC: no-connect counts per pin, all pin pairs, sheet path strings per use | confirmed | in the ERC figure above | in the ERC figure above | 3b51e0ec5 |
| `Connection::clone` copies fields that nothing reads | confirmed | | | 593e67234 |
| `pcb render` and STEP clone the loaded board | confirmed | render jetson 5.81 s / 893 MB, vme-wren 5.41 s / 1305 MB; step vme-wren 4.04 s / 488 MB, jetson 1.78 s | 2.35 s / 900 MB, 3.45 s / 1294 MB; 2.90 s / 479 MB, 0.62 s | cc7dc389d |
| PDF numbers formatted through the general printf path | confirmed | sch pdf jetson 1.40 s, vme-wren 1.11 s | 0.93 s, 0.91 s | 90ebb353c |
| board plot jobs build connectivity for layers that never read it (Edge.Cuts, Fab, CrtYd, user layers) | confirmed (input of the open-path investigator, `perf/neon2/open.md` Finding 5) | svg Edge.Cuts,F.Fab,F.CrtYd jetson 0.75 s, vme-wren 0.90 s, video 0.37 s | 0.52 s, 0.31 s, 0.18 s (best of 5); outputs equal (`cmp_dirs`: 15 files) | the commit of this note |
| teardown of the loaded board on the critical path (`DropLater`, drop on a thread that the process end cancels) | small | A/B on the same binary, best of 6, sync vs async drop: gerbers jetson 852 / 796 ms, vme-wren 2237 / 2214 ms; odb 803 / 746, 854 / 813; ipc2581 and step: no difference (within 3 %) | | the same commit |

The layers that read connectivity are copper and the silk, mask, paste and adhesive layers (a through-hole pad maps them to copper, `pad_flash_layer`). `LoadedBoard::connect_for` builds it when one of them is plotted, always for the Gerber job file and always before `fill_all_zones` (net propagation changes the nets the fill reads). A plot of copper, silk, mask or paste still builds it.

## Where the time is now (loaded PC, best of runs, wall seconds)

| command | start | now | factor | what remains |
| --- | --- | --- | --- | --- |
| odb jetson | 11.59 | 1.26 | 9.2 | board load 0.33, connectivity 0.18 (pf-open, pf-drc), `init_eda_data` 0.45, layers on all cores, 6.9 MB zip |
| odb vme-wren | 4.14 | 1.07 | 3.9 | the same, load 0.14 + connectivity 0.29 |
| ipc2581 jetson | 10.06 | 1.93 | 5.2 | 227 MB of XML: 120 MB/s end to end, formatting on all cores; load + connectivity 0.3 |
| ipc2581 vme-wren | 4.28 | 1.63 | 2.6 | load + connectivity 0.43 |
| gerbers jetson | 2.20 | 1.18 | 1.9 | load 0.26, plot 0.31 (all cores), job file, 18 MB written |
| gerbers vme-wren | 5.55 | 2.2 to 5.3 (load of the PC) | 1 to 2.5 | load 0.56 + connectivity 0.29 + zone refill (pf-fill) |
| sch pdf jetson / vme-wren | 2.06 / 2.51 | 0.93 / 0.91 | 2.2 / 2.8 | load 0.13, connectivity 0.2, page plot 0.47, end_plot (compression on the pool) |
| sch erc jetson / vme-wren | 1.11 / 2.21 | 0.53 / 0.69 | 2.1 / 3.2 | load 0.12, connectivity 0.2, `Erc::new` |
| pcb render jetson / vme-wren | 5.81 / 5.41 | 2.35 / 3.45 | 2.5 / 1.6 | 3D adapter `init_settings` 1.8 to 2.9 s, scene build (the 3D lane) |
| pcb step vme-wren / jetson | 4.04 / 1.78 | 2.9 / 0.62 | 1.4 / 2.9 | model load and the 3D adapter |

None of these reaches 100 times. The floor is not the disk or the compressor: jetson IPC writes 227 MB in 1.9 s (0.12 GB/s) against an NVMe disk that is not measured here but is far above that; the compressed variant `ipc2581z` takes 8.9 to 9.0 s of CPU for the same 227 MB (measured, `cpu` column of `measure.py`), about 25 MB/s per core including formatting, so on 16 cores deflate at KiCad's level bounds it near 0.6 s. What sets it is the load of the board (parse 0.3 to 0.5 s, single thread, plus connectivity 0.2 to 0.3 s, in the commands' process every time) and, for the big files, one pass of formatting on the cores. Under half a second for every export needs a board that is already loaded (a session, or the mapped cache of pf-open) and the connectivity shared between the jobs of one run; the one-shot process pays 0.3 to 0.8 s before the first byte.

## For another lane

- pf-open / pf-drc / pf-fill: board load (0.14 to 0.56 s) and `build_connectivity` (0.18 to 0.29 s) are now the largest single costs of every export. An export command that takes a loaded board and its connectivity (`export_*_of(job, loaded)`, as `export_svg_of` already does) would remove both in a session. The exports need: gerbers/svg/pdf/dxf the board, the project file, the drawing sheet and connectivity only for copper, silk, mask and paste layers; drill and pos the board only; ipc2581, odb, gencad, step connectivity (`flash_layer`).
- 3D lane: `pcb render` and `pcb export step` spend 1.8 to 2.9 s in the adapter's `init_settings` and the model load; the render of the first frame is 0.4 s after that.
- Zone refill in gerbers (`check_zones_before_plot`) is the whole difference between the gerbers of vme-wren and of jetson.
- The sheet scene cache of the app (sheet switch within one frame) is not built: `build_sheet_scene` was not measured with `sch_snap --time`, and the cache needs a key of sheet, revision, zoom and colour configuration plus the derived `Sheets` state; build it off the UI thread with `detached`. It stays open for an app lane.

## What a reviewer should attack first

1. `LoadedBoard::connect_for`: the list of layers that read connectivity (copper, silk, mask, paste, adhesive) and the order with `fill_all_zones`; a job that reads `loaded.connectivity` on another layer would read an empty value.
2. The chunked deflate (`deflate_entry`, 1 MB, sync flush, final empty chunk): equal bytes to a single deflate is proven by the zip members compared by content, not by identical compressed bytes; a tool that compares the compressed bytes of a zip would differ.
3. `DropLater` in the jobs: a panic in a destructor now happens on another thread.
4. PDF `Deferred` streams: the xref offsets and `/Length` are resolved at the end by shifting; a plot that writes into the stream after the first deferral is the risk.
5. The `%g` fast path in `write_double` for 1e-4 to 1e5: exact by the property test; check values near the decade edges.

## Wording of the zip claim (critic finding F1)

A zip with a member over 2 MiB is member-identical to the v02 and the KiCad writers (names, sizes, CRC, inflated content), not byte-identical: members over 2 MiB deflate as independent 1 MiB chunks with a sync flush, which makes the archive about 0.2 to 0.4 % larger than a single deflate of the member (critic: 17 MiB of text 4,272,955 to 4,291,362 bytes). Measured against KiCad's own archives (`kicad-cli` through `kcli`, same board, PC, 2026-12-07):

| board | ODB++ zip Kelvin / KiCad | IPC-2581 zip Kelvin / KiCad |
| --- | --- | --- |
| vme-wren | 4,133,881 / 4,148,712 (-0.36 %) | 7,168,323 / 7,451,191 (-3.8 %) |
| video | 913,797 / 915,202 (-0.15 %) | 1,207,217 / 1,239,726 (-2.6 %) |
| jetson | 7,121,596 / 7,129,042 (-0.10 %) | 10,477,409 / no KiCad file: stopped at 1,500 s |

Kelvin's archives are smaller than KiCad's on each of the five pairs that exist, so the chunking costs nothing against the reference. `zip` and `zip_stream` now return `ZipLimit` for a member over 4 GiB, a name over 65,535 bytes or 65,535 members (F2), and `threads::drop_later` is the one drop-later worker of the engine and the app (F3).

## A1: one parsed board for the jobs of `kelvin jobset run` (host.md Finding 4)

What it is: a `BoardCache` (`pcb/board_cache.rs`) holds the parsed `Board` per file while a jobset runs. The jobset runner owns it and hands it to each job in `JobBase`; outside a jobset the field is empty and a command reads as before. each job gets its own clone, so a job cannot change what the next one reads. Dropped after `special_execute`, `special_copyfiles`, upgrades, imports and a DRC job that saves the board. The last job that reads the board, and every job that refills zones, takes the cached board instead of cloning it. Connectivity, zone triangulation and the schematic are NOT shared.

Exactness: four jetson jobsets (PC, 2026-12-07) give the same files with and without the cache (`cmp_dirs.py`, dates masked): `light` 44, `release` 44, `drcfirst` 44, `verify` 48 files. `verify` renames one reference through a `special_execute` that keeps the file's size and time; both runs show `Z288`.

Numbers (loaded PC, wall times noisy, CPU seconds are the steadier figure; without -> with the cache, runs interleaved):

| jobset | wall best / median s | cpu median s | peak MB |
| --- | --- | --- | --- |
| light: gerbers, drill, pos, stats, svg, ipcd356 (7 runs) | 1.86 / 2.10 -> 1.27 / 1.63 | 11.72 -> 8.08 | 366-377 -> 346-362 |
| release: gerbers, drill, pos, odb, ipc2581, drc (4 runs) | 5.12 / 6.16 -> 4.34 / 9.84 | 35.98 -> 31.41 | 663-763 -> 664-704 |
| drcfirst: drc first, then the exports (7 runs, before the refill rule) | 18.51 / 30.00 -> 7.59 / 11.70 | 46.78 -> 37.20 | 637-757 -> 639-730 |
| verify: refills, special_execute, 11 jobs (4 runs) | 19.85 / 25.11 -> 19.39 / 24.18 | 101.00 -> 101.04 | 706-726 -> 655-746 |

The claim of 2.7 to 3.5 s for six jobs is not met: only the parse is shared. The rest of the claim is `build_connectivity` and zone triangulation per job, which need `Clone` on the connectivity data and a board whose nets are already propagated.

Gate (PC, perf profile, the committed head, 2026-12-07): `comments` 0 forbidden; `cli-jobs-compare jobset` 80 cases, 71 equal, 2 equal apart from the violation order, 7 different. The 7 are the known gencad `PART` order. To show that the cache causes none of them, the gate ran twice with one binary, cache off and cache on (a temporary switch, not committed): the same counts, and the 257 Kelvin output files of the 7 cases are equal after masking dates, the scratch path and render times.

Current numbers, on the merged code (`1583da1f9`, v02 with the runner-owned cache; PC, 2026-12-08, same script, a temporary env switch not committed). The four jobsets give equal files with and without the cache (44, 44, 44, 48). These replace the table above as the A1 figures; the machine was loaded and wall times swing by a factor of four, so read the CPU column.

| jobset | wall best / median s | cpu median s | peak MB |
| --- | --- | --- | --- |
| light (7 runs) | 1.80 / 6.21 -> 1.31 / 3.80 | 10.81 -> 7.78 | 356-387 -> 352-362 |
| release (4 runs) | 35.88 / 50.98 -> 26.70 / 38.69 | 43.46 -> 39.80 | 660-740 -> 648-664 |
| drcfirst (7 runs) | 11.93 / 48.04 -> 10.91 / 31.71 | 38.41 -> 33.09 | 638-751 -> 632-755 |
| verify (4 runs) | 30.23 / 58.86 -> 41.98 / 53.72 | 100.45 -> 95.82 | 666-781 -> 677-757 |

## What the command-line client would need from an engine host (host.md Finding 1, not ordered)

- Request: the command words, the working directory, the absolute input and output paths, and every environment variable that changes output (`KICAD*` paths, text variables, `KELVIN_OFFLINE`).
- Response: the exit code, stdout and stderr in their order, and the list of written files. The same command without a host must give the same bytes.
- Freshness: the host cannot see why a file changed, so size and modification time are not enough (the `verify` jobset changes a board and keeps both). It needs a content hash per input, including the schematic sheets, project file and library tables.
- A build id in the handshake, so a client never uses a host of another build.
- Commands that start programs (simulator, git, plugins, `special_execute`) stay in the client.

## Parallel PDF pages (sch.md Finding 6, step 2)

What it is: workers plot the pages of one window (2 x threads) into detached buffers; the main plotter takes them in page order, assigns the stroke-font codes, plots the bitmaps in their place, and allocates the objects. A page that needs an outline font or a bitmap in the drawing sheet is plotted on the main thread as before.

Exactness: 444 corpus cases (148 projects from demos and qa/data/eeschema, three option sets), 1143 pages: 0 different from the serial binary, dates masked. 21 pages took the serial path.

| `sch export pdf` (loaded PC, 7 runs, interleaved) | wall best / median s before -> after | peak MB |
| --- | --- | --- |
| vme-wren | 1.02 / 1.25 -> 0.89 / 0.92 | 195-198 -> 195-198 |
| jetson-agx-thor-baseboard | 0.73 / 1.17 -> 0.67 / 0.88 | 105-109 -> 105-110 |
| video | 0.167 / 0.260 -> 0.138 / 0.172 | 44-45 -> 46-48 |
| kit-dev-coldfire | 0.093 / 0.115 -> 0.088 / 0.109 | 38-39 -> 37-41 |
| pic_programmer | 0.065 / 0.087 -> 0.062 / 0.080 | 36 -> 35-37 |

Peak rises by about 2 MB on `video`. Ruled exception (orchestrator, 2026-12-08): accepted, +2 MB on `video` only, unchanged on vme-wren and jetson, for the gain on the large PDFs. An earlier run of the same measurement on another build (without the bitmap step) gave 0.83 / 1.12 -> 0.63 / 0.79 on vme-wren: the loaded PC moves these by more than 20 %.

sch.md claims: "stroke-only pages can deflate in the worker" is refuted (stroke-font codes are assigned document-wide in first-seen order, so a page's bytes depend on the pages before it). "150 to 180 ms cold" is not reached: the gain is 1.1x to 1.4x.

## Netlist writers without the document tree (sch.md Finding 3, step 2)

What it is: each `comp`, `libpart` and `net` is formatted when it is complete and kept as text; the tree is consumed while the document is written.

Exactness: 444 corpus cases (`kicadsexpr`, `kicadxml`, `python-bom`): 0 different, dates masked.

| (loaded PC, 5 runs, interleaved) | peak MB before -> after | wall median s |
| --- | --- | --- |
| vme-wren netlist | 275-276 -> 196-198 | 1.29 -> 1.05 |
| vme-wren xml | 258-260 -> 197-198 | 1.08 -> 1.18 |
| vme-wren python-bom | 258-260 -> 196-199 | 1.24 -> 1.03 |
| jetson netlist | 115-118 -> 92-107 | 0.73 -> 0.67 |
| video netlist | 46-47 -> 42-43 | 0.20 -> 0.18 |

Wall time is unchanged within noise; CPU seconds fall a little (vme-wren 1.80 -> 1.64). sch.md claimed 146 MB less peak: changed, measured 61 to 78 MB on vme-wren.

Gates for both (PC, perf profile, head `a8b5d5a7c`): `netlist-compare` exit 0 (python-bom 239 equal, 0 different, 2 known KiCad failures), `plot-compare` exit 0, `cli-jobs-compare "sch export"` 351 of 351 equal, `comments` 0 forbidden.

Gate hazard (`xtask/src/cli_jobs.rs`, `run_in_copy`): every run of `cli-jobs-compare` uses the same `cli-jobs/tmp` folder and removes it around each case, and removes new identifier folders in `LOCALAPPDATA/Temp`. A second run at the same time takes the first one's TEMP away. One `jobset` run on this head showed 27 differences, all "Failed to create temporary directory", "Failed to create file" or "Could not write" under `<TEMP>`.

Fixed: the TEMP folder, the KiCad work folder and the staging folder of a cached run are under the run's own `scratch-<pid>`; a LOCALAPPDATA identifier folder is deleted only when the child of that case named it (the only such folder on the PC on 2026-12-08 held a `swap.vhdx` that is not ours). Proof: two `cli-jobs-compare jobset` runs started 20 s apart, with two other `xtask` processes on the machine: each 80 cases, 71 equal, 2 equal apart from the violation order, 7 different (gencad `PART` order), 0 temp-folder failures. Unit test `the_folder_of_any_run_reads_as_the_folder_of_the_stored_kicad_run`. Still shared between runs: `cli-jobs/diff/<case>` (read after a run only).

On the merged head `1583da1f9` (v02 merged; PC, 2026-12-08): `netlist-compare` exit 0 (python-bom 239 equal, 0 different, 2 known KiCad failures), `plot-compare` exit 0, `cli-jobs-compare "sch export"` 351 of 351 equal, `cli-jobs-compare jobset` rerun 80 cases, 71 equal, 2 equal apart from the violation order, 7 different (all gencad `PART` order, 0 temp-folder failures), `comments` 0 forbidden. Built with the temporary jobset env switch in the tree, unset for the gates.

## Minor items of c-exp (`de660605a`, `adb1ba883`, `33188e8be`)

1. A drawing sheet with a bitmap that is not for the first page only, or an outline default font, sends the whole document down the serial path: the check runs once, and no page is plotted twice.
2. `sch::plot::pdf_pages_tests` reaches the redo path (an image that does not decode, a minimum pen width that differs).
3. `Child::Formatted` carries its syntax; both writers assert it, the XML writer also the depth. A test compares an early-formatted entry with the tree.
4. `plot/pdf.rs` is 709 lines; the text functions are in `plot/pdf_text.rs`, the detached pages in `plot/pdf_detached.rs`.

CPU seconds before and after (loaded PC, median of 5, `sch export pdf`; peak memory unchanged within 1 MB):

| case | 1 thread | 2 threads | all threads |
| --- | --- | --- | --- |
| vme-wren, sheet with a logo | 2.56 to 2.16 | 2.05 to 2.06 | 2.58 to 1.66 |
| vme-wren, `--default-font Arial` | 2.97 to 2.31 | 3.22 to 2.89 | 4.97 to 3.41 |
| jetson, sheet with a logo | 1.28 to 1.27 | 1.12 to 1.09 | 1.72 to 1.88 |
| jetson, `--default-font Arial` | 1.80 to 1.47 | 1.62 to 1.39 | 1.91 to 1.48 |

Sample gate (2026-12-08): 40 PDF cases against the binary before the change (5 boards; default, black and white, logo sheet, Arial; 1 and all threads), 0 different. `plot-compare pdf` 5 roots equal. `netlist-compare` on video, kit-dev, jetson, vme-wren, complex_hierarchy: 0 different. `board-plot-compare --format pdf` on video, jetson, ecc83, pic_programmer: 0 different. `comments`: 0 forbidden. Engine tests `pdf xnode netlist`: 18 passed.

## JPEG and interlaced PNG in plots (`028037252`)

Both were left out of schematic plots without a message. KiCad writes decoded pixels, so JPEG pixels must be libjpeg's. Against libjpeg-turbo on 16 JPEGs: zune-jpeg (already a dependency) differs on 2 to 27 % of samples (max 12), jpeg-decoder on 2 to 14 % (max 3), the mozjpeg crate on none. `sch/wx_image::decode` uses mozjpeg for JPEG; interlaced PNG rows come from the png crate; `plot/png.rs` writes pHYs in pixels per metre as wxImage does.

- mozjpeg 0.10.13 and mozjpeg-sys 2.2.3, default features off (no SIMD, no nasm): C compiler only, vendored sources, no network in the build script. Licences IJG (mozjpeg), IJG, zlib and BSD-3-Clause (mozjpeg-sys), all GPL-3-compatible.
- Cost on the PC: clean release build of mozjpeg and its dependencies 22.7 s; `kelvin.exe` (perf profile) 82,627,584 to 82,799,104 bytes (+171,520). Linux build not tried.
- Against `kicad-cli`, 26 images (16 JPEGs, CMYK, 96 dpi, 40 dpcm, 6 interlaced PNGs, 1 PNG with unknown unit): decompressed PDF image streams equal in all 26, colour and black and white; SVG picture bytes equal for the 19 JPEGs.
- Sample gate: `plot-compare` pdf and svg on jetson, vme-wren, tinytapeout, v_i_sources equal; 40 earlier PDF cases unchanged; `comments` 0; 74 focused engine tests pass; the 5 new or tightened tests failed before.

## SVG pictures and PDF compression (`e66063312`, `047ddb4a3`)

Found by the comparison above, both older than this lane.

- The SVG plotter had its own PNG writer, which differed from wxImage in 46 of the fixture cases (zlib header of small images, no palette). It now calls `sch::wx_image::plot_png`; `plot/zlib.rs` and `plot/zlib_trees.rs` are gone (1,101 lines).
- PDF streams were compressed by miniz_oxide, KiCad compresses with zlib (level 9, window 15, memory level 8, default strategy). They now go through the zlib that the PNG writer already links (libz-sys, no new dependency or build step).
- Against `kicad-cli`: whole PDF files equal but for the date in 21 of 21 cases (6 demo schematics in colour and black and white, 3 multipage board PDFs, 6 image schematics), 6,015 of 6,015 compressed streams equal; 96 of 96 picture checks (PDF image streams and SVG pictures) equal. `comments` 0.
- Cost: compressing the 11.9 MB of streams of a jetson schematic PDF takes 0.38 s of CPU against 0.19 s before (Mac, release, one thread; the export compresses on the worker pool). The file is 1 % smaller.

## A closed export form keeps its result (`cbb52638a`, `2a9e6ea06`)

The receiver of a running export lived in the form, so closing the dialog dropped the result. Running exports now live in the window's palette state (`Session::exports`); a result whose form is gone becomes a toast with the file written or the error (a job with a report says how many messages it had). `an_export_that_ends_after_its_form_closed_still_says_whether_the_file_was_written` fails on the old code and passes; app tests `plot_tests`, `palette::`, `export`, `census`: all pass (Mac).

## PDF image reuse (`f0216e6e2`)

KiCad's `findHandleForImage` (`PDF_plotter.cpp`) also compares the bitmap type, so pixel-equal PNG and JPEG pictures keep two objects. `PlotImage::kind` carries it. The mask comparison has nothing to port: wxImage creates no mask for PNG or JPEG (`imagpng.cpp` allocates alpha at the first pixel that is not opaque), and Kelvin plots no other type. Without alpha the fourth byte of `rgba` is 255 from both decoders, so comparing `rgba` equals KiCad's RGB comparison. Test fails before (1 object, 2 expected); `kicad-cli` byte comparison 3 of 3 (two PNG and two JPEG pictures with equal pixels: 2 objects in both; jetson; vme-wren); `comments` 0.

## BMP and GIF pictures

A BMP or GIF picture was left out of schematic and drawing-sheet plots; `kicad-cli` plots them. `sch/wx_image/bmp.rs` and `gif.rs` port wxWidgets 3.3.1 `imagbmp.cpp` and `gifdecod.cpp` (no new dependency). `PlotImage` carries wxImage's mask: the PDF writer puts the render settings' background colour in masked pixels and writes a soft mask, the PostScript writer writes white, the reuse test compares the mask colour. `RenderSettings::background_color` is new (schematic and board background).

- The PNG writer differed from wxImage in two palette cases, both fixed: a mask colour that no pixel uses is black in the palette; a palette picture with alpha states the alpha of every entry (older than this item, it also changed SVG plots of such PNGs).
- Real wxImage (wxPython of the KiCad install) is the oracle of 25 new fixtures (`tests/data/wximage/make_branch_fixtures.py`, `golden.json`): 1, 4, 8, 16 and 32 bit, RLE4, RLE8, bit fields, top-down, the old header; GIF with a frame smaller than the screen, local table, interlace, 87a, two frames, a bad second frame, truncation, no trailer.
- Against `kicad-cli`, whole files but for the date, PDF and SVG in colour and black and white, and PostScript, on 35 pictures: 162 of 175 equal; a drawing sheet with a masked GIF in a schematic PDF and a board PDF: 2 of 2; the PNG and JPEG sample (3 files): 3 of 3. 78 focused engine tests pass, `check --workspace --all-targets` passes, `comments` 0.
- The 13 that differ are broken GIF files. Truncated or without a trailer (`gcut`, `gnotrailer`): `kicad-cli` itself fails with exit 3 in some runs and not in others (4 of 8 for `gnotrailer`), and its output for the truncated one changes from run to run; where it plots the file without a trailer, the PDF bytes equal Kelvin's. Bad second frame (`gbadsecond`): see below.

## Unreadable picture data and opaque PNGs

- A schematic whose picture data wxImage cannot read now fails to load ("Failed to read image data.", `kicad-cli` path: "Failed to load schematic", exit 3). In a sub-sheet the items before the picture are kept, the error is reported and loading goes on, as KiCad does. The check is in `parse_image` (`sch/sch_read_items.rs`), the one reader of `(image` in an s-expression schematic, so it covers `load_schematic` (CLI jobs, engine and app open, ERC, netlist, plot), paste, Import Sheet and design blocks, `sch upgrade`. The legacy `.sch` reader does not change: KiCad ignores the failure there. The Altium importer now refuses such a picture with "Error reading image", as KiCad does.
- Loaded although Kelvin cannot decode them, because KiCad reads them: TIFF, ICO, CUR, ANI, WebP, IFF, PCX, PNM, TGA, XPM (by signature, so a broken one is not refused), and a BMP whose header is good (KiCad reads past the end of a truncated one into its buffer). Kelvin still does not plot those formats.
- PNG: a bad zlib checksum now fails the load; no alpha channel when every pixel is opaque; the transparency key of a grey picture gives alpha. 7 fixtures from the wxPython of the KiCad install, with the rotated and mirrored PNG bytes.
- Against `kicad-cli`: exit codes of 31 picture files equal (for a PNG without IEND `kicad-cli` crashes and Kelvin exits 3); the sub-sheet case gives the same netlist exit and the same words in both SVGs; an opaque RGBA picture rotated and saved by Kelvin equals the wx bytes, and plots equal (PDF colour and black and white, SVG); `sch upgrade --force` of that file gives the same bytes in `kicad-cli` and Kelvin; PDF sample 3 of 3 equal. KiCad also prints libpng warnings for broken PNGs; Kelvin does not.
- The full engine suite did not finish within 15 minutes on the loaded Mac (2,309 passed, 1 failed on a fixture without pixel data, since fixed); the 202 tests of the touched areas pass.

## Sheets that did not load completely

Ordered by the orchestrator after the data loss seen in a probe (261 bytes to 161). Entry: `docs/deviations.md`, "Lane pf-exports".

- Load: a sub-sheet keeps what was read before the error, as `loadHierarchy` does, for syntax errors too (`sexpr::parse_partial`; the finished symbols of an unfinished `lib_symbols` stay) and for legacy `.sch` sub-sheets. The root still refuses. The error text in `load_errors` is `file: error`.
- Save: `Schematic::kept_from_writing(target)` is asked by the save, Save As, sheet copy and autosave. `Engine::kept_sheets()` holds the warnings of the last save.
- Kept as before: text after the closing bracket of a sub-sheet is an error in Kelvin (KiCad ignores it); such a sheet now shows all its items and is not written over. A file that is not UTF-8 loads empty and is not written over.
- Not changed: the instances in a good sheet that belong to sheet paths behind the error are written as KiCad writes them, from the hierarchy that loaded.
- Gates (PC, debug, 2026-12-08): engine tests (10 filters) 175 passed; ax 27 passed; app 91 passed, 1 ignored (its own long test); with `kept_from_writing` forced to nothing, 6 of the 10 new engine tests fail (the 6 that save); `sch-roundtrip` complex_hierarchy 8, jetson 17, video 17 identical, 0 different; PDF sample 3 of 3 equal to kicad-cli; `comments` 0; `check --workspace --all-targets` clean.

## Later

- Exports that run on the frame (`Runner::Now` and the query exports in `shell/export.rs`: VRML, IDF, HyperLynx, Specctra DSN; schematic plot, print, BOM, reports). Longest on jetson: VRML, about 31 to 35 s of window freeze (CLI wall of `pcb export vrml`, perf build, board load of about 0.4 s included). Schematic plot is about 1 s warm (PDF 1.2 s, DXF 1.4 s, SVG 0.9 s). IDF, HyperLynx and DSN were not timed. The fix needs the query to run on a snapshot of the engine: not a few lines. For VRML it is a user-visible freeze, worth doing first.
- 3D render (`pcb render`, adapter `init_settings` and model load, 1.8 to 2.9 s): not profiled again in this lane (wind-down of speed work). State and stage times are in `docs/progress/speed-render3d.md`.

- `sch export pdf` on vme-wren, about 0.9 s: the rest is load, `plot_connectivity` (`screen_load_trees`, lane pf-sch's step) and the compression tail. Compressing inside the workers needs the font codes before plotting, which means a first pass over every text: a large change.
- Outline-font and drawing-sheet-bitmap pages in the workers (21 of 1143 corpus pages): not worth a change.

## Gates

On the tree of `88be49491` (v02 `91e9a0793` merged; PC, perf profile, 2026-12-07; `C:/kelvin-build/tmp-perf-pf-exports/gates-head2/summary.txt`):

- `cargo check --workspace --all-targets`: 0 errors.
- Engine tests `plot::`, `pcb::export`, `pcb::connectivity`, `sch::connectivity`, `sch::erc`, `sch::plot`, `threads` (Mac): 111 passed, 0 failed.
- `board-plot-compare`: exit 0.
- `fab-export-compare`: exit 1 from gencad only (74 equal, 16 different, as before the lane). drill 581, pos 269, ipcd356 46, stats 91, ipc2581 133, odb 132 equal, 0 different; 3 known KiCad failures each for ipc2581 and odb.
- `erc-compare`: exit 0. `oracle erc`: 423 stored, 2 refused by KiCad as expected, 0 failed.
- `netlist-compare`: exit 0. `plot-compare`: exit 0.
- `cli-jobs-compare "sch export"`: 351 of 351 equal. `cli-jobs-compare "sch erc"`: 76 equal, 2 equal apart from the violation order, 0 different.
- `comments`: 0 forbidden.

