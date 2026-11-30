# Progress: the frame of an edit, part 2 (stream `speed-edit-frame-2`, item A20)

Branch `speed/edit-frame-2` (from `dev` `52aab4c44`), worktree `t3-7767a27a-587b0b997f742fc8`. Build directory `C:/kelvin-build/target-speed-ui` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-ui`. Board: jetson-agx-thor-baseboard, a fresh copy for each run.

Programs: "before" is a `perf` build of `52aab4c44` (`C:/kelvin-build/tmp-speed-ui/a20-before/kelvin-app.exe`).

## Tools

- A13's `tools/actions.py`, A12's `tools/snaps.py` and `tools/kprobe.py`, A16's `tools/a16-compare.py`.
- `tools/a20-cargo.sh <cargo args>`: A16's wrapper for this worktree (stops under 21 GB free on drive C).
- `tools/a20-probes.py [undo]`: applies or removes the temporary timers (`kprobe` lines on stderr). Never committed.

## Decisions

- **The ratsnest after a commit** (`Design::recalculate_ratsnest`): the net propagation stays in the commit, because its net changes go into the commit's undo record. The rest (cluster search for the ratsnest, the nets' node lists, the triangulation and spanning tree of each dirty net) runs on a thread `kelvin-ratsnest` that owns the `ConnectivityData` and reads the board snapshot (`Arc<Board>`) of the commit. `Design` holds the connectivity in a `LiveConnectivity` (`OnceLock` plus the thread handle); every read (`Design::connectivity`) and every write (`live`, `board_and_connectivity_mut`, the next commit) waits for the thread first. Nothing changes the board or the connectivity between the commit and that wait, so the result is the one of the in-line computation by construction. Only the app turns it on (`Engine::set_ratsnest_later`); the CLI, MCP and the tests keep the in-line computation. The app shows the lines of its rebuild thread (A13), as before; no second computation of the shown lines was added.
- **The board lists**: `tracks`, `zones` and `drawings` are `Shared<Vec<_>>` (one shared vector each), not `Vec<Shared<_>>`: about 5 changed sites against about 100 for zones alone, and the batch loops keep contiguous memory. A footprint edit copies none of these lists; a track edit copies the track vector, a zone edit the zone vector.
- **Schematic sheets**: `LoadedScreen::screen` is `Shared<Screen>`, so the explicit Save hands the save thread pointers in place of 20 sheet copies.
