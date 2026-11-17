# Stream 3d-model

Brief: `docs/briefs/wave5.md`, section `3d-model`. Branch `t3/board-3d-model-vrml`. Build directory `C:/kelvin-build/target-3d-model`. Oracle copies under `D:/kelvin/oracle/3d-model/`.

## Slice 1: board 3D scene data, `board.model3d`, VRML export

State: in progress.

Decisions:

- KiCad's VRML exporter (`pcbnew/exporters/exporter_vrml.cpp`) builds every layer with `VRML_LAYER` (`utils/idftools/vrml_layer.cpp`), which calls the GLU tessellator three times per layer (union of the solids as a boundary, the boundary minus the holes as a boundary, then triangles). The vertex set and the vertex order of the output come from the tessellator. The port therefore includes the SGI tessellator (libtess) itself, from Mesa GLU 9.0.3 `src/libtess` (SGI Free Software License B 2.0, GPL-compatible). The source is at `C:/kelvin-build/ref-glu/glu-glu-9.0.3/src/libtess` (downloaded from gitlab.freedesktop.org/mesa/glu, tag glu-9.0.3).
- KiCad on Windows calls the system `glu32.dll`. The port follows the Mesa source; a differential test against `glu32.dll` checks that both give the same callbacks.
- `unsigned long` is 32 bits on Windows: the quicksort seed of `priorityq.c` is a `u32`.
- The gate runs on board copies without `(model ...)` blocks: with models, `kicad-cli` needs minutes per board to load them.
- The VRML scene graph writes coordinates in 0.1 inch units with 8 significant digits (`S3D::FormatFloat`), so a written coordinate below 100 units (254 mm) has a step of 1e-6 units (2.54 nm).

## Remaining

- Slice 1: libtess port, `VRML_LAYER`, `EXPORTER_PCB_VRML`, the scene graph writer, `board.model3d`, `kelvin pcb export vrml`, `cargo xtask model3d-compare`.
- Slice 2: IDF and HyperLynx exports.
- Slice 3: VRML and X3D component models placed with their transforms.
- Slice 4: STEP, BREP, GLB, STL, PLY, XAO, U3D, STPZ exports.
