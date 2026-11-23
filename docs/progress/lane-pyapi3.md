# Lane `pyapi3`

Brief: `docs/briefs/lane-pyapi3.md`. Stream `py3-extra`. Build directory `C:/kelvin-build/target-pyapi3`. Scratch `C:/kelvin-build/tmp-pyapi3`.

State: stopped on 2026-11-23 20:28 by the user's order of 20:21. The next agent resumes from this file.

## For the orchestrator

- 2026-11-23 20:05: the KiCad programs start only through `cargo xtask`, `kcli` and `kpy`; the hook refuses a command that names the KiCad program.
- Footprint-level variant propagation (`BOARD.DeleteVariant`, `RenameVariant`, `CopyVariant` touching footprints) waits for lane pyapi2's `FOOTPRINT` variant members. The BOARD-level variant list works.
- `cargo xtask comments` was not run on the last Rust files (`crates/api/src/pcb/query_board.rs`, edits in `query.rs`, `mod.rs`) because the stop order came first. They hold only the port line at the top of `query_board.rs`. Run the check before the next merge.
- The full gate on pic_programmer before the last edits: 62207 calls, 61947 equal, 257 different, 3 missing (the 3 were `polygon_outlines`, now written). I read only the head of the difference list: it showed connectivity, plotter and step calls of other lanes. I did not check the whole list for regressions in older BOARD calls. Do that first.

## What I read

- KiCad sources: `pcbnew/board.cpp`, `board.h`, `board_item.cpp`, `pad.cpp`, `edit_zone_helpers.cpp`, `include/eda_item.h`.
- Package files: `_items.py`, `_item_reads.py`, `_items_footprint.py`, `_shape.py`, `_netclass.py`, `_maps.py`, `_gal.py`, `_textvars.py`, `_board.py`, `_board_reads.py`, `_casts.py`, `_session.py`.
- Probes in `C:/kelvin-build/tmp-pyapi3/` (not in the repo; p5, p7, p8 and the signature lists `sigs.py`, `missing.py`): KiCad's behaviour for the visible elements, the item cache, `GAL_SET`, and the `EDA_ITEM` flag, locking, hit-test and description members across item types.

## Done (committed)

- Class `BOARD_EXTRA` in `crates/api/python/pcbnew/_board_extra.py`, mixed into `BOARD` before `BOARD_READS`: variants, timestamp, visible elements (per project directory, as the oracle shares the PROJECT), opaque pointers (`SwigPyObject`), sorted pads, text variables, cross references (`ConvertCrossReferencesToKIIDs`, `ConvertKIIDsToCrossReferences`), flags, groups, zone intersection, `FlipLayer`, item caches (`GetItemByIdCache`, `GetCachedItemById`), layer table overrides, `RemoveAllItemsOnLayer`, `DELETED_BOARD_ITEM`, `BOARD_ITEM` proxy view with `Cast_to_*` unwrap.
- Calls for all of these in `xtask/fixtures/pcbnew/pyapi3_calls.py`; run alone with `--calls pyapi3_only.py` (`compare.py` appends `pyapi3_calls.py` to the script hash for that file).
- Last measured: `pyapi3_only` on pic_programmer 263 of 267 equal before the polygon outline work.

## Done (in the commit with this file, built, not fully verified)

- `board.polygon_outlines` named query in `crates/api/src/pcb/query_board.rs` (Rust, builds): calls `build_board_outlines_reporting`, optional NPTH hole subtraction with `transform_hole_to_polygon`, then `simplify`.
- `BOARD.GetBoardPolygonOutlines(outlines, infer, handler, arcs, npth)` in `_board_extra.py`. The arcs flag is ignored (the engine function has no arcs mode). I wrote no calls with it.
- Result on pic_programmer: 266 of 267 equal. The one difference is `b3.polygon_outlines.npth`: the oracle's NPTH hole chains have 42, 42, 42, 34, 42, 42, 42 points; Kelvin has 50 for each. The outline and hole counts match. `GetMaxError` in KiCad is `board->GetDesignSettings().m_MaxError`, which is the value I pass, so the cause is open. Suspects: the oracle takes the hole error from the pad's own `GetMaxError` after the footprint is parented, or `transform_hole_to_polygon` rounds the segment count differently for the oval hole; compare with a plain NPTH call without `boolean_subtract`. If it stays open, mark the row `unverified: `.

