# finish-pyapi3

Rows: `docs/parity/12-programs.md` lines 177 (row 1) and 180 (row 2). Gate: `cargo xtask pcbnew-compare`, calls in `xtask/fixtures/pcbnew/pyapi3_calls.py` (`pyapi3_only.py` runs that file alone).

## State

Every member of the classes of both rows is present: `xtask/fixtures/pcbnew/coverage.py` lists no missing name for BOARD (214), BOARD_ITEM, BOARD_CONNECTED_ITEM, EDA_ITEM, BOARD_DESIGN_SETTINGS, NETINFO_ITEM, NETINFO_LIST, NET_SETTINGS, NETCLASS, TITLE_BLOCK, UNITS_PROVIDER, SETTINGS_MANAGER, EDA_SHAPE, EDA_TEXT, PCB_SHAPE, PCB_TEXT, PCB_TEXTBOX, PCB_FIELD, the dimension classes, PCB_GROUP, PCB_REFERENCE_IMAGE, TEXT_ATTRIBUTES, PCB_PLOT_PARAMS, TEMPLATE_FIELDNAME, IPC356D_WRITER, TRACKS, PADS, DRAWINGS.

Gate `pyapi3_only.py` (KiCad's Python is the oracle), 2026-11-24:

| board | calls | equal | different | missing |
| --- | --- | --- | --- | --- |
| pic_programmer | 1985 | 1985 | 0 | 0 |
| interf_u | 1993 | 1993 | 0 | 0 |
| StickHub | 1993 | 1993 | 0 | 0 |
| One-Air-Max | 1993 | 1993 | 0 | 0 |

Engine side: named queries `dimension.update`, `textbox.attributes`, `shape.polygon`, `shape.bezier_points`, `item.text_polygons`, `board.generators` (`crates/api/src/pcb/query_item.rs`, `query_board.rs`). Python side: `_dimension_set.py`, `_textbox_set.py`, `_eda_text_set.py`, `_eda_shape_set.py`, `_items_text.py`, `_items.py`, `_design.py`.

## Limits (not oracle-checked or not persisted)

- SETTINGS_MANAGER: `GetPreviousVersionPaths`, `ReloadColorSettings` and `LoadProject`/`SaveProjectAs`/`SaveProjectCopy` with arguments crash the oracle (wx assert). They exist and follow the C++ code; no call compares them.
- PCB_TEXTBOX margins, border flag and border width, and the unit of an automatic dimension, travel through `KelvinSetItemSettings` (`KelvinTextBoxSettings`, `dimension_units`) into the engine model. Items inside a footprint do not receive the settings.
- Board groups cannot be created through the API message set; the group-in-board paths of `PCB_GROUP` follow the C++ code and the calls cover groups loaded from a file only.
- A dimension in automatic units uses the unit that the engine reports (`dimension.update`, `units`): a loaded dimension has millimetres, a new one has the user units of the board.
- `DeepDuplicate(True, None)` hangs the oracle; no call covers it.
- `BOARD.Generators()` returns opaque `PCB_GENERATOR *` pointers (count from the engine), as the oracle does; the tuning pattern members are not exposed.
- Engine nets are re-derived after a layer change through the API (pre-existing); calls that read the net run before layer changes.

## Full `calls.py` run (all call files in one process, 2026-11-24)

Causes of the carry-over differences, all fixed:

- KiCad's `LSET.AllCuMask()` and `LSET.UserMask()` return references to statics. `ClearCopperLayers()` and `AddLayer()` change them for the whole process, and later pads get another layer set. The calls `lset.static_alias`, `lset.static_alias2` and `lset.static_alias_restored` restore them. Kelvin copied `PAD.PTHMask()` out of the static `AllCuMask` and wrote into it (`_pad_extra.py`).
- `pcbnew.SaveBoard(path, board)` moves the project of the board to the new path (`SETTINGS_MANAGER::SaveProjectAs`). A later `LoadBoard` of the old path starts a project with default visible items. `_board_extra.py` keys the visible items by project path and `SaveBoard` renames the key.
- KiCad's Python crashes in `PLOT_CONTROLLER.OpenPlotfile` on a damaged heap. The call `zonefiller` holds its `BOARD`, and the `plotter2.*` calls run early in `calls.py`.
- `Clone()` of a dimension needed the board. It copies the measured value and the units now.

- Gate numbers, `compare.py` on all call files in one process (2026-11-24, after the third merge of `dev`):

| board | calls | equal | different |
| --- | --- | --- | --- |
| pic_programmer | 75,465 | 75,459 | 6 |
| interf_u | 76,485 | 76,475 | 10 |

- Both boards, 4 calls: the oracle crashes (access violation, code 3221225477) in `pr.bezier.loose.footprint.box` (lane pyapi_read: `holder.Add(shape)` on a `FOOTPRINT(...)` copy, then `GetBoundingBox`). The calls `pr.bezier.rebuilt.footprint.box`, `bc3.crash.text_vars` (`PCB_BARCODE.SetBarcodeText('${TITLE} ${REFERENCE} ${UNKNOWN}')`) and `bc3.crash.shown` have no oracle value. The crash calls are quiet in a fresh process and in the `*_only.py` gates. They run at the very end (`LATE_CALLS` in `calls.py`), so no other call is lost.
- Both boards, 2 calls (lane pyapi_zmisc): `textvars.expand.empty_board` and `textvars.board.empty_board`. They differ when `pyapi_zmisc_only.py` runs alone too. The merge of two text variable designs in `dev` (`_project_data` of `a79a6e883`, `project_resolver` of `c03ad6f68`) gives `${PROJECTNAME}` and `${VCSHASH}` unresolved for `BOARD()`. `board_resolve` called the removed `_title_block_var`; it calls `title_block_resolve` now. The owners of the two designs decide the rest.
- interf_u, 2 calls: `ipc356d.Write.skip_unconnected` and `ipc356d.Write.keep_unconnected` (lane pyapi_zmisc). After the `edit.track.*` calls of `calls.py` the engine derives the net of the via at X 27998, Y 5472 again: PC-AEN, where KiCad keeps PC-RST. It is the limit "engine nets are re-derived after a layer change" above. The calls are equal when `pyapi_zmisc_only.py` runs alone.
- Lane files run in sorted order, with `*barcode*` last (`calls.py`).
- `LSET._static` returns the shared mask again (`_lset.py`): KiCad returns `const LSET &`, and the calls `lset.static_alias*` show it. The change of `92c92e22b` (copy per call) hid the defect of `PAD.PTHMask()`, which now returns its own value.

## Update 2026-11-25 (agent pyapi3, branch `t3/pcbnew-python-bindings-1`)

Gate runs go through `compare.py` directly with a copy of the fixtures, the package and the binary (`C:/kelvin-build/tmp-pyapi3/snap-*`), so edits do not change a running gate.

- Item 6 fixed (`api_kitchen_sink`, cut of `calls.py` to the first 1274 calls: 1274 of 1274 equal). `GetDrawings` follows the board order (query `board.drawing_order`, also for `PCB_TARGET`): the API lists items by kind. `PCB_TRACK` and `PCB_SHAPE` with a solder mask are on the mask layer (`IsOnLayer`, `HasItemsOnLayer(F_Mask)`).
- Item 5 fixed (`issue14008`: 2548 of 2548 equal with the kitchen sink). `BOARD.Markers()` holds one `PCB_MARKER` for each DRC exclusion of the project that resolves (`_markers.py`: port of `BOARD::ResolveDRCExclusions` and `PCB_MARKER::DeserializeFromString` and `SerializeToString`). `m_DrcExclusions` and its comments hold the resolved exclusions after load. The marker `KIID` is random in KiCad: the call `board.user_units` lists class, serialized string, position, layer, type, scale and box of each marker, not the UUID.
- Item 4 fixed (`connect`, calls up to `ipc356d.Write`: 4355 of 4355 equal). Cause 1: the plot of a polygon with arcs (`fp_poly` of a rotated footprint) rebuilt the arcs from their end points and moved the points by up to 5 nm; the chain keeps its points and arcs now (`brditems_text.rs`, `parsed_chain`). The SVG and PostScript of `B.Mask` differed from `kicad-cli`. Cause 2: `PLOT_CONTROLLER` plots a layer that the board does not enable (the Gerber of `B.SilkS` on `connect` is an empty file); `kelvin pcb export gerbers --plot-sequence` plots the first layer of the sequence without the enabled-layer filter.
