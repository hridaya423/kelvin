# Finish: checks

## Closed

- Router: PNS regression logs compared with a KiCad 10 log (`cargo xtask pns-regressions`: 10/10 strict; evidence in the ledger row).

## Work in progress

- Generators (3 rows): KiCad 10.0.8 GUI oracle. `docs/progress/tuning-gui/record_tune.sh` runs pcbnew in the container `kelvin-pns-recorder:1` (Xvfb, xdotool): Edit > Update All Tuning Patterns, then Ctrl+S. The saved boards are in `D:/kelvin/oracle/generators-gui/<name>.kicad_pcb`. `cargo xtask generators-gui [name]` compares Kelvin's `board.regenerate_generators` with the oracle per generator and per track (nets by name; KiCad renumbers net codes on save).
- Result so far: see the ledger rows.

## Open (reason)

- Python scripting: pcbnew package, board read calls: open-ended coverage of about 120 members of `BOARD` and the other classes; not started.
