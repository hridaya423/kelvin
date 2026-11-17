# Stream pcb-io-2

Branch: `t3/pcb-io-2-implementation`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-pcb-io-2`. Oracle dir: `KELVIN_ORACLE=D:/kelvin/oracle/pcb-io-2`. Gate output goes to `D:/kelvin/pcb-io-2/`.

Gate command: `cargo run -q -j 4 -p xtask -- pcb-roundtrip [path-filter]` (the `cargo xtask` alias does not take `-j` after the subcommand). The gate also runs the fixtures in `xtask/fixtures/pcb/`.

## Done

- `dev` merged (engine-core, connectivity, sch-connectivity, router placers).
- Item 7, arc overflow (`b796b51`): KiCad subtracts `VECTOR2I` values in `int` before the conversion to `double`, so the subtraction wraps. `calc_arc_angles`, the segment centre and `set_arc_geometry` wrap in the same way. Test: `pcb::shape::tests::near_zero_arc_of_reverse_via_does_not_overflow` (a debug build, `reverse_via.kicad_pcb`).
- Item 1, KiCad 5 dimension format (`dimension.rs`): `width`, `feature1`, `feature2`, `crossbar` (`update_height`), `arrow1a` to `arrow2b`, and the units. KiCad's `SetText` clears the render cache, which calls `Update()` on a dimension. So `FetchUnitsFromString` sees the updated text ("0.0000 in" at that point, with the default units), and a KiCad 5 dimension always ends in inches without automatic units. The port does the same (`dim.update()` before the fetch). While the style is not known, the text position mode is manual and the text is not kept aligned.
- Item 1, the file that holds the format (`qa/data/cli/artwork_generation_regressions/ZoneFill-4.0.7.kicad_pcb`) needed four more changes:
  - A stroked zone fill of KiCad 5 is converted with `InflateWithLinkedHoles` (`zone.rs`, on `geom::shape_poly_set`).
  - A footprint `path` is a KIID path: each step is read as a KIID (`/3EBF7D04` becomes `/00000000-0000-0000-0000-00003ebf7d04`).
  - A via without a drill takes the drill of its net class. A board of KiCad 5 or older holds the net classes (`Board::net_classes`, `NetClassDrills`); the `.kicad_pro` is still not read.
  - The gate masks the order of items that KiCad orders by heap address (see Decisions).
- Item 4, `EDA_SHAPE::rotate` of a rectangle with a radius above 0: `ROUNDRECT::TransformToPolygon` from `geom::roundrect` (`pcb/roundrect.rs`, `rounded_rect_to_polygon`). `EdaShape::rotate` takes `max_error`.
- Item 2, `fp_text_box` and `table` in footprints (`textbox.rs`, `table.rs`, `footprint.rs`): `PCB_TEXTBOX::Rotate` and `Move` after the content, with the polygon-to-rectangle conversion at a cardinal text angle. The gate fixture `xtask/fixtures/pcb/footprint_text_box.kicad_pcb` has four text boxes and one table at several footprint angles.
- Item 3, `FootprintSave` (`footprint_save.rs`): `Footprint::for_library` resets the orientation of a footprint with fields, pads, shapes, texts and text boxes. It returns a typed error for a back-side footprint (needs `FOOTPRINT::Flip`) and for zones, points, dimensions, targets, images, tables and barcodes when the orientation is not 0 (need their `Rotate`). Not ported, with the reason: no oracle in `kicad-cli`, and `Flip` of every item kind is a port of its own.

## Decisions

- Items that KiCad orders with `BOARD_ITEM::ptr_cmp` end in a pointer compare when type, layer set and uuid are equal. This happens for footprints with equal uuids (KiCad 5 files hold `(tstamp 3)` for all of them) and for tracks, vias and zones that have no uuid (KiCad gives each a random one on load). KiCad's order then follows heap addresses or random numbers. The gate reports a file as identical when both texts hold the same top-level items and only footprints, zones, tracks and vias stand in another order (`POINTER-ORDER` lines in the output, counted in "identical").
- Item 8 (the teardrop zones of `teardrop_spike`, `complex_hierarchy`, `issue25580`): two teardrop zones have no uuid. KiCad gives each a random uuid on load and `ptr_cmp` orders by it. The port does the same (`Kiid::random`), so the order and the `(priority …)` that goes with each zone change from run to run. This is KiCad's behaviour, confirmed in `BOARD_ITEM::ptr_cmp` and the zone sort. The gate mask above covers it.

## Remaining, with reasons

- Item 6, render caches of outline fonts (5 files differ, see below). They need FreeType hinting, which the stream does not add. In all five files KiCad's regenerated cache has another number of vertices than the cache stored in the source (`(xy` entries in the whole file, KiCad's re-save against the port's output): `jetson-agx-thor-baseboard` 578,890 against 578,636, `RoyalBlue54L-Feather` 90,761 against 91,431, `tinytapeout-demo` 108,155 against 108,389, `issue14549` 12,776 against 11,485, `issue22475` 153,288 against 153,430. A cache is one polygon per glyph contour with 1 nm digits. The font engine differs from hinted FreeType by 5 to 20 µm (`docs/progress/font.md`), so no cache can be byte-equal. The regeneration path (`EDA_TEXT::GetRenderCache` and `CALLBACK_GAL::DrawGlyphs`) is not ported either. A per-file residual of the engine itself was not measured: it needs that path first.
- Item 3, `FootprintSave` of a back-side footprint, and the orientation reset of a footprint with zones, points, dimensions, targets, images, tables or barcodes. They need `FOOTPRINT::Flip` and `Rotate` of those items. `Footprint::for_library` returns a typed error for them.
- `Dimension::update` still skips the arrow and crossbar shapes (nothing writes them).
- The stock-library gate compares each file with its own source (the libraries are at version 20260206 with generator 10.0, so KiCad's re-save equals the source). It does not run `kicad-cli fp upgrade` over the libraries: a run of the first 85 libraries took more than 30 minutes, with one library (`Connector_JST`, 155 files) over 10 minutes.

## Gate numbers

All runs use the release build of `xtask`. Output files are in `D:/kelvin/pcb-io-2/`.

Whole corpus (`gate-all.txt`, at `1c70a3f` plus the fixes that followed; 651 files: 307 boards and 344 footprints):

| | boards | footprints | total |
| --- | --- | --- | --- |
| identical | 252 (3 of them up to the heap-address order) | 344 | 596 |
| identical to the kicad-cli re-save only | 47 | 0 | 47 |
| rejected by both | 3 | 0 | 3 |
| different | 5 | 0 | 5 |
| error | 0 | 0 | 0 |

- Baseline before this stream: 591 / 46 / 3 / 10 / 1.
- The 3 rejected: `fakeboard` (kicad-cli crashes, the port says "Expecting '('"), and `qa/data/eeschema/issue24201/issue24201.kicad_pcb` and `issue24201_label/issue24201.kicad_pcb` (format 20260410, newer than KiCad 10.0.8; kicad-cli crashes with 0xc0000005, the port says "written by a newer KiCad").
- The 5 different files, all inside outline-font render caches (item 6): `jetson-agx-thor-baseboard`, `RoyalBlue54L-Feather`, `tinytapeout-demo`, `issue14549`, `issue22475`. For `issue14549`, the first difference is the angle of a cache of a text that has a text variable (`270`, KiCad's regenerated cache, against `-90`, the stored one).
- The 3 pointer-order files: `complex_hierarchy`, `issue25580`, `ZoneFill-4.0.7` (and `teardrop_spike` when its zones land in the other order).
- The 10 differences of the baseline: `teardrop_spike`, `complex_hierarchy`, `issue25580` are now masked; `VCU118` and `issue25670` were fixed on `dev` by the connectivity stream; the 5 render caches remain.
- `ZoneFill-4.0.7` (the former error) is identical up to the heap-address order of its footprints and tracks.

Fixture (`gate-fixture.txt`): `xtask/fixtures/pcb/footprint_text_box.kicad_pcb`, 1 file, identical to `kicad-cli pcb upgrade` (text boxes at 0, 90 and 45 degrees, a polygon text box that becomes a rectangle, a table in a rotated footprint).

Stock footprint libraries (`D:/KiCad/share/kicad/footprints`, 155 libraries, 15,468 files), partial: the run reached 3,500 files in library order (up to `Connector_Molex.pretty`) with 0 differences and 0 errors, then a Windows restart at 16:27 on 2026-11-17 killed it. The gate ran at about 50 files per minute (the machine was short of memory and the walk of the library tree is slow), so a full run needs about 4 hours. The remaining 12,000 files are not checked. Rerun with `KELVIN_PCB_LIBRARIES=D:/KiCad/share/kicad/footprints KELVIN_PCB_NO_ORACLE=1 cargo run -q --release -j 4 -p xtask -- pcb-roundtrip stock/`.

Tests: `cargo test -p kelvin-engine -p xtask -j 4`: 570 + 12 + 6 + 3 + 2 tests pass (debug build).
