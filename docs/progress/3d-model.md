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

- Where kicad-cli prints the `wxLogWarning` "Board outline is malformed. Run DRC for a full analysis.": not yet checked. Kelvin reports it as a warning.

## Slice 3: footprint VRML models in the VRML export (views lane, 2026-11-18)

State: done for VRML 2 model files (`.wrl`, `.wrz`) in the default output and in the linked-file output (`--models-dir`, `--models-relative`), with `--no-dnp` and `--no-unspecified`. STEP models are slice 4.

Gate (`cargo xtask model3d-compare <format>`, debug build, head of this commit):

| Format | Boards | Equal in geometry | Byte-identical | Failed |
| --- | --- | --- | --- | --- |
| `vrml` (no models) | 10 | 10 | 10 | 0 |
| `vrml-inline` (no models) | 10 | 10 | 10 | 0 |
| `vrml-models` | 5 | 5 | 5 | 0 |
| `vrml-models-inline` | 5 | 5 | 5 | 0 |
| `vrml-models-relative` | 5 | 5 | 5 | 0 |
| `vrml-nodes` | 1 | 1 | 1 | 0 |
| `vrml-nodes-inline` | 1 | 1 | 1 | 0 |
| `vrml-nodes-filtered` | 1 | 1 | 1 | 0 |

- `vrml-models*`: the five demo boards with VRML models in their project directories (ecc83-pp_v2, ecc83-pp, kit-dev-coldfire-xilinx_5213, pic_programmer, video). The board copies keep the `${KIPRJMOD}` VRML models and drop the others; the model files are copied with them. Work directory `D:/kelvin/oracle/3d-model-models/`.
- `vrml-nodes*`: ecc83-pp_v2 with its 11 model names replaced in turn by `xtask/fixtures/model3d/nodes.wrl` (Box, Switch, Group, DEF and USE of shapes and coordinates, a transform with centre, rotation, scale and scale orientation, colours per face and per vertex, colour indices, out-of-range material values, line sets, point sets, discarded nodes, ROUTE, `Inline` with a relative url, a `file://` url and a missing file), the corpus file `tiny_tapeout/tinytapeout-kicad-libs/symbols/Pico.wrl` (5.4 MB: 8,095 line sets, `Group`), the kicad-cli linked-file export of the same board (a top-level scale, `Inline` with relative urls), `gzip.wrz`, and `proto.wrl`. The second through-hole footprint is marked DNP and the third has no type, for `vrml-nodes-filtered` (`--no-dnp --no-unspecified`). The harness checks that each fixture loads as designed: all give a scene except `proto.wrl`. Work directory `D:/kelvin/oracle/3d-model-nodes/`.
- In the linked-file formats, kicad-cli and Kelvin each start with an empty model directory; kicad-cli's is kept as `shapes3D-kicad`, and Kelvin's must hold the same files with the same bytes.
- Run times (kicad-cli, then the Kelvin debug build): `vrml-models` 0.5 to 15 s and 0.3 to 28 s per board; `vrml-nodes` 8 to 54 s (Pico.wrl) and 32 to 39 s.
- `cargo test -j 4 -p xtask model3d`: 3 passed, 0 failed.

Done:

- `crates/engine/src/pcb/model3d/vrml/`: `proc.rs` (`WRLPROC`), `v2.rs` (the VRML 2 node tree of `plugins/3d/vrml/v2`: DEF and USE, `FindNode`, the child and reference slots, the dangling-shape rule, one reader per node), `facet.rs` (`wrlfacet.cpp`: f32 face normals, the crease limit, triangle fans), `translate.rs` (`TranslateToSG` of each node, `Inline` with `GetInlineData`), `mod.rs` (`LoadVRML`, the gzip member of a `.wrz` file).
- `crates/engine/src/pcb/model3d/sg.rs`: owned and referenced links, colours, one name counter per node type, `graft` of a model scene into the board scene.
- `crates/engine/src/pcb/model3d/sg_cache.rs`: the parent swaps of `S3D::WriteCache` (below).
- `crates/engine/src/pcb/model3d/resolver.rs`: `FILENAME_RESOLVER::ResolvePath` for the export.
- `crates/engine/src/pcb/model3d/placement.rs`: `model_rotation` and `model_offset` split out of `model_instances`, for the exporter.
- `crates/engine/src/pcb/export/vrml/exporter_vrml.rs`: `ExportVrmlFootprint` with models: the unspecified and DNP filters, the footprint library base path, `S3D_CACHE::Load` (one scene per resolved file; the model top is a child at its first use and a reference after), the linked-file branch (copy a `.wrl`, expand a `.wrz` when the modification times differ; the `Inline` transform text).
- Slice 1 faults found by the new gates: the hole arc error of the linked-file output is divided by 2.54 (`ExportVrmlViaHoles`, `ExportVrmlPadHole`); the closing wall of a contour does not reset the line counter of `Write3DIndices`.

Decisions:

- `S3D_CACHE::checkCache` writes a `.3dc` file (in `AppData/Local/kicad/10.0/3d`) for each model that it loads from the model file, and `SCENEGRAPH::WriteCache` changes the scene graph on the way: a node that a parent refers to before its owner writes it becomes the child of that parent. The export uses the changed graph. Kelvin applies the same swaps (`Scene::swap_parents_as_cached`) and writes no cache file. A second kicad-cli run, which reads the `.3dc` file, gives the same bytes (checked on `vrml-nodes`).
- KiCad's reader discards only the interface list of a `PROTO`; the body then stops the reader and the file gives no model. Kept (`proto.wrl`). `EXTERNPROTO` reads two names before the list, so the usual form stops the reader too.
- The relative url of an `Inline` node in a `.wrz` file starts in the temporary directory, where KiCad expands the file. Kept. Environment variables in an `Inline` url (`wxPATH_NORM_ENV_VARS`) are not expanded: no file shows one.
- VRML 1 and X3D model loaders: not ported. No corpus file is VRML 1 or X3D (the corpus has eight `.wrl` files, all VRML 2).
- In a run without a GUI, `S3D_CACHE::load` loads a STEP model with the same name when the VRML file is missing. Not ported: it needs the STEP loader (slice 4). The KiCad 10 install has only STEP models, so every `${KICAD*_3DMODEL_DIR}/...wrl` name of the demos becomes a STEP model in kicad-cli; the gate drops those models.
- `--variant`: Kelvin takes one variant name and filters with `dnp_for_variant`. No corpus board defines footprint variants, so no gate covers it.

