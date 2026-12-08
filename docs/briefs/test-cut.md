# Test cut

Starts when lanes ax-eff, ax-place and weird have merged their final heads into `v02`. Owner: one lane, `test-cut`, on `claude-sonnet-5-5`, worktree from `v02`, builds on the PC (`pc-sh test-cut`, `CARGO_TARGET_DIR=C:/kelvin-build/target-v02-test-cut`).

## Why

The user, 2026-12-08: "make sure if the test stays, it really proves its purpose. like i dont want it to feel complete slop". A reading of 299 random tests cut 30 % of the suite (60 % of `crates/app`, 15 % of `crates/engine`); the sample verdicts and the rubric are in `docs/progress/v02-orchestrator.md` (entry of 2026-12-08, test audit). The bar is the section "Verification" of `AGENTS.md` and rule 41 of `docs/briefs/lanes.md`.

## Work

1. Before: count the tests (`#[test]` in `crates/` and `xtask/`) and time `cargo test -p kelvin-app --bin kelvin-app` and `cargo test -p kelvin-engine --lib` on the PC.
2. File by file, `crates/app` first, then `crates/engine`, then the rest: read each test and keep it only if it meets the bar (bug pin, logic no gate reaches with an independent expectation, or a contract no gate checks). Delete the rest, and the helpers and fixtures that only they used. A kept test whose asserts are weak gets the assert that proves its purpose (an exact value, the full list), or goes.
3. Each kept test with no clear failure in its name: break the code it names with one changed line, see it fail, restore. A test that passes on the broken code is cut or rewritten.
4. `cargo xtask action-audit`: lists actions as present or absent; drop the `present without a test` verdict.
5. After each crate: `cargo check --workspace --all-targets`, that crate's tests green, and for the engine the gates `roundtrip`, `netlist-compare`, `erc-compare` and the DRC oracle unchanged from before the cut.
6. Check the result: draw 100 random kept tests, and for 20 of them break the code and see the test fail. More than 2 that still pass, or more than 5 of the 100 that fail the bar, sends the lane back to step 2 for that crate.

## Report

Tests before and after per crate, suite times before and after, gate numbers, the 100-test check with the 20 broken-code results, and the commits. Commit per crate with the noreply identity, no push.
