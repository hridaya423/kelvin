# Progress: the drag frame (stream `speed-drag-frame`, item A27)

Branch `speed/drag-frame` (from `dev` `60555b3d1`), worktree `t3-35aa4e82-b279f34d0d7a51c1`. Start 2026-11-30, time limit 4 hours. Board: jetson-agx-thor-baseboard (a fresh copy for each app run).

Build directory `C:/kelvin-build/target-speed-drag`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-drag` (my files in `a27/`).

## Tools (`C:/kelvin-build/tmp-speed-drag/a27/`)

- `b.sh <cargo args>`: the cargo guard (stops under 21 GB free on drive C, sets the build directory, `TMP`, `TEMP`, `KICAD_CLI`; 590 s limit). `blong.sh`: the same without the limit, for the cold build (the engine crate alone took more than 590 s with other builds beside).
- `probe.py`: temporary timers and a per-thread counting allocator (`kprobe <name> <ms> <allocations>`), never committed. `stats.py <log>`: p50/p95 per probe.
- Test `the_parts_of_a_drag_frame_on_jetson` (`crates/app/src/shell/tools/snap_drag_tests.rs`, ignored): drives the bench drag on jetson in the test program and prints the parts.

## State

- Cold perf build of the start commit is running.
