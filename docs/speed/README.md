# Speed scoreboard

- Command (one line, from the repository root): `TMP=C:/kelvin-build/tmp-bench TEMP=C:/kelvin-build/tmp-bench CARGO_TARGET_DIR=C:/kelvin-build/target-bench sh -c 'cargo build --profile perf -p kelvin-cli -p xtask && cargo xtask bench'`. It writes `scoreboard.md` and `scoreboard.json` in this folder. The bench refuses to run when `target-bench/perf/kelvin.exe` or `perf/xtask.exe` is absent or older than the last commit of its sources.
- Boards: `C:/kelvin-build/bench/boards/<name>`, copied once from `D:/kelvin/ref/kicad/demos` (a folder with `.bench-copy-complete` is not copied again). Program: `xtask/src/bench.rs`; KiCad's phase timers: `xtask/fixtures/bench/pcbnew_phases.py`.
- Small cut: `cargo xtask bench --board pic_programmer --job "pcb drc" --runs 1`. `--job` and `--board` match a part of the name; `--job phase` runs only the phase rows; `--timeout SECONDS` (default 600). A cut writes to `$TMP/scoreboard.md`, not to this folder.
- A whole run takes longer than 600 s. Run it outside cargo when a time limit applies: `sh xtask/fixtures/bench/run-bench.sh` sets the environment of `.cargo/config.toml` and starts `target-bench/debug/xtask.exe bench`.
