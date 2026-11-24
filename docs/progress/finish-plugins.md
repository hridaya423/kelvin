# Finish: plugins

Branch `t3/pcbnew-plugin-compatibility`. Gate: `cargo xtask pcbnew-compare` (KiCad's Python is the oracle), calls in `xtask/fixtures/pcbnew/pyapi_plugins_calls.py` (run alone with `pyapi_plugins_only.py`).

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

## Update 2026-11-24 (second commit)

- Other SWIG classes: 0 of 180 absent. Closed.
- Board item base and marker classes: all present. Open: `PCB_SHAPE` as base of `PCB_TEXTBOX` (the `pyapi` rows own the members of `PCB_TEXTBOX`).
- Gate `pyapi_containers_only.py`: 1393 of 1393 calls on 7 boards (4 demos and 3 corpus boards with tables and targets).
- Fixed: `m_ZoneKeepExternalFillets` reads `zones_allow_external_fillets` of the project file.
