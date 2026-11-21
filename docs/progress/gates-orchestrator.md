# Gate runs of the orchestrator

The relay thread ordered on 2026-11-21 (about 05:20): a row of size L or XL is `done` only when the orchestrator ran its gate on the merged head. This file holds those runs. Tool: `bash C:/kelvin-build/orchestrator/heavy.sh <name> <gate> [args]` (release build of `xtask` in `C:/kelvin-build/target-gates`, checkout `dev-gates`, log `C:/kelvin-build/gates/<name>.log`).

Each gate compares Kelvin's output with the stored output of `kicad-cli` 10.0.8 under `D:/kelvin/oracle`. A run confirms Kelvin against that store. The store itself was written by gate runs of the lanes.

| Date and head | Gate | Result of my run | Rows that it confirms |
| --- | --- | --- | --- |
| 2026-11-21 05:35, `505bf8a1` | `pcb-roundtrip` (129 s) | identical 602 (4 of them up to the heap-address order), equal to the `kicad-cli` re-save only 47, rejected by both 3, different 0, error 0 | `Board file .kicad_pcb` (XL) |
| 2026-11-21 05:50, `505bf8a1` | `pcb-roundtrip stock/` with `KELVIN_PCB_LIBRARIES=D:/KiCad/share/kicad/footprints` (861 s) | identical 15,467, equal to the re-save only 1 (`Symbol.pretty/Smolhaj_Scale_0.1.kicad_mod`), rejected 0, different 0, error 0 | `Footprint file .kicad_mod` (L) |
| 2026-11-21 05:50, `505bf8a1` | `netlist-read` (32 s) | 239 of 239 oracle netlists equal, 24 of 24 netlists of `qa/data/eeschema/netlists`, 6 of 6 legacy and Cvpcb netlists; 0 different | `Netlist reader` (L) |
| 2026-11-21 05:54, `505bf8a1` | `netlist-compare` (278 s) | kicadsexpr, kicadxml, orcadpcb2, cadstar, pads, allegro, pythonbom: 239 equal, 0 different, `kicad-cli` fails on 2; spice and spicemodel: 235 equal, 0 different, `kicad-cli` fails on 6; Kelvin fails on 0 | `Connection graph` (XL), `Simulator: ngspice device models` (XL) |
| 2026-11-21 06:12, `505bf8a1` | `render3d-compare` (24 s) | 60 of 60 pictures within 2 % coverage, largest colour difference 3.0, 0 failed | `Board 3D geometry builder` (XL), `3D render to PNG or JPEG` (L) |
| 2026-11-21 06:13, `505bf8a1` | `render3d-compare-models` (62 s) | 54 of 54 pictures within 2 % coverage, largest colour difference 0.9, 0 failed | `3D model scene graph and model substitution` (L), `Board 3D geometry builder` (XL), `3D render to PNG or JPEG` (L) |
| 2026-11-21 06:17, `505bf8a1` | `render3d-compare-quality` (247 s) | 27 of 27 pictures within 2 % coverage, largest colour difference 2.2, 0 failed | `3D render to PNG or JPEG` (L) |
| 2026-11-21 06:17, `505bf8a1` | `render3d-compare-presets` (13 s) | 18 of 18 pictures within 2 % coverage, largest colour difference 0.1, 0 failed | `3D render to PNG or JPEG` (L) |
| 2026-11-21 06:17, `505bf8a1` | `model3d-compare glb` and `model3d-compare stl` (4 s each) | 10 of 10 boards equal in each format (vertex positions equal to 7 significant digits), 0 failed | `Board 3D geometry builder` (XL) |
| 2026-11-21 06:33, `743a1851` | `board-plot-compare` (948 s) | 4,120 files equal in 15 cases (gerbers-x2 833, gerbers-nox2 833, drill-origin 55, svg-multi 854, svg-single-bw 42, ps-multi 336, dxf-multi 336, dxf-contours 336, pdf-separate 336, pdf-multipage 42, subtract-mask 57, common-edge 8, kicad-ext 44, svg-crossout 6, dxf-crossout 2), 0 different, 0 KiCad failed | `Gerber X2 writer`, `SVG plotter`, `PostScript plotter`, `DXF plotter`, `Board layer plotting` (L each) |
| 2026-11-21 06:49, `743a1851` | `plot-compare svg default`, `pdf default`, `ps default`, `dxf default` (176, 63, 106 and 161 s) | svg 433 equal, pdf 147, ps 380, dxf 380; 0 different, 0 Kelvin failed; `kicad-cli` fails on 2 roots in svg (`qa/data/pcbnew/issue24543`, `issue24544`, exit 3) | `Fab plot of the schematic` (L) |
| 2026-11-21 09:16, `da88450b` (debug) | `import-compare easyedajlcedapro`, `import-compare easyedajlcedastd`, `import-project-sch` (209, 6 and 100 s) | Pro: equal 17 of 18 (the one left is a `kicad-cli` crash on a footprint library); Std: equal 5 of 8 (3 `kicad-cli` crashes on footprint libraries); project schematics: 75 pass, 3 refused as KiCad refuses, 0 failed. On `73c22614`, before the cure of the polygon points, Pro was 15 of 18 | none (run after a merge that kept one of two copies of the schematic graphics importer) |
| 2026-11-21 10:32, `8a8f8a39` (debug) | `zones-compare teardrop` and `zones-compare issue11814` (2 and 84 s) | teardrop: 5 boards equal, 31 zones equal, 0 different; issue11814: 1 board equal, 571 zones equal, 0 different | `Teardrops` (L) |
| 2026-11-21 10:56, `f543ed3b` (debug) | `drc-rules post-machining`, `properties-check`, `route-oracle 1 1`, `pns-regressions` (2, 28, 72 and 17 s) | post-machining: 1 fixture equal (`track_on_post_machined_layer` 5/5); properties: missing 0, extra 0, 7 incomplete getters or setters; route oracle: attempted 10, completed 9, broken 1 (One-Air-Max, net `/RX_CE`, added unconnected +1); pns regressions: 2 of 4 cases pass, 0 of 4 commits equal the log | `Padstack model` (L); the two app rows of the router and `Property manager` are not confirmed |
| 2026-11-21 12:27, `4689c56f` (debug) | `sim-compare` (171 s; also 88 s on `c1abb174`), the QA case counts of four KiCad test files against the engine test log | sim: 31 projects equal (546 vectors identical), 0 different, 1 without a plot from either netlist, 3 without a KiCad netlist, 18 IBIS cache files equal; one run under load gave `laser_driver` "no current plot" (3 single runs equal). QA cases: `test_footprint_library_adapter.cpp` 5 of 5, `test_symbol_import_manager.cpp` 16 of 16, `test_symbol_library_manager.cpp` 6 of 8 (2 test buffer classes), `test_template_fieldnames.cpp` 10 of 10 | `Simulator: Analysis commands`, `Footprint library adapter, library tree and info`, `Symbol library manager, tree adapter and import manager`, `Field data model` (all L); `Annotation` is not confirmed (5 cases of `test_annotation_units_integration.cpp` and `test_issue22651_sheet_annotation.cpp` without a named test) |
| 2026-11-21 13:32, `734a8b4b` (debug) | `sym-compare` (99 s), `drawing-sheet-compare` (52 s), `legacy-lib-compare` (1 s), `import-misc kicad_legacy_sch` (8 s), `import-compare legacy` (6 s), `import-altium sch` (16 s), `import-project-sch` (131 s), `vcs` (43 s), `import-compare easyedajlcedapro` (23 s); test counts from the round's logs | sym: 44 roots, 1,734 equal, 0 failed. wks: 231 outline texts, largest extent difference 0. legacy-lib: equal 19, different 0, failed 0. legacy sch: 15 roots, svg equal 29, erc equal 12, **erc different 2** (exit 1). legacy boards: equal 10 of 10. altium sch: 10 pass, 0 failed. project-sch: 75 pass, 3 refused as KiCad refuses, 0 failed. vcs: 21 of 21. EasyEDA Pro: equal 17 of 18, 1 `kicad-cli` crash. Tests: `vcs::` 81 (2 ignored), `database::` 13, `drawing_sheet` 35, `symbol_edit::tests` 23, `pcm` 10, `pcm_dialog` 9, `fields_table` 12, `zone` (app) 12, `gerb` (app) 16 | `Git integration core`, `Import: Altium schematic` (XL); `.kicad_wks`, `Legacy board`, `Database library`, `Import: EasyEDA Pro`, `Symbol editor services`, `Zone properties`, `Plugin And Content Manager`, `Applying Package Changes`, `Gerber viewer: Layer stack`, `Symbol Fields Table` (L). `Legacy schematic` is not confirmed (erc different 2, the lane note expects 1). The nine gates of round 69 ran on `7b6bcbcd` with the same numbers; that head never was `dev` |
| 2026-11-21 13:56, `942eb21d` (debug) | `properties-check` (16 s); QA case counts of seven KiCad annotation test files against the round's test log | properties: `missing: 0, extra: 0; Mask/Override/Replace/Inherits differences: 0; incomplete getters or setters: 7`. Annotation: 34 cases (4, 6, 5, 8, 3, 5, 3), 32 with a passing test (`sch::annotate::tests` 5, `refdes_tracker` 23), 1 that asserts nothing, 1 without a counterpart. `render_job` 5 tests | `Annotation`, `Render PCB Job Options` (L). `Property manager` waits for the note that names the QA cases left out |
| 2026-11-21 14:42, `b0c69365` (debug); `netlist-compare` on `942eb21d` | `netlist-compare` (about 15 min), `route-oracle 1 1` (343 s), `import-misc kicad_legacy_sch` (73 s), `properties-check` (16 s); QA case counts of ten KiCad test files | netlist: `kicadsexpr`, `kicadxml`, `orcadpcb2`, `cadstar`, `pads`, `allegro`, `pythonbom` each equal 239, different 0; `spice` and `spicemodel` equal 235, different 0. route: `attempted 10, completed 10, failed 0, broken 0, pour splits 1` (One-Air-Max, net `/RX_CE`). legacy sch: svg equal 29, erc equal 13, erc different 1 (`electric.sch`, its own row). properties: 0 missing, 0 extra, 0 differences, 5 incomplete. Tests: 23 `pns_basics`, 125 `router::`, 31 `core::route_tests`, 34 `tuning`, 30 `http_lib`, 23 simulator QA tests | `Router: shove, walkaround`, `Router: differential pairs` (XL); `Router: length tuning`, `Route Single Track`, `Route Differential Pair`, `Property manager`, `Simulator: Model serialization`, `Simulator: SPICE netlist generator`, `HTTP and database library connections` (L) |
| 2026-11-21 16:06, `feb1ce05` (debug); the three `render3d` gates and `sch-scene-compare` on `b0c69365` | `render3d-compare-models` (502 s), `render3d-compare-models idf` (29 s), `render3d-compare-step` (1,293 s), `sch-scene-compare` (374 s) on `b0c69365`; `project-roundtrip` (27 s), `variants` (215 s), `sync-compare` (471 s), `import-misc kicad_legacy_sch` (42 s) on `feb1ce05`; three runs of `kcli sch erc` on scratch copies of `flat_hierarchy.sch`; test names of each marked row against the round's logs | 3D: 54 of 54, 6 of 6, 24 of 24 pictures within 2 % coverage (largest colour difference 0.9, 0.1, 1.2), 0 failed. sch-scene on `b0c69365`: passed 48, failed 0. project: `.kicad_pro` identical 312, older-format 21, different 1, error 0; `project-open: 334/334`. variants: equal 250, different 0, kicad failed 0. sync: no-op 11 unchanged, 29 changed only where parity does not check (with `teardrop zones rebuilt` 11), 0 changed where it checks, 0 failed; repair 10 of 52. legacy sch: svg equal 29, erc equal 13, erc different 1. KiCad's ERC: 4 `same_local_global_label` warnings per run, the three reports differ pairwise. Tests: `ltspice` 11, `clipboard` 68, `import_gfx` 28, `graphics` 13, `pcb_autoplace_tests` 9, `bitmap2component` 7, `settings::` 29, `pcm` 15, `bom` 14, `stackup` 6; app `plot` 26, `simulator` 38, `jobset` 13, `image_converter` 6, `pcm_dialog` 10, `vcs::` 5, `autoroute` 7 | `Legacy schematic`, `.kicad_pro`, `Import: LTspice`, `Netlist generator`, `Clipboard formats`, `Graphics import`, `Autoplacer`, `Attempt Finish Selected`, `Board stackup`, `Track & Via Properties`, `Bill of Materials`, `Plot Schematic`, `Eeschema editing options`, `Common settings`, `Git Repository`, `Image converter: Bitmap to footprint`, `Simulator: Tuner`, `Plugin and Content Manager: repositories`, `Jobsets: Jobset editor panel`, `Settings manager` (L). `Netlist reader for the board` is not confirmed (the teardrop count of `sync-compare` needs pairing) |
| 2026-11-21 16:44, `feb1ce05` (debug) | `sch-scene-compare` with `SCH_SCENE_ORACLE=D:/kelvin/oracle/sch-scene-2` (after a 10 minute build of the `sch_snap` example), `step-check "" 25` (521 s), `sim-compare` (136 s) | sch-scene: passed 51, failed 0 (48 corpus sheets, 3 fixtures). step-check: 286 files, 286 loaded, 0 not loaded; 725,323 triangles; slowest file 30.2 s. sim: `corpus: 31 projects with equal results (546 vectors identical, 0 within 1e-9, 0 within ngspice tolerances, 6 that two runs of KiCad's netlist give differently), 0 different, 1 without a plot from either netlist, 3 without a KiCad netlist`; `IBIS cache files: 18 equal to KiCad's, 0 different` | `Schematic painter`, `3D viewer: 3D model cache and loaders`, `Simulator: Plot tabs` (XL) |

