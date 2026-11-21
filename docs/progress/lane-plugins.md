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

## For the orchestrator

- Step 0, item 1 (2026-11-21 23:12): the hook file `C:/kelvin-build/lane-settings-no-cargo.local.json` is copied to `.claude/settings.local.json` (the file is git-ignored). Test: the call `C:/kelvin-build/tmp-plugins/no-such-folder/kicad-cli.exe --version` was refused with `Refused by the Kelvin hook` (result A). The call `cargo --version` was refused with `Refused by the Kelvin hook: this lane has no build directory yet ...`. Both refusals are as the brief wants.
- The model of this session: `claude-sonnet-5-5`.
