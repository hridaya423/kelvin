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

### 2026-11-20 10:00: product sharing, BREP, XAO

Changes since the entry above:

- STEP keeps one product per distinct model (key: file name and scale) and one `NEXT_ASSEMBLY_USAGE_OCCURRENCE` with an `ITEM_DEFINED_TRANSFORMATION` per placed instance, as KiCad does. The instance name is the reference designator, the product name is the model's base name. `step-models` is now 2 of 3: `video` and `complex_hierarchy` equal. `kit-dev-coldfire-xilinx_5213` fails because the engine's STEP loader places one mesh of KiCad's own STEP near the origin; KiCad's STEP of that board has the same fault when read by the loader, so the gate cannot compare its bounding box. The same board passes `step-models-board` (3 of 3).
- `pcb/export/step/brep.rs` writes BREP (OpenCASCADE `BRepTools::Write` text, format version 1) and XAO. Faces come from the same prism specs as the STEP writer (`prism.rs`). Kelvin writes explicit coordinates and no `Location`, KiCad writes one translation per prism; the geometry is equal. Zero-thickness shapes (silkscreen and mask) are bare faces under the root compound, as in KiCad's file. Component meshes are open shells.
- XAO pad groups (`Pad_<F|B>_<reference>_<number>_<short net>`) follow `WriteXAO`: for each pad point on F.Cu or B.Cu (extra pad thickness on) every planar face is a member whose bounding box contains the pad centre at the top of the pad and that touches the pad outline in that plane. The distance test of `BRepExtrema_DistShapeShape` is replaced by a segment and polygon test on the outline of the first polygon of the pad; a vertical face that crosses the pad plane away from its own edges is not seen.

Gate: `cargo xtask model3d-compare <case>`. The BREP gate has no OpenCASCADE reader. `xtask/src/brep_read.rs` parses the BREP text (shapes, locations, planes and lines) and gives per solid the bounding box from the vertices, and for planar models the area and the volume. KiCad's own BREP has cylinders, so its area and volume come from KiCad's STEP of the same options (`kicad-<case>-ref.step`, read by the engine's STEP loader). The gate compares: solid and face count (not for `-models`), per-solid bounding box when all KiCad solids are planar, total bounding box, area and volume against that STEP (the loader counts a bare face twice; Kelvin's BREP flat faces are counted twice for the comparison), and for XAO the list of groups with the number of faces in each.

| case | boards equal | note |
| --- | --- | --- |
| brep, xao | 10 of 10 | one solid; area within 0.2 %, volume within 0.8 % |
| brep-layers | 10 of 10 | all copper, silkscreen and mask: up to 1,499 solids and faces |
| xao-layers | 10 of 10 | groups and BREP |
| xao-pads | 10 of 10 | pad groups: name and number of faces of every group equal to KiCad's (up to 266 groups on `StickHub`) |
| brep-models | 2 of 3 | `kit-dev-coldfire-xilinx_5213`: the loader fault above; volume is not compared (model meshes are open shells) |

Boards that the gate cannot use: `Connector_Dsub` models (and every folder after `Transformer_THT`) are missing from the partial KiCad install, so a board that needs them has no model in KiCad's output. The `-models` cases use the three boards whose models exist (`STEP_BOARDS`).


### 2026-11-20 13:00: dashed shapes, tables, option cases, jobset