Confirmed by the round itself (tests on the merged head, snapshots that I judged): `Track and graphics cleanup` (L, the test reads the corpus), `Create Array` (L), `3D Export` (L), `Copper Zone Properties` (L, round 59), `Export 3D Model` (L, round 59), `Sym lib table` and `Fp lib table` (L each, round 60: the four tests of the library tables pass in the round, and I judged `s69-symbol-libraries-migrate.png` and `s69-footprint-library-options.png`).

Set back to `partial` at round 59 and `done` again at round 61: `Project manager: Project tree` (L). At round 59 the snapshots `manager-tree-menu` and `manager-tree-select` showed no menu and no selection; at round 61 the scenes make their own files, `s70-manager-tree-menu.png` and `s70-manager-tree-select.png` show both, and the five tree tests pass.

## Sample check of the oracle store

The relay thread ordered on 2026-11-21 (about 06:45): the gates compare Kelvin with a store that lanes wrote, so for each heavy gate I make a random sample of the store again with `kicad-cli` through the wrapper `C:/kelvin-build/kcli` in my own scratch folder and compare it byte for byte with the stored file. About 20 files for a gate, or 2 % where the gate has thousands. A difference that is only KiCad's known variation from run to run counts as equal and is named. If a stored file differs in content, the store of that gate is made again and the row waits. Tool: `bash C:/kelvin-build/orchestrator/oracle-sample.sh <relative board path>...`; the sample list of the board gate is `C:/kelvin-build/orchestrator/sample-pcb.txt` (20 of the 285 stored boards, Python `random` with seed 20261121).