## Remains

Row 1:
- `BOARD`: other missing members after the gate list (`python C:/kelvin-build/next-rows.py pyapi3` shows the current count). Finish the NPTH difference above.
- `EDA_ITEM` (33), `BOARD_ITEM` (27), `BOARD_CONNECTED_ITEM` (15): plan a new mixin file `_items_extra.py`, to keep `_items.py` and `_board.py` (about 1,020 lines) small. Flags follow `include/eda_item.h`: `SetSelected` sets `SELECTED` (2048), `SetBrightened` sets `BRIGHTENED` (67108864), `SetModified` sets `IS_CHANGED` and propagates to the parent, `GetEditFlags` and `GetTempFlags` are masks of `GetFlags`. Locking, rollover, `SetForceVisible`, parent group, embedded files and fonts, `HitTest` overloads, `ViewBBox`, `ViewGetLayers`, `GetMenuImage`, `SetUuid`, `ResetUuid`, teardrop setters, `SetLayerSet`. For `GetItemDescription` and `DisambiguateItemDescription` add a named query over `drc::describe::item_description`. The probe `p8.py` lists every call to compare across item types.
- `BOARD_DESIGN_SETTINGS` (32 missing), `NETINFO_ITEM` (7), `NET_SETTINGS` (27), `NETCLASS` (72, needs a local mutable model in `_netclass.py`), `SETTINGS_MANAGER` (40). `TITLE_BLOCK`, `UNITS_PROVIDER` and `NETINFO_LIST` were complete in the coverage list.
- Gate on the other three boards (interf_u, StickHub, One-Air-Max). I ran only pic_programmer. Use a copy of `kelvin.exe` for gates so a rebuild does not collide.

Row 2: nothing started. I did not read `EDA_SHAPE`, `EDA_TEXT` or `PCB_SHAPE` source yet. Plan: list the missing members with `missing.py` against the oracle, then build them as a mixin per class on the wrapped protobufs (`_items.py` `wrap`), using named queries for any geometry the engine already ports (hit test, bounding box, polygon conversion, `ShapePolySet` API). Classes: `EDA_SHAPE` (52), `EDA_TEXT` (34), `PCB_SHAPE` (12), `PCB_TEXT` (11), `PCB_TEXTBOX` (21), `PCB_FIELD` (10), dimension classes (about 45), `PCB_GROUP` (9), `PCB_REFERENCE_IMAGE` (6), `TEXT_ATTRIBUTES` (6), `PCB_PLOT_PARAMS` (9), `TEMPLATE_FIELDNAME`, `IPC356D_WRITER`, `TRACKS`, `PADS`, `DRAWINGS` (13 each).

## Hazards found

- Oracle calls that freeze or crash KiCad's Python: `EDA_ITEM.Sort`, `Matches`, `Visit` (freeze); `GetContextualTextVars(None)` (segfault); `GAL_SET.set(pos, True)` (crash; use `set(layer)`). They are not in the call list. Stop a frozen run by its process id.
- Oracle state leaks between boards in one directory (visible elements, local settings): the package models it with a per-directory dict.
- Random UUIDs differ between runs: calls compare class and equality, not values.
- `GetZoneList()[0]` raises in the oracle; use `Zones()[0]`.

## Scratch

`C:/kelvin-build/tmp-pyapi3/run.sh <dir/board>` runs `pyapi3_only` on a board copy in `tmp-pyapi3/boards/`. `runfull.sh` runs the full call list. The oracle cache is `tmp-pyapi3/oc`.
