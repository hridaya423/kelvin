# Progress: the undo frame and edits during a rebuild (stream `speed-undo-frame`, item A31)

Branch `speed/undo-frame` (from `dev` `dc5e92dfa`), worktree `t3-e21009e3-1c33204a92608528`. Start 2026-11-30, time limit 4 hours. Board: jetson-agx-thor-baseboard, copied from `C:/kelvin-build/bench/boards` for each run.

Build directory `C:/kelvin-build/target-speed-undo`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-undo` (my files in `a31/`).

## Tools (`C:/kelvin-build/tmp-speed-undo/a31/`)

- `b.sh <cargo args>`: the cargo guard (stops under 21 GB free on drive C, prints the cargo and rustc counts, sets the build directory, `TMP`, `TEMP` and `KICAD_CLI`; `TL` sets the time limit, default 590 s). `bb.sh`: the app and the two render examples in one build.
- `crates.sh`: lists my running rustc processes by crate.

## Plan

1. Pick geometry kept across an edit that changes the item lists (delete, undo of a delete): the entries of the untouched footprints, drawings and zones move to their new indexes; the fill thread then computes only the new items.
2. An edit while a background rebuild runs does not wait for it: the change waits beside the running rebuild and starts from its result when it arrives.
3. Kept shapes of a deleted footprint for its undo (if time allows).

## State

Cold build of the start commit running.