| Date | Gate and store | Sample | Equal | Different |
| --- | --- | --- | --- | --- |
| 2026-11-21 07:15 | `pcb-roundtrip`, `D:/kelvin/oracle/upgrade/pcb-io` | 20 boards, `kicad-cli pcb upgrade --force` on a private copy | 20: 16 byte for byte, 4 equal except the uuids that KiCad makes new at each run for items that have none in the source (`ipc2581/filled-tented-via`, `ipc2581/whitespace-text`, `ipc2581/edgecuts-circles-only`, `issue24649`) | 0 |
| 2026-11-21 07:45 | `netlist-compare` and `netlist-read`, `D:/kelvin/oracle/netlist` (2,143 files in 9 formats) | 20 files over the formats, `kicad-cli sch export netlist --format <format>` or `sch export python-bom` on a private copy (`oracle-sample-netlist.py`) | 20: 4 byte for byte (pads, spice), 16 equal except the folder path of the copy and the time of the export, which KiCad writes into the file | 0 |
| 2026-11-21 08:26 | `pcb-roundtrip` on footprints, `D:/kelvin/oracle/upgrade/pcb-io` (135 stored footprint libraries of the corpus and of the stock set) | 8 libraries with 512 footprints, `kicad-cli fp upgrade --force --output` on a private copy (`oracle-sample-fp.py`) | 512: 211 byte for byte, 301 equal except the uuids that KiCad makes new at each run for items that have none in the source | 0 |
| 2026-11-21 10:08 | `board-plot-compare`, `D:/kelvin/oracle/board-plot` and the reused `D:/kelvin/oracle/fab/<board>/gerber-x2` and `gerber-nox2` (388 case folders, 4,120 files) | 16 case folders with 181 files (4.4 %), `kicad-cli pcb export gerbers`, `svg`, `ps`, `dxf` or `pdf` with the arguments of the case on a private copy (`oracle-sample-boardplot.py`) | 181: 24 byte for byte (dxf), 157 equal except the creation date and the folder path of the copy; all 16 exit codes equal | 0 |
| 2026-11-21 10:10 | `plot-compare` variant `default`, `D:/kelvin/oracle/plot/default` (192 roots in svg, 147 in pdf, ps and dxf) | 5 roots for each format, 45 files, `kicad-cli sch export <format>` on a private mirror of the project folder (`oracle-sample-plot.py`) | 45: 14 byte for byte (dxf), 31 equal except the creation date and the output path in the title; all 20 exit codes equal | 0 |

