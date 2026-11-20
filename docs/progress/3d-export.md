# 3d-export: the STEP, mesh and PDF writers of `kicad-cli pcb export`

Scope moved from lane `views` to lane `output` on 2026-11-20. Lane views keeps the viewer, the model loaders (`crates/engine/src/pcb/model3d/`, the STEP reader) and `pcb render`. This lane owns the writers and their jobs: `pcb export step`, `stpz`, `brep`, `xao`, `glb`, `stl`, `ply`, `u3d`, `3dpdf`, and the options of the command.

KiCad sources read: `pcbnew/exporters/step/exporter_step.cpp` (all), `step_pcb_model.cpp` (`CreatePCB`, `MakeShapes`, `AddPadShape`, `AddHole`, `AddBarrel`, the stackup placement, `getModelLabel`, `getModelLocation`, the writers), `kicad/cli/command_pcb_export_3d.cpp`, `pcbnew/pcbnew_jobs_handler.cpp` (`JobExportStep`), `pcbnew/exporters/u3d/`.

## Design

KiCad builds a B-rep with OpenCASCADE and writes it with OpenCASCADE's writers. Kelvin does not link OpenCASCADE. A byte-equal file is therefore not possible, and the gate is geometric.

Every body that KiCad builds from the board is a set of prisms: a polygon set with holes, extruded between two heights (`MakeShapes`: `BRepPrimAPI_MakePrism` of a planar face; a flat face when the thickness is 0). The holes, the pad and via barrels, and the cutouts are cylinders that span the full height of the body they cut (`AddHole` adds a margin of 0.001 mm, 0.011 mm for pads, on each side). A cut of such a cylinder from a prism equals a 2D subtraction. So Kelvin keeps each body as a list of `Extrusion { polygons, z0, z1 }` (`pcb/export/step/solid.rs`), and the 2D work uses the engine's `ShapePolySet`.

A component is the mesh of its model file (`ModelCache`, the STEP loader of lane views), placed by the transform of `getModelLocation`. KiCad's `readSTEP`/`transferModel` keep the assembly tree; Kelvin keeps one body per model, named as KiCad names it.

Plan:

1. Body model (`pcb/export/step/`), ported from `exporter_step.cpp` and `step_pcb_model.cpp`; STL, PLY and GLB writers on the mesh of the bodies.
2. STEP and STPZ: an AP214 writer (assembly, names, colours, faceted B-rep of the extrusions; component models re-emitted from their shells).
3. BREP and XAO.
4. U3D (port of `pcbnew/exporters/u3d/`) and 3D PDF.
5. Every option of the command, with a gate case each.
6. The jobs in a jobset (`cli-jobs-compare` cases).

## Gate

`cargo xtask model3d-compare <format>` (formats `glb`, `stl`, `ply`, `step`, `stpz`, `brep`, `xao`, `u3d`, `3dpdf`, with suffixes for option cases). For each board: `kicad-cli pcb export <format>` on a private copy, Kelvin's export, then the count and names of the bodies, the colours, the bounding box of each body, and the area and volume of each body.

State: not started. See "Log" below.

## Log

### 2026-11-20 05:00: body model and the mesh writers (STL, PLY, GLB), board only

`pcb/export/step/` compiles and runs: `model.rs` (the bodies of `STEP_PCB_MODEL`: board body, copper, pads, vias, silkscreen, soldermask), `collect.rs` (`EXPORTER_STEP` collection of footprints, pads, tracks, zones, graphics), `zplace.rs` (stackup heights), `colors.rs`, `mesh.rs` (a prism of a polygon set becomes triangles), `mesh_formats.rs` (the three writers). The output layouts were read from `kicad-cli` files of `pic_programmer` (`D:/kelvin/output/m3d/o/`): STL is ASCII (`solid ` header, `%e` numbers), PLY is ASCII with RGB per vertex and a `SurfaceID` per face, GLB is metres and Y-up (x, z, -y), one mesh per body, one material per colour.

Gate `model3d-compare <format>` (release `xtask`, boards with the models stripped, no options), 10 boards:

| format | boards equal | note |
| --- | --- | --- |
| glb | 10 of 10 | body count, names, colours, per-body bbox (0.05 mm), area and volume (3 %) |
| stl | 10 of 10 | total bbox, area, volume |
| ply | 10 of 10 | total bbox, area, volume |

The triangle counts differ (OpenCASCADE meshes a cylinder wall with a 0.14 mm deflection; Kelvin keeps the polygon approximation), the measures agree.

Not done: component models, the options, STEP and the other formats.

### 2026-11-20 06:45: components, options, fuse, STEP, STPZ, U3D, 3D PDF

Code: `pcb/export/step/component.rs` (`AddComponent`, `getModelLocation`, DNP, unspecified, board-only, component filter, `--subst-models`), `step_writer.rs` (AP214 assembly: one product per body, prisms as planar B-rep faces with shared edges, `OPEN_SHELL` for flat bodies and for model meshes, colours as `STYLED_ITEM`, STPZ as gzip), `prism.rs` (the planar faces of a prism, shared by the STEP writer and later the BREP writer), `u3d.rs` and `u3d_stream.rs` (port of `pcbnew/exporters/u3d/`: the bit-stream writer with its arithmetic coder, the context manager, the data blocks, the mesh per colour and group per body), `pdf3d.rs` (WritePDF: U3D stream, four views, A3 page). The PDF plotter (`plot/pdf_document.rs`) got `export_3d_mode` and `plot_3d_model` (the three branches that `m_3dExportMode` adds, and `Plot3DModel`).

Gate: the readers are in `xtask/src/model3d_export.rs` (GLB, STL, PLY, STEP through the engine's STEP loader) and `xtask/src/u3d_read.rs` (a U3D decoder written for the gate: block parser and a range decoder; it reads KiCad's U3D files, which is the check that the decoder and, through Kelvin's files, the port agree with the ECMA-363 stream). The 3D PDF reader inflates the `/Subtype /U3D` stream and calls the same decoder.

| case | boards equal | note |
| --- | --- | --- |
| step, stpz | 10 of 10 | body names (product names), colours, bbox, area, volume |
| step-layers | 10 of 10 | all copper, silkscreen and mask bodies |
| step-models-board | 3 of 3 | boards with models, `--board-only` |
| u3d, 3dpdf | 10 of 10 | per body (group) name, colour, bbox, area, volume |
| u3d-layers | 10 of 10 | |
| u3d-models, 3dpdf-models | 2 of 3 | `kit-dev-coldfire-xilinx_5213`: C212 and C215 differ in volume (model meshes that are open shells; also the case in `glb-models`) |
| step-models | see below | |

Differences kept on purpose:

- KiCad writes no style for a white colour. Kelvin follows (a body whose colour is exactly white gets no `STYLED_ITEM`).
- The STEP product names inside a model file (KiCad keeps the product tree of the model: for example `CQ assembly` and the sanitised name of the part) are not reproduced: Kelvin's loader flattens a model to meshes. The gate compares the names of the board bodies, the root product and the footprint products, and requires that every name Kelvin writes exists in KiCad's file.
- Kelvin writes the model meshes as open shells of triangles; the STEP of a board with models is therefore several times larger than KiCad's.
- The U3D mesh of a body has shared vertices across its faces, OpenCASCADE writes the vertices per face. Counts of triangles differ; the measures agree.
