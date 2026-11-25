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

## Update 2026-11-25, six faults of the `pcbnew` package

Gate: `pyapi_plugins_only.py` (calls `sb.*`, `rs.resend`, `fi.*` at the end of `pyapi_plugins_calls.py`); test `shell::plugin_runner::tests` (fault 6).

1. `SaveBoard` writes `.kicad_pro` and `.kicad_prl` beside the board (query `board.project_files`; the file text is `SETTINGS_MANAGER::SaveProjectAs` of KiCad: every default key, the four teardrop targets complete, the net maps as objects, the default top-level sheet of the source project). The plugin runner passes the skip flag, so a run on a board does not rewrite the project files.
2. Board variants load from the board (`board.variants`) and save with `SaveBoard` (engine command `board.set_variants`). `GetVariantNamesForUI` sorts as `SortVariantNames`.
3. A footprint that goes through the API again keeps `-0` model values, the text of `net_tie_pad_groups` and the closing point of a pad polygon (`adopt_stored_unpacked_details`). `rs.resend` on One-Air-Max: no difference.
4. Text boxes and dimensions inside footprints receive their settings (`fi.textbox`, `fi.dimension`). `PCB_TEXT(footprint)` and the dimensions took the footprint as board and failed with `AttributeError`; they take it as parent now.
5. `pyapi3_calls.py` falls back to the footprint where a board has no track, via, pad, zone, shape or text.
6. KiCad's `RunActionPlugin` runs the plugin on the UI thread and then `RebuildAndRefresh` copies the `SELECTED` flags of the items into the selection: the runner sends `AddToSelection` and `RemoveFromSelection` at the end, and the app takes the selection of the API server back (`take_selection_of_api`, with the linked symbols of a footprint that leaves the selection). The UI thread of KiCad is busy during the run, so no user edit can occur: the board takes no edit and no undo while a plugin runs on the open document (`plugin_locks_board`), and the undo merge always has only the plugin's entries.

Gate numbers, 2026-11-25 (oracle: KiCad's Python): `pyapi_plugins_only.py` 1836 of 1836 on 4 boards (interf_u, pic_programmer, StickHub, One-Air-Max); `pyapi2_only.py` 5013 of 5013, `pyapi3_only.py` 2000 of 2000, `pyapi_containers_only.py` 206 of 206, `pyapi_shapes_only.py` 2397 of 2397, `pyapi_only.py` 603 of 603, `pyapi_zmisc_only.py` 456 of 456, `pyapi_notes_b_only.py` 10627 of 10627, `pyapi_read_only.py` 3488 of 3488, `read_calls.py` 6762 of 6762 (all on pic_programmer).
Limits: `SaveBoard` of a board with no loaded project writes no project files. The app test for fault 6 needs the plugin venv.
