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

## Final state 2026-11-24

Closed (ledger `done`): export, settings and text functions (18); footprint library and plugin functions (11); footprint library IO classes (6); other SWIG classes (0 of 180 absent); board item base and marker classes (all 8, bases of `BOARD`, `FOOTPRINT`, `PCB_GROUP`, `LSET`, `LSEQ`, `PCB_TEXTBOX`).
Gates: `pyapi_plugins_only.py` 1164 of 1164 on 4 boards; `pyapi_containers_only.py` 796 of 796 on 4 boards (1393 of 1393 on 7).

Open:
- Five widely used plugins (`cargo xtask pcbnew-compare --plugins`: 65 of 82 calls equal). Left: Interactive HTML BOM (`bom.html` hash on 4 boards: arc centre of 1 nm and `PAD.MergePrimitivesAsPolygon` order, ledger remainder 1a and 1b), Fabrication Toolkit `extended_edge` (needs `kelvin pcb export gerbers` to plot the exact sequence, lane cli), Round Tracks `native.large` on One-Air-Max (a difference of routes, ledger remainder 2).
- Rows with an `unverified: ` note (24): the whole-corpus gate is not run. One full call list is 65,068 calls and runs over 25 minutes on one board; 307 boards need about 150 hours. The note stays.
- `PCB_MARKER` cannot be built (needs an `RC_ITEM`); edits of a loaded board's `PCB_TARGET` and `BOARD.Add` of a target are not provided (the API message has no target).

## Update 2026-11-24, lane dialogs

- Five widely used plugins closed: `cargo xtask pcbnew-compare --plugins` 82 of 82 calls equal on 4 boards. Last fix: `FOOTPRINT` copies move their `ReferencePoint` items (pic_programmer `bom.html`).
- Left outside the gate: the pinned fetch script for the five zips, Replicate Layout on a board without groups.

## For the orchestrator

- 2026-11-24 22:24: by mistake I ran `D:/KiCad/bin/kicad-cli.exe` with no arguments (not through `C:/kelvin-build/kcli`) in the shell, to print its help. It made no file. `sh C:/kelvin-build/user-files-check` then reported that the user's `kicad_common.json` or `kicad.json` has a new write time (2026-11-24 22:24:35). I did not repair it. The same program was also started at that minute by other agents, so the cause may not be mine.

## Update 2026-11-25, rows at lines 144 to 154 of `docs/parity/12-programs.md`

- Gate: `pcbnew-compare` ran on pic_programmer and 20 more corpus boards (each project copied to scratch). Rows `SEG`, `COLOR4D` and `VECTOR3D`, type and layer functions, units functions, small headless functions and `colorRefs` do not read the board: the `unverified: ` note is gone. Row `path and text variable functions` is closed with a call for every board token.
- Rows with a note left (one reason each): the four-board classes row and the `EDA_TEXT` row, because the bounding box of an outline-font `PCB_TEXT` differs by 3.9 µm on issue22475 (Kelvin's glyph layout is not KiCad's font code).
- New: `COLOR4D(index)`, `VECTOR3D.Dot`, `EDA_SHAPE` hatch fill reads (query `item.shape_fill`), arc `Duplicate` keeps its center, `GetTextBox` of one line (query `item.text_line_box`), `GetInterline` (query `font.interline`), `GetProject` and `ExpandTextVars` with a project.
- Differences that the gate found and that are not in these rows: `lset.*` calls (static `LSET` objects that other calls change; the oracle leaks state), `edit.zone_fill.digest` on issue12831 (zone fill, row of the zone fill lane), `jobfile.*`, `plotctl` on `connect`, `board.user_units` on issue14008, `board.drawings.order` and `HasItemsOnLayer(1)` on api_kitchen_sink, an `IndexError` of the `pyapi3` calls on boards without tracks.
