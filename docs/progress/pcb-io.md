# Stream pcb-io

Branch: `t3/pcb-io-board-roundtrip`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-pcb-io`. Add `-j 4` to every cargo command. Run one cargo or kicad-cli process at a time.

Goal: typed board model plus a faithful reader and writer for `.kicad_pcb` and `.kicad_mod`, in `crates/engine/src/pcb/`. Gate: `cargo xtask pcb-roundtrip [path-filter]` (`xtask/src/pcb.rs`). Gate output goes to `D:/kelvin/pcb-io/gate-*.txt`.

## Decisions

- The reader is a port of KiCad's token-stream parser (`PCB_IO_KICAD_SEXPR_PARSER`) on a port of `DSNLEXER`, not a walk over `sexpr::parse`. Reason: KiCad's lexer is line-based and byte-based (escapes, comment lines, `|` bars in embedded files), and the parser's behaviour depends on token kinds. A token stream also keeps the 84 MB board fast.
- Footprint children hold absolute board coordinates, as in KiCad. The writer converts back with a port of `RotatePoint` (`out::fp_xy`). This matches KiCad's load-and-save rounding. Points are the exception: KiCad parses them with no parent, so their position is kept as written.
- Each item family is one file that holds its model, its parser (`impl Parser`) and its writer (`impl Out`): `shape.rs`, `text.rs`, `textbox.rs`, `table.rs`, `dimension.rs`, `target.rs`, `image.rs`, `barcode.rs`, `pad.rs`, `padstack.rs`, `track.rs`, `zone.rs`, `group.rs`, `generator.rs`, `point.rs`, `embedded.rs`, `footprint.rs`, `footprint_variant.rs`, `board.rs`, `setup.rs`, `page.rs`, `plot.rs`.
- The writer sorts items with ports of KiCad's comparators. The model keeps file order.
  - A comparator that ends in a pointer compare (`BOARD_ITEM::ptr_cmp`, `cmp_tracks`, `cmp_points`, `FOOTPRINT::cmp_drawings`) never finds two items equal, so it becomes `sort::stable_sort_by_less`; file order stands in for pointer order.
  - `BOARD::cmp_drawings` can return equal for two identical shapes, and the `std::set` then drops one. It becomes `sort::ordered_set_by_less`.
- Net lookup by name is a `HashMap` in the parser (`Parser::find_or_add_net`), so a board with many nets stays linear.
- Net codes follow the order of first appearance, as `NETINFO_LIST` appends them. KiCad 10 writes nets by name.
- A via with drill -1 (`UNDEFINED_DRILL_DIAMETER`) is written with `GetDrillValue`. That reads the via's net class from the project. The port uses KiCad's default net class drill (0.3 mm, micro via 0.1 mm), because the `.kicad_pro` is not read.
- Embedded files keep the compressed, base64 data and the checksum as read. KiCad decompresses each file and re-hashes it with MurmurHash3; for a file whose 32-character checksum matches, the hash does not change. Every checksum in the corpus has 32 characters. A 64-character SHA-256 checksum would be replaced by KiCad and is kept by the port. Zstd and MurmurHash3 are not ported.
- `EmbedFonts` (fonts embedded = yes) needs font files and is not ported. With fonts not embedded, the library writer and the board writer drop `font` files as `ClearEmbeddedFonts` does.
- Component classes of a library footprint are dropped on save, as KiCad does: only a board resolves them.
- `zone_defaults` in the setup is read and dropped, as KiCad's writer drops it.
- The render cache of outline-font text is written as it was read. Regenerating it needs a font engine.
- Zones: a stroked legacy fill (before 20250210 with no `(filled_areas_thickness no)`) and a legacy segment fill are errors, because they need `InflateWithLinkedHoles` and polygon booleans, which are not ported. A zone with 0 vertices is dropped, as KiCad drops it.
- Groups: `resolve_groups` runs per owner (board, or each footprint) with the owner's item uuids as scope. KiCad looks members up in one board-wide uuid cache and then checks that the member and the group have the same parent footprint; the two agree unless two items share a uuid. The writer sorts groups with `BOARD_ITEM::ptr_cmp` on the union of the members' layer sets.
- A layer with no user name falls back to `LayerName` ("F.Adhesive", "User.Drawings"), as `BOARD::GetLayerName` does, so the writer prints that as the user name.
- Known KiCad nondeterminism: a teardrop zone has no uuid, so KiCad gives it a random one on load and `ptr_cmp` then orders teardrop zones at random. Two kicad-cli saves of `complex_hierarchy.kicad_pcb` differ from each other (private copies in `D:/kelvin/oracle/upgrade/pcb-io/probe/teardrop/{a,b}`).
- A board that embeds an outline font: KiCad resolves the font after load and regenerates the render cache of every text that uses it. The port keeps the cache as read (`RoyalBlue54L-Feather.kicad_pcb` differs for this reason).
- The expected output for a file: the file itself when it is at version 20260206 with generator version 10.0; otherwise what `kicad-cli pcb upgrade --force` or `kicad-cli fp upgrade --force` writes. kicad-cli on Windows writes CRLF; the gate converts it to LF.
  - Every kicad-cli run works on a private copy under `D:/kelvin/oracle/upgrade/pcb-io/`, never on `D:/kelvin/ref` and never in another stream's tree.
  - Boards: the board plus its `.kicad_pro`, `.kicad_prl` and `.kicad_dru` are copied, then `pcb upgrade --force` saves the copy in place.
  - Footprints: `fp upgrade` takes a library directory, not a file, and refuses an output directory that exists. The gate copies the library's `.kicad_mod` files to `<lib>` and upgrades into `<lib>.out`. One unreadable file fails the whole library load, so then each file is upgraded alone under `<lib>.one/<stem>`.
  - A `.done` marker caches each run. It holds KiCad's failure text, or nothing on success. Each run has a 600 s timeout.
  - A file that both KiCad and the port reject counts as "rejected by both".

## Done

- Lexer, units, layers, angles, polyline and arc, overbar notation, `Kiid` ports.
- Footprint reader and writer: shapes, text and fields, pads and padstacks, 3D models, attributes, net ties, jumper groups, units, private layers, stackup mode, embedded files, points, component classes.
- Board reader and writer: header, general, page, title block, layers (with v3 names), setup with stackup and plot params, properties, variants, legacy nets and net classes, footprints, drawings (shapes, text), points, segments, arcs, vias (padstack modes, backdrills, post machining, tenting, covering, plugging, filling, capping, zone layer connections, teardrops), embedded files and fonts flag, undefined-layer error.
- Zones for boards and footprints (4c28969), with the layer-set cleanup after load.
- Groups for boards and footprints (27e38f8).
- Dimensions: aligned, orthogonal, leader, center, radial, on boards and in footprints (`dimension.rs`). `Dimension::update` ports the parts of `updateGeometry` and `updateText` that decide the written text: value, units, prefix and suffix, position, angle. The arrow and crossbar shapes are not ported (nothing writes them). The KiCad 5 dimension format (`(dimension <value> (width ...)`) is an error: no corpus file has it.
- Generators: the tuning pattern (`generator.rs`), with `SetProperties` and `GetProperties` ported for every key. KiCad reuses one uninitialised variable for the target length and delay reads, so a missing `target_delay` takes the last length value read; the port keeps that order (the corpus shows it). The variable starts at 0 in the port, where KiCad has an undefined value. Generators share membership with groups in `resolve_groups`, groups first. A generator's layer becomes the layer of a member track; KiCad takes the first in an `unordered_set`, the port the first in uuid order (they differ only when a pattern spans layers).
- `format_internal_units` uses integer arithmetic. It is exact: see the test `internal_units_match_the_float_formatting`.
- Dimension text uses '.' as the decimal separator. KiCad uses the locale's separator: `video.kicad_pcb` holds "20,5740 mm" from its author's locale, and kicad-cli on this machine re-saves it as "20.5740 mm". The port's output equals that re-save byte for byte (`D:/kelvin/oracle/upgrade/pcb-io/probe/video`).
- Footprint text keeps its render cache through the footprint-relative angle fix-up. KiCad clears it there and regenerates it on save; for a file that KiCad 10 wrote, the regenerated cache equals the stored one.
- Board drawings are ordered as MSVC's `std::set` orders them (`sort::ordered_set_by_less`, a red-black tree insert). `EDA_SHAPE::Compare` has a 2 nm tolerance, so it is not a strict weak order, and a sort gives another order for near-coincident shapes (`reverse_via.kicad_pcb`). libstdc++ and libc++ take another path only when an item is equivalent to a node on the search path but not a duplicate.
- Targets (`target.rs`), text boxes (`textbox.rs`), tables (`table.rs`, cells reuse the text box reader and writer), reference images (`image.rs`), barcodes (`barcode.rs`), footprint variants (`footprint_variant.rs`).
  - A reference image keeps its base64 text, as KiCad writes back the bytes it read. The reader checks only that the text is base64; KiCad also decodes the image with wxImage and rejects an image that does not decode.
  - A barcode keeps only the parameters that the file holds. `AssembleBarcode` builds the symbol polygons, which the file does not hold; it is not ported.
  - Images, barcodes and footprint variants are read in footprints too. Text boxes and tables in footprints are still errors: no corpus file has one, and a footprint text box needs `PCB_TEXTBOX::Rotate`, which turns a polygon back into a rectangle at a cardinal angle.
- The 3 corpus files that `sexpr::parse` rejects (`cargo xtask roundtrip`):
  - `RoyalBlue54L-Feather-Connector_FFC-FPC.pretty/CONN-SMD_5P-P0.50_HCTL_HC-FPC-05-09-5RLTAG.kicad_mod`: an extra `)` closes the footprint after pad 1, and pads 2 to 5 follow the root list. KiCad's reader stops at the end of the root list and ignores the rest, so it drops those pads. The port does the same, and its output equals `kicad-cli fp upgrade`.
  - `qa/data/pcbnew/teardrop_offcenter_two_segment.kicad_pcb`: text after the root list (`</content>` and `</invoke>`). Ignored, as KiCad ignores it; the output equals the kicad-cli upgrade.
  - `qa/data/pcbnew/plugins/fakeboard.kicad_pcb`: the text "A fake Board file for testing", not an S-expression. kicad-cli crashes on it; the port returns "Expecting '('". The gate counts it as rejected by both.
- The gate compares a current-version file that differs from its source with the kicad-cli re-save too ("identical to the kicad-cli re-save only"). Many qa files are hand-edited at version 20260206, so the file itself is not what KiCad writes.

## Remaining

- Text boxes and tables inside footprints (see above).
- Render-cache regeneration for outline fonts: needs a font engine. Three demo boards and two qa boards differ only inside render caches (checked by stripping the caches from both sides).
- Net propagation on load: kicad-cli's `LoadBoard` builds connectivity, and `RecalculateRatsnest` calls `PropagateNets`, which can change a track's or via's net. `issue25670` (a via moves from SIG to NET8) and `VCU118` (segments move from VCC1V2_FPGA to GND) differ for this reason. It belongs to the connectivity stream.
- `FootprintSave` resets the orientation and flips a back-side footprint. Not ported yet.
- `ROUNDRECT` with a radius above 0, for a rect rotated by a non-cardinal angle.

## Gate numbers

- `demos/` at 8f2cea9: 291 identical, 0 rejected by both, 0 different, 23 errors. Every error is an unported family: zone, dimension, group (the boards also stopped at point and component classes, which da80a9b adds).
- `demos/` at 4c28969: 296 identical, 2 different (complex_hierarchy: KiCad nondeterminism; RoyalBlue54L-Feather: render cache), 16 errors (dimension 9, group 7).
- At 43bc7a5, filtered runs: `multichannel` 9/9 identical, `StickHub` 2/2, `SparkFun_ThingPlus` 1/1. `One-Air-Max` stops at `generated`, `tinytapeout-demo` and `jetson-agx-thor-baseboard` at `dimension`.
- `demos/` at da22e0e (`D:/kelvin/pcb-io/gate-demos.txt`): 309 identical, 0 rejected by both, 5 different, 0 errors. Every difference is explained:
  - `complex_hierarchy.kicad_pcb`: KiCad's random teardrop-zone order.
  - `jetson-agx-thor-baseboard.kicad_pcb`, `RoyalBlue54L-Feather.kicad_pcb`, `tinytapeout-demo.kicad_pcb`: only inside outline-font render caches, which KiCad 10 regenerates.
  - `video.kicad_pcb`: the locale's decimal separator in dimension text; equal to kicad-cli's re-save on this machine.
- `demos/` at 61d276f (after the red-black tree order): 309 identical, 1 identical to the re-save only (`video`), 4 different (the same four as at da22e0e), 0 errors.
- `qa/data/pcbnew` at 27743bc: 228 identical, 37 identical to the re-save only, 1 rejected by both (`plugins/fakeboard`: kicad-cli crashes, the port reports "Expecting '('"), 7 different, 13 errors (image 6, gr_text_box 5, target 1, footprint variant 1). The 7 differences:
  - `teardrop_spike`, `issue25580`: KiCad's random teardrop-zone order (the same lines in another order).
  - `issue25670`, `VCU118`: net propagation on load.
  - `issue22475`, `issue14549`: only inside render caches.
  - `reverse_via`: the `std::set` order, fixed at 61d276f.
- After 7ed986d, filtered runs: every file that was an error at 27743bc passes. `issue7567`, `incorrect_text_mirroring_drc`, `issue24442`, `topology_mismatch`, `keepout_no_clearance`, `group_and_image`, `group_and_image_formatted`, `reference_images_load_save`, `stonehenge`, `variant_test` are identical; `textbox-border`, `api_kitchen_sink`, `issue24525` equal the kicad-cli re-save.
- At 19f5a87, full runs (`D:/kelvin/pcb-io/gate-demos.txt`, `gate-qa.txt`):
  - `demos/`: 309 identical, 1 identical to the re-save only (`video`), 0 rejected by both, 4 different, 0 errors. The 4 are `complex_hierarchy` (teardrop order), and `jetson-agx-thor-baseboard`, `RoyalBlue54L-Feather`, `tinytapeout-demo` (render caches).
  - `qa/data/pcbnew`: 239 identical, 40 identical to the re-save only, 1 rejected by both (`fakeboard`), 6 different, 0 errors. The 6 are `teardrop_spike` and `issue25580` (teardrop order), `issue25670` and `VCU118` (net propagation), and `issue22475` and `issue14549` (render caches).
  - Release timing at 19f5a87: `jetson-agx-thor-baseboard` parse 1.05 s, write 2.38 s; `vme-wren` (demos copy) parse 0.74 s, write 2.02 s; `VCU118` parse 0.84 s, write 1.59 s.
- Release timing, `jetson-agx-thor-baseboard.kicad_pcb` (84 MB): parse 1.2–2.3 s, write 5.8–8.6 s at da22e0e, varying with the machine's load. `vme-wren.kicad_pcb` (70 MB): parse 0.7–0.9 s, write 1.9–2.3 s.
