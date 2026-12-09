# Test cut lane tc-eng3

Base: v02 head 10e46f52c on branch t3/tc-eng3. Actions from `~/kelvin-build/gardening/audit/lanes/engine3.tsv`: 345 total (127 NUKE, 204 MERGE in 58 groups, 14 SLOW-TIER), all in crates/engine.

## Rescues (NUKE kept, 2)

- `boards_that_reach_the_coordinate_limits_load_and_save_without_a_panic` (crates/engine/tests/weird.rs): pins a crash. Its adding commit 05f12daf0 ("wrap as KiCad's 32-bit arithmetic does instead of panicking") names the panic it prevents; the test is also the only one reaching the tracks_and_vias and footprints limit files (the sibling exact-wrap test covers only spans_everything).
- `a_bus_alias_that_reaches_itself_expands_the_rest_of_its_members` (crates/engine/tests/weird_bus_alias.rs): pins a crash class. Its adding commit d0f4e0294 records the deviation where KiCad overflows its stack on a self-reaching bus alias; it is the only test in that file and the only reach into cycle expansion.

Not rescued: `an_inner_pool_thread_has_room_for_the_fills_of_every_zone_thread_nested_on_it` asserts nothing (eprintln only) and its sibling `a_panic_in_one_zone_reaches_the_caller_and_no_zone_that_reads_it_runs` pins the panic path from the same commit; the remaining NUKE dup claims were checked against existing tests/gates named in the lane file.

## Counts

- kelvin-engine tests before: 3469 (`cargo test -p kelvin-engine -- --list` on the base tree, PC)
- kelvin-engine tests after: 3198 (same command, PC, first regenerated tree; recount pending on final tree)
- Fall: 271 = 125 nukes + (204 − 58) merge reduction − 0 (rescues already excluded from the 125)
- SLOW-TIER: 14 tests gained `#[ignore = "release: ..."]` (2 rewrites of existing ignore reasons with the `release: ` prefix); they still count in `-- --list`.

## Merges kept apart

None. Every group became one test whose `cases` table holds each original body as a labelled case (bodies copied exactly, including multi-line string contents); a failing case re-panics with `{label}: {message}` so the failure names the original test. Two tests share the name `get_next_ref_des_for_units_integration` in different submodules of refdes_tracker/tests.rs and belong to different groups; the serialize-group case is the submodule copy whose body serializes, the sequence-group case is the other copy.

## Mutation lines

TBD

## Gates

TBD
