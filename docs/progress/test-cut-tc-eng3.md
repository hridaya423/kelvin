# Test cut lane tc-eng3

Base: v02 head 10e46f52c on branch t3/tc-eng3. Actions from `~/kelvin-build/gardening/audit/lanes/engine3.tsv`: 345 total (127 NUKE, 204 MERGE in 58 groups, 14 SLOW-TIER), all in crates/engine.

## Rescues (NUKE kept, 2)

- `boards_that_reach_the_coordinate_limits_load_and_save_without_a_panic` (crates/engine/tests/weird.rs): pins a crash. Its adding commit 05f12daf0 ("wrap as KiCad's 32-bit arithmetic does instead of panicking") names the panic it prevents; the test is also the only one reaching the tracks_and_vias and footprints limit files (the sibling exact-wrap test covers only spans_everything).
- `a_bus_alias_that_reaches_itself_expands_the_rest_of_its_members` (crates/engine/tests/weird_bus_alias.rs): pins a crash class. Its adding commit d0f4e0294 records the deviation where KiCad overflows its stack on a self-reaching bus alias; it is the only test in that file and the only reach into cycle expansion.

Not rescued: `an_inner_pool_thread_has_room_for_the_fills_of_every_zone_thread_nested_on_it` asserts nothing (eprintln only) and its sibling `a_panic_in_one_zone_reaches_the_caller_and_no_zone_that_reads_it_runs` pins the panic path from the same commit; the remaining NUKE dup claims were checked against existing tests/gates named in the lane file.

## Counts

- kelvin-engine tests before: 3469 (`cargo test -p kelvin-engine -- --list` on the base tree, PC)
- kelvin-engine tests after: 3198 (same command, PC, regenerated final tree)
- Fall: 271 = 125 nukes + (204 − 58) merge reduction − 0 (rescues already excluded from the 125)
- SLOW-TIER: 14 tests gained `#[ignore = "release: ..."]` (2 rewrites of existing ignore reasons with the `release: ` prefix); they still count in `-- --list`.

## Merges kept apart

None. Every group became one test whose `cases` table holds each original body as a labelled case (bodies copied exactly, including multi-line string contents); a failing case re-panics with `{label}: {message}` so the failure names the original test. Two tests share the name `get_next_ref_des_for_units_integration` in different submodules of refdes_tracker/tests.rs and belong to different groups; the serialize-group case is the submodule copy whose body serializes, the sequence-group case is the other copy.

## Mutation lines

Each mutation was applied alone, the named merged test was run on the PC and failed with the case label in its re-panic message, then the product line was restored (`git checkout --`) and the test passed again:

- `net_display_name_cases`: `crates/engine/src/pcb/netinfo.rs` in `short_netname`, `netname.rsplit('/').next().unwrap_or(netname)` replaced by `netname`. Failed with label `a_short_name_that_one_net_has_is_its_display_name`.
- `pwl_generation_cases`: `crates/engine/src/sim/value.rs` mega branch, `(if si { "M" } else { "Meg" }, 6)` changed to `(if si { "M" } else { "M" }, 6)`. Failed with label `pwl_mega_prefix` ("1Meg" not in output). (An earlier attempt mutating `PFX_MEGA` in `sim/spice_value.rs` did not fail the test, because PWL item lines do not take that path; that line was restored unchanged.)
- `inline_skew_rule_cases`: `crates/engine/src/pcb/drc/matched_length.rs` in `check_skews_impl`, `skew.abs() < value.min()` changed to `skew.abs() > value.min()`. Failed with label `skew_minimum_not_tested_against_reference_net`.

The first generated tree had a re-indentation bug: merged bodies were re-indented by line, which also shifted the contents of multi-line string literals. Two merged tests failed on it (`idf_export_model_cases`, `library_table_write_cases`). The tree was regenerated from the base with a string-aware re-indent (lines inside a string literal keep their exact bytes), after which both tests pass and the full suite is green.

## Gates

- `cargo check --workspace --all-targets` (PC): exit 0 on the final tree.
- `cargo test -p kelvin-engine --lib --tests` (PC): 3157 passed, 0 failed, 41 ignored (lib plus all 17 integration binaries; 3157 + 41 = 3198 listed tests).
- `cargo xtask test-bar`: 0 problems (after renaming the three merged drive-literal entries to their merged test names and removing nine stale entries: two nuked tests, one start_wizard duplicate, three dp_gateways no-assert entries whose merged test now asserts through its cases, and the merged members' stale keys).
- `cargo xtask file-size`: 0 problems (tests_zone_filler.rs entry removed; the file now has 407 lines).
- `cargo xtask dup-fn`: 0 problems. `cargo xtask dead-pub`: 0 problems. `cargo xtask swallow`: 0 problems. `cargo xtask comments`: 0 forbidden in 0 files.
- Oracle gates (roundtrip, drc-compare and friends) not run: the diff touches only `#[cfg(test)]` modules, test files under `crates/engine/tests/`, `xtask/checks/*.txt` entries and this progress file; no product code changed (verified by hunk locations and the inventory check).
