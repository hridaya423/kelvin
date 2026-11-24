# Finish: plugins

Branch `t3/pcbnew-plugin-compatibility`. Gate: `cargo xtask pcbnew-compare` (KiCad's Python is the oracle), calls in `xtask/fixtures/pcbnew/pyapi_plugins_calls.py` (run alone with `plugins_only.py`).

## Closed

- Export, settings and text functions (18): 1164 of 1164 calls equal on 4 boards.
- Footprint library and plugin functions (11): same gate.
- Footprint library IO classes (6): same gate.

## Known loss (polish list)

- `FootprintSave` of a footprint with a rule-area zone, a group or a `-0` 3D model value: the API proto carries none of min_thickness, thermal values, groups or the sign of zero. 12 of 513 stock footprints. `lib.bulk.*` skips those.
- `PCB_IO_KICAD_SEXPR.Parse`, `DoLoad`, `FormatBoardToFormatter`: raise `NotImplementedError`.
- One-Air-Max: KiCad's own `ImportSpecctraSES` crashes, so that board runs no SES import.

## Open

- Other SWIG classes (11 absent): see `docs/progress/pcbnew-coverage.md`.
- Board item base and marker classes (8).
- Five widely used plugins: remainder in the ledger row.
- Rows with an `unverified: ` note.
