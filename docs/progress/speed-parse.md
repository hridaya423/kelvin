# Speed item E3: parallel board parse, DRC and phase peaks

Branch `speed/parse` from `dev` `8fe145c8f` (2026-11-30). Build directory `D:/kelvin/build/target-speed-parse` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-parse`, board copies in `C:/kelvin-build/tmp-speed-parse/boards`.

## Tools

- `crates/engine/examples/board_mem.rs`: `board_mem drc <board>` loads the board as `bench-phases` does, runs `run_tests` and prints the heap over the load in windows of 0.25 s (run it with `RAYON_NUM_THREADS=1` and `KELVIN_DRC_TRACE=1` to see each provider). `board_mem time <board> [runs]` times `parse_board` with the counting allocator switched off. The counting allocator updates three shared atomics on each allocation; in a parallel parse that serializes the threads (vme-wren: 0.30 s counted against 0.15 s uncounted), so parse times come from `time`, heap figures from the counted mode. `board_mem lex <board>` times the tokenizer alone.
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

Small boards (`board_mem time`, 5 runs; "one thread" is `RAYON_NUM_THREADS=1`, which parses the pieces in order): video 0.045 to 0.061 s → 0.017 to 0.021 s; kit-dev-coldfire 0.022 s → 0.006 to 0.008 s; pic_programmer (2 pieces) 0.006 to 0.008 s → 0.005 to 0.021 s, no gain. The first parse of a process with all threads also starts the rayon pool (pic_programmer: 0.079 s for the first run); the connectivity build in the same `board-load` phase started the pool before this change, so the phase pays it either way.

### `board-load` phase (`xtask bench-phases`, back to back, 2 compiler processes beside)

`board-load` is `DrcBoard::load`: read, parse, project, design settings and the first connectivity build (with the zone triangulation cache). Timers inside it (after this change): jetson read and parse 0.13 to 0.20 s, connectivity 0.11 to 0.20 s; vme-wren read and parse 0.19 to 0.26 s, connectivity 0.44 to 0.75 s.

| Board | Before (`target-speed-mem` binary, code of dev) | After | KiCad |
| --- | ---: | ---: | ---: |
| jetson | 0.89, 0.96, 1.26 s | 0.42, 0.54, 0.61 s | 8.57 s |
| vme-wren | 1.22, 1.28, 1.41 s | 0.96, 1.23, 1.28 s | 15.40 s |

jetson is at half. vme-wren is not: its first connectivity build triangulates the zone fills (928,318 points; the largest zone holds a fifth of the file), and that build, not the parse, is the larger part of the phase. The triangulation already runs per zone layer on rayon, largest first; the largest zone bounds it.

## Item 2: DRC peak memory on vme-wren (commit `db4b0effc`)

- Cut: `connection_width` built the fractured polygon set of every (net, layer) key in one `par_iter` before its units ran, and kept all of them until the provider ended. Now each unit builds the polygon set of its key and drops it at its end; a unit holds the widths of one key in the old order, so `min_checker` runs in the same order and `for_each_unit` keeps the serial result.
- Tried and not kept: running the providers in consecutive groups split at `connection_width`, `copper_clearance`, `physical_clearance`, `silk_clearance` and `matched_length` (a temporary switch, removed). The report stayed equal and the peak fell to 720 to 784 MB, but the wall time rose from 3.5 to 4.3 s to 4.3 to 5.6 s, over the limit of 5 %.

| Board | Before (`target-speed-mem` binary) | After | KiCad |
| --- | ---: | ---: | ---: |
| vme-wren `pcb drc` time | 3.48, 3.57, 3.67 s | 2.92, 2.96, 3.51 s | 71.39 s |
| vme-wren `pcb drc` peak | 926, 959, 992 MB | 920, 921, 966 MB | 1,189 MB |
| jetson `pcb drc` time | 2.32, 2.52, 3.36 s | 1.78, 1.80, 2.12 s | 33.75 s |
| jetson `pcb drc` peak | 672, 721, 757 MB | 624, 717, 761 MB | 980 MB |

With one thread the vme-wren DRC peaks at 520 MB. Probe (`board_mem drc <board>` with `RAYON_NUM_THREADS=1` and `KELVIN_DRC_TRACE=1`: a sampler thread reads the live heap every 5 ms; output `D:/kelvin/build/run-speed-parse/drc-probe1.txt`): the board, the two connectivity builds and the zone caches hold 306 MB before `run_tests`. Over that, the caches and the first providers add 41 to 90 MB. `connection_width` builds the shared copper R-trees of `DrcCaches` (`copper_item_tree` and `copper_zone_tree`, `OnceLock`s that live until the run ends), and from then on 148 to 157 MB stay alive through `copper_clearance` and every later provider. `silk_clearance` lifts it to 204 MB for half a second at the end. 306 + 204 = 510 MB, the one-thread peak. The same probe with all threads (`drc-probe-all.txt`; the counting allocator slows the threads, so the overlap is smaller than in the real process): 307 to 440 MB over the load in the first 2.5 s of `run_tests`, while every provider starts at once and collects its items and shapes; then 212 to 228 MB until `copper_clearance` ends. The parallel peak is this start burst, not the R-trees that stay. A cut there must stagger the starts of the providers or shrink what each collects at its start, without the wall time that the grouping cost. The target of 736 MB is not reached: the peak is the overlap of the providers that run at one time (at least `copper_clearance`, `silk_clearance` with its two R-trees and its list of pair tests, and the zone fill caches), and the grouping that removes it costs too much wall time. The next step is a probe of the live heap at each provider in the parallel run (the counting allocator of `board_mem` serializes the threads, so it needs per-thread counters) and a cut inside the provider that holds the most.

## Item 3: the phases peak

Not changed. Measured after items 1 and 2 (`jobs.sh phases`): jetson 746 to 793 MB (KiCad 916 MB), vme-wren 1,092 to 1,112 MB (KiCad 1,157 MB): both under KiCad. No time was left for a local cut.

## Item 4: embedded files

Not started (time).

## Proof (head `db4b0effc`, 2026-11-30 05:55 to 06:22)

The `perf` xtask program, copied to `C:/kelvin-build/tmp-speed-parse/xtask-gate.exe` and run with the environment of `.cargo/config.toml` (`C:/kelvin-build/tmp-speed-parse/proof.sh`, logs in `D:/kelvin/build/run-speed-parse`):

- `comments`: 0 forbidden in 0 files.
- `roundtrip`: byte-identical 768, legacy format 349, failed 3 (the 3 known failures). With `RAYON_NUM_THREADS=1`: the same.
- `pcb-roundtrip`: identical 602 (4 of them up to the order that KiCad takes from heap addresses), re-save only 47, rejected by both 3, different 0, error 0. With `RAYON_NUM_THREADS=1`: identical 602 (3 up to KiCad's heap order), 47, 3, 0, 0. The count of heap-order matches depends on KiCad's run, not on Kelvin's output: both runs have 602 identical.
- `drc-compare`: equal 301, different 0, no oracle 6, errors 0.
- `zones-digest`: 26 of 26 digests equal to `C:/kelvin-build/tmp-speed-zones/runs/b2.txt`.
- Engine unit tests (`perf`): 2,806 passed, 0 failed, 16 ignored. The two new tests also pass with `RAYON_NUM_THREADS=1`.
- `cargo check --profile perf --workspace --all-targets`: exit 0.
- DRC reports of `kelvin pcb drc` on jetson and vme-wren: equal to the `target-speed-mem` binary after the date lines.

## Public types that changed

- `pcb::lexer::Lexer`: derives `Clone`; new methods `source`, `cur_start`, `line`, `resume_after_right`.
- `pcb::parser::Parser`: new public fields `piece_nets: Option<usize>` and `unsure: bool`, new method `net_count`.
- `Parser::parse_board_file` takes a second argument `piece_bytes: usize` (0 parses serially).
- No model type changed.

## Still over the bar

- vme-wren `board-load`: 0.96 to 1.28 s against 1.22 to 1.41 s before, not half. Cause: the first connectivity build (zone triangulation, 0.44 to 0.75 s), bounded by the largest zone.
- vme-wren DRC peak: 920 to 966 MB against the target of 736 MB (KiCad 1,189 MB). Cause: providers that run at one time. One thread: 306 MB before the providers, 148 to 157 MB of shared copper R-trees from `connection_width` to the end of the run, 204 MB at most (`silk_clearance`). The other 400 to 450 MB of the parallel run are the work data of the providers that overlap; see item 2.
- pic_programmer `board-load` row (ratio 0.54 on the scoreboard): its parse did not get faster (2 pieces, 6 ms either way); the row is the process start and the connectivity build of a small board.