## Slice 2: HyperLynx export (views lane, 2026-11-19)

State: done in the engine. The IDF export follows below.

- `crates/engine/src/pcb/export/export_hyperlynx.rs`: port of `pcbnew/exporters/export_hyperlynx.cpp` (`HYPERLYNX_EXPORTER::Run`).
- Query `board.export_hyperlynx` (no arguments): `{ text, errors }`. `text` is the `.hyp` file; `errors` holds the messages
  that KiCad logs, here only "Board outline is malformed. Run DRC for a full analysis.".
- Gate `cargo xtask hyperlynx-check [filter]`, debug build, at `88258873` and after the merge of dev-next `72dbd027`:
  304 boards exported, 3 not parsed by the engine (not counted as failures), 84 with a malformed outline, 0 failed.
  Records: PIN 48,293, VIA 31,257, SEG 231,466, ARC 15,579, DEVICE 10,973, PADSTACK 3,016, POLYGON 6,920,
  POLYVOID 53,740, LINE 2,887,467, PERIMETER_SEGMENT 3,762, SIGNAL 894, DIELECTRIC 1,180.

The gate has no KiCad output to compare with: KiCad writes `.hyp` only from the board editor's File > Export menu, and
neither kicad-cli nor the Python module has the function. The gate checks each file against the format and the board:
every line is a known record in its block; braces balance; each perimeter loop and each polygon closes; polygon and void
ids follow KiCad's numbering; every `P=` names a written pad stack; every pin names a device; the SIGNAL count equals
the copper layer count; the PIN, VIA, SEG, ARC and DEVICE counts equal the board's items; the layers of SEG, ARC,
POLYGON and pad shapes are copper layers of the board; every number parses.

Decisions and KiCad behaviour kept:

- A malformed outline leaves the `{BOARD` block open: `writeBoardInfo` returns before its closing brace, and `Run`
  ignores the result. KiCad returns `false` also for a board without an Edge.Cuts shape (`BuildBoardPolygonOutlines`
  starts with `success = false`); this is why 84 corpus boards count as malformed.
