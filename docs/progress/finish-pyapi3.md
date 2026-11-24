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

- Gate numbers, `compare.py` on all call files in one process (2026-11-24, after the second merge of `dev`):

| board | calls | equal | different |
| --- | --- | --- | --- |
| pic_programmer | 75,052 | 75,052 | 0 |
| interf_u | 76,069 | 76,064 | 5 |

- interf_u, 2 calls: `ipc356d.Write.skip_unconnected` and `ipc356d.Write.keep_unconnected` (lane pyapi_zmisc). After the `edit.track.*` calls of `calls.py` the engine derives the net of the via at X 27998, Y 5472 again: PC-AEN, where KiCad keeps PC-RST. It is the limit "engine nets are re-derived after a layer change" in the list above. The calls are equal when `pyapi_zmisc_only.py` runs alone (365 of 365).
- interf_u, 3 calls: the oracle crashes (access violation, code 3221225477) in `bc3.crash.text_vars`, `PCB_BARCODE.SetBarcodeText('${TITLE} ${REFERENCE} ${UNKNOWN}')`, and `bc3.crash.shown` has no oracle value. The call is quiet in a fresh process and in `pyapi2_only.py`. On pic_programmer it does not crash. The call sits at the end of `pyapi2_barcode_calls.py`, which runs last.
- Lane files run in sorted order, with `*barcode*` last (`calls.py`).
- `LSET._static` returns the shared mask again (`_lset.py`): KiCad returns `const LSET &`, and the calls `lset.static_alias*` show it. The change of `92c92e22b` (copy per call) hid the defect of `PAD.PTHMask()`, which now returns its own value.
