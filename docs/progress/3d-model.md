# Stream 3d-model

Brief: `docs/briefs/wave5.md`, section `3d-model`. Branch `t3/board-3d-model-vrml`. Build directory `C:/kelvin-build/target-3d-model`. Oracle copies under `D:/kelvin/oracle/3d-model/`.

## Slice 1: board 3D scene data, `board.model3d`, VRML export

State: done for boards without footprint 3D models (models are slice 3).

Gate, on the merged head `b5b1e21` (dev-next merged at `462f470`):

- `cargo xtask model3d-compare vrml`: 10 boards, 10 equal in geometry, 10 byte-identical, 0 failed.
- `cargo xtask model3d-compare vrml-inline` (`--models-dir`): ecc83-pp_v2 equal and byte-identical apart from the title line; the other 9 boards not run yet (the run was stopped for the slice report).
- `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`: 1033 passed, 0 failed.

Run: `CARGO_TARGET_DIR=C:/kelvin-build/target-3d-model TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo xtask model3d-compare vrml|vrml-inline [board filter]`. kicad-cli runs once per board and format; its output stays in `D:/kelvin/oracle/3d-model/<board>/kicad.wrl` and `kicad-inline.wrl`. Delete a file to run kicad-cli again. kicad-cli needs 7 to 125 s per board; Kelvin (debug build) 1 to 24 s.

The 10 boards (demos, copied without `(model ...)` blocks): ecc83-pp_v2, ecc83-pp, microwave, pic_programmer, interf_u, complex_hierarchy, StickHub, sonde xilinx, RoyalBlue54L-NFC-Antenna, multichannel_mixer.

Done:

- `crates/engine/src/pcb/export/vrml/libtess/`: port of the SGI tessellator (Mesa GLU 9.0.3 `src/libtess`).
- `tools/glu-oracle`: a differential test of the port against the Windows `glu32.dll` (the DLL that `_pcbnew.dll` imports). It generates random polygon sets (self-intersections, shared vertices, holes, all five winding rules, boundary-only on and off) and compares every callback in order. Result: 100,000 cases, 0 mismatches, 14,878,478 callback events, 1,878,587 combine callbacks. Run: `C:/kelvin-build/target-3d-model/release/glu-oracle.exe --cases N [--seed S] [--verbose]`.
- `crates/engine/src/pcb/export/vrml/vrml_layer.rs`: port of `utils/idftools/vrml_layer.cpp` (contours, arcs, the three tessellator passes, 2D and 3D triangles, the text writers of the inline output).
- `crates/engine/src/pcb/model3d/sg.rs`: the scene graph of `plugins/3dapi` and `3d-viewer/3d_cache/sg` that the exporter builds, and its VRML 2 writer (`S3D::WriteVRML`, DEF and USE names, `S3D::FormatFloat`).
- `crates/engine/src/pcb/export/vrml/layer_contours.rs`: `BOARD::ConvertBrdLayerToPolygonalContours`, `FOOTPRINT::TransformPadsToPolySet` and `TransformFPShapesToPolySet`, pad mask and paste margins.
- `crates/engine/src/pcb/export/vrml/exporter_vrml.rs`: `EXPORTER_PCB_VRML`: board body, copper, paste, mask, silkscreen, plated holes, colours; the scene graph output and the inline output (`write_triangle_bag`, `ExportFp3DModelsAsLinkedFile`).
- `crates/engine/src/pcb/export/vrml/mod.rs`: the `pcb export vrml` job (`Job::ExportPcb3d` with format VRML), with `--units`, `--user-origin`, `--models-dir`.
- `crates/engine/src/pcb/model3d/mod.rs`: query `board.model3d`, with a unit test (`model3d/tests.rs`).
- `xtask/src/model3d.rs`: the gate.

Public API for the 3D viewer stream:

- Query `board.model3d` (no arguments): `{ units: "mm", layers: [{ layer, shapes: [{ material, coords, normals, triangles }] }], models: [ModelInstance], warnings }`. `layer` is one of `Board`, `TopCopper`, `TopPaste`, `TopSolderMask`, `BottomCopper`, `BottomPaste`, `BottomSolderMask`, `PlatedHoles`, `TopSilk`, `BottomSilk`; a layer without triangles is left out. Coordinates are in mm: x right, y up (board y negated), z up, the board-edge box centred on the origin. `triangles` indexes `coords`; `normals` has one entry per coordinate. The board body has two shapes: top and bottom faces, then the walls.
- Rust: `kelvin_engine::pcb::model3d::board_scene(&Board, Option<&ProjectFile>, &mut Reporter) -> Result<BoardScene, ExportError>`; `BoardScene { scene: sg::Scene, layers: Vec<(SceneLayer, usize)>, origin_mm }`, where the `usize` is the index of the layer's transform in `scene.transforms` and `origin_mm` is the board point at the scene origin.
- Model placement: `kelvin_engine::pcb::model3d::placement::model_instances(&Board, origin_mm) -> Vec<ModelInstance>`, a port of the transform of `ExportVrmlFootprint`. `ModelInstance { footprint, reference, filename, unspecified, dnp, rotation_axis, rotation_angle, translation, scale, opacity }`: each shown model, in scene coordinates; apply scale, then the rotation (radians), then the translation. `filename` is as the footprint writes it (`${KICAD10_3DMODEL_DIR}/...`); resolving it and loading the model file are slice 3.

