# Speed item E3: parallel board parse, DRC and phase peaks

Branch `speed/parse` from `dev` `8fe145c8f` (2026-11-30). Build directory `D:/kelvin/build/target-speed-parse` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-parse`, board copies in `C:/kelvin-build/tmp-speed-parse/boards`.

## Tools

- `crates/engine/examples/board_mem.rs`: `board_mem time <board> [runs]` times `parse_board` with the counting allocator switched off. The counting allocator updates three shared atomics on each allocation; in a parallel parse that serializes the threads (vme-wren: 0.30 s counted against 0.15 s uncounted), so parse times come from `time`, heap figures from the counted mode. `board_mem lex <board>` times the tokenizer alone.
- `C:/kelvin-build/tmp-speed-parse/jobs.sh <perf dir> [filter]`: wall time and peak working set of `bench-phases`, IPC-2581, DRC and ODB on jetson and vme-wren.

## Item 1: parallel board parse (commit `bbb0d4d1d`)

Profile first (one thread, quiet): the tokenizer alone takes 0.13 to 0.14 s of the 0.56 to 0.76 s jetson parse (15,187,393 tokens) and 0.09 s of the vme-wren parse. It does not dominate; the parse in pieces came first.

Design (`crates/engine/src/pcb/board_pieces.rs`):

- At the first top-level item that only adds to a vector of the board (footprints, tracks, vias, arcs, zones, board drawings, groups, generators, points), the parser guesses piece starts at equal byte steps: the next line break followed by the indentation of the first item and `(`. It counts the line breaks of each piece in parallel, so each piece lexer starts with KiCad's line number.
- Each piece parses with a copy of the parser state (layer maps, net maps, version) and a seed board without items, on rayon (`par_iter`, with one rayon thread the pieces run in order on the calling thread, so no rayon call from a scoped thread can wait on a busy pool).
- A piece stops at the start of the next piece (its first item must start exactly there), at the end of the board, at an item that changes parser state (`net`, `setup`, `embedded_files` and the other header items: the main parser parses it and may try pieces again, at most 4 times), or when an item fails, reads a numeric net code at or past the nets that it knows, adds a legacy zone net, or changes the version. Then the piece rolls back that item, and the main parser continues serially from the last joined item. So a broken file gives the serial error message at the same line and offset.
- The join runs in file order: each name that a piece added to the nets gets its code in file order (`find_or_add_net`), and the net codes of pads, pad primitives, shapes, text boxes, table cells, tracks, vias and zones of that piece are renumbered when they differ.
- Pieces of 256 KB, at most 4 per rayon thread. Files under 512 KB parse serially.

Decisions:

- No full scan of the file before the parse: a scan that respects strings and comments costs about 0.08 s on jetson, as much as the whole parallel parse. The guessed boundaries are checked by the previous piece instead.
- A legacy zone net name makes a piece unsure only when the name is new (`zone.rs`); a known name gives the same code in both parses.

### Numbers (parse, `board_mem time`, 3 runs, 0 to 3 compiler processes beside)

| Board | Before (one thread) | After | KiCad board load |
| --- | ---: | ---: | ---: |
| jetson | 0.56 to 0.76 s (dev binary, counted) / 0.62 s (pieces off) | 0.09 to 0.11 s | 8.57 s |
| vme-wren | 0.53 to 0.67 s / 0.49 s | 0.15 to 0.17 s | 15.40 s |

Heap peak during the parse (counted mode): jetson 197.9 → 222.9 MB (+25 MB: the seed boards and the copies of the net maps of 128 pieces), vme-wren 194.8 → 195.3 MB.

On vme-wren the largest zone (13.6 MB, a fifth of the file) is one item: its piece takes 0.11 s and bounds the parse.

### Unit tests

`pcb::board_pieces::tests` (engine, `perf`): `piece_parse_equals_serial_parse` parses the 6 bench boards and 20 boards of `qa/data/pcbnew` serially and in pieces of 256 KB and 4 KB, and each again with a broken token in the middle, and compares the re-saved text, the nets, a hash of the item vectors (`Debug`, without the UUIDs), and the UUIDs where two serial parses agree (old boards get random UUIDs for items without one; the writer sorts zones by UUID, so the text of complex_hierarchy differs between two serial parses). `piece_parse_runs_in_a_scoped_thread_of_a_rayon_task`. Both pass with all threads (47.7 s) and with `RAYON_NUM_THREADS=1` (53.4 s).

## Item 2: DRC peak memory on vme-wren

Not started.

## Item 3: the phases peak

Not started.

## Item 4: embedded files

Not started.

## Proof

Not run yet.
