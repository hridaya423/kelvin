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

## Remaining

(filled in when the gate has run)

## Gate numbers

(filled in when the gate has run)
