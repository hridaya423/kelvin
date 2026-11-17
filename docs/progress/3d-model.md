# Stream 3d-model

Brief: `docs/briefs/wave5.md`, section `3d-model`. Branch `t3/board-3d-model-vrml`. Build directory `C:/kelvin-build/target-3d-model`. Oracle copies under `D:/kelvin/oracle/3d-model/`.

## Slice 1: board 3D scene data, `board.model3d`, VRML export

State: code written and committed; the gate has not run yet.

Done:

- `crates/engine/src/pcb/export/vrml/libtess/`: port of the SGI tessellator (Mesa GLU 9.0.3 `src/libtess`).
- `tools/glu-oracle`: a differential test of the port against the Windows `glu32.dll` (the DLL that `_pcbnew.dll` imports). It generates random polygon sets (self-intersections, shared vertices, holes, all five winding rules, boundary-only on and off) and compares every callback in order. Result: 100,000 cases, 0 mismatches, 14,878,478 callback events, 1,878,587 combine callbacks. Run: `C:/kelvin-build/target-3d-model/release/glu-oracle.exe --cases N [--seed S] [--verbose]`.
- `crates/engine/src/pcb/export/vrml/vrml_layer.rs`: port of `utils/idftools/vrml_layer.cpp` (contours, arcs, the three tessellator passes, 2D and 3D triangles).
- `crates/engine/src/pcb/model3d/sg.rs`: the scene graph of `plugins/3dapi` and `3d-viewer/3d_cache/sg` that the exporter builds, and its VRML 2 writer (`S3D::WriteVRML`, DEF and USE names, `S3D::FormatFloat`).
- `crates/engine/src/pcb/export/vrml/layer_contours.rs`: `BOARD::ConvertBrdLayerToPolygonalContours`, `FOOTPRINT::TransformPadsToPolySet` and `TransformFPShapesToPolySet`, pad mask and paste margins.
- `crates/engine/src/pcb/export/vrml/exporter_vrml.rs`: `EXPORTER_PCB_VRML` for the default (non-inline) path: board body, copper, paste, mask, silkscreen, plated holes, colours.
- `crates/engine/src/pcb/export/vrml/mod.rs`: the `pcb export vrml` job (`Job::ExportPcb3d` with format VRML).
- `crates/engine/src/pcb/model3d/mod.rs`: query `board.model3d` (layers, shapes, materials, coordinates, normals, triangles in mm).
- `xtask/src/model3d.rs`: `cargo xtask model3d-compare vrml [board]`.

Decisions:

- KiCad's VRML exporter builds every layer with `VRML_LAYER`, which calls the GLU tessellator three times per layer (union of the solids as a boundary, the boundary minus the holes as a boundary, then triangles). The vertex set and the vertex order of the output come from the tessellator. The port therefore includes the SGI tessellator itself, from Mesa GLU 9.0.3 `src/libtess` (SGI Free Software License B 2.0, GPL-compatible). The source is at `C:/kelvin-build/ref-glu/glu-glu-9.0.3/src/libtess` (downloaded from gitlab.freedesktop.org/mesa/glu, tag glu-9.0.3).
- `unsigned long` is 32 bits on Windows: the quicksort seed of `priorityq.c` is a `u32`.
- The gate runs on board copies without `(model ...)` blocks: with models, `kicad-cli` needs minutes per board to load them.
- Gate tolerance: the scene graph writes coordinates in 0.1 inch units with 8 significant digits (`S3D::FormatFloat`). The gate accepts a difference of one unit in the 8th significant digit (at most 2.54 nm for a coordinate under 254 mm). It compares, per material, the multiset of vertices that triangles use and the triangle count. It also counts byte-identical files.
- KiCad behaviour kept: the plated-hole shell is never written (`create_vrml_shell` returns when the plane index list is empty); the board body is black when the dielectric colour is "Not specified"; the segment count of a round pad hole comes from the drill in whole mm (`GetArcToSegmentCount( (int) hole_drill_mm, ... )`).
- Pad mask and paste margins come from the pad, the footprint and the board setup. Rules from a `.kicad_dru` file are not applied (the implicit rules have no mask or paste constraint).
- The export returns a typed error for items on exported layers that the engine cannot yet turn into polygons here: board text boxes, tables, dimensions and barcodes; footprint text boxes, barcodes and hatched footprint shapes. The gate boards have none on exported layers.
- Not ported yet: the inline path (`--models-dir`, which writes the board as one file with linked model files) and footprint models (slice 3).

## Remaining

- Slice 1: compile, run the gate on 10 boards, fix mismatches, merge `dev-next`, tests, report.
- Slice 1 follow-up: the inline path; the kicad-cli messages and exit codes of `pcb export vrml` for the error cases.
- Slice 2: IDF and HyperLynx exports.
- Slice 3: VRML and X3D component models placed with their transforms.
- Slice 4: STEP, BREP, GLB, STL, PLY, XAO, U3D, STPZ exports.
