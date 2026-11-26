# Finish gates, board half (`gates-board`)

Branch `t3/specctra-ses-import`, merged with `dev` (`266d44991`) at the start. Gate programs run from copies in `C:/kelvin-build/gates-gb` (debug build of `C:/kelvin-build/target-gates-board`); logs `C:/kelvin-build/gates-gb/<name>.log`, one line per run in `summary.txt`. Last record = `docs/progress/gates-orchestrator.md` and the lane files.

| Gate | Result of this run | Last record | Verdict |
| --- | --- | --- | --- |
| `roundtrip .kicad_pcb` (18 s) | identical 171, legacy format 134, failed 2 (`plugins/fakeboard`, `teardrop_offcenter_two_segment`: not S-expression files) | roundtrip over all four extensions: 767 identical, 3 failed | pass (same failures) |
| `roundtrip .kicad_mod` (1 s) | identical 282, legacy format 61, failed 1 (`royalblue54L_feather` FFC footprint: trailing content) | same line | known difference |
| `pcb-roundtrip` (130 s) | identical 602 (4 up to heap-address order), re-save only 47, rejected by both 3, different 0, error 0 | identical 602 (4), re-save only 47, rejected 3, different 0, error 0 | pass |
| `pcb-roundtrip stock/` (239 s) | identical 15,467, re-save only 1 (`Symbol.pretty/Smolhaj_Scale_0.1`), rejected 0, different 0, error 0 | identical 15,467, re-save only 1 | pass |
| `connectivity-compare` (177 s) | no fills: equal 181, different 0; fills: equal 120, different 0; no oracle 6; errors 0 | equal 181 and 120 | pass |
| `ipc356-compare` (96 s) | equal 304, different 0 (79,550 records), refused by KiCad as expected 3, errors 0 | equal 304, 3 refused | pass |
| `gerber-export-roundtrip` (29 s) | 4 boards, 40 layers, 0 failed | 4 boards, 40 layers, 0 failed | pass |
| `fp-svg-compare` (246 s) | equal files 3,525, different 0, KiCad failed 0 | 3,525 equal | pass |
| `fab-export-compare drill` (213 s) | equal 581, different 0 | 581 | pass |
| `fab-export-compare pos` (150 s) | equal 269, different 0 | 269 | pass |
| `fab-export-compare ipcd356` (13 s) | equal 46, different 0 | 46 | pass |
| `fab-export-compare gencad` (127 s) | equal 90, different 0 | 90 | pass |
| `fab-export-compare ipc2581` (571 s) | equal 133, different 0, known KiCad failures 3 (jetson) | 133, 3 | pass |
| `fab-export-compare odb` (476 s) | equal 132, different 0, known KiCad failures 3 (tinytapeout) | 132, 3 | pass |
| `board-plot-compare` (2,004 s) | 15 cases, 4,210 files equal (gerbers-x2 852, nox2 852, drill-origin 55, svg-multi 872, svg-single-bw 43, ps-multi 344, dxf-multi 344, dxf-contours 344, pdf-separate 344, pdf-multipage 43, subtract-mask 57, common-edge 8, kicad-ext 44, svg-crossout 6, dxf-crossout 2), 0 different, 0 KiCad failed | 15 cases, 4,120 files equal (833, 833, 55, 854, 42, 336 ...) | pass (corpus grew by 90 files, all equal) |
| `drc-rules` (17 s; needs the repository root as working directory) | fixtures equal 33, different 0, errors 0 | fixtures equal 33 | pass |
| `fab-export-compare stats` (53 s) | equal 91, different 0 | 91 | pass |
| `model3d-compare` VRML family (14 cases) | `vrml`, `vrml-inline`, `-memory` variants: 10 of 10 byte-identical; `vrml-models*`: 5 of 5 byte-identical; `vrml-library` 3 of 3 equal in geometry; `vrml-nodes`, `-filtered`: 1 of 1 byte-identical; `vrml-nodes-inline`: **1 failed** | `vrml-nodes-inline` 1 of 1 (before the X3D fixture joined `NODE_MODELS`) | regression fixed (below) |
| `model3d-compare` glb (18), stl (3), ply (3), step (8), stpz, u3d (3), 3dpdf (2), brep (5), xao (3) cases | every case equal on all boards (10 of 10, 3 of 3, 1 of 1); `step-models` and `brep-models`: 1 of 3 equal, 2 failed | `step-models` 3 of 3 | regression fixed (below) |
| `idf-check` | boards 304 exported in mm and in thou, 3 not parsed; 604 outline loops, 17,909 drilled holes; failed 0 | not recorded as a number | pass |
| `hyperlynx-check` | boards 304 exported, 3 not parsed, 84 with a malformed outline (KiCad writes the file); failed 0 | not recorded as a number | pass |
| `specctra-compare` | 26 equal, 0 different, 0 failed | not recorded as a number | pass |
| `specctra-ses-compare` | 23 equal, 0 different, 0 failed, 3 without oracle | not recorded as a number | pass |

