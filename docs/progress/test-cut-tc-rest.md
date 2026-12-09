# Test cut lane tc-rest

Base: v02 (10e46f52c). Branch: t3/tc-rest. Actions: 125 in render, plugins (none listed), ax, cli, api, xtask: 43 NUKE, 41 MERGE (12 groups), 41 SLOW-TIER.

## Done

- NUKE: 43 deleted. Test-only helper `flat_floor` in post_shader deleted with its emptied test module.
- SLOW-TIER: 41 tests got `#[ignore = "release: ..."]`; existing ignore reasons kept behind the `release: ` prefix (replay_t02, replay_t12, the_short_layer_path_agrees_on_corpus_boards, every_corpus_footprint).
- MERGE: 12 groups became 12 table tests: flip-items, hit-test (api); client-config-file, cli-line-json, do-delta (ax); pbr-classify, polygon-blocks, layer-item-disc, round-segment-3d, stamp_span, pin-layout-rotations (render); strip-models (xtask). do-delta spans three test modules in do_tool.rs; the merged test sits in `mod attack` with local `report`/`pairs` builders copied from the deleted helpers; `report` (mod tests) and `pairs` (mod attack2) deleted as unused.
- release-tests command: `cargo xtask release-tests` in `xtask/src/release_tests.rs`, one arm in main.rs. It walks crate module trees from lib/main/bin/test roots, finds `#[ignore = "release: ..."]` tests with full module paths, groups by package and target (`--lib`, `--bin <name>`, `--test <name>`), runs `cargo test -p <pkg> <target> -- --ignored --exact <names>`, prints one passed/failed line per crate, exits non-zero on any failure or unrun test. Unit tests cover release-found, plain/generator-ignore-not-found, inline-module prefix, result-line parsing and the tests/ target mapping. Rule 42 of docs/briefs/lanes.md and AGENTS.md Verification name the command.

## Rescues

None. Every NUKE body was read; the xtask oracle-transport duplicates were checked against the central tests in xtask/src/oracle_run.rs (run_oracle, run_oracle_writing, run_oracle_json, store_run exist with exit/timeout/missing/cut cases). No NUKE was the only test reaching its called code, pinned a crash/hang/safety rule, or guarded user files or an API surface.

## Counts

Expected fall per crate (nukes + merge members - groups): kelvin-render 35, kelvin-ax 18, kelvin-api 2, kelvin-cli 0, xtask 17. Cargo `--test -- --list` after counts on the PC: kelvin-render 117 (83 passed, 33 ignored), kelvin-ax 66 (65 passed, 1 ignored), kelvin-api 25 listed by the test run (19 + 5 passed, 1 ignored; `-- --list | grep -c` reported 0 for this crate both before and after, a list-output quirk, the run totals are the count), kelvin-cli 55 (42 + 4 passed, 9 ignored), xtask 75 (75 passed, includes the 5 new release-tests unit tests). Attribute counts at HEAD minus after counts match the expected falls (render 152 -> 117, ax 85 -> 67 lines by attribute grep against 66 listed, api 27 -> 25; xtask attribute-grep lines include fixture strings in test_bar.rs/swallow.rs). The pre-change `--list` baseline run for kelvin-render reported 0 and was stopped before finishing the other crates; the falls above are the arithmetic check.

## Mutation checks

One broken line per merged test, run on the PC, restored after. All 12 failed with their case label:

- render batch (one run, 6 failed): stamps `a.1.max` -> `a.1.min` in stamp_span; pbr metal return metallic 1.0 -> 0.0 in classify_part; polygon grid [1,1] -> [3,3] for the no-division case; layer disc t_top from bbox.max -> bbox.min; round segment t_hit = t_plane + 1.0; pins Up arm pos.x + side -> pos.x - side in number_info.
- ax batch: clients Zed servers "context_servers" -> "servers" (failed with label zed_gets_a_context_server); do delta `new_errors |= key.1 == "error"` -> `!=` (failed with label an_error_that_takes_the_place_of_another_of_its_rule_is_new); cli gerber precision `args.int("--precision") as i32 + 1` in crates/ax/src/cli/pcb.rs (failed with label gerbers_line_and_json_build_the_same_job). An engine plot_settings precision break was tried first and did not reach the job path; it was restored unused.
- api batch: hit result HtrHit/HtrNoHit swapped in crates/api/src/pcb/geometry.rs (failed with label .../the middle of the cell); flip apply condition `||` -> `&&` (failed with label flip_items_flips_a_pad_about_its_own_position_and_a_second_flip_restores_it: flipped once). A `drop(flipped)` break first did not reach the pad/group paths and was restored unused.
- xtask: strip_models keep predicate negated (failed with label strips_model_blocks).

## Gates

- `cargo check --workspace --all-targets` on the PC: pass (one transient os error 1450 on icu_segmenter_data, rerun clean). Unused-import and dead-helper warnings left by deletions in this lane's files were cleaned (emptied test modules removed in 19 files, printed_lean and weird_tests.rs deleted).
- Full tests on the PC: kelvin-api ok (19 + 5 passed), kelvin-cli ok (42 + 4 passed, 54.6 s bin suite), kelvin-ax ok (65 passed), kelvin-render ok (83 + 1 passed, 33 ignored), xtask ok (75 passed).
- xtask checks on the PC: test-bar 0 problems after removing one stale entry (page.rs sheet-variables test), file-size 0, dup-fn 0, dead-pub 0, swallow 0, comments 0.
- `cargo xtask release-tests` on the PC (this tree only, 41 tests): kelvin-ax 1 passed 0 failed, kelvin-render 33 passed 0 failed, kelvin-cli 5 passed 2 failed. The 2 cli failures are replay_t02 and replay_t12, which panic on the missing KELVIN_BENCH_RUN env var by design (`expect` in the test body, unchanged). With KELVIN_BENCH_RUN set to a scratch dir, replay_t12 passes and replay_t02 still fails at its handle assert (replay.rs:177) because it needs the seeded work root that docs/ax/bench-replay.sh prepares; both behaviours predate this lane (the tests were already ignored bench tests; only the ignore reason gained the `release: ` prefix). The command exited non-zero for that group, as specified.