Decisions:

- KiCad's VRML exporter builds every layer with `VRML_LAYER`, which calls the GLU tessellator three times per layer (union of the solids as a boundary, the boundary minus the holes as a boundary, then triangles). The vertex set and the vertex order of the output come from the tessellator. The port therefore includes the SGI tessellator itself, from Mesa GLU 9.0.3 `src/libtess` (SGI Free Software License B 2.0, GPL-compatible). The source is at `C:/kelvin-build/ref-glu/glu-glu-9.0.3/src/libtess` (downloaded from gitlab.freedesktop.org/mesa/glu, tag glu-9.0.3).
- `unsigned long` is 32 bits on Windows: the quicksort seed of `priorityq.c` is a `u32`.
- The gate runs on board copies without `(model ...)` blocks: with models, `kicad-cli` needs minutes per board to load them.
- Gate tolerance: the scene graph writes coordinates in 0.1 inch units with 8 significant digits (`S3D::FormatFloat`). The gate accepts a difference of one unit in the 8th significant digit (at most 2.54 nm for a coordinate under 254 mm). It compares, per material, the multiset of vertices that triangles use and the triangle count. It also counts byte-identical files; for the inline output it leaves out the `WorldInfo` title, which names the output file. All 10 boards are byte-identical, so the tolerance is not used.
- `getBoard` loads the project, and `BOARD::SetProject` takes the maximum arc error from it (`rules.max_error`). The VRML job and `board.model3d` apply it before the export (pic_programmer has 0.01 mm). The other board design settings that the export reads (mask and paste margins, thickness) come from the board file.
- KiCad behaviour kept: the plated-hole shell of the default output is never written (`create_vrml_shell` returns when the plane index list is empty); the inline output writes the plated-hole vertices but no walls (`Write3DIndices` skips plated contours); the board body is black when the dielectric colour is "Not specified"; the segment count of a round pad hole comes from the drill in whole mm (`GetArcToSegmentCount( (int) hole_drill_mm, ... )`).
- kicad-cli does not print the messages of `ExportVRML_File`; on a failure it prints only "Error exporting VRML" (exit code 2, `ERR_UNKNOWN`). Kelvin prints the same, and before it the reason for a Kelvin-only failure (an unported item, below).
- Pad mask and paste margins come from the pad, the footprint and the board setup. Rules from a `.kicad_dru` file are not applied (the implicit rules have no mask or paste constraint).
- The export returns a typed error for items on exported layers that the engine cannot yet turn into polygons here: board text boxes, tables and dimensions; footprint text boxes and hatched footprint shapes. The gate boards have none on exported layers. Barcodes are exported since the views lane (2026-11-18): `PCB_BARCODE::TransformShapeToPolygon` came with barcode slice 1.

Open in slice 1:

- Footprint 3D models in both outputs (slice 3). Until then Kelvin writes the board without the models of a board that has them.
- Where kicad-cli prints the `wxLogWarning` "Board outline is malformed. Run DRC for a full analysis.": not yet checked. Kelvin reports it as a warning.
- `--variant`: affects only which models are exported (slice 3).

## Parity rows

| File | Row | State |
| --- | --- | --- |
| 01-cli | `pcb export vrml` | in progress: board done, footprint models open (slice 3) |
| 01-cli | `pcb export 3dpdf`, `brep`, `glb`, `ply`, `step`, `stl`, `stpz`, `u3d`, `xao` | open (slice 4) |
| 02-actions-pcb 169, 14-unassigned 181 | exportVRML | in progress, as the CLI row |
| 02-actions-pcb 170, 14-unassigned 182 | exportIDF | open (slice 2) |
| 02-actions-pcb 171 | exportSTEP | open (slice 4) |
| 02-actions-pcb 173, 14-unassigned 184 | exportHyperlynx | open (slice 2) |
| 02-actions-pcb 174, 14-unassigned 600 | collect3DModels | open (slice 3) |
| 08-formats 79, 14-unassigned 189 | IDF export | open (slice 2) |
| 08-formats 80, 14-unassigned 190 | Hyperlynx export | open (slice 2) |
| 08-formats 81, 14-unassigned 191 | VRML export | in progress, as the CLI row |
| 08-formats 83 | STEP and STEPZ export | open (slice 4) |
| 08-formats 84, 14-unassigned 627 | 3D mesh and CAD exports | open (slice 4) |
| 11-dialogs 25, 14-unassigned 186 | Export IDFv3 dialog | open (slice 2) |
| 11-dialogs 27, 28 | Export 3D Model, 3D Export dialogs | open (slice 4) |
| 11-dialogs 29, 14-unassigned 187 | VRML Export Options dialog | open: the job takes every option; the dialog is the app's |
| 14-unassigned 619 to 626 | kicad-cli 3D exports | as the 01-cli rows |

## Remaining

- Slice 2: IDF and HyperLynx exports. kicad-cli has neither command, and KiCad's Python module has neither function (it has `ExportVRML` and `ExportSpecctraDSN` only). The oracle must come from the pcbnew GUI (File > Export).
- Slice 3: VRML and X3D component models placed with their transforms.
- Slice 4: STEP, BREP, GLB, STL, PLY, XAO, U3D, STPZ exports.
