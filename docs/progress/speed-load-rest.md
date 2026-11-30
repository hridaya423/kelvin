# Speed item E4: the rest of the board load, small boards, render, DRC start burst, bench

Branch `speed/load-rest` from `dev` `b06e71f83` (2026-11-30). Build directory `D:/kelvin/build/target-speed-parse` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-parse/e4` (board copies with their project files in `e4/boards`, the 21 digest boards of `qa/data` and `demos` in `e4/tri`), run output `D:/kelvin/build/run-speed-parse/e4`. The binaries of the start commit are in `D:/kelvin/build/run-speed-parse/base`.

The machine was loaded during the whole item: 0 to 8 `rustc` and 0 to 5 `cargo` processes of other agents, and at times 100 % CPU from other programs (virtual machines, WSL). Each number below says what ran beside it. Single runs vary by 10 to 30 %, so every comparison is interleaved: before, after, before, after.

## Tools

- `e4/env.sh`: the environment of `.cargo/config.toml`, `comp` (counts `rustc` and `cargo`), `phases <xtask.exe> <board dir/name> <runs>` (prints the four phase timers of `bench-phases pcb`).
- `e4/dig.sh <xtask.exe> <tag>`: `connectivity-digest`, `triangulation-digest` and `triangulation-digest --unpartitioned` on the 6 bench boards and 21 boards of `qa/data` and `demos` (27 boards).
- `e4/gates.sh <steps>`: `comments`, `zones-digest` (all threads and `RAYON_NUM_THREADS=1`), `pcb-roundtrip`, `drc-compare`, `render3d-compare`, with the head's `perf` xtask copied to `run-speed-parse/e4/xtask-new.exe`.
- `e4/attrib.py <stderr file>`: puts each DRC provider's start and end (a temporary trace) beside the heap samples of `board_mem drc` (a temporary sampler line) and prints each provider's heap peak over its start, and which providers ran at the peak. The trace and the sampler line were temporary and are not committed.
- Stage timers: temporary `eprintln` lines behind an environment variable, removed before each commit.

## Decisions

- The temporary stage timers are the profile; no sampling profiler runs in session 0 without a change of the system's configuration.
- An optimization stays only when an interleaved measurement shows its gain. Two did not and were reverted (see "Tried and reverted").
