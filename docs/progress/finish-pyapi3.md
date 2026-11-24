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
- PCB_TEXTBOX margins, border flag and border width live in the Python object. The API message `TextBox` has no field for them, so they are not saved to the board.
- Board groups cannot be created through the API message set; the group-in-board paths of `PCB_GROUP` follow the C++ code and the calls cover groups loaded from a file only.
- Dimension text in automatic units uses millimetres from the engine; a loaded dimension freezes its derived values at the first read.
- `DeepDuplicate(True, None)` hangs the oracle; no call covers it.
- `BOARD.Generators()` returns opaque `PCB_GENERATOR *` pointers (count from the engine), as the oracle does; the tuning pattern members are not exposed.
- Engine nets are re-derived after a layer change through the API (pre-existing); calls that read the net run before layer changes.

## Full `calls.py` run (all call files in one process, pic_programmer, 2026-11-24)

70851 calls, 67900 equal, 2951 different. The oracle exits with code 3221225477 at call 68215 (`plotter2.svg.Layer`, a call of lane py-extra), so the last 2635 calls have no oracle value ("only kelvin"). 316 calls differ with both values present. They are state carry-overs between the call files: `connectivity[...]` (129), `pad2`/`pad3`/`padstack` (about 100, a pad layer set grows to all copper layers in Kelvin after an earlier pad edit), `fp3`, `zone3.mut.same_net`. The same calls are equal when `pyapi2_only.py` (4503 of 4503) and `pyapi3_only.py` run alone. The `ei1.*` and `ei2.*` calls that differ in the full run (pad layers, pad and zone description, `similarity`) differ only after those earlier edits. Left for the owners of those call files.
