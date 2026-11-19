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

- Merge of `dev` at `e4b25c9` (DRC engine), resolved to one net-class type. `LegacySettings` (`pcb/legacy_settings.rs`) is the type the DRC engine reads. It holds the class values and the `add_net` names, and `LegacySettings::via_drill(net_name, micro)` holds the net-class lookup of `PCB_VIA::GetDrillValue` (the net's class, then the `Default` class or the setup values, then KiCad's built-in drill). `NetClassDrills` and `ClassDrills` are gone. `Via::drill_value(legacy, net_name)` is the one function; `drill_value_or_default` is gone. Callers: the writer (`Out::legacy`), `Via::effective_shape` and the DRC hole shape (both take the board), the statistics report, D-356, GenCAD, and the drill writer. The DRC provider's `via_drill_value` reads the effective net class of the expression board (which `NetSettings` builds from `LegacySettings`) and stays as it is.

- Merge of `dev-next` (`1a354fc`, with properties-2 and the orchestrator's `Cx.legacy` fix): the tree equals `dev-next`. The stock-library run moved to chunks of about 800 files that survive a restart (`xtask pcb-roundtrip` takes a comma-separated list of filters).

## Decisions

- Items that KiCad orders with `BOARD_ITEM::ptr_cmp` end in a pointer compare when type, layer set and uuid are equal. This happens for footprints with equal uuids (KiCad 5 files hold `(tstamp 3)` for all of them) and for tracks, vias and zones that have no uuid (KiCad gives each a random one on load). KiCad's order then follows heap addresses or random numbers. The gate reports a file as identical when both texts hold the same top-level items and only footprints, zones, tracks and vias stand in another order (`POINTER-ORDER` lines in the output, counted in "identical").
- Item 8 (the teardrop zones of `teardrop_spike`, `complex_hierarchy`, `issue25580`): two teardrop zones have no uuid. KiCad gives each a random uuid on load and `ptr_cmp` orders by it. The port does the same (`Kiid::random`), so the order and the `(priority …)` that goes with each zone change from run to run. This is KiCad's behaviour, confirmed in `BOARD_ITEM::ptr_cmp` and the zone sort. The gate mask above covers it.

## Remaining, with reasons

- Item 6, render caches of outline fonts (5 files differ, see below). They need FreeType hinting, which the stream does not add. In all five files KiCad's regenerated cache has another number of vertices than the cache stored in the source (`(xy` entries in the whole file, KiCad's re-save against the port's output): `jetson-agx-thor-baseboard` 578,890 against 578,636, `RoyalBlue54L-Feather` 90,761 against 91,431, `tinytapeout-demo` 108,155 against 108,389, `issue14549` 12,776 against 11,485, `issue22475` 153,288 against 153,430. A cache is one polygon per glyph contour with 1 nm digits. The font engine differs from hinted FreeType by 5 to 20 µm (`docs/progress/font.md`), so no cache can be byte-equal. The regeneration path (`EDA_TEXT::GetRenderCache` and `CALLBACK_GAL::DrawGlyphs`) is not ported either. A per-file residual of the engine itself was not measured: it needs that path first.
- Item 3, `FootprintSave` of a back-side footprint (`FootprintSaveError::BackSide`), and the orientation reset of a footprint with zones, points, dimensions, targets, images, tables or barcodes (`FootprintSaveError::Item`: "zones", "points", "dimensions", "targets", "reference images", "tables", "barcodes"). These errors stay: they are blocked by pcb-edit (`t3/pcb-edit-commands`, which ports `Rotate`, `Flip` and `Mirror` of every board item). `dev` has `pcb/footprint_flip.rs` for the flip of fields, pads, shapes and texts, but it takes a board and leaves out the zones, and nothing was ported a second time here. Lane `board`, 2026-11-18: pcb-edit is merged now, and `core/pcb_transform.rs` has `FOOTPRINT::SetOrientation` (`set_footprint_orientation`) and `FOOTPRINT::Flip` (`flip_footprint`) for every child kind, zones, points and drawings included. `Footprint::for_library` keeps its own partial reset in `pcb/`, which cannot import `core/`, and no code calls it yet. The fix is one copy of these transforms where both layers reach it; that move edits board engine types, so it waits for the `cleanup` scope.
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

Merged with `dev-next` (head `68ce39c`, same tree as `dev-next` `1a354fc`), release build in `C:/kelvin-build/target-pcb-io-2`:
- `cargo test -j 4 -p kelvin-engine -p kelvin-cli -p xtask`: all pass (720 engine tests, 0 failed), on the head before the final merge; the final merge took `dev-next`'s version of the six files that both sides had fixed.
- `pcb-roundtrip`, whole corpus plus fixture: identical 597 (4 of them up to the heap-address order), re-save only 47, rejected by both 3, different 5 (the same render-cache files), error 0.
- `drc-compare`, run in chunks of path filters: equal 301 (`demos/` 19, `qa/data/pcbnew/` 242, `cli` 3, `eeschema` 34, `libraries` 1, `fuzz` 2), different 0, no oracle 6, errors 0. Hazard: `drc-compare` writes its report to `$TMP/drc-compare/report.json`, and streams that run it at the same time with the same `TMP` overwrite each other's report. A first chunk run of `qa/data/pcbnew/` showed 5 different boards and 13 errors for that reason (empty or foreign reports, "Failed to fetch schematic netlist"). The rerun with a private `TMP` (`D:/kelvin/tmp/pcb-io-2-drc`) had none. A single whole-run process also wedged once (one thread waiting, no CPU) while three streams ran it.

Earlier head, merged with `dev` (`e4b25c9`):
- `cargo test -j 4 -p kelvin-engine -p kelvin-cli -p xtask`: all pass (718 engine tests, 14 + 1 + 1 cli, 12 + 6 + 3 + 2 xtask, 0 failed).
- `pcb-roundtrip`, whole corpus plus the fixture (`gate-all-merged.txt`): identical 597 (3 of them up to the heap-address order), re-save only 47, rejected by both 3, different 5, error 0. The 5 differences are the same five render-cache files.
- `drc-compare` (`drc-compare2.txt`): equal 301, different 0, no oracle 6, errors 0. `dev` had 300 equal and 1 load error. The extra equal board is `qa/data/cli/artwork_generation_regressions/ZoneFill-4.0.7.kicad_pcb`, which loads now. One earlier full run showed `demos/interf_u` with an extra `isolated_copper` marker on a zone without a net (zone order from random uuids); three single runs and the next full run were equal. An earlier full run also stopped on an empty engine report from one board in `qa/` after `issue24192`, and the gate now names such a board as an error instead of panicking. The rerun had no such error, and I did not find that board.
