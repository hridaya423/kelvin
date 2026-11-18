# barcode stream

Branch `t3/implement-barcode-export`. Owns `crates/engine/src/zint/`, `crates/engine/src/pcb/barcode.rs` and `barcode_geom.rs`, the barcode arms in the painter and the statistics exporter, `xtask/src/barcode.rs`, this file.
Build: `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp CARGO_TARGET_DIR=C:/kelvin-build/target-barcode cargo build -p kelvin-engine -p xtask -j 4` (add `-p kelvin-render` for the painter).
Gate: `cargo xtask barcode-compare [name filter]` (boards, KiCad output, and per-case `port.txt` / `kicad.txt` under `D:/kelvin/oracle/barcode/cases/`).

## Status: slice 1 done (encoders and geometry)

Done:
- zint 2.15.0.9 port (`crates/engine/src/zint/`): Code 39, Code 128, Data Matrix, QR, Micro QR.
- `PCB_BARCODE` port: stored fields, parser, formatter (`barcode.rs`), geometry (`barcode_geom.rs`).
- Port of `test_barcode_load_save.cpp` (7 tests) and 5 oracle vectors in `crates/engine/tests/barcode_load_save.rs`, data in `crates/engine/tests/data/barcode/`.
- Painter arm and statistics arm are written and compile. Their gates are not yet run (see "Remaining").

Gate `barcode-compare` (generated matrix: 5 kinds, every ECC, 20 strings, knockout, text, plus back-layer, rotated and copper variants; oracle = `kicad-cli pcb export gerbers`, exact in nm):
| Kind | Equal | Of which empty (KiCad rejects the text) | Different | Upgrade changed | kicad-cli failed |
| --- | --- | --- | --- | --- | --- |
| code128 | 83 | 6 | 0 | 0 | 0 |
| code39 | 83 | 14 | 0 | 0 | 0 |
| datamatrix | 77 | 3 | 0 | 0 | 0 |
| microqr | 243 | 54 | 0 | 0 | 0 |
| qr | 299 | 18 | 0 | 0 | 0 |

Total: 785 cases, 0 different, 0 harness failures, measured on the merged head. Plot function: `Barcode::plot_polygons`.

`cargo test -p kelvin-engine -p xtask -j 4` on the merged head (after `git merge dev-next`): engine unit 720 passed, `barcode_load_save` 12 passed, font tests 21 passed, xtask 2 passed, 0 failed.

## Remaining

- `cargo xtask pcb-scene-compare api_kitchen_sink` and `issue24525` (F.Cu, F.SilkS, Edge.Cuts): not run. Needs the release `pcb_snap` example.
- `cargo xtask fab-export-compare` statistics for `api_kitchen_sink`: not run.
- `cargo xtask pcb-roundtrip`: not run since the merge.
- `cargo test -p kelvin-render`: not run.
- Painter output has no visual check yet.

## Findings for other streams

- The accessors in `properties/acc_pcb.rs` write fields directly. They skip `KeepSquare`, the Margin >= 1 mm clamp, the H to Q change on a kind change and the `Rotate` semantics. `properties::incomplete()` lists no barcode entry.
- KiCad's `Fracture()` in `BRDITEMS_PLOTTER::PlotShape` runs again on the barcode polygon. A plotter must fracture `plot_polygons` output a second time to match the Gerber start vertices.

## What the zint port contains

Only the code that `PCB_BARCODE::ComputeBarcode` reaches. KiCad sets `UNICODE_MODE`, `show_hrt = 0`, scale 1, `output_options` 0, `option_1` (QR and Micro QR only: L=1, M=2, Q=3, H=4), and `eci = 26` for QR and Data Matrix with non-ASCII text.

| File | Source |
| --- | --- |
| `zint/mod.rs` | `library.c` (`ZBarcode_Encode`, `ZBarcode_Buffer_Vector` for one segment; error ids 217, 218, 245, 777, 778) |
| `zint/code.rs` | `code.c` (Code 39) |
| `zint/code128.rs` | `code128.c` (min-cost code set selection) |
| `zint/dmatrix.rs`, `dmatrix_tables.rs` | `dmatrix.c`, `dmatrix.h` |
| `zint/qr.rs`, `qr_tables.rs` | `qr.c`, `qr.h` (QR and Micro QR) |
| `zint/reedsol.rs` | `reedsol.c` |
| `zint/common.rs`, `eci.rs`, `utf8_table.rs`, `sjis_tables.rs`, `bar_tables.rs` | `common.c`, `eci.c`, `sjis.h`, `code128.h`, `code.h` |
| `zint/vector.rs` | `vector.c` (rectangles, `vector_reduce_rectangles`, `vector_scale`) |

Omitted, because `ComputeBarcode` cannot reach them: Structured Append, GS1, Code 128 escape sequences, user mask and version options, rMQR, UPNQR, Data Matrix `FAST_MODE` and `dm_isoenc`, Kanji and Big5 and GB tables beyond Shift JIS, hexagons (Maxicode), quiet zones and whitespace, text and add-ons, dotty mode.
The Rust tables are generated mechanically from the named C headers by a one-off script that is not in the repository. Each table file names its source on its first line.

