# Finish: py-extra

Branch `t3/pyapi-lane-implementation`. Build directory `C:/kelvin-build/target-py-extra`. Gate: `cargo xtask pcbnew-compare` (KiCad's Python is the oracle). Calls: `xtask/fixtures/pcbnew/pyapi_calls.py` (row 1) and `pyapi_shapes_calls.py` (row 2).

## Row 1: `CONNECTIVITY_DATA`, `CN_DISJOINT_NET_ENTRY`, `PLOTTER`, `UTILS_STEP_MODEL`

Closed for `CONNECTIVITY_DATA`, `CN_DISJOINT_NET_ENTRY` and `PLOTTER`. The STEP functions of `UTILS_STEP_MODEL` stay open, as their own ledger row.

- `PlotText` and `PlotTextItalicBold` now raise `TypeError` like KiCad.
- `GetPlotter` of the Gerber plotter, `dir()` lists and `thisown` equal KiCad's.
- `UTILS_STEP_MODEL` constructor and `LoadSTEP` equal KiCad's.
- Open: bounding box, `Translate`, `Scale` and `SaveSTEP` of `UTILS_STEP_MODEL`. The box of KiCad comes from the triangulation of OpenCascade. Kelvin has no OpenCascade, so no value would equal KiCad's. The names exist and raise `NotImplementedError`.

## Row 2: `SHAPE_ARC`, `SHAPE_LINE_CHAIN_BASE`, `SHAPE_SIMPLE`, members of `SHAPE_LINE_CHAIN` and `SHAPE_POLY_SET`

Closed.

- One new named query, `shape.call` (`crates/api/src/pcb/query_shape.rs`, `query_shape_poly.rs`). The request carries the class, the method and the state of the object as JSON. The answer carries the new state and the result. The engine ports do the work: `ShapeArc`, `ShapeLineChain`, `ShapePolySet` (Clipper2), `ShapeSimple`. No second mechanism.
- The Python side is table driven: `_shape_engine.py` (dispatch, overload and type checks), `_shape_arc.py`, `_shape_chain.py` (`SHAPE_LINE_CHAIN_BASE`, `SHAPE_LINE_CHAIN`, `SHAPE_SIMPLE`), `_shape_poly.py`.
- Engine change: `unfracture_single` lost a `debug_assert!(poly.len() == 1)`. KiCad's release build has no such check, and `InflateWithLinkedHoles` on a polygon with holes needs the call.
- `compare.py` now reads result lines that have SWIG leak messages glued in front.
- Gate on `interf_u`: 2397 calls, 2397 equal, 0 different, 0 missing. Gate on `pic_programmer`, `StickHub` and `One-Air-Max`: 7191 calls, 7191 equal, 0 different, 0 missing.

### KiCad behaviour copied on purpose

- `SHAPE_POLY_SET::NewHole(outline)` returns the index of the last polygon.
- `SHAPE_SIMPLE` is always closed, `IsSolid` is true, `SetWidth` does nothing, `GetCachedBBox` returns `None`.
- `SHAPE_ARC()` and `SHAPE_LINE_CHAIN_BASE()` raise `AttributeError` (abstract).
- `SHAPE_ARC.NearestPoints`, `SHAPE_LINE_CHAIN.ClosestPoints` and `ClosestSegments` always raise `TypeError`.
- `Move` keeps the triangulation of a polygon set. `Rotate` and `Mirror` rebuild it.

### KiCad bugs that the gate cannot reach

These calls hang, assert or crash KiCad's own Python. They are not in the call file. Kelvin returns a defined value.

- `SHAPE_LINE_CHAIN.Insert(arc)` segfaults.
- `SHAPE_POLY_SET.SquaredDistance(p, True)` asserts. Boolean operations on polygons with arcs assert.
- `SHAPE_POLY_SET.Append` on an empty set segfaults. `RemoveContour(0, 0)` then a dump segfaults.
- `ChamferPolygon` and `FilletPolygon` segfault in the SWIG wrapper (the function returns a `POLYGON` by value). Kelvin answers with an opaque object. The gate has only the bad-argument calls for these two, so the values are not compared.

## Gate numbers

- `pyapi_shapes_calls.py`: `interf_u` 2397 of 2397 equal; the other three boards 7191 of 7191 equal.
- `pyapi_calls.py` (row 1), all four boards: 3018 calls, 3018 equal, 0 different, 0 missing.
- Regression run of the whole `calls.py` on `interf_u` (67230 calls): 61684 equal. The oracle (KiCad's Python) crashed with exit code 3221225477 at `fn.specctra_dsn`, a call of another lane, so the 5546 later calls show `only kelvin`: they were not compared in that run. One value differs before the crash: `board.GetDesignSettings().m_ZoneKeepExternalFillets` (oracle true, Kelvin false). Nothing in this branch touches it; it belongs to the board settings lane.
- `cargo xtask comments`: 0 forbidden. `cargo check -p kelvin-api -p kelvin-engine`: clean.

## Merge of `dev` (2026-11-24)

- `_shape_arc.py`: the full `SHAPE_ARC` of this branch stays. Every member of `dev`'s small class exists in it (`GetP0`, `GetP1`, `GetArcMid`, `GetCenter`, `GetRadius`, `GetWidth`, `SetWidth`, `GetCentralAngle`, `BBox`, `Clone`) and the gate compares them.
- `_shape_json.build_shape` of `dev` built an arc with the 4-argument constructor, which KiCad's class does not have. It now calls `SHAPE_ARC._from_state`.
- `PCB_TRACK.GetEffectiveShape`: one definition, `BOARD_ITEM_EXTRA.GetEffectiveShape` of `dev` (item query). The copy of this branch is removed.
- Gate `--extra` on `interf_u` (all `pyapi*_calls.py`): 6021 calls, 5215 equal, 130 different, 676 missing. All 806 lines are rows of other agents: `pyapi2_pad_calls.py` (via2, pad2, padstack: 803 lines minus 3 below; the lane pyapi2 stopped before it built them) and `ei1.shape.setpos`, `ei1.shape.bbox`, `ei1.text.hit` of `pyapi3` (known in `finish-pyapi3.md`). `pyapi_calls.py` and `pyapi_shapes_calls.py`: 0 different, 0 missing.