- Nets are written in the order of `NETINFO_LIST`, a `std::map` on `wxString`: UTF-16 code unit order.
- `R` of an ARC is `PCB_ARC::GetRadius`: the distance from the rounded centre to the start, clamped to `INT_MAX / 2`.
  The gate therefore checks R against one end within 1e-8 in; the other end of a file's arc can sit up to 57 nm off that
  circle (the file's own rounding), and the gate allows 1e-4 in there. A clamped radius (one arc of VCU118) skips the check.
- The GUI path passes no reporter, so the exporter writes no pad shape warnings.

## Slice 2: IDFv3 export (views lane, 2026-11-19)

State: done in the engine, with footprints that have an `.idf` 3D model (slice 6 below).

- `crates/engine/src/pcb/export/idf_common.rs`: port of `utils/idftools/idf_common.cpp` (`IDF_POINT`, `IDF_SEGMENT`,
  `IDF_OUTLINE`, `IDF3::GetOutline`, `IDF_DRILL_DATA`) and `CompareToken`.
- `crates/engine/src/pcb/export/export_idf.rs`: port of `pcbnew/exporters/export_idf.cpp` with the parts of
  `IDF3_BOARD` (`idf_parser.cpp`) and `BOARD_OUTLINE` (`idf_outlines.cpp`) that the exporter reaches: board outline
  and cutouts, slots, drilled holes, the `.emn` and `.emp` writers.
- Query `board.export_idf`: `units` (`mm` or `thou`), `reference_point` (nanometres; default the centre of the board
  edges, as the dialog without "Set board reference point"), `include_unspecified`, `include_dnp`. It returns
  `{ emn, emp }`. A failure is KiCad's "IDF Export Failed:" text.
- Gate `cargo xtask idf-check [filter]`, debug build, at `48630ede`: 304 boards
  exported in mm and in thou, 3 not parsed by the engine, 0 failed; 604 outline loops and 17,909 drilled holes (mm).
- Unit tests `pcb::export::export_idf::tests` (the first 2): a hand-traced board with a rectangle outline, a circular cutout, a
  round PTH drill, an NPTH hole and an oval drill, in mm and in thou.

As for HyperLynx, no KiCad output exists to compare with: KiCad writes IDF only from the board editor's File > Export
menu. The gate checks each file against the format and the board: the exact header; the record grammar and decimals;
each loop ends on the same text as its first point; loop 0 runs counterclockwise and every other loop clockwise, by a
signed area that includes the arc segments; the last loops are the slots (five points, two half circles); the drilled
holes equal the round drills of the pads (plating and PIN or MTG); the drill is at least 0.3 mm; the `.emp` file is the
header alone.

KiCad behaviour kept:

- A `gr_rect` on Edge.Cuts is written without the y flip that every other item gets (`idf_export_outline` adds
  `offY` to `start.y` and `end.y` directly). The bounding box used when the outline does not close is not flipped
  either.
- The header date prints `wxDateTime::GetMonth()`, which counts from 0, and pads only the month: 19 November 2026,
  04:30:00 is `2026/10/19.4:30:0`. The engine has no time zone data, so the time is UTC (as `DateTime` elsewhere).
- `IDF_DRILL_DATA` writes a drill under 0.3 mm as 0.3 mm. A footprint whose reference and value are empty or `~` owns
  its holes as `BOARD`; one with an empty reference and a value is `NOREFDES`.
- An oval drill becomes a board cutout (`AddSlot`); a slot narrower or shorter than 0.001 mm is dropped silently.
- Loops are written counterclockwise for the board (index 0) and clockwise for cutouts; a loop the other way round is
  written backwards, and the first point is copied to the last.

Slice 6 (output lane, 2026-11-20): footprints with an `.idf` 3D model.

- `export_idf.rs` now ports `idf_export_footprint` to its end: the model loop resolves each shown model with the
  filename resolver and the footprint library path, skips files whose resolved extension is not `idf` or `IDF`, takes the
  reference (or `NOREFDESn<counter>` for an empty or `~` reference), reads the outline once per file and once per UID
  (`GetComponentOutline`, `MatchCompOutline`, the duplicate-UID error), places the component (`SetPosition` once, the
  conflict error when a second footprint has the same reference at another place, side or angle) and adds the outline
  data with the offsets rotated for the top or the bottom side. The writers add the component outlines to the `.emp`
  file (`IDF3_COMP_OUTLINE::writeData`, in the unit of the `.idf` file, properties sorted by name) and the `.PLACEMENT`
  section to the `.emn` file (`IDF3_COMP_OUTLINE_DATA::writePlaceData`, `NOREFDES` for numbered references).
- `model3d/idf_outlines.rs` keeps what the exporter needs: component type, geometry, part, unit, comments, properties.
- No oracle: `kicad-cli` has no IDF export. Tests `export_idf::tests` (7): two hand-made `.idf` files (an
  `.ELECTRICAL` box in mm with properties, a `.MECHANICAL` can in thou), one footprint on top turned 90 degrees and one
  on the bottom turned 30 degrees; every number in the expected files was computed by hand from the rules in
  `idf_parser.cpp` and `export_idf.cpp`; the reference without text; the reference conflict message; the duplicate UID.
  The 16 outlines of `utils/idftools/idf_examples/test_idf2.emp` (written by KiCad 2014) read, and survive a write and a
  read. The 2014 writer used 3 decimals and the loop number 1 for the one outline, so its text is not a byte oracle.
- The mesh that the 3D viewer builds from an `.idf` model is the plugin loader of `model3d/idf.rs`; its test
  (`model3d::tests`) pins vertex and face counts, bounds and the palette against the plugin's rules.
- Error texts: KiCad prefixes them with `__FILE__` of its build and the file position; Kelvin writes the source file
  name and line of KiCad 10.0.8 and no file position.

## Slice 3, part 2: the VRML export of the board in memory (views lane, 2026-11-19)

State: done in the engine and in the board view.

- `pcb/export/vrml/mod.rs`: `board_vrml_text` holds the work of `JobExportStep` with `FORMAT::VRML` that makes the text of the
  file; `job_export_vrml` reads the board from disk and writes that text. The job output did not change.
- Query `board.export_vrml`: `{ text, messages }`. Arguments: `units` (mm, m, tenths, in), `origin`, `include_unspecified`,
  `include_dnp`, `variant`, `models_dir`, `relative_paths`, `path`. The query reads the design in memory, so an edit that is
  not saved shows in the file. With `models_dir` the query also copies the model files, as `--models-dir` does.
- File > Export > VRML in the board view (`pcbnew.EditorControl.exportVRML`): units `m`, centre origin (the first values of
  `dialog_export_vrml.cpp`), the file `<board>.wrl` next to the board, a toast with the result. Snapshot
  `D:/kelvin/snaps/3d-viewer/export-vrml.png` (pic_programmer, 6,392,489 bytes written).
- Gate `cargo xtask model3d-compare` with the new formats `vrml-memory`, `vrml-inline-memory`, `vrml-models-memory`,
  `vrml-models-relative-memory`, `vrml-nodes-filtered-memory`: they export through `Engine::open` and the query, and compare
  with `kicad-cli`. Results: 10 of 10, 10 of 10, 5 of 5, 5 of 5 and 1 of 1 boards byte-identical, 0 failed. After the
  refactor the eight CLI formats are still byte-identical: vrml 10 of 10, vrml-inline 10 of 10, vrml-models 5 of 5,
  vrml-models-inline 5 of 5, vrml-models-relative 5 of 5, vrml-nodes 1 of 1, vrml-nodes-inline 1 of 1,
  vrml-nodes-filtered 1 of 1.
- Test `core::pcb_vrml_tests::the_vrml_export_follows_an_edit_that_is_not_saved`: a footprint moves by 5 mm, the text
  changes, and the text equals the text of the saved board.

## Slice 4, part 1: the STEP loader (views lane, 2026-11-19)

State: done for the viewer and for the model data of the exports. `pcb/model3d/step/` (`mod.rs`, `colours.rs`, `assembly.rs`); `PluginManager::load_3d_model` calls it for `.stp` and `.step` files, so `ModelCache` gives STEP models to the viewer, to `kelvin pcb render` and to the VRML export. Not ported: `.stpz`, `.stp.gz`, IGES (the plugin lists them).

- Reader: `truck-stepio` parses and converts the shells; `truck-meshalgo` (`robust_triangulation`) tessellates. The tolerance is 0.001 of the bounding box diameter of the shell, at least 0.0001 mm. KiCad uses OpenCASCADE's `BRepMesh_IncrementalMesh` with a linear deflection of 0.14 mm and an angle of 30 degrees; truck has one tolerance, so the triangles differ.
- Each face is converted and tessellated by itself: a face that truck cannot convert drops out alone, and its triangles keep its colour. A face with no `STYLED_ITEM` takes the colour of its solid.
- Colours (`colours.rs`): `STYLED_ITEM` through `PRESENTATION_STYLE_ASSIGNMENT`, `SURFACE_STYLE_USAGE`, `SURFACE_SIDE_STYLE`, `SURFACE_STYLE_FILL_AREA`, `FILL_AREA_STYLE` and `FILL_AREA_STYLE_COLOUR` to `COLOUR_RGB`; the target is an `ADVANCED_FACE`, or a `MANIFOLD_SOLID_BREP`. Not read: `OVER_RIDING_STYLED_ITEM` (31 of 143 sampled files have some), transparency.
- Materials as `DATA::GetColor`: a face without a colour gets shininess 0.05, specular 0.04, ambient 0.1, diffuse 0.6; a coloured face shininess 0.1, specular 0.12, ambient 0.1, diffuse the colour. One shape per colour for the whole model (OpenCASCADE's plugin makes one per face). A shell that is not in a solid is drawn on both sides (`useBothSides`), with its own vertices for the reverse side, so the normals do not cancel. Normals: `S3D::CalcTriangleNormals` (`sg::calc_triangle_normals`).
- Units: the length unit of the file (SI with a prefix, or the inch) to mm. In the 143-file sample all 192 unit entities are millimetres.
- Assemblies (`assembly.rs`): `REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION` places a child representation in its parent by an `ITEM_DEFINED_TRANSFORMATION`, from the axis `A1` of the child to the axis `A2` of the parent: `A2 x A1^-1`. A solid that a representation holds several times is drawn at each place. 8 of 143 sampled files are assemblies. Not handled: a mirrored placement, a depth above 32.
- The cause of the Stocko file that did not finish in 120 s (`Stocko_MKS_1668-6-0-1818_1x18_P2.50mm_Vertical.step`): edge 331 of 1,016 is a rational B-spline circle with the knot vector (-2.094, 0, 0, 2.094, 2.094, 4.189, 4.189, 6.283, 6.283, 8.378). truck evaluates it as NaN at both ends. `parameter_division` of `truck-geotrait` tests `dist2 < tol * tol`, which is false for NaN, and recurses into both halves to depth 100: 2^100 calls. The other 1,015 edges tessellate. The loader checks every vertex and each edge at both ends and in the middle before it tessellates, and a file with a non-finite point is not loaded (`StepError::NonFinite`): the model is missing, as for a file that does not exist. No timeout and no thread is left running. The same fault is in 2 of the first 143 files of the library (a 12-pin Stocko and `TDFN-8_1.4x1.6mm_P0.4mm.step` with 7 such edges). Not guarded: a surface that evaluates to NaN; another loop in truck would stop the gate `step-check` (below), and the loader has no bound against it.
- Cache: `ModelCache` keeps the model of each file, with its modification time, and keeps a failure too, so a model is read and tessellated once per session. The 3D viewer builds on a thread that holds the cache across rebuilds.
- Gate `cargo xtask step-check [filter [stride]]` (release build; `KICAD_CLI` names the install): loads each `.step` of the library through the plugin manager on a thread with a limit of 60 s (a longer model ends the gate), and checks the meshes: finite coordinates, one normal per position, indices in range, a bounding box diameter between 0.1 and 500 mm. Numbers: see "Gate numbers of the STEP loader" below.
- Gate `cargo xtask render3d-compare-step` (release build): `kelvin pcb render` against `kicad-cli pcb render` on three boards whose library STEP models the install has (`complex_hierarchy` 10 of 10, `kit-dev-coldfire-xilinx_5213` 31 of 31, `video` 23 of 23), six sides each, all models kept: 18 pictures, 18 within 2 % coverage, largest colour difference 54.8, 0 failed (`D:/kelvin/oracle/3d-render-step/`). Judged by eye: `kit-dev-coldfire-xilinx_5213/compare-top.png` (the same parts at the same places: toggle switch, DB9 sockets, QFPs, electrolytic capacitors, pin headers; the barrel jack is a project VRML model and shades differently in the two renderers), `video/compare-top.png` (BNC connectors, QFP, SIMM sockets, PLCC), `complex_hierarchy/compare-front.png` (heights and colours of the parts). The largest differences are the renderers' shading (OpenGL against ray tracer) and the facets of the tessellation.
- Test `pcb::model3d::step::tests` (a generated cube in inches with one red face: `cube.step`): the size in mm, the two materials, the red mesh, a shell that is not a solid drawn twice, assembly placements, a non-finite vertex, text that is not STEP.

### Second hang: a hyperbola edge (2026-11-19 22:20)

The full-library `step-check` (stride 1, 7,141 files) ran to file 4,074 in alphabetical order: 4,072 loaded, 2 not
loaded (`SW_SPST_FSMSM.step`, `SW_CK_JS202011CQN_DPDT_Straight.step`, both non-finite vertices), then
`DVI-D_Molex_74320-4004_Horizontal.step` did not finish in 60 s and the gate stopped. A re-run alone and a run of 500 s
confirm that it does not end. Cause, found by bisecting the 917 faces of its largest shell: face 426 alone
(`#17440`, a plane bounded by five edges, one of them an `EDGE_CURVE` on `#17452 = HYPERBOLA` with the semi axes
7.79e-6 and 2.43e-6 mm) never leaves `Table::to_compressed_shell`; meshing is not involved. The loader calls that
function for the whole shell first, so the thread stays in it. The remaining 3,067 files were not checked.

Fix of the second hang (commit `8230b685`): `step/guard.rs` leaves out the faces whose edge lies on a `HYPERBOLA` or
`PARABOLA` with a semi axis under 1e-3 of the file unit. DVI-D then loads. The model has holes where such a face was.

### Third hang: an unclamped B-spline surface (2026-11-20 00:25)

The full-library run after the guard went to file 4,516 (4,487 loaded, 29 not loaded: 27 `Stocko_MKS_*`, `SW_SPST_FSMSM`,
`SW_CK_JS202011CQN_DPDT_Straight`, all non-finite) and stopped at `Ferrite_THT.3dshapes/LairdTech_28C0236-0JW-10.step`
(69 KB), which did not finish in 60 s. Cause, found with a trace of the face id before each `robust_triangulation`:
the last face traced is `#322`. Its surface `#345` is a rational B-spline surface (9 x 3 control points, degrees 2 and 2)
whose u knot vector is not clamped (multiplicities 1,2,2,2,2,2,1: the valid domain is [-pi, pi], the knot range
[-3 pi / 2, 3 pi / 2]). `BSplineSurface::parameter_range` of truck returns the whole knot range; the surface division
(`truck-geotrait` `algo::surface::parameter_division`) then samples outside the valid domain, where the weighted basis
does not sum to one, finds the surface far from its bilinear cells everywhere and doubles the grid without a depth limit.
Fix (`step/clamp.rs`): before the triangulation, a B-spline or NURBS surface whose knot vector is not clamped in u or v
is cut to [knot[degree], knot[len - degree - 1]] with `ucut` and `vcut` (knot insertion in homogeneous coordinates, the
domain OpenCASCADE uses). The file then loads in 0.03 s with 4,183 triangles in 3 meshes. Regression test
`a_face_on_a_bspline_surface_with_an_unclamped_knot_vector_is_triangulated_in_its_valid_domain` with the fixture
`step/unclamped_face.step` (the face and what it references, 6 KB, a thread with a limit of 30 s). Unclamped curves
are handled since 2026-11-20 05:55, see "Unclamped curves" below.

### Fourth hang: boundary curves that leave the surface (2026-11-20 03:30)

The run after the third fix went to file 5,193 and stopped at `Inductor_THT_Wurth.3dshapes/L_Wurth_WE-HCFT-3521.step`
(835 KB), which did not finish in 60 s. The trace of the face id before each `robust_triangulation` ends at `#8246`
(107 faces traced, 106 done). Its surface `#68` is a rational B-spline surface (degrees 1 and 2, 21 quadratic spans in v,
v in [0, 0.875]), the flat spiral top of a coil. The two boundary curves `#70` and `#72` are rational B-spline curves with
24 spans (t in [0, 1]): they run three spans past the end of the surface. Their end points at t = 1, (-14.2, 6.72, 19.2)
and (-7.2, 6.72, 19.2), have no parameter on the surface (`search_parameter` gives `None`), and the nearest-parameter
search returns points 2.5 mm away ((-14.2, 4.18, 19.27)). The boundary polyline in the parameter plane is then wrong and
the trimming never ends. The file itself is inconsistent; OpenCASCADE repairs the face with its tolerances.
Fix (`step/mod.rs`, `boundary_projects_onto_surface`): the boundary points of the face are projected onto the surface;
the face is not given to the triangulation when a point has no parameter or lies farther from the surface than ten
tolerances (1 % of the shell diameter). Regression test
`a_face_whose_boundary_curves_leave_its_surface_is_filled_from_its_boundary_instead_of_hanging_truck` with the fixture
`step/boundary_off_surface.step` (the face and what it references, 21 KB; a thread with a limit of 30 s).

### Fifth hang: a boundary point outside the surface domain (2026-11-20 05:30)

The run after the fourth fix went to file 6,208 and stopped at `Package_QFP.3dshapes/PQFP-256_28x28mm_P0.4mm.step`
(3.4 MB; 3,879 faces; the neighbours PQFP-208 and PQFP-240 take 12 s and 8 s). Face `#9722` lies on a rational B-spline
surface with degrees 2 and 11 and the domain u in [0, 0.0367], v in [1.705, 1.742]: a triangular patch at a corner of the
body whose third vertex is a pole (the row of control points `#2250` is one point). A copy of `truck-meshalgo` with traces
(scratch crate `D:/kelvin/views/truckdbg`) shows the boundary in the parameter plane: (0, 1.705), (0.0367, 1.705) and
(-0.808, 1.972). The hinted search for the pole puts it outside the domain; `insert_surface` then divides the bounding box
of the boundary, and `parameter_division` samples the extrapolated surface without a depth limit (the same loop as in the
third hang). The cause depends on the tolerance: the face alone (tolerance 1e-4) triangulates in 1,225 triangles; in the
shell (tolerance 0.049) it never ends.
Fix: `boundary_projects_onto_surface` follows the boundary points with the hint chain of truck and refuses the face when
a point of a B-spline or NURBS surface lies more than four spans of the domain outside it. The limit comes from two
measured cases: `LairdTech_28C0236-0JW-10.step` `#322` (a closed rational surface that truck does not know as periodic)
projects 2.2 spans outside and loads; PQFP face `#9722` projects 6 and 22 spans outside and hangs. Regression test
`a_face_whose_boundary_projects_outside_the_surface_domain_is_filled_from_its_boundary_instead_of_hanging_truck` with
`step/boundary_outside_domain.step` (the face and a large face for the tolerance, 0.039).

### Unclamped curves (2026-11-20 05:55)

The full-library run of 05:20 (head `fcdb9764`) finished: 7,141 files, 7,069 loaded, 72 not loaded (71 `NonFinite`, 1
`Geometry`: `EasterEgg_EWG1308-2013_ClassA.step`), 18,711,159 triangles, no file over 60 s, slowest `Smolhaj_Scale_0.1.step`
12.2 s, 0 suspect results. The 71 `NonFinite` models (16 `L_Coilcraft`, 13 `TestPoint_Loop`, 27 `Stocko_MKS`, ...) were a
whole model missing in the 3D view. Cause, found with the scratch probe on `TestPoint_Loop_D3.80mm_Drill2.8mm.step`: the
edges `#89` and the like are B-spline curves of degree 6 with the knot multiplicities (1, 6, 6, 1), a knot vector that is not
clamped; `truck` takes the whole knot range, (-2 pi, 4 pi), as the parameter range and evaluates NaN at both ends. Fix
(`step/clamp.rs`, `clamp_curve`): the curve is cut to [knot[degree], knot[len - degree - 1]] with `Cut::cut` before the finite
check, the same domain as for surfaces. Test `a_model_with_unclamped_bspline_curves_loads_instead_of_failing_on_a_curve_that_is_not_finite`
with the whole file `step/unclamped_curves.step` (47 KB). `step-check TestPoint_Loop`: 13 of 13 load (was 0 of 13).

### Filling a refused face (2026-11-20 05:45)

A refused face left a hole in the model (order of 04:45). `step/fill.rs` fills it: the boundary polyline (one boundary
only) is projected on its best-fit plane (Newell normal), triangulated with the earcut port `ShapePolySet`
(`cache_triangulation`), lifted back to the original 3D points and wound with the normal of the surface at a boundary
point and the `same_sense` of the face. A flat face (the coil top, the corner patch) is exact; a curved face gets a
chordal fill. Test `a_filled_face_winds_like_the_triangulated_one`: for each of the six faces of the cube the sum of the
triangle normals of the fill points the same way as that of `robust_triangulation`.

The fill is limited to a boundary that is flat within one tolerance (commit of 07:35): a first picture of
`Inductor_THT_Wurth.3dshapes/L_Wurth_WE-HCFT-3521.step` (a board with only this model, `D:/kelvin/snaps/3d-model/wurth-3521.kicad_pcb`)
showed spikes across the winding, because the helical coil faces are not flat and a fill on a best-fit plane crosses itself.
Face `#8246` of that model is not flat either, so it is left out, not filled. No stock model shows a visible fill: the
corner patches of `Package_QFP.3dshapes/PQFP-256_28x28mm_P0.4mm.step` are filled, but each is 0.04 mm wide.

Model for a picture (order of 07:17), the Wurth coil, with its two defects:
`D:/kelvin/snaps/3d-model/wurth-3521-kelvin-top.png` (Kelvin) against `wurth-3521-kicad-cli-top.png` (`kicad-cli pcb render`),
the same board, top view. Judged by eye: (1) the position and the turn of the model now equal those of `kicad-cli` (the
ferrite, the 4.45 mm and -6.75 mm shift, the 90 degree turn); (2) the copper winding is wrong: its faces are long strips
on rational B-spline surfaces that follow a helix, and `truck` triangulates the accepted ones into spikes (the parameter
polygon of a strip that winds three and a half turns is not simple). It is a defect of the triangulation, not of the fill.
The remedy is a sanity check of each triangulated face (its mesh against its boundary) or a better surface triangulation;
open item.

### Placement behind a plain relationship (2026-11-20 07:40)

The picture showed the Wurth model unrotated at the origin where `kicad-cli` shows it shifted by (4.45, -6.75, -0.3) mm and
turned by 90 degrees. The file links the representation that carries the placement (`#8968`) to the one that holds the solid
(`#1939`) with a plain `SHAPE_REPRESENTATION_RELATIONSHIP` (identity); `step/assembly.rs` read only the relationship with a
transformation, so the solid had no parent and kept the identity. The identity link is read now (the side that holds solids
is the child), and equal placements of one shell are kept once. Test
`a_solid_behind_a_plain_representation_relationship_takes_the_placement_of_its_parent`. Models whose parts were misplaced
by this are not counted yet; the full-library run compares the triangle totals (19,007,968 before).

### Spikes across the coil winding (2026-11-20 16:50, orders of 09:50, 12:35 and 15:58)

State: the spikes are gone. The winding is not drawn. Picture: `D:/kelvin/snaps/3d-model/wurth-3521-kelvin-top-1600.png`
(`kelvin pcb render --background opaque` on a private copy of `wurth-3521.kicad_pcb`), against `kicad-cli` in
`D:/kelvin/views/coil-test/kc/coil-kc.png`. The ferrite, its position and its turn equal those of `kicad-cli`. The four
copper strips are missing. The two grey triangles over the centre column are face `#8620`, a flat polygon at z = 4.2 mm:
the area of its mesh equals the area of its boundary (checked on all 484 faces of the model), so it is correct geometry that
`kicad-cli` hides below the copper.

Checks that run on every triangulated face in `step/mod.rs` (`add_shell`), in this order:

- `winds_round` (`step/unroll.rs`): a face on a cylinder or cone whose boundary winds more than one period in `u` does
  not go to `truck`; it goes to `unroll`, which does not succeed for the coil strips (see below), so the face is left out.
- `is_wrapped`: a face on a curved surface whose parameter polygon wraps is left out. A triangle edge counts when the
  surface point at the mean parameter of its two ends is more than 20 tolerances and more than one edge length away from the
  midpoint of the edge. A face is left out when at least 3 triangles count and they are more than 2 percent of the face.
  Measured on four models (`D:/KiCad/share/kicad/3dmodels`): face `#8247` of the Wurth coil 60 of 609 triangles (9.9 percent);
  the faces of three capacitors and a resistor 0.05 to 0.5 percent (poles and seams). A single test per triangle without a
  share dropped 126 models by up to 92 percent; a limit of 0.25 edge length on the true distance of the chord removed
  the LairdTech face of `unclamped_face.step`. Fixture `coil_strip_face.step`, test
  `a_helical_strip_whose_parameter_polygon_wraps_is_left_out_instead_of_drawn_as_spikes`.
- `Extent::holds`: the mesh stays within one diameter of the box of the vertices of the shell and of its closed edges
  (full circles). Open edges are not counted: the blown-up face `blown_up_face.step` owns open edges 600 mm away. A version
  that counted vertices only lost six round parts (`Battery_CR1225`, five `Mounting_Wuerth_WA-SMST-*`).
- `Extent::encloses`: the diameter of the mesh is at most 1.2 times the diameter of the box of the samples of the edges of the
  face plus 10 tolerances.

Faces left out of the coil: `#8246` and `#8248` (rational B-spline strips, `truck` does not finish: `guard`/boundary check),
`#8247` (`is_wrapped`), and `#8384`, `#8516` (cylinder strips, 3.5 turns, refused by `unroll`).

Open part and next step. `step/unroll.rs` is the intended triangulation of a strip that winds round a cylinder: it unwraps
`u` along the boundary, clips the polygon to slabs of 15 degrees, triangulates each slab with the earcut port, lifts the
corners with `surface.subs` and winds each triangle by the surface normal and the sense of the face. It does not reach the
strips of this coil: for `#8384` and `#8516` (514 boundary points) the unwrapped loop ends at `u = -2 pi` where it began at
`u = 0`, and `parameter_polygon` refuses a loop that does not close within half a period. The test
`a_strip_that_winds_around_a_cylinder_is_triangulated_in_slabs_of_its_unrolled_surface` is `#[ignore]`d for this reason. The
next step: print `u` along the boundary of `#8384` edge by edge. Either one edge jumps by a period at the seam (then the
unwrapping must follow the curve parameter and not the projection), or the loop truly encircles the axis (then the face is a
band and the polygon must be cut open at the seam first). The B-spline strips `#8246` and `#8248` need the same slab
treatment on a rational B-spline surface (`surface.subs` over a clipped parameter domain), after the cylinder case works.

Numbers: the full library run (`xtask step-check`, 7,141 models) of this head is in `D:/kelvin/views/step-check-all12.txt`;
interim result of the first 768 files against the run of 2026-11-20 03:30 (before the placement and check changes): 65
files differ (8.5 percent), 13,018 of 4,685,919 triangles fewer (0.28 percent). The run of the head before the last change
(`step-check-all11.txt`, the wrap test without a share) loaded 7,141 of 7,141 with 18,816,841 triangles (run 8: 19,259,163).
The final numbers are added to the report of `lane-views.md` when the run ends.

Background of `pcb render` (order of 09:50, item 2; order of 15:58, item a): the default background of both renderers is
transparent for PNG, so the corner pixel of both default pictures is (0, 0, 0, 0)
(`D:/kelvin/views/coil-test/coil-default.png` and `kc/coil-kc-default.png`); a viewer that shows the alpha channel on white
gives a white picture. `--background opaque` gives the gradient in both: corner pixel (202, 202, 227) in Kelvin and
(203, 203, 228) in `kicad-cli` at the top, (104, 104, 130) and (103, 103, 129) at the bottom. No correction in Kelvin is
needed; the difference of one level is not investigated.

## STEP reader evaluation (2026-11-19, orchestrator order of 06:18)

Question: can a pure-Rust reader replace a binding to OpenCASCADE for the STEP models of KiCad's libraries? Candidate: the `truck` crates (`truck-stepio` 0.3.0 with `ruststep` 0.4.0, `truck-meshalgo` 0.4.0 for the tessellation). All are Apache-2.0, which is compatible with GPL-3.0-or-later. No dependency was added to the workspace: the scratch crate is `D:/kelvin/views/stepeval` (its own lock file and build directory, removed after the run). The harness parses the file, builds each shell, tessellates it with the tolerance of the crate's own `step-to-mesh` example (0.001 of the diameter) and prints the measures; each file runs in its own process with a limit of 120 s. Release build, the Intel UHD 770 machine (CPU only).

The 20 models (`D:/kelvin/views/step-models.txt`, results `D:/kelvin/views/step-eval-results.txt`): 20 of 20 load, 0 errors, 0 panics, 0 failed shells. In every file the number of meshed faces equals the number of `ADVANCED_FACE` entities. Time per file (read, parse, tessellate) 0.1 to 1.0 s (the process wall time includes the start). Kinds and sizes (triangles; bounding box in mm): R_0603 148 (1.60 x 0.80 x 0.45), C_0805 188, SOT-23 344 (2.50 x 3.00 x 1.20), SOIC-8 776, DIP-8 625, LQFP-100 6,908 (1,535 faces; 16.00 x 16.00 x 1.50), BGA-165 13,268, TO-220 252 (10.25 x 4.46 x 28.53), 1x04 pin header 292, USB-A Molex 4,044 (10 shells), barrel jack 1,367 (5 shells), HC49 crystal 424, 5 mm LED 591, radial capacitor D10 17,212, L_1210 140, DPDT relay 220, transformer 2,734 (8 shells), heatsink 692, 7-segment display 600, Raspberry Pi Pico 4,872 (473 faces; 21.00 x 52.30 x 3.70). The bounding boxes agree with the part names and data sheets.

A wider sample (every 50th of the 7,141 `.step` files of the install, 143 files, `D:/kelvin/views/step-sample-results.txt`): 142 load (median 0.27 s of wall time, at most 2.2 s; median 1,044 triangles, at most 34,174; no zero-triangle result, no failed shell, no face count mismatch). One file does not finish in 120 s: `Connector_Stocko.3dshapes/Stocko_MKS_1668-6-0-1818_1x18_P2.50mm_Vertical.step` (1.4 MB). A reader in the product needs a time limit per model, which `S3D_CACHE` does not have either.

What the reader does not give (the work that a Kelvin loader adds):

- Colours. KiCad's library models carry one `COLOUR_RGB` per face through `STYLED_ITEM`s (143 of 143 sampled files; LQFP-100 has 1,535 `STYLED_ITEM`s). `truck-stepio` reads no colour: its source has no `colour`, `styled_item`, `mapped_item` or transformation of an assembly. A colour pass over the entities of `ruststep`'s parse (`STYLED_ITEM` to `ADVANCED_FACE` to `COLOUR_RGB`) is needed; `S3D_PLUGIN_OCC` reads them through `STEPCAFControl_Reader`.
- The mesh differs from OpenCASCADE's (`BRepMesh_IncrementalMesh` with KiCad's deflection), so a byte-equal VRML or STEP export is not possible from this reader; the viewer's picture and the exports that need only the shape are.
- Dependency weight: 135 packages in the scratch lock file, among them `nom` 3.2.1 and `quick-xml` 0.22.0, which Cargo warns "will be rejected by a future version of Rust".
- The measure is the shape of the geometry only; the exact edge and face geometry (NURBS, trimmed surfaces) is truck's own.

Conclusion: the pure-Rust reader is enough for the 3D viewer and for the model data of the exports, after a colour pass and a time limit. A binding to OpenCASCADE is not needed for these, and it stays an option for the byte-equal STEP export only. Next in this scope: the colour pass and the loader that gives `S3D::GetModel` a mesh per colour; then the viewer shows the library models.


Dependency added (orchestrator decision of 17:33, 2026-11-19): `truck-stepio = "=0.3.0"` and `truck-meshalgo = "=0.4.0"` are plain dependencies of `kelvin-engine`, no cargo feature. The lock file gains 58 packages (the other packages of the scratch lock already were in the workspace); no existing package changed its version. Cost in `C:/kelvin-build/target-views`, measured with `cargo build -j 4 -p truck-stepio -p truck-meshalgo` in each profile on a build directory without these crates:

| Profile | Added size on disk | Cold build time of the added crates |
| --- | --- | --- |
| debug | 139 MB (whole directory 3,293 to 3,432 MB) | 1 min 39 s |
| release | 181 MB (whole directory 3,432 to 3,613 MB) | 1 min 13 s |
| both | 320 MB | 2 min 52 s |

The limits were 1.5 GB and 6 min. Cargo warns that `nom` 3.2.1 and `quick-xml` 0.22.0 contain code that a future Rust version will reject; the warning is in the build output of both profiles.

## Parity rows

| File | Row | State |
| --- | --- | --- |
| 01-cli | `pcb export vrml` | in progress: board and VRML models done (slice 3); the STEP loader gives the exporter library models (slice 4, part 1); the VRML text of a STEP model is not comparable byte for byte (the tessellation differs from OpenCASCADE's) |
| 01-cli | `pcb export 3dpdf`, `brep`, `glb`, `ply`, `step`, `stl`, `stpz`, `u3d`, `xao` | open (slice 4) |
| 02-actions-pcb 169, 14-unassigned 181 | exportVRML | partial: the query `board.export_vrml` and the File > Export entry of the board view (snapshot `export-vrml`); open: the options form, STEP models |
| 02-actions-pcb 170, 14-unassigned 182 | exportIDF | partial: the query `board.export_idf` and the File > Export entry of the board view (snapshot `export-idf`); open: `.idf` models |
| 02-actions-pcb 171 | exportSTEP | open (slice 4) |
| 02-actions-pcb 173, 14-unassigned 184 | exportHyperlynx | done: the query `board.export_hyperlynx` and the File > Export entry of the board view (snapshot `export-hyperlynx`) |
| 02-actions-pcb 174, 14-unassigned 600 | collect3DModels | open: `EMBEDDED_FILES::AddFile` compresses with libzstd; a byte-equal board file needs the same compressor (a new dependency) |
| 08-formats 79, 14-unassigned 189 | IDF export | partial: `idf-check` 304 boards, 0 failed; open: `.idf` component models |
| 08-formats 80, 14-unassigned 190 | Hyperlynx export | done: `hyperlynx-check` 304 boards, 0 failed |
| 08-formats 81, 14-unassigned 191 | VRML export | partial: as the CLI row; gate numbers in slice 3 |
| 08-formats 83 | STEP and STEPZ export | open (slice 4) |
| 08-formats 84, 14-unassigned 627 | 3D mesh and CAD exports | open (slice 4) |
| 11-dialogs 25, 14-unassigned 186 | Export IDFv3 dialog | partial: the query takes every setting; open: the dialog (app) |
| 11-dialogs 27, 28 | Export 3D Model, 3D Export dialogs | open (slice 4) |
| 11-dialogs 29, 14-unassigned 187 | VRML Export Options dialog | open: the job takes every option; the dialog is the app's |
| 14-unassigned 619 to 626 | kicad-cli 3D exports | as the 01-cli rows |

## Remaining

- Slice 2, open: `.idf` component outlines in the IDF export. The reader exists since 3d-viewer slice 2, part 2 (`pcb/model3d/idf_outlines.rs`), with the fixture board `xtask/fixtures/render3d/idf`; the export still needs `IDF3_COMP_OUTLINE::writeData` and the PLACEMENT records; the Export IDFv3 dialog. The File > Export entries for HyperLynx and IDF run the queries with the first values of KiCad's dialogs and write next to the board (3d-viewer slice 2, 2026-11-19). A form for the settings needs a palette form that runs queries (lane shell).
- Slice 3, open: `collect3DModels` (libzstd); STEP substitution of a missing VRML file (slice 4).
- Slice 4: STEP, BREP, GLB, STL, PLY, XAO, U3D, STPZ exports.
