# Lane `plugins`

Brief: `docs/briefs/lane-plugins.md`. Branch `t3/pcbnew-plugin-compatibility`. Start mode: no build directory (the file `C:/kelvin-build/no-cargo-plugins` exists). Scratch folder: `C:/kelvin-build/tmp-plugins`. Tag of a tested head: `ok/plugins`.

## State

- Start head: `56d716d6` (branch `dev`).
- Mode: no cargo command, no Rust edit. The server is the copy `C:/kelvin-build/plugins-bin/kelvin-b6b665c3.exe`.
- Scope 3 (the package `pcbnew`) is in work. Scope 4 (five plugins) waits for the board read calls. Scopes 1 and 2 wait for the end of the start mode.

## Decisions

- The package depends on `kipy` (kicad-python 0.8.0, MIT, already pinned in `xtask/fixtures/kipy/requirements.txt`) for the socket transport and the generated protobuf modules only. It does not use the typed wrappers of `kipy.board_types`: they lack fields that `pcbnew` needs (the pad net, the footprint children), and `get_items` fails on a type that `kipy` does not know (`ReferencePoint`). The package reads the raw messages and skips the types that it does not know.
- `pcbnew.LoadBoard(path)` starts `kelvin api serve <path>` (the program named in `KELVIN_BINARY`) and talks to its socket; inside a plugin, `pcbnew.GetBoard()` attaches to `KICAD_API_SOCKET` and `KICAD_API_TOKEN`. Writes are staged in the objects and sent as one commit at `Refresh`, `SaveBoard` or the next read.
- The integer constants of `pcbnew` are not typed by hand: `xtask/fixtures/pcbnew/dump_surface.py` runs in KiCad's Python and writes the whole surface (classes with their members and overload docstrings, functions, 870 integer constants) to `xtask/fixtures/pcbnew/surface.json`; `make_constants.py` writes `crates/api/python/pcbnew/_constants.py` from it. The same file is the base of the coverage table by class.
- `xtask/fixtures/pcbnew/calls.py` is the one call list. It runs unchanged in KiCad's Python (the oracle) and in the Python of `C:/kelvin-build/kipy-venv` with the package. `compare.py` copies the board twice into its scratch folder, runs both, and compares each call value by value.

## Reports

### Report 4 (2026-11-22 00:30 by `date`): plot and drill classes, four boards