- Board graphics with a dash style are stroked as `buildGraphic3DShape` does: lines, arcs, circles, rectangles, polygons and Béziers become dash pieces from `dashed_line_dash_ratio` and `dashed_line_gap_ratio`. Hatched fills add their hatch lines. Tables export the text of every cell and the table borders and separators.
- Gate fixture `xtask/fixtures/model3d/dash-table.kicad_pcb`: a dashed line, a dotted circle, a dash-dot rectangle, a dash-dot-dot arc on the back, a hatched polygon and a table with four cells. Cases `glb-fixture`, `step-fixture` and `brep-fixture` (all board layers on) run `kicad-cli` on a private copy: 1 of 1 equal in each case (BREP: 139 solids, area 14,835.3 against 14,835.8, volume 3,624.0 against 3,624.0).
- Option cases on the 10 board corpus: `step-cut-vias`, `step-origin`, `step-net-filter` and `glb-min-distance` 10 of 10; `step-fuse` 9 of 10 (`StickHub`: the loader of the oracle file adds a stray mesh near the origin); `glb-models-subst` 2 of 3 (`kit-dev-coldfire-xilinx_5213`, open-shell model volumes); `stl-models` and `ply-models` 3 of 3.
- Jobset `export-3d` (every 3D format, `cli-jobs-compare "jobset"`): 80 cases, 74 equal, 4 equal apart from the violation order of DRC and ERC reports, 2 different. Both differences are the OpenCASCADE message `Wire self-interference check failed` in the standard output of `StickHub` and `One-Air-Max`. The output files equal KiCad's by name.
- Still not ported (the exporter stops with an error on a board that uses one): castellated pads, backdrills, counter-bores and counter-sinks of pads and vias. No corpus board has them.
- Gate on this head: `cargo check` 0 warnings of ours, 1,636 engine tests, 17 CLI tests and the xtask tests pass, `cargo xtask comments` 0 forbidden in 0 files.


### 2026-11-20 18:50: cuts, castellated pads, the wire check, fuse

- Backdrills (`secondary_drill`, `tertiary_drill`), counter-bores, counter-sinks and castellated pads are ported (`step/cuts.rs`, `step/collect.rs`, `step/model.rs`). A solid carries z-limited cuts; `slab_parts` splits it into z slabs, subtracts the covering cuts, merges equal slabs and emits the caps at the interfaces as set differences. A counter-sink cone is cut as a stack of cylinders of 0.02 mm radius steps (the writers have no conical surface). A via copper ring takes `PCB_VIA::GetEffectiveShape`, so the ring of a backdrilled layer is the drill disc and vanishes as in KiCad.
- Gate fixture `xtask/fixtures/model3d/cuts.kicad_pcb` (4 layers; vias with counter-bore, counter-sink and both backdrill slots; small and 8 mm pads with each feature; two castellated pads at the edge). The cases `step-cuts`, `glb-cuts` and `brep-cuts` run it with the corpus boards `backdrill` (issue25021) and `issue19325` (castellated pad): 3 of 3 in each case; BREP solids 60 and 28 and 23 in both programs, area 5,782.9 against 5,776.0 (fixture). `RoyalBlue54L-Feather` is out of the list: its `castellated_pads` flag is a board setting and `kicad-cli` crashes on it (exit -1073741819). `issue5093` and `issue8909` only mention "castellated" in a footprint description.
- The wire check: KiCad's `MakeShapes` tests every contour with `BRepAlgoAPI_Check` and prints `Wire self-interference check failed` with the z and the bounding box. `step/arc_approx.rs` ports `approximateLineChainWithArcs`; `step/wire_check.rs` runs the check on the approximated chain, then on the plain contour, drops a hole or a whole outline that fails both, and reports the message. OpenCASCADE finds the crossing of an arc and a segment that `SHAPE_LINE_CHAIN::SelfIntersectingWithArcs` misses (a vertex 0.4 µm inside an arc on `StickHub`), so the arc and segment tests are analytic in `f64`. Jobset `export-3d` (`cli-jobs-compare "jobset run"`): 80 cases, 76 equal, 4 equal apart from the violation order, 0 different. `StickHub` prints one message and `One-Air-Max` six, equal to KiCad's including z and bounding box.
- Fuse: fused slabs of one net hide the faces that touch each other (`Solid.covered_above`, `covered_below`), as the OpenCASCADE fuse does. `glb-fuse` 10 of 10 (area of `ecc83-pp_v2` copper 1,415 against 1,411; it was 1,546), `step-fuse` 10 of 10 (`StickHub` now equal).
- Gate numbers on the head of this entry (debug profile): `step`, `glb`, `brep`, `step-layers`, `glb-layers`, `brep-layers`, `xao-layers`, `u3d-layers`, `stl-layers`, `ply-layers`, `glb-fuse`, `step-fuse` 10 of 10 each; `step-fixture`, `glb-fixture`, `brep-fixture` 1 of 1; `step-cuts`, `glb-cuts`, `brep-cuts` 3 of 3. `cargo te` 1,656 tests, `cargo ti` 100, `cargo to` 229, `cargo xtask comments` 0 forbidden in 0 files.