## Fixed in this run

- `vrml-nodes-inline` (commit `24b2549ce`): the X3D loader port (`c0396cb27`) put `x3d-test.x3d` into the node gate. With a models directory KiCad writes every model that is not `.wrl` or `.wrz` with `S3D::WriteVRML` (`exporter_vrml.cpp` line 1155); Kelvin wrote only `.wrl` and `.wrz` and dropped the model. `write_linked_model` now loads the model and writes `Scene::write_vrml`. After the fix: 1 board, byte-identical.
- `step-models` and `brep-models` (commits `1ae1cdcaa` and the next): the stricter oracle check of `b8de50f74` (exit code 0 required, marker file) failed `video` and `kit-dev-coldfire-xilinx_5213`. `kicad-cli pcb export step` exits with 2 on both because `SMD_Packages.3dshapes/ST23AK#1.wrl` is not in KiCad 10.0.8's stock 3D set ("Could not add 3D model", the STEP file is still written). A full KiCad install does not change this. The two cases are now known `kicad-cli` failures (`known_oracle_failures.txt`, gate `model3d-export`), counted apart in the result line; the third board (`complex_hierarchy`) is equal and `step-models-board` covers all three boards (3 of 3).
- 3D render colour (commit `da73f5314`, revert of `0c3814112` of 2026-11-22 06:27): `render3d-compare-presets` failed on `StickHub` (colour difference 4.1, 7.6, 3.7 against a tolerance of 2.0) and `pic_programmer` (2.8). Bisect: the gate programs of 2026-11-22 03:01 give 0.1, those of 2026-11-23 20:06 give 2.8; reverting `0c3814112` alone (ray tracer: the segment and circle tests keep the C++ comparisons for NaN, so a zero-length ray segment hits a round segment) gives 0.1 again. `kicad-cli` 10.0.8 does not behave as that commit read the C++ source. After the revert: presets 18 of 18, largest colour difference 0.1 (record 0.1); `render3d-compare` 60 of 60, 3.0 (record 3.0; before the revert 6.4); `cargo test -p kelvin-render --lib raytracing` 38 passed. The same revert brings `render3d-compare-models` back to its record, see the table.
| `import-compare` for the board importers | legacy 16 of 16 (10 boards, 6 footprint libraries); allegro 15 of 15; altiumdesigner 14 of 14; altiumcircuitstudio 1 of 1; altiumcircuitmaker 0 of 0 (no corpus file); eagle 8 of 8; easyedajlcedastd 5 of 8 (3 `kicad-cli` crashes on footprint libraries); easyedajlcedapro 17 of 18 (1 `kicad-cli` crash); fabmaster 4 of 4; gedaleptoneda 6 of 6; pcad 1 of 1; pads 35 of 35; cadstarpcbarchive 6 of 6; solidworkspcb 0 of 0 (no corpus file); `import-qa-cadstar` 0 failures | legacy 16, allegro 15, altiumdesigner 14, eagle 8, easyeda std 5 of 8 and pro 17 of 18 (crashes of `kicad-cli`), fabmaster 4, geda 6, pcad 1, pads 35, cadstar 6 | pass (the EasyEDA crashes are the known ones) |
| `render3d-compare` (after the ray tracer revert) | 60 of 60 within 2 % coverage, largest colour difference 3.0 | 60 of 60, 3.0 | pass |
| `render3d-compare-presets` (after the revert) | 18 of 18, largest colour difference 0.1 | 18 of 18, 0.1 | regression fixed |
| `render3d-compare-models` (after the revert) | 66 of 66, largest colour difference 1.3 | 54 of 54, 0.9 (the corpus has 12 more pictures now) | pass |
| `route-oracle 1 1` (50 s) | attempted 10, completed 10, failed 0, broken 0, oracle failed 0, pour splits 1 (One-Air-Max) | attempted 10, completed 10, broken 0, pour splits 1 | pass |
| `pns-regressions` (2 s) | 10 of 10 test cases pass; strict: 10 of 10 commits equal the log | 2 of 4 cases pass (2026-11-21), later rounds closed | pass |
| `text-vars pcb` (18 s) | 35 files, 0 failed, 11,299 of 11,299 texts matched | 35 files, 11,299 matched | pass |
| `barcode-compare` (62 s) | 785 cases, 0 different, 0 harness failures | not recorded as a number | pass |
| `render-cache-compare` (14 s) | 0 files differ | not recorded as a number | pass |
| `cli-jobs-compare` (1,701 s) | 956 cases: 932 equal, 24 equal apart from the violation order (KiCad's own heap order; openair-max, microwave, multichannel), different 0, not run 0 | per-job runs: 0 different | pass |
| `pcb-tables-oracle` (47 s) | boards 8, variants 12, files equal after `kicad-cli pcb upgrade` 91, skipped as refused 5, failures 0 | not recorded as a number | pass |
| `fp-edit-oracle 1 50` (18 s) | footprints 59, calls 210, equal 56, unchanged 3, different 0, errors 0 | footprints 59, equal 56, unchanged 3 | pass |
| `pcb-edit-oracle 1 400` (412 s) | sequences 400: files equal 367, equal after KiCad's reload order 30, equal after a reload 3, different 0; unconnected equal 393, different 0; kicad-cli failures 0; known 7 (issue24853 DRC crash 1, issue25521_zone_names 5, teardrop_arc_anchor 1); errors 0 | files equal 372, unconnected different 6, 1 DRC crash | pass (better than the record: unconnected different 0) |
| `sync-compare` (136 s) | no-op: 11 unchanged, 28 changed only where parity does not check, 1 changed where it checks (`qa/data/pcbnew/issue21482`: rebuilt teardrop zone differs in the outline), 0 failed; repair 10 of 52 | the same line (2026-11-21 17:53), repair 10 of 52 | known difference |
| `oracle drc` (2 s) | stored 301, failed 6: `issue24201`, `issue24201_label` (KiCad exit 3: boards of a newer format), `issue24543`, `issue24544`, `legacy_power4` (KiCad exit -1), and `plugins/fakeboard` (not a board file) | `oracle drc` exit 1, 6 failed (2026-11-24) | known difference |
| `drc-compare` (1,505 s) | boards equal 301, different 0, no oracle 6, errors 0; every violation type has equal counts for Kelvin and KiCad (clearance 4,282, unconnected_items 1,931, track_width 1,090, drill_out_of_range 1,247 ...); the differences file is empty | boards equal 301, different 0 | pass |
| `zones-compare` (1,507 s) | boards 159 equal, 0 different, 0 without oracle; zones 6,769 equal, 0 different, 0 open; fill 1,469 s, KiCad 6,880 s | zones 6,764 equal, 5 open (2026-11-21 19:26) | pass (the 5 open zones are closed) |
| `step-check 3dshapes 1` (1,990 s; every STEP file of the installed 3D model library, stride 1) | 7,141 files, 7,141 loaded, 0 not loaded (unreadable 0, syntax 0, non-finite 0, panic 0, no geometry 0); 22,360,120 triangles; slowest 51.7 s (`L_Wurth_WE-HCFT-3533_LeadDiameter2.0mm`) | stride 25: 286 files, 286 loaded, 725,323 triangles, slowest 30.2 s | pass (the install lacks the 3D folders after `Transformer_THT`) |
| `pcb-scene-compare` (about 1,850 s; `pcb_snap` of this build) | 220 layers passed, 0 failed; 220 child processes with exit code 0 | 209 of 210 layers passed (`microwave` F.SilkS open), then 208 + 2 | pass (the open layer is closed; the board painter compares pixels, no picture was judged by eye in this run) |
| `fab-store-check` (19 s) | 95 variants checked (19 boards), 0 incomplete; known: `microwave/drill-gerber` without marker | not recorded as a number | pass |
| `fab-parse D:/kelvin/oracle/fab` (18 s) | files parsed 833, skipped 133 (38 `.gbrjob`, 95 `.done`), with messages 0, panics 0, 2,178,882 items | skipped 133 | pass |
| `fab-parse` over `board-plot` as well (224 s) | 1,859 parsed, 0 panics; 4 messages, all on SVG files that the file sniffer takes for Excellon (the directory holds SVG plots) | not applicable | pass (input choice, not a defect) |
| `fab-oracle` (1 s) | failed variants 0 (all stored) | not recorded | pass |
| `library-load` (6 s) | footprint table: 155 rows loaded, 15,468 items; symbol table 223 rows, 22,911 items; failures 0 | not recorded | pass |
| `library-search-cases` (6 s) | runs; slowest search 208 ms | not recorded | pass |
| `legacy-lib-compare` (1 s) | equal 19, different 0, failed 0 | equal 19 | pass |
| `api-compare pic_programmer` (9 s) | responses 1,080, equal 1,080, failures 0 | 1,047 of 1,047 (2026-11-22) | pass |
| `render3d-compare-quality` (1,046 s, after the revert) | 33 of 33 within 2 % coverage, largest colour difference 2.2, 0 failed (before the revert 6.1) | 27 of 27, 2.2 | pass |
| `render3d-compare-step` (about 400 s, after the revert) | 24 of 24 within 2 % coverage, largest colour difference 1.3, 0 failed (before the revert 2.6) | 24 of 24, 1.2 | pass |
| `generators-compare` (6,146 s, debug) | boards 13 (equal 4, different 9, failed 0); generators 379, equal 38; stored values reproduced 81, not reproduced 280 (268 differ after the rebuild) | boards 13 (equal 4, different 9), 379 patterns, 38 equal; reproduced 81, not reproduced 280 | known difference (identical to the record; the open `Rebuild All Generators` rows, 11 of the 13 boards were written by KiCad 7.99 to 9.99; not worked on) |
| `generators-pcbnew` (5,547 s, debug; KiCad's Python as oracle) | boards 13 (equal 4, different 9, failed 0); pattern nets 262, equal 71; other nets 3,451, equal 3,416; 26 child processes, all exit code 0 | boards 13 (4 equal, 9 different); pattern nets 262 (71 equal); other nets 3,451 (3,416 equal) | known difference (identical to the record, tuning pattern code is with another agent) |

## Not run

- `drc-proof`, `pcb-edit-bench`, `pcb-edit-parity`, `render3d-bench`, `frame-times`: a repeat-run probe, a benchmark, an action-table check and a timing gate, not corpus comparisons (`frame-times` needs the desktop session).
- `generators-gui`, `kipy`, `kipy-wx`: need the desktop session or the Python API (the other half).
- `zones-oracle`, `fab-export-oracle`, `specctra-ses-make`, `fab-compare`, `fab-mutate`, `fab-vs-pbm`, `fab-render`: they write or read single files and take arguments; their stores are read by the compare gates above.
- `route-oracle` with seeds other than 1: the record is for `1 1`.
- `fab-export-compare` for `gerbers`, `svg`, `pdf`, `ps`, `dxf`: the cases of `fab-export-compare` are drill, pos, ipcd356, gencad, ipc2581, odb and stats; the plots are covered by `board-plot-compare` and `cli-jobs-compare`.
- The schematic half (`sch-roundtrip`, `sym-compare`, `erc-compare`, netlists, BOM, sim, drawing sheet, project, database, gerbview, calculator, `pcbnew-compare`) belongs to the other agent.

## For the orchestrator

- `sh C:/kelvin-build/user-files-check` reports `USER KICAD SETTINGS FILES CHANGED: now 2026-11-20 01:23:13 2026-11-24 22:24:35, baseline 2026-11-20 01:23:13 2026-11-21 14:45:02`. The second file (the write time of 2026-11-24 22:24:35) changed before this session started (2026-11-25 17:05); this session ran `kicad-cli` through `C:/kelvin-build/kcli` (and `cargo xtask`, which sets the private folder) only, once by hand: `C:/kelvin-build/kcli pcb export step --output <scratch>/out.step <scratch copy of demos/video>/video.kicad_pcb`, and the same with `--subst-models`, and once on the copy of `demos/kit-dev-coldfire-xilinx_5213`. The queue ran the gate programs from `C:/kelvin-build/gates-gb` with `KICAD_CONFIG_HOME` unset (the programs set the private folder themselves).
- The stricter oracle check of `b8de50f74` had left two stale oracle entries for `step-models` and `brep-models` (KiCad exit code 2); they are known failures now (see above).
