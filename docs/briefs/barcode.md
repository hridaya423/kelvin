# Brief: barcode

Stream name: `barcode`. Build directory: `D:/kelvin/target-barcode`. Needs `pcb-scene` and `fab-export` on `dev` (both merged 2026-11-17).

## Goal

A barcode on a board (KiCad 10's `PCB_BARCODE`: Code 39, Code 128, Data Matrix, QR code, Micro QR code) has in Kelvin the same geometry as in KiCad: the same modules, the same polygons, the same bounding box, the same knockout. Three merged streams left a hole here: the board scene does not draw a barcode, the statistics exporter does not count its copper, and the Gerber plot will not plot it. An agent that places a QR code with a serial number on silkscreen must get the pattern that KiCad would write to the fab file.

## What exists on your branch

- `crates/engine/src/pcb/barcode.rs` (`docs/progress/pcb-io.md`): the stored fields of a barcode, read and written.
- `crates/render/src/pcb/paint/` (`docs/progress/pcb-scene.md`): the board painter; 3 gate layers fail because barcodes are not drawn (`api_kitchen_sink` F.Cu and F.SilkS, `issue24525` Edge.Cuts).
- `crates/engine/src/pcb/export/` (`docs/progress/fab-export.md`): the statistics exporter; `api_kitchen_sink` differs by a QR barcode.
- `crates/engine/src/pcb/connectivity/` item geometry (`shape_geom.rs`, `pad_geom.rs`): effective shapes and `TransformShapeToPolygon` of the other item classes. `crates/engine/src/geom/`: `ShapePolySet`, Clipper2.
- `crates/engine/src/font/`: text to polygons for the text under a barcode and for knockout.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/engine/src/zint/` (new module): the encoders
- `crates/engine/src/pcb/barcode.rs` and new files beside it for the geometry
- the barcode arm of the painter in `crates/render/src/pcb/paint/` (smallest edit) and of the statistics exporter in `crates/engine/src/pcb/export/` (smallest edit; the fab-export stream works there now)
- `xtask/src/barcode.rs` (plus the smallest edit in `xtask/src/main.rs`)
- `docs/progress/barcode.md`

## Work

KiCad source is in `D:/kelvin/ref/kicad`.

1. `thirdparty/zint/backend/`: port exactly the code that `PCB_BARCODE::ComputeBarcode` reaches for its five kinds with the options it sets (read `pcbnew/pcb_barcode.cpp` from line 400 first: the symbology constants, `option_1`, the error-correction mapping, the input mode, what it reads back from `zint_symbol`: `encoded_data`, `rows`, `width`, the row heights). That is: `library.c` (the parts of `ZBarcode_Encode` on that path, the input checks, ECI and encoding handling as far as KiCad's input mode reaches), `code.c` (Code 39), `code128.c`, `dmatrix.c` with `reedsol.c`, `qr.c` (QR and Micro QR, with the Kanji and `sjis`/`gb` tables only if the path reaches them for the input mode KiCad sets; if a table is only reached for input that the mode excludes, leave it and say so). The first line of each file names its zint source and version (`thirdparty/zint` has the version). zint is BSD-3-Clause; keep its licence text in the module.
2. `pcbnew/pcb_barcode.cpp`, complete: `ComputeBarcode`, the symbol polygon from the module matrix (merge order of the rectangles matters for vertex order), the text under the barcode, margins, `AssembleBarcode` with knockout, `GetBoundingBox`, `GetEffectiveShape`, `TransformShapeToPolygon`, `HitTest`, `Move`, `Rotate`, `Flip`, `Mirror`, `SetLayer`, and the property side that `properties` registers (if a getter is listed in `properties::incomplete()`, tell it in your progress file; do not edit `crates/engine/src/properties/`).
3. Connect: the painter draws the barcode polygons (`PCB_PAINTER::draw( const PCB_BARCODE* )`); the statistics exporter counts them; give the board-plot stream one function that returns the polygons to plot (`BRDITEMS_PLOTTER::PlotBarCode`), and write its name in the progress file. Do not edit `crates/engine/src/pcb/plot/`.
4. `qa/tests/pcbnew/test_barcode_load_save.cpp` and any zint test vectors in `thirdparty/zint` that cover the five kinds: port them.

## Gate

- The oracle: `kicad-cli pcb export svg` (and `gerber`) of a board with barcodes, on private copies under `D:/kelvin/oracle/barcode/`. Build test boards by text: take `qa/data/pcbnew/issue24525/issue24525.kicad_pcb` as the template and write boards with one barcode each, over a matrix of kind (5), error correction (4, where the kind has it), and text (20 strings: digits, upper case, lower case, mixed, punctuation, UTF-8 with accents, an empty string, a 1-character string, the longest string each kind accepts at its smallest and largest size, a string that is too long), with and without knockout and with and without the text line. `kicad-cli pcb upgrade` of each board must keep it unchanged (that proves the file is valid KiCad).
- `cargo xtask barcode-compare`: for each test board, the port's barcode polygons equal the polygons in KiCad's SVG (parse the path data; compare vertex for vertex after the coordinate transform; if KiCad's SVG rounds, compare at its precision and say so). Report boards equal and different per kind. Target: 0 different. A string that KiCad rejects must give the same empty or error result in the port.
- `cargo xtask pcb-scene-compare api_kitchen_sink` and `issue24525`: the 3 barcode layers pass. `cargo xtask fab-export-compare` statistics: `api_kitchen_sink` equal.
- `cargo xtask pcb-roundtrip` keeps its numbers. `cargo test -p kelvin-engine -p kelvin-render -p xtask -j 4` passes.
