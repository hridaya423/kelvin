# finish-pyapi3

Rows: `docs/parity/12-programs.md` lines 177 (row 1) and 180 (row 2). Gate: `cargo xtask pcbnew-compare`, calls in `xtask/fixtures/pcbnew/pyapi3_calls.py`.

## Done (uncommitted work is committed on branch `t3/pcbnew-python-bindings-1`)

- EDA_ITEM, BOARD_ITEM, BOARD_CONNECTED_ITEM members: `_items_extra.py`, `_items_board_extra.py`, `_items_view.py`, `_shape_json.py`, `_shape_arc.py`.
- Rust queries in `crates/api/src/pcb/query_item.rs`: `board.clearances`, `item.description`, `item.hit_test`, `item.effective_shape`, `item.polygon`, `item.own_clearance`, `pad.view_margins`.
- Calls `ei1.*` and `ei2.*` in `pyapi3_calls.py`; pic_programmer: 649 calls, 646 equal, 3 different (all three need row 2: EDA_SHAPE `SetPosition`, text `HitTest` argument count).

## Open

- Row 1: BOARD (26 members), BOARD_DESIGN_SETTINGS (32), NETINFO_ITEM (7), NET_SETTINGS (27), NETCLASS (72), SETTINGS_MANAGER (40), PackNet/UnpackNet, GetMsgPanelInfo, Matches/Replace, EDA_GROUP.
- Row 2: all of it.

## Findings

- The engine re-derives the net of a track when its layer changes through the API (VCC on F_Cu becomes Net-(D2-A) on B_Cu). KiCad keeps the net. Present before this work. Calls that read the net run before layer changes.
- Oracle state leaks across `LoadBoard` calls in one KiCad process (visible elements). `pyapi3_calls.py` restores them.