## Decisions

- `Barcode` keeps only the stored fields. The geometry (`m_poly`, `m_symbolPoly`, `m_textPoly`, `m_bbox`) is a pure function of those fields: `Barcode::assemble( board, footprint )` returns it. `Move`, `Rotate`, `Flip` change fields; KiCad changes the cached polygons in place, with the same result for integer moves.
- `parse_barcode` normalises `size` as `SetRect` does: width and height become `2 * ( value / 2 )` (an odd value loses 1 nm) with a minimum of 10000 nm. KiCad does this in the last `AssembleBarcode` call of the parser, so a re-save writes the even value.
- The text member `m_text` is a default `PCB_TEXT` with the barcode text size and the barcode position. `SetTextSize` sets the thickness to `max( 1, round( size / 8 ) )`, which equals the effective pen width that a thickness of 0 gives. The struct therefore stores no thickness.
- `PCB_BARCODE::SetOrientation`, `SetBarcodeWidth` (with `KeepSquare`) and the other setters of the property table live in `crates/engine/src/properties/`, which this stream does not edit. The property accessors write fields directly, so `Width` and `Height` do not copy to the other axis for QR, Micro QR, and Data Matrix. That belongs to the properties stream.
- Mirror: `PCB_BARCODE` has no `Mirror` override; `BOARD_ITEM` has none for this type in `pcb_barcode.h`. `Flip` is ported.
- `CacheTriangulation` is not ported: no output of the barcode reads it.

## Connection points

- Plot polygons (`BRDITEMS_PLOTTER::PlotBarCode`): `Barcode::plot_polygons( board, footprint ) -> ShapePolySet`. The plotter draws them as a filled polygon of width 0 on `barcode.layer`. The board-plot stream calls it; the stream did not edit `crates/engine/src/pcb/plot/`.
- Statistics: `board_statistics_report.rs` adds a `Drawing::Barcode` arm in the copper area collection (`TransformShapeToPolySet` of every child on F.Cu or B.Cu).
- Painter: `PCB_PAINTER::draw( const PCB_BARCODE* )` in `crates/render/src/pcb/paint/barcode.rs`.

## Output lane, step 0 (2026-11-18)

The lane `output` merged this branch (`8b99d5f`). The last commit was the WIP of the stop of 2026-11-17. It held:

- `core/pcb_barcode.rs`: the commands `board.add_barcode` (`DRAWING_TOOL::DrawBarcode` with the dialog's OK) and
  `board.edit_barcode` (`DIALOG_BARCODE_PROPERTIES::TransferDataFromWindow`), with three tests in
  `core/pcb_barcode_tests.rs`. Checked against `drawing_tool.cpp`: the new barcode takes the active layer, the cursor
  position and `bds.GetTextSize( layer ).y`; the rest are the `PCB_BARCODE` constructor defaults (40 mm, QR code, level L).
  Kept.
- `Barcode::normalize_size` (the size rule of `SetRect`, moved out of the parser so the dialog uses it too). Kept.
- `GetBoundingBox` and `HitTest` of a barcode in `pcb/item_bbox.rs` and `pcb/item_hit.rs`, the barcode snap anchors in
  `core/pcb_snap.rs` (centre and the corners of the symbol box), and the descriptions of `board.select_box` and
  `board.snap` without "barcodes" in their untested lists. Kept.
- `core/args.rs`: `Args::opt_number`. Kept.
- `xtask/src/pcb_edit.rs`: the reason line of `pcbnew.InteractiveDrawing.barcode` is gone, because the action is ported.
  Kept.
- A rename of `simplified_text_shape` to `text_inside_poly_set`. Dropped: `dev-next` named it `simplified_text_shape`.

Fixed after the merge: the test `box_selection_hits_a_barcode_by_its_symbol` opened a board with an empty text, which
`item.add` refuses. The test helper `pcb_tests::board` now skips the add for an empty text. The three barcode command
tests pass on the lane base.

The barcode bounding box now also feeds `BOARD::ComputeBoundingBox` and `FOOTPRINT::GetBoundingBox`
(`pcb/footprint_bbox.rs`): board-plot had `todo!` there, so `api_kitchen_sink` no longer panics in the board plot.

## Output lane, round 1 (2026-11-18)

Gates on the build of `d78c1418`:

- `fab-export-compare stats`: 91 equal, 0 different on 42 boards; `api_kitchen_sink` is equal (its QR barcode now counts
  in the copper area). Log `D:/kelvin/fab-export/compare-o2-stats.log`.
- `pcb-roundtrip`, whole corpus (`D:/kelvin/barcode/roundtrip-o8.txt`): identical 601 (4 of them up to the heap-address
  order), identical to the `kicad-cli` re-save only 47, rejected by both 3, different 1, error 0. The one difference is
  a vertex of jetson's Lato render cache (font-hinting). Before (pcb-io-2 baseline): identical 597, different 5.
- The board plot draws barcodes through `PlotBarCode` (`plot/brditems_shapes.rs`, from `Barcode::plot_polygons`), and
  ODB++ through `PCB_BARCODE::TransformShapeToPolygon`; `api_kitchen_sink` is equal in both gates.
