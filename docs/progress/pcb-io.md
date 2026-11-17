# Stream pcb-io

Branch: `t3/pcb-io-board-roundtrip`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-pcb-io`. Add `-j 4` to every cargo command. Run one cargo or kicad-cli process at a time.

Goal: typed board model plus a faithful reader and writer for `.kicad_pcb` and `.kicad_mod`, in `crates/engine/src/pcb/`. Gate: `cargo xtask pcb-roundtrip [path-filter]` (`xtask/src/pcb.rs`).

## Decisions

- The reader is a port of KiCad's token-stream parser (`PCB_IO_KICAD_SEXPR_PARSER`) on a port of `DSNLEXER`, not a walk over `sexpr::parse`. Reason: KiCad's lexer is line-based and byte-based (escapes, comment lines, `|` bars in embedded files), and the parser's behaviour depends on token kinds. A token stream also keeps the 84 MB board fast.
- Footprint children hold absolute board coordinates, as in KiCad. The writer converts back with a port of `RotatePoint` (`out::fp_xy`). This matches KiCad's load-and-save rounding.
- Each item family is one file that holds its model, its parser (`impl Parser`) and its writer (`impl Out`): `shape.rs`, `text.rs`, `pad.rs`, `footprint.rs`, `board.rs`.
- The writer sorts items with ports of KiCad's comparators (`BOARD::cmp_drawings`, `FOOTPRINT::cmp_pads`, ...). The model keeps file order. KiCad's `std::set` with a comparator becomes `sort::ordered_set_by_less`: a stable merge sort, then equivalent neighbours are dropped, as a set insert drops them.
- The render cache of outline-font text is written as it was read. Regenerating it needs a font engine.
- The expected output for a file: the file itself when it is at version 20260206 with generator version 10.0; otherwise what `kicad-cli pcb upgrade --force` or `kicad-cli fp upgrade --force` writes.
  - Every kicad-cli run works on a private copy under `D:/kelvin/oracle/upgrade/pcb-io/`, never on `D:/kelvin/ref` and never in another stream's tree.
  - Boards: the board plus its `.kicad_pro`, `.kicad_prl` and `.kicad_dru` are copied, then `pcb upgrade --force` saves the copy in place.
  - Footprints: `fp upgrade` takes a library directory, not a file, and refuses an output directory that exists. The gate copies the library's `.kicad_mod` files to `<lib>` and upgrades into `<lib>.out`. One unreadable file fails the whole library load (`FP_CACHE::Load` throws after the loop), so then each file is upgraded alone under `<lib>.one/<stem>`.
  - A `.done` marker caches each run. It holds KiCad's failure text, or nothing on success.
  - Each run has a 600 s timeout.

## Done

- Lexer, units, layers, angles, polyline and arc, overbar notation, `Kiid` ports.
- Footprint reader and writer for shapes, text and fields, pads and padstacks, 3D models, attributes, net ties, jumper groups, units, private layers, stackup mode.

## Remaining

- Board reader and writer: header, general, page, title block, layers, setup with stackup and plot params, properties, variants, nets, board-level sort. Then tracks, vias and arcs, zones, groups and generators, dimensions, text boxes, tables, images, barcodes, points, targets, embedded files.
- Footprint items not yet read: text boxes, tables, images, barcodes, dimensions, zones, groups, points, embedded files, component classes, variants. A footprint with one of these is an error for now.
- Undefined-layer tracking (the CLI reports an error for an undefined layer).
- `FootprintSave` resets the orientation and flips a back-side footprint. Not ported yet.
- `ROUNDRECT` with a radius above 0, for a rect rotated by a non-cardinal angle.
- `StyleFromSettings` uses the constructor defaults. The project `.kicad_pro` is not read.
- The 3 files that the raw S-expression parser rejects.
- Release timing of `demos/jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pcb`.

## Gate numbers

Not yet measured with the fixed oracle.
