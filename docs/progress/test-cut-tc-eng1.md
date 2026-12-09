# test-cut tc-eng1 (crate kelvin-engine, lane file engine1.tsv)

Baseline (v02 HEAD 10e46f52c, PC): `cargo test -p kelvin-engine --lib -- --list | grep -c ': test$'` = 3334.
After: 3134. Fall 200 = 47 nuked + (209 merged - 56 groups). SLOW-TIER tests still list (ignored).
All-targets form: 3469 before, 3251 after.

Actions applied: 93 SLOW-TIER (ignore = "release: ..."), 209 MERGE into 56 test functions
(one `cases` table per group; each row is (old test name, closure with the original body
verbatim); a failure re-panics as `case <old name>: <original message>`), 47 NUKE.

## Rescued NUKEs (4)

- `crates/engine/src/action/mod.rs::names_are_unique_and_well_formed` — only test reaching
  `Action::get_tool_name` (grep: no other test calls it); it panics on a malformed action name,
  so the discarded call is a real well-formedness assert over the ACTIONS registry, and the
  uniqueness assert guards the registry hotkey_store compares by name.
- `crates/engine/src/action/mod.rs::lookup_by_key_within_a_scope` — only test reaching
  `find_by_hot_key` and `default_bindings` (grep: no other caller in tests).
- `crates/engine/src/core/route_critic_tests.rs::crit_the_work_count_clock_does_not_outlive_an_autoroute` —
  pins a time limit: after `board.autoroute` a fresh `TimeLimit` must expire on wall-clock time;
  sole `TimeLimit` test in the crate (router/time_limit.rs has no tests).
- `crates/engine/src/core/project_import_settings_tests.rs::the_import_of_an_eagle_board_writes_no_view_into_the_local_settings` —
  sole test that an Eagle import writes no view into the imported project's local settings
  (user's settings file); other Eagle import tests assert net classes and footprint cache only.

## Merge method

Every group became one test named `<group>_cases` at the first member's site. Rows keep the
original body byte-for-byte (setup, inputs, expected values, asserts), re-indented into the
closure. Heterogeneous setups (stateful sequences, corpus loads, temp projects) are held by
the closure row; no case was dropped and no assert was rewritten. No group was kept apart.

## Verification

- Test count (`cargo test -p kelvin-engine --lib -- --list` on PC): 3334 before, 3134 after.
  Fall 200 = 47 nuked + (209 - 56) merged. All-targets form: 3469 before, 3251 after.
  (A first baseline read of 3610 was taken while a second cargo run shared the pipe;
  the recount at HEAD through a temporary worktree gave 3469. Source `#[test]` count
  in crates/engine/{src,tests}: 3439 at HEAD, 3239 after, fall exactly 200.)
- Full crate tests on PC: lib 3020 passed, 0 failed, 114 ignored; every other target ok.
- `cargo check --workspace --all-targets`: exit 0.
- xtask checks: test-bar 0, file-size 0, dup-fn 0, dead-pub 0, swallow 0, comments 0.
  Entries fixed for my files only: 9 stale test-bar entries removed, 2 added for the
  merged print tests (`crit_kept_world_nonet_cases`, `plane_pour_whole_cases`),
  file-size entry for pcb_tests.rs lowered 2323 -> 2318.
- Gates on PC: roundtrip 767 identical, 351 legacy, 1 failed (fakeboard, the known one);
  netlist-compare 0 different in every format. Product code untouched (verified: every
  diff hunk is inside #[cfg(test)] code or a test file), so gates match base by construction.
- Mutation probes: for 55 of 56 merged groups, one product line was broken, the merged
  test failed naming the expected case label, and the line was restored (calc batch,
  action batch, clipboard/cache/find/grid batch, and the remaining core and ax groups).
  `plane_pour_whole_cases` is the exception. Eight breaks were tried, each restored:
  (1) pours_of near() own-net flip, (2) poured.cut.is_empty() inversion,
  (3) cut filter `of(&is, net) > 0` inverted, (4) touched filter inverted,
  (5) breaches() early return, (6) signal_layers restricted to zone layers with the
  shared layers removed (verify also off), (7) signal_layers including zone layers with
  VIA_NEAR_END = 0 (verify also off), (8) all of (6) plus VIA_NEAR_END = 0.
  Every one left the test passing. The historical fixes are fa4c9fad8 (plane layers as
  second choice, no via near an end) and 3b50c8867 (pours_of in the verify); in this
  fixture the solver routes pad to pad on the plane layer and the gaps past the pads
  are wider than the zone minimum thickness, so the pour stays connected under every
  break above. The case body is verbatim and passes in the full suite.
