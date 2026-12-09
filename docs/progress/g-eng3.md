# g-eng3 gardening lane

Branch `t3/g-eng3` from v02 `3edb42aef`. Packages in order: Pengine-10, Pengine-11, Pengine-12, Pengine-13, Pengine-03. One commit per package.

## Baseline

- PC, base `3edb42aef`: `cargo test -p kelvin-engine --lib -- --list` = 3522 tests.
- `cargo te` on base: 3483 passed, 1 failed, 38 ignored, in 1736.65s under load from other lanes. The failure is pre-existing on the base: `core::route_run_tests::fuzz_autoroute_adds_no_violation_and_repeats`. Baseline te log warnings: 34 `warning` lines.

## Pengine-10 (probes in core and ax, one copy_dir)

Decisions:

- `crates/engine/src/core/sch_save_as.rs` copy_dir left in place: its body differs (flat copy of files only, no recursion), package says leave one that differs.
- `crates/engine/src/ax/tests/profile.rs` deleted with its `mod profile;` line per package (C3 timing probe, no assert).
- Deleted tests birth commits checked (`git log --diff-filter=A -S<name>`): engine_time and parallel_cluster born in `bb1f9cc32` "Speed: the engine part of an edit command"; corpus_runs born in `236eee805` (autoroute fixes commit, but the test is an ignored manual corpus probe, not the pin for those fixes); route_steps born in `c996d5627`; a_profile_of_one_edit born in `9b529a3dd`. None names a failure of the test itself.
- `route_run_tests.rs` helpers `corpus_boards` and `copy_project` deleted with the corpus probe (only caller).
- Shared `copy_dir` added to `test_ref.rs` with the `edit_speed_tests.rs` body (skips `~*` and `*.lck`); the save/checks/inspection/altium/sync copies had identical effect on the corpus dirs.
- Strengthened: `item_replace_that_gives_pads_new_uuids_then_a_snap` and `item_replace_that_swaps_two_pad_uuids_then_a_snap` now call `check(&engine, "after the snap")` after the snap, as neighbours do.
- Verify on PC: `cargo check --workspace --all-targets` exit 0, no warning in a touched file (170 warning lines workspace-wide, all in untouched files); `cargo te` 3483 passed, 0 failed, 29 ignored (listed 3512, exactly 10 under the 3522 baseline: 9 ignored probes + `route_steps_are_well_formed`; the baseline's one failure, the autoroute fuzz test, passed here); `cargo xtask comments` 0 forbidden.
- Mutation for the strengthened tests: removed the `table.still_holds(board, &ids).is_some()` guard in `BoardLineage::items` (`crates/engine/src/core/lookup_carry.rs`); both tests failed ("the carried item table differs from a fresh one"); restored, both pass.

## Pengine-11 (ERC and DRC tests that repeat the corpus gates)

- Pending.

## Pengine-12 (router tests and dead router items)

- Pending.

## Pengine-13 (remaining dead items)

- Pending.

## Pengine-03 (C-library style helpers)

- Pending.
