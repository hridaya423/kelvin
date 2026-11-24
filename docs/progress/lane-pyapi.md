# Lane pyapi

State at 2026-11-23 20:30: stopped by the user's order of 20:21. Nothing runs. All code on this branch compiled (`cargo build -p kelvin-cli --bin kelvin`, 20:00, build directory `C:/kelvin-build/target-pyapi`); the commit after it only changed fixture files.

## Row in work

Row 1 of `python C:/kelvin-build/next-rows.py pyapi`: `CONNECTIVITY_DATA`, `CN_DISJOINT_NET_ENTRY`, `PLOTTER`, `UTILS_STEP_MODEL` (class `PLOTTER` with its members). It is not closed: the row in `docs/parity/12-programs.md` still says `not started`; set it to `done` with the notes below when the gate is clean.
Rows 2 to 5 of the lane: per the orchestrator's message of 20:04, `FOOTPRINT`/`PAD`/`PADSTACK`/`ZONE` members went to lane pyapi2, `EDA_SHAPE`/`EDA_TEXT`/`PCB_SHAPE` members to lane pyapi3. Row 2 (`SHAPE_ARC`, `SHAPE_LINE_CHAIN_BASE`, `SHAPE_SIMPLE` and the missing members of `SHAPE_LINE_CHAIN` (51) and `SHAPE_POLY_SET` (81)) is not started; the plan is below.

## How a new member uses KelvinQuery (stable interface)

- Proto: `KelvinQuery { header, name, arguments (JSON text) }` and `KelvinQueryResponse { header, result (JSON text) }` in `crates/api/proto/board/board_commands.proto`.
- Handler: add an arm to `answer` in `crates/api/src/pcb/query.rs` (name string; `Arguments` reads integers, flags and items by uuid) that returns a `json!` value. The Python descriptor in `_kelvin.py` needs no change.
- Python: `board._flush()` then `board._session.query("connectivity.net_count", net=3)` returns the parsed JSON. Example: `CONNECTIVITY_DATA._ask` in `_connectivity.py`.
- Gate calls: each lane writes `xtask/fixtures/pcbnew/pyapi*_calls.py` (own file, own namespace through a copy of the globals); `cargo xtask pcbnew-compare --extra` and the full gate run every such file. This lane's file is `pyapi_calls.py`.

## Done

- `CONNECTIVITY_DATA` (41 members) and `CN_DISJOINT_NET_ENTRY` over `KelvinQuery`: Python `crates/api/python/pcbnew/_connectivity.py`, handler `crates/api/src/pcb/query.rs`, `BOARD.GetConnectivity()`. Names handled: `connectivity.connected_items`, `connected_tracks`, `connected_pads`, `net_count`, `node_count`, `pad_count`, `unconnected_count`, `is_connected_on_layer`, `dangling`, `zone_islands`. Members that KiCad cannot call from Python (a SWIG pointer argument) raise `TypeError` like KiCad.
- `PLOTTER` exported as an abstract class (`pcbnew.PLOTTER()` raises `AttributeError`), 26 new members (`_plotter_object.py`); new ops in `crates/engine/src/pcb/plot/script.rs`: `AddLineToHeader`, `ClearHeaderLinesList`, `Bookmark`, `HyperlinkBox`, `StartBlock`, `EndBlock`, `SetTextMode`, `SetSvgCoordinatesFormat`, `SetGerberCoordinatesFormat`, `SetViewport`, `ThickPoly`, `FlashPadCustom`, `PlotText`.
- `UTILS_STEP_MODEL`: stub only (`_structs.py`). `LoadSTEP` returns `None` for a missing or non-STEP file and an object for a STEP file; the box, `Translate`, `Scale` and `SaveSTEP` raise `NotImplementedError`. Reason: OpenCascade's bounding box depends on its triangulation (measured: the box of a resistor model changes by 1e-7 after `Translate`), and `SaveSTEP` into a missing folder crashes KiCad's own Python. The row closes with `unverified: UTILS_STEP_MODEL needs OpenCascade`.
- Fixture: `xtask/fixtures/pcbnew/pyapi_calls.py` (connectivity, plotter members on svg, ps, pdf, dxf and gerber, STEP), `extra_only.py` (prelude of `calls.py` found by markers, then every `pyapi*_calls.py`); `cargo xtask pcbnew-compare --extra` runs only these. xtask was not rebuilt after the `--extra` edit in `xtask/src/pcbnew_compare.rs`: build it before the first use (`cargo build -p xtask`).
- The build directory moved to `C:/kelvin-build/target-pyapi`. I started a delete of `D:/kelvin/build/target-pyapi` in the background (order A); check that the folder is gone.