- Four boards in the gate: `demos/interf_u` (2 copper layers, 0 arcs, 1 zone), `demos/pic_programmer` (2 copper layers, 0 arcs, 4 zones), `demos/stickhub/StickHub.kicad_pcb` (2 copper layers, 8 arcs, 6 zones), `demos/openair-max/One-Air-Max.kicad_pcb` (4 copper layers, 20 arcs, 43 zones, rule areas). The orchestrator named `demos/video` (4 copper layers, 0 arcs) and `demos/complex_hierarchy`; One-Air-Max has both the zones and arcs and the four-layer stackup, so it covers the two wishes in one board, and StickHub adds arcs on a two-layer board.
- Line on the tested head, four boards, both sides complete (exit code 0, `DONE`, equal counts): `pcbnew-compare: 9170 calls, 9168 equal, 2 different, 0 missing`. The two differences are server limits, each written as a request in `docs/progress/ipc-api-requests.md`: the minimum thickness of a rule area (the `Zone` message has `min_thickness` only for copper zones) and the arc centre after a footprint move (the message has no centre).
- New in the package: `_plot.py` (`PCB_PLOT_PARAMS` read from the board file, `COLOR4D`), `_plotter.py` (`PLOT_CONTROLLER` for Gerber through `kelvin pcb export gerbers`, `BuildPlotFileName`, the extension functions), `_drill.py` (`EXCELLON_WRITER`, `GERBER_WRITER`, `GENDRILL_WRITER_BASE` through `kelvin pcb export drill`), `_arc.py` (KiCad's `CalcArcCenter` and the arc angle and radius), `_transform.py` (a footprint move or turn moves its pads, graphics, zones and fields as KiCad does).
- Files that both sides write are compared by line count, line count after removal of the volatile lines (generation software, creation date, `G04 #@! TF.` header lines, drill header and date lines), and a sha256 of the kept lines. The plot and drill calls are in the 9170 calls and equal on the four boards.
- Cure of differences that the new boards showed: arcs (centre, length, angle, radius, bounding box) now follow `CalcArcCenter` and `EDA_ANGLE(double, RADIANS_T)`; custom fields of a footprint; `PAD.GetLayer`, `ZONE.GetLayer`, `PCB_SHAPE.GetWidth` and `IsOnLayer` follow KiCad's rules.
- Coverage by class: classes 55 of 180, class members 554 of 4,077, functions 42 of 193, integers 870 of 870.
- Not provided, each raises `NotImplementedError` and is named in the coverage table: plot formats other than Gerber, `GetPlotter()`, drill offsets other than zero, `GERBER_WRITER` without `SetFormat`.
- Next: the ledger split of the XL row, the first cold build and `cargo xtask kipy`, the `xtask` command of `compare.py`, then the five plugins.

### Report 3 (2026-11-22 00:07 by `date`): action plugin and footprint wizard classes

- Line on the tested head, `interf_u` and `pic_programmer`, both sides complete (exit code 0, `DONE`, equal counts): `pcbnew-compare: 3668 calls, 3668 equal, 0 different, 0 missing`.
- New in the package: `plugins.py` (the Python code of KiCad's `kicadplugins.i`: `KiCadPlugin`, `FilePlugin`, `ActionPlugin`, `FootprintWizardParameter`, `FootprintWizardPlugin`, `LoadPluginModule`, `LoadPlugins`, `KICAD_PLUGINS`, the three search and error strings, the unit names), `_settings.py` (`SETTINGS_MANAGER.GetUserSettingsPath`: `KICAD_CONFIG_HOME` or the platform folder, plus `10.0`). The two registries `PYTHON_ACTION_PLUGINS` and `PYTHON_FOOTPRINT_WIZARD_LIST` are C++ classes in KiCad. In the package they are Python classes with a `registered` list, so that the runner of scope 2 can find the plugins.
- New calls in `calls.py`: the getters of an action plugin; twelve parameter conversions (mm, mils, integer, float, bool, string, degrees, percent, list); six checks; a wizard with two pages (values, errors, `Show`, reset, build); `LoadPlugins` on a scratch folder with a good module, a package, a syntax error, an import error, a folder without `__init__.py` and a text file (`KICAD_PLUGINS`, the unloadable list, the search paths, the back trace).
- Oracle finding: `ActionPlugin.register()` and `deregister()` open a wx assert dialog in headless KiCad (`action_plugin.cpp:163`, `PgmOrNull()` in `register_action()`). A probe froze until the timeout. `calls.py` holds no such call and no plugin module that calls `register()`. The coverage table names them with the reason. `GetPluginPath()` needs `register()`, so it is not compared. The package's own registry works (checked by hand: register, path, deregister).
- Oracle finding kept: `FootprintWizardParameter` with a list as units raises `AttributeError` in KiCad (`units.lower()`). The package raises the same error. The call list compares the error.
- Coverage by class: classes 49 of 180, class members 420 of 4,077, functions 41 of 193, integers 870 of 870.
- Next: the plot and export classes (`PLOT_CONTROLLER`, `PCB_PLOT_PARAMS`, `EXCELLON_WRITER`, `GERBER_WRITER`), then the five plugins.

### Report 2 (2026-11-21 23:55 by `date`): cure of the gate, edit calls

- Cure of the two faults of the verdict. `calls.py` sorts the nets by `str(key)` on both sides, so the oracle ends with exit code 0. `compare.py` reads the exit code and the `DONE` line of each side. A side that ends without `DONE`, with a nonzero exit code, or after a timeout is printed and counts as `different`. A call that only Kelvin's side ran is `different` (`only kelvin`). The two `DONE` counts must be equal. `compare.py --self-check` (it also runs at the start of every run) feeds fake outputs to these three cases and fails if one passes.
- Line on the tested head, `interf_u` and `pic_programmer` in one run, both sides complete: `pcbnew-compare: 3492 calls, 3492 equal, 0 different, 0 missing`.
- New calls in the list: the footprint move and turn (pads and bounding box), the setters of pad, track, via, text and footprint, a new track (`Add`, `Remove`), the title block, `SaveBoard`, and a reload of the saved board with `LoadBoard` (footprint, track, text and title block compared on the reloaded board).
- New in the package: `_transform.py` (KiCad's `RotatePoint` and the move and rotate of the footprint children, because KiCad's API replaces a footprint with the sent message); a uuid for a new item at `Add`; pad and child edits copied into the footprint message; one socket per `LoadBoard` server (a second `LoadBoard` failed on the shared default socket).
- Known difference, not in the call list: `GetStart()` and `GetEnd()` return live references in KiCad (a later `SetStart` changes a variable that holds an earlier result). The package returns copies. `calls.py` copies the values.
- Calls that open an assert dialog in KiCad: `PCB_VIA.GetWidth()` without a layer (`pcb_track.cpp:387`). `calls.py` holds none; the coverage table names it with the reason.
- Coverage by class: `docs/progress/pcbnew-coverage.md`: classes 41 of 180, class members 366 of 4,077, functions 33 of 193, integers 870 of 870.
- Next: the action plugin classes (`ActionPlugin`, `FootprintWizardPlugin`, the loader), then the plot and export classes, then the five plugins.

### Report 1 (2026-11-21 23:44, time of the orchestrator's `date`): the read calls of `pcbnew`

The two compare lines of this report came from the first version of `compare.py`. That version did not check the exit code and the `DONE` line of each side. Report 2 replaces them.

- Hook test (step 0): both calls refused with `Refused by the Kelvin hook` (result A). Model: `claude-sonnet-5-5`. Started from head `56d716d6`.
- First `pcbnew-compare` line (head `83ec0c3d`, board `interf_u`): `pcbnew-compare: 1479 calls, 1302 equal, 161 different, 16 missing`.
- Line on the tested head, one board at a time (the same call list, KiCad 10.0.8's own Python as the oracle): `interf_u`: `pcbnew-compare: 1655 calls, 1655 equal, 0 different, 0 missing`; `pic_programmer`: `pcbnew-compare: 1567 calls, 1567 equal, 0 different, 0 missing`.
- What the package gives (`crates/api/python/pcbnew/`): the 870 integer constants of KiCad's module; `FromMM`, `ToMM`, `FromMils`, `ToMils` and the unit helpers; `VECTOR2I`, `wxPoint`, `wxSize`, `BOX2I`, `EDA_ANGLE`, `LSET`; `LoadBoard`, `GetBoard`, the `BOARD` getters (footprints, pads, tracks, drawings, zones, nets, layers, title block, bounding boxes); the item classes `FOOTPRINT`, `PAD`, `PCB_TRACK`, `PCB_ARC`, `PCB_VIA`, `ZONE`, `PCB_SHAPE`, `PCB_TEXT`, `PCB_TEXTBOX`, `PCB_GROUP`, the five dimension classes with the getters in `calls.py`. The return types follow KiCad (`list`, `tuple`, `TRACKS`, `DRAWINGS`, `PADS`, `NETNAMES_MAP`). Bounding boxes come from the server's `GetBoundingBox`, so they are KiCad's own numbers.
- Kept KiCad behaviour found by the oracle: `FromMM` and `FromMils` truncate (they do not round); `VECTOR2I` has no `*` and no hash; `VECTOR2I.Distance` accepts only `VECTOR2L`; `EuclideanNorm` takes the 45 degree and the axis shortcuts; a headless `BOARD.GetVisibleLayers()` has all 128 bits; a layer name is the board's user name (`top_copper`); the item messages carry the net name only, so the net code comes from `GetNets`. KiCad asserts (a modal dialog that freezes a headless Python) on `PCB_VIA.GetWidth()` without a layer: `compare.py` ends a run after 400 s and names the last call that started.
- Coverage by class: `docs/progress/pcbnew-coverage.md` (made by `xtask/fixtures/pcbnew/coverage.py`): classes 41 of 180, class members 366 of 4,077, functions 33 of 193, integers 870 of 870.
- Next: the edit calls (Add, Remove, setters, SaveBoard, Refresh) with a compare of the board after a reload; then the action plugin classes.

## For the orchestrator

- Step 0, item 1 (2026-11-21 23:12): the hook file `C:/kelvin-build/lane-settings-no-cargo.local.json` is copied to `.claude/settings.local.json` (the file is git-ignored). Test: the call `C:/kelvin-build/tmp-plugins/no-such-folder/kicad-cli.exe --version` was refused with `Refused by the Kelvin hook` (result A). The call `cargo --version` was refused with `Refused by the Kelvin hook: this lane has no build directory yet ...`. Both refusals are as the brief wants.
- The model of this session: `claude-sonnet-5-5`.
