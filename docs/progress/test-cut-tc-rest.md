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

Expected fall per crate (nukes + merge members - groups): kelvin-render 35, kelvin-ax 18, kelvin-api 2, kelvin-cli 0, xtask 17. Cargo --list numbers before and after: pending PC runs.

## Mutation checks

Pending PC runs (one broken line per merged test, restored after).

## Gates

Pending: cargo check --workspace --all-targets, full tests of kelvin-render, kelvin-ax, kelvin-api, kelvin-cli, xtask on the PC; xtask checks test-bar, file-size, dup-fn, dead-pub, swallow, comments with allow-list entries fixed for this lane's files only.