## Gate numbers (last run 20:27, board `interf_u` only, `compare.py --calls extra_only.py`)

769 calls, 698 equal, 71 different, 0 missing. The 71:
- The oracle (KiCad's Python) hung at `plotter2.ps.Viewport` (`SetViewport` on a PostScript plotter) and was stopped by the limit of 420 s; all calls after it (ps from Viewport on, pdf, dxf, gbr, plotter class, STEP) show `only kelvin` (about 64 calls). Fix: find out why the oracle blocks (an assertion dialog in KiCad's debug code is the likely cause, as with `OpenFile`, which I removed from the calls) and leave that call out for the ps format, or call `SetViewport` only where it works. Then run again; the plotter, pdf, dxf, gbr and STEP calls are untested against the oracle.
- `plotter2.svg.PlotText` and `PlotTextItalicBold`: the oracle raises `TypeError`, the package raises `AttributeError`. The call in `pyapi_calls.py` passes `None` for font, metrics and data; check the SWIG signature of `PLOTTER.PlotText` with `pcbnew.PLOTTER.PlotText.__doc__` (through `C:/kelvin-build/kpy`) and fix the call or the member.
- `connectivity.dir`: the member lists differ in a few names (the diff is cut in the gate output: print both lists to see which names).
- Earlier run with connectivity calls only: 675 calls, 636 equal, 39 different; all 39 fixed (`GetConnectedPadsAndVias` now always raises `TypeError`, `GetRatsnestForNet` accepts `0..GetNetCount()`, `CN_DISJOINT_NET_ENTRY.a` returns a `BOARD_CONNECTED_ITEM` proxy).
- Only one board ran. The row needs the four boards (`interf_u`, `pic_programmer`, `StickHub`, `One-Air-Max`); run as a background task with `KELVIN_PCBNEW_ORACLE_CACHE=C:/kelvin-build/tmp-pyapi/oc` and `KELVIN_PCBNEW_LIMIT=420`, never in the foreground (it takes over 10 minutes).

## Next step

1. `cd` to the worktree, `git merge dev`.
2. Fix the three differences above, run the gate on `interf_u`, then on all four boards.
3. Set row 1 in `docs/parity/12-programs.md` (done, with `unverified: UTILS_STEP_MODEL needs OpenCascade`), run `cargo xtask comments`, commit.

## Plan for row 2 (not started)

Do not port `SHAPE_LINE_CHAIN` and `SHAPE_POLY_SET` into Python. The engine has complete ports (`crates/engine/src/geom/shape_arc.rs`, `shape_line_chain/`, `shape_poly_set/` with Clipper2). Delegate through `KelvinQuery` with state in the JSON: a chain is `{p: points, s: shapes, a: arcs [sx,sy,mx,my,ex,ey,w], c: closed, w: width}`, an arc is `[sx,sy,mx,my,ex,ey,w]`, a poly set is a list of polygons, each a list of chains. One query per class (`shape.arc`, `shape.chain`, `shape.poly_set`) with `{method, state, args}` returning `{state, result}`. Needs: `ShapeLineChain::from_state(points, shapes, arcs, closed, width)` in the engine (the fields are private); a stateless session (an empty board file for a script that builds shapes before it loads a board); a Python class per shape that keeps the state and calls the query. Keep `_outlines` of `SHAPE_POLY_SET` as `(chain, holes)` pairs: `_plotter_object._json` and the zone code read it. The member lists and SWIG signatures are in `C:/kelvin-build/tmp-pyapi/probe3.txt` (made with `kpy` from `__doc__` of each member); the names of the missing members are in `docs/progress/pcbnew-coverage.md`.

## For the orchestrator

- 2026-11-23 step 0: hook test gave result B; the orchestrator answered "go on" (20:04).
- Order A done: build directory `C:/kelvin-build/target-pyapi`, `dev` merged at 19:57 (conflict in `calls.py` resolved: dev's calls first, then the loop over `pyapi*_calls.py`).
- Oracle hang: a KiCad assertion (`plotter.cpp(81): assert "!m_outputFile" failed in OpenFile()`) blocks KiCad's Python on a dialog; a call that asserts in KiCad's debug code cannot be in a call file. `KELVIN_PCBNEW_LIMIT` (seconds) stops such a run.
