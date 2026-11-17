# Stream pcb-io

Branch: `t3/pcb-io-board-roundtrip`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-pcb-io`.

Goal: typed board model plus a faithful reader and writer for `.kicad_pcb` and `.kicad_mod`, in `crates/engine/src/pcb/`. Gate: `cargo xtask pcb-roundtrip`.

## Decisions

- The reader is a port of KiCad's token-stream parser (`PCB_IO_KICAD_SEXPR_PARSER`) on a port of `DSNLEXER`, not a walk over `sexpr::parse`. Reason: KiCad's lexer is line-based and byte-based (escapes, comment lines, `|` bars in embedded files), and the parser's behaviour depends on token kinds. A token stream also keeps the 84 MB board fast.
- Footprint children hold absolute board coordinates, as in KiCad. The writer converts back with a port of `RotatePoint`. This matches KiCad's load-and-save rounding.
- The expected output for a file: the file itself when it is at version 20260206 and the output equals it; otherwise what `kicad-cli pcb upgrade --force` or `kicad-cli fp upgrade --force` writes for a copy under `D:/kelvin/oracle/upgrade/`.
- The writer sorts items with ports of KiCad's comparators (`BOARD::cmp_drawings`, `PCB_TRACK::cmp_tracks`, `FOOTPRINT::cmp_pads`, ...). The model keeps file order.

## Done

## Remaining

## Gate numbers
