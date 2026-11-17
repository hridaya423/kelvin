# router-tuning stream

Branch `t3/router-diff-pair-tuning`. Owns the diff-pair and tuning files in `crates/engine/src/router/`, `crates/engine/src/pcb/length_delay/`, and this file.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-router-tuning TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp cargo test -p kelvin-engine -j 4`.

## Status

Started. Part 1 (independent of `router-placers`) in progress.

## Done

Nothing yet.

## Remaining

- Part 1: `pns_diff_pair`, `pns_meander`, `pns_topology_dp`, `pns_optimizer_dp`, `pcb/length_delay`.
- Part 2: the placers, after `router-placers` merges into `dev`.
