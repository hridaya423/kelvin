# Stream pcb-io

Branch: `t3/pcb-io-board-roundtrip`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-pcb-io`. Add `-j 4` to every cargo command. Run one cargo or kicad-cli process at a time.

Goal: typed board model plus a faithful reader and writer for `.kicad_pcb` and `.kicad_mod`, in `crates/engine/src/pcb/`. Gate: `cargo xtask pcb-roundtrip [path-filter]` (`xtask/src/pcb.rs`). Gate output goes to `D:/kelvin/pcb-io/gate-*.txt`.

## Decisions

- The reader is a port of KiCad's token-stream parser (`PCB_IO_KICAD_SEXPR_PARSER`) on a port of `DSNLEXER`, not a walk over `sexpr::parse`. Reason: KiCad's lexer is line-based and byte-based (escapes, comment lines, `|` bars in embedded files), and the parser's behaviour depends on token kinds. A token stream also keeps the 84 MB board fast.
- Footprint children hold absolute board coordinates, as in KiCad. The writer converts back with a port of `RotatePoint` (`out::fp_xy`). This matches KiCad's load-and-save rounding. Points are the exception: KiCad parses them with no parent, so their position is kept as written.
- Each item family is one file that holds its model, its parser (`impl Parser`) and its writer (`impl Out`): `shape.rs`, `text.rs`, `pad.rs`, `padstack.rs`, `track.rs`, `point.rs`, `embedded.rs`, `footprint.rs`, `board.rs`, `setup.rs`, `page.rs`, `plot.rs`.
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

## Remaining

- Zones, for boards and footprints, with the zone layer-set cleanup after load. Next.
- Dimensions, groups and generators (`resolveGroups`), text boxes, tables, images, barcodes, targets. A file with one of these is an error for now.
- `FootprintSave` resets the orientation and flips a back-side footprint. Not ported yet.
- `ROUNDRECT` with a radius above 0, for a rect rotated by a non-cardinal angle.
- The 3 files that the raw S-expression parser rejects.
- Release timing of `demos/jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pcb`.
- `qa/data/pcbnew` gate run.

## Gate numbers

- `demos/` at 8f2cea9: 291 identical, 0 rejected by both, 0 different, 23 errors. Every error is an unported family: zone, dimension, group (the boards also stopped at point and component classes, which da80a9b adds).
