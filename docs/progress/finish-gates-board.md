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
