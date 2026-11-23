# Lane pyapi

## For the orchestrator

- 2026-11-23 step 0: hook test gave result B (the call failed with "no such file", not refused). The settings file was copied after the session started, so the hook may load only at the next start. I type no path of a KiCad program in a shell until the orchestrator answers.
- 2026-11-23 19:55 orders A and B received: build directory is `C:/kelvin-build/target-pyapi` from now; work until 05:00 on 2026-11-24; commit at least every 30 minutes.
- Decision (no question asked): `UTILS_STEP_MODEL` stays a documented remainder. `LoadSTEP` returns `None` for a missing or non-STEP file and an object for a STEP file; the box, `Translate`, `Scale` and `SaveSTEP` raise `NotImplementedError`. Reason: the bounding box of KiCad's OpenCascade shape depends on its triangulation (measured: the box of a resistor model grows by 1e-7 after `Translate`), and `SaveSTEP` to a missing folder crashes KiCad's own Python (segmentation fault). Row 1 closes with an `unverified: ` note for this class.

## How a new member uses KelvinQuery (stable interface)

- Proto: `KelvinQuery { header, name, arguments (JSON text) }` and `KelvinQueryResponse { header, result (JSON text) }` in `crates/api/proto/board/board_commands.proto`.
- Handler: add an arm to `answer` in `crates/api/src/pcb/query.rs` (name string, `Arguments` reads integers, flags and items by uuid) that returns a `json!` value; the Python descriptor in `_kelvin.py` needs no change.
- Python: `board._flush()` then `board._session.query("connectivity.net_count", net=3)` returns the parsed JSON. Example: `CONNECTIVITY_DATA._ask` in `_connectivity.py`.
- Gate calls: each lane writes `xtask/fixtures/pcbnew/pyapi*_calls.py` (own file, own namespace); `cargo xtask pcbnew-compare --extra` and the full gate run every such file.

## Done

- Row 1, part 1 (uncommitted until the next commit): `CONNECTIVITY_DATA` and `CN_DISJOINT_NET_ENTRY` over a generic named JSON query `KelvinQuery` (proto `board_commands.proto`, handler `crates/api/src/pcb/query.rs`, descriptor in `_kelvin.py`, `Session.query`). Python in `_connectivity.py`; `BOARD.GetConnectivity()`.
- Row 1, part 2: `PLOTTER` exported (abstract constructor), 26 new members, new ops in `crates/engine/src/pcb/plot/script.rs`.
- Fixture: `xtask/fixtures/pcbnew/extra_calls.py` (connectivity, plotter members on five formats, STEP) and `extra_only.py`; `cargo xtask pcbnew-compare --extra` runs only these.

## Gate numbers

- First run on `interf_u`, connectivity only: 675 calls, 636 equal, 39 different. The 39 were `GetConnectedPadsAndVias` (oracle raises `TypeError`), `GetRatsnestForNet` at the highest net code, and the type name of `CN_DISJOINT_NET_ENTRY.a`. All three fixed; not yet re-run.
- Plotter and STEP calls: not yet run.

## Remains

- Re-run `compare.py --calls extra_only.py` on the four boards (a run on one board takes more than 9 minutes: run it as a background task with the oracle cache `KELVIN_PCBNEW_ORACLE_CACHE=C:/kelvin-build/tmp-pyapi/oc`).
- Fix the differences, set row 1 in `docs/parity/12-programs.md`, run `cargo xtask comments`.
- Rows 2 to 5: `python C:/kelvin-build/next-rows.py pyapi`.

Rows: `python C:/kelvin-build/next-rows.py pyapi`.