The stock footprint gate reads the store for few files: 15,467 of its 15,468 files carry the current format version, and for those the expected text is the shipped file itself.

Still to sample: the five `render3d` stores (`oracle-sample-render.py`) and `model3d-compare glb` and `stl` (`oracle-sample-3dexport.py`); both scripts are written.

## The 47 boards that equal only KiCad's re-save

Each file carries the version of KiCad 10 but was not written by the writer of KiCad 10.0.8 as it stands. `kicad-cli pcb upgrade` changes it, and Kelvin's output equals that re-save byte for byte (new uuids masked). The causes are in the note of the row `Board file .kicad_pcb` in `docs/parity/08-formats.md`.

- `demos/video/video.kicad_pcb`
- `qa/data/cli/artwork_generation_regressions/Issue24143.kicad_pcb`
- `qa/data/eeschema/issue23403/issue23403.kicad_pcb`
- `qa/data/eeschema/issue23962/issue23962.kicad_pcb`
- `qa/data/eeschema/issue24409/issue24409.kicad_pcb`
- `qa/data/eeschema/spice_netlists/dual_subckt/dual_subckt.kicad_pcb`
- `qa/data/pcbnew/api_kitchen_sink.kicad_pcb`
- `qa/data/pcbnew/connect/connect.kicad_pcb`
- `qa/data/pcbnew/drc_arc_arc_edge_clearance/drc_arc_arc_edge_clearance.kicad_pcb`
- `qa/data/pcbnew/drc_skew/drc_skew.kicad_pcb`
- `qa/data/pcbnew/ipc2581/dielectric-sublayer.kicad_pcb`
- `qa/data/pcbnew/ipc2581/edgecuts-circles-only.kicad_pcb`
- `qa/data/pcbnew/ipc2581/filled-silk-circle.kicad_pcb`
- `qa/data/pcbnew/ipc2581/filled-tented-via.kicad_pcb`
- `qa/data/pcbnew/ipc2581/textbox-border.kicad_pcb`
- `qa/data/pcbnew/ipc2581/thirty-copper-layers.kicad_pcb`
- `qa/data/pcbnew/ipc2581/whitespace-text.kicad_pcb`
- `qa/data/pcbnew/issue23053/issue23053.kicad_pcb`
- `qa/data/pcbnew/issue23332_min_width/issue23332_min_width.kicad_pcb`
- `qa/data/pcbnew/issue23389/issue23389.kicad_pcb`
- `qa/data/pcbnew/issue23418_diffnet/testing.kicad_pcb`
- `qa/data/pcbnew/issue23467/issue23467.kicad_pcb`
- `qa/data/pcbnew/issue23690_via_in_pad.kicad_pcb`
- `qa/data/pcbnew/issue24211/issue24211.kicad_pcb`
- `qa/data/pcbnew/issue24340/issue24340.kicad_pcb`
- `qa/data/pcbnew/issue24355/issue24355.kicad_pcb`
- `qa/data/pcbnew/issue24525/issue24525.kicad_pcb`
- `qa/data/pcbnew/issue24597/issue24597.kicad_pcb`
- `qa/data/pcbnew/issue24649.kicad_pcb`
- `qa/data/pcbnew/issue24865/issue24865.kicad_pcb`
- `qa/data/pcbnew/issue24875/issue24875.kicad_pcb`
- `qa/data/pcbnew/issue24875_capstraight/issue24875_capstraight.kicad_pcb`
- `qa/data/pcbnew/issue24875_fullround/issue24875_fullround.kicad_pcb`
- `qa/data/pcbnew/issue24885/issue24885.kicad_pcb`
- `qa/data/pcbnew/issue24924/keepout_self_exclude.kicad_pcb`
- `qa/data/pcbnew/issue24935/issue24935.kicad_pcb`
- `qa/data/pcbnew/issue25021/backdrill.kicad_pcb`
- `qa/data/pcbnew/issue25089/odb_circle_edge_cases.kicad_pcb`
- `qa/data/pcbnew/issue25089/odb_circles.kicad_pcb`
- `qa/data/pcbnew/issue25670/issue25670.kicad_pcb`
- `qa/data/pcbnew/length_calculations.kicad_pcb`
- `qa/data/pcbnew/npth_mask_bridge_test.kicad_pcb`
- `qa/data/pcbnew/plugins/kicad_sexpr/Issue23625_CorruptedStackup/corrupted_stackup.kicad_pcb`
- `qa/data/pcbnew/plugins/kicad_sexpr/Issue24133_DuplicatedStackup/duplicated_stackup.kicad_pcb`
- `qa/data/pcbnew/plugins/kicad_sexpr/ScientificNotation.kicad_pcb`
- `qa/data/pcbnew/teardrop_qfn_thermal_pad_zone.kicad_pcb`
- `qa/data/pcbnew/tuning_path_through_pad.kicad_pcb`
