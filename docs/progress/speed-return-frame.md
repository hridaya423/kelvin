# Progress: the return frame, the install frames and the coverage target (stream `speed-return-frame`, item A43)

Branch `speed/return-frame` (from `dev` `c01596ea3`), worktree `t3-5448c89b-35ccea4858d8086b`. Start 2026-12-01 about 03:35 (local), time limit 6 hours. Board: jetson-agx-thor-baseboard from `C:/kelvin-build/bench/boards`, a fresh copy for each run.

Build directory `C:/kelvin-build/target-speed-drag`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-drag/a43`. Programs and run output under `D:/kelvin/build/run-return-frame`.

## Tools (`C:/kelvin-build/tmp-speed-drag/a43/`)

- `b.sh <cargo args>`: the cargo guard (21 GB floor, 590 s limit). `go.ps1 -tag <t> -cargs "<cargo args>"`: the same command as a detached process (`bd.sh`), log `log/<t>.log`, exit line `log/<t>.exit`. The app link takes more than 590 s under load.
- `probes.py <worktree>`: applies temporary timers (never committed). With `KPROBE=1` each timed part prints `kprobe <name> <ms>`; Rune's headless loop prints `kprobe f:update` and `kprobe f:frame <ms> t <ms>` at the end of each frame.
- `actions.py <adapter> <tag>`: A39's action script (open, drop U21, rotate, flip, undo, redo by the palette, lock, unlock, delete, undo, select a track, delete it); `WORK` sets the work folder.
- `parts.py <log> [min ms]`: the parts of each frame over the limit.

## State

Measuring the start program.
