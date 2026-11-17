# barcode stream

Branch `t3/implement-barcode-export`. Owns `crates/engine/src/zint/`, `crates/engine/src/pcb/barcode.rs` and `barcode_geom.rs`, the barcode arms in the painter and the statistics exporter, `xtask/src/barcode.rs`, this file.
Build: `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp CARGO_TARGET_DIR=D:/kelvin/target-barcode cargo build -p kelvin-engine -p xtask -j 4` (add `-p kelvin-render` for the painter).
Gate: `cargo xtask barcode-compare [name filter]` (boards, KiCad output, and per-case `port.txt` / `kicad.txt` under `D:/kelvin/oracle/barcode/cases/`).

## Status: in progress

- zint 2.15.0.9 port: written, compiles. Verified only through `barcode-compare` (see numbers).
- `PCB_BARCODE` geometry (`barcode_geom.rs`): written, compiles.
- Painter arm, statistics arm, plot function, `test_barcode_load_save.cpp` port: see "Remaining".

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
