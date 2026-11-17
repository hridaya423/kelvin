# Brief: pcb-io-2

Stream name: `pcb-io-2`. Build directory: `D:/kelvin/target-pcb-io-2`. It follows the merged `pcb-io` stream.

## Goal

The board reader and writer accept every board and footprint file of the corpus, and `cargo xtask pcb-roundtrip` over the whole corpus has 0 errors. Every remaining difference has a cause that this stream cannot remove, written down with its evidence.

## What exists on your branch

- `crates/engine/src/pcb/` and `xtask/src/pcb.rs`: read `docs/progress/pcb-io.md` completely first. It has the decisions, the gate rules, the private-copy rule for `kicad-cli`, and the list "Remaining".
- The gate on `dev` at 06:30 on 2026-11-17, over all 651 board files that `cargo xtask pcb-roundtrip` finds: 591 identical, 46 identical to the `kicad-cli` re-save only, 3 rejected by KiCad and by Kelvin, 10 different, 1 error.
- The error: `qa/data/cli/artwork_generation_regressions/ZoneFill-4.0.7.kicad_pcb`, line 1041: "the dimension format of KiCad 5 and older is not supported". It is the only corpus file with that format.
- The 10 different files: `complex_hierarchy`, `teardrop_spike`, `issue25580` (KiCad's random teardrop-zone order); `jetson-agx-thor-baseboard`, `RoyalBlue54L-Feather`, `tinytapeout-demo`, `issue14549`, `issue22475` (outline-font render caches); `issue25670`, `VCU118` (net propagation on load, owned by the `connectivity` stream; do not work on these two).

## Owned paths

- `crates/engine/src/pcb/` (the files of the pcb-io stream; the `connectivity` stream adds its own new files there at the same time, so keep each edit small and do not move or rename a file)
- `xtask/src/pcb.rs`
- `docs/progress/pcb-io.md` (add a section "pcb-io-2"; keep the rest)

## Work

KiCad source is in `D:/kelvin/ref/kicad`.

1. The dimension format of KiCad 5 and older: `PCB_IO_KICAD_SEXPR_PARSER::parseDIMENSION` with `isLegacyDimension` (`pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp`, from line 4620): the `width` token, the units taken from the text (`FetchUnitsFromString`, automatic units when none is found), `feature1`, `feature2`, `crossbar`, `arrow1a` to `arrow2b`, the text handling while the style is not known yet, and what the parser derives from them (start, end, height, the legacy fix-ups after the loop). The output must equal the `kicad-cli pcb upgrade` re-save of that file.
2. Text boxes and tables inside footprints (`fp_text_box`, `table` in a footprint), with `PCB_TEXTBOX::Rotate` for the footprint-relative transform. No corpus file has one, so take the cases from KiCad's own tests (`qa/tests/pcbnew/`, search for `PCB_TEXTBOX` and `PCB_TABLE` with a footprint parent) or write two small footprint files and compare with `kicad-cli fp upgrade`.
3. `FootprintSave`: the orientation reset and the flip of a back-side footprint when a footprint is written to a library (`PCB_IO_KICAD_SEXPR::FootprintSave`). Oracle: none in `kicad-cli` for a board-to-library save; port it from the source and pin it with one test that follows KiCad's own test if one exists.
4. `ROUNDRECT` with a radius above 0, for a rectangle rotated by a non-cardinal angle (see "Remaining" in the progress file).
5. The whole-corpus view: the first stream measured `demos/` and `qa/data/pcbnew`. Run the gate over everything. For each file outside those two directories that is not identical, find the cause and fix it. Then the same for footprint files (`.kicad_mod`) of the whole corpus and of the stock libraries in `D:/KiCad/share/kicad/footprints`: report how many the gate covers and its numbers.
6. Render-cache regeneration for outline fonts: `docs/progress/font.md` describes the outline-font engine that is now on `dev` (`engine::font`), and `progress.md` says its glyphs differ from KiCad's by up to 20 µm without TrueType hinting. Find out whether the five render-cache differences disappear with the font engine as it is. If they need hinting, write down the measured residual per file and stop there; do not add a hinting engine in this stream.

7. From the engine-core stream's report: a debug build of `pcb-roundtrip` panics on an `i32` overflow in `EdaShape::calc_arc_angles` (`crates/engine/src/pcb/shape.rs:239`) on a corpus board. Read what KiCad computes at that place (a wider type, or a C++ signed overflow that wraps in practice) and write the same arithmetic explicitly (`wrapping_sub` or `i64`), so that debug and release builds agree. Do not silence it without reading the source.
8. (Finding of the connectivity stream, read it first: two teardrop zones of this file have no uuid, and both KiCad and the port order them at random. If you confirm that, mask that order in the gate and close this item.) `qa/data/pcbnew/teardrop_spike.kicad_pcb` gives `(priority 30000)` in one run and `(priority 30001)` in the next. That is a nondeterminism in Kelvin's code (probably iteration over a hash container, or a sort without a total order). Find it and remove it. Then check whether `complex_hierarchy` and `issue25580` (teardrop-zone order) still differ, and whether the remaining cause is KiCad's random uuid order as the first stream concluded.
9. The engine-core merge changed `format_board` (`Out::format_board_header` split out), `Parser::parse_board_file` (takes the board to fill), and added `pcb::parse_board_items`. Merge `dev` into your branch first.

## Gate

- `cargo xtask pcb-roundtrip` over the whole corpus: 0 errors; the count of different files does not rise; report all five numbers.
- The footprint gate numbers for the corpus and for the stock libraries.
- `cargo test -p kelvin-engine -p xtask -j 4` passes.
