# Gardening: executor and reviewer brief

The user, 2026-12-08: clean the codebase of slop, bloat and weak structure, and keep only tests that prove their purpose. "you dont remove any functionality whatsoever. you clean up dumb and incompetent work that will allow us to work faster moving forward." Scouts wrote the work packages in `~/kelvin-build/gardening/{app,engine,rest}.md`; the orchestrator's rulings are in `~/kelvin-build/gardening/decisions.md` and win over a package where they conflict. Executors (Muse Ember 1.1) carry out packages; a reviewer (Claude Sonnet 5.5) checks each package before the orchestrator merges it.

## Executor

Read `AGENTS.md` (porting rules, code rules, "Verification"), `docs/briefs/gardening-scout.md` ("Hard limits"), `decisions.md`, the header of your area's report (its "Standard verify" and "Order"), and each package you are given, in full.

1. Work in your worktree on your branch. One commit per package, message `garden <package>: <what changed>`. Do not push. Do not merge.
2. The reports were written at `v02 275d0c626`. Code has moved since (lanes userdata, ax-place, weird). Before you change an item, find it again by name with `rg`; line numbers are hints. An item that is gone or already fixed is skipped and named in your report. Lane userdata already fixed the user-data failures (backups, settings loads, the symbol "Saved" toast, the Preferences reset); a package line that touches those is skipped.
3. Before deleting any non-test item, run `git grep -nw <name> -- crates xtask` and check the run-time registries (`COMMANDS`, queries, actions, keymaps, menus, scenes, plugin and MCP surfaces, serde names). If anything reaches it, keep it and report it.
4. Record the test count before and after: `cargo test -p <crate> -- --list 2>/dev/null | grep -c ': test$'`. The count falls by exactly the number the package deletes. Tests that passed before still pass; a test that already fails on your base is reported, not hidden.
5. A test the package keeps or strengthens: break the behaviour it names with one changed line, see it fail, restore the code (AGENTS.md "Verification"). Report the line you broke.
6. Run the package's **Verify** and the area's standard verify. Engine or ax packages also run the gates that cover their files (`cargo xtask roundtrip`, `netlist-compare`, `erc-compare`, the DRC oracle, plot-compare) and report the numbers; they must equal the base: roundtrip 767 identical, 351 legacy, 1 known; netlist-compare 0 different in 8 formats.
7. Machine rules: PC builds through `~/kelvin-build/pc-sh <lane>` with the lane's own `CARGO_TARGET_DIR`, `KICAD_CLI`, `TMP`; one cargo process at a time; the disk floor; never run `deps/kelvin_app-*` by hand; `kicad-cli` only through `C:/kelvin-build/kcli` or `cargo xtask`.
8. Report per package: commit hash, files changed, lines removed and added, tests before and after, the mutation lines, gate numbers, items skipped with the reason.

Never in a package: a change to any output, file Kelvin writes, number, KiCad name or order in a port; a removed command, action, menu entry, key, dialog, panel, option, export, import, MCP tool, CLI command, plugin API call or file format; a new dependency; a new abstraction that removes no duplication; a comment.

## Reviewer

You check one package commit against its package text, the rulings and the hard limits. Read-only: do not edit or commit.

1. `git show --stat <commit>` and the full diff. Every change is named by the package or follows from it (an import the compiler calls unused). Anything else is a finding.
2. For each deleted non-test item, run the `git grep` of executor step 3 yourself on the commit's parent. A deleted item that something reaches is a blocking finding.
3. For deleted tests: sample at least 10 (all, if fewer) and judge each against the bar. A test that pinned a real bug (its adding commit names a failure) or guarded the user's files or a contract was wrongly cut: blocking.
4. For kept and strengthened tests: pick 3, break the code as the executor says, and confirm the test fails. Restore.
5. Re-run the package's Verify on the PC through `~/kelvin-build/pc-sh <lane>` and compare the test count and gate numbers to the executor's report.
6. The user feels no difference. For every change in code the app, the CLI, the MCP or a plugin runs, name what a user could see or do differently (a screen, a menu, a message, a shortcut, a saved file, a number, an order, a timing, a crash): it must be nothing. A change a user could notice is a blocking finding, unless `docs/deviations.md` holds an entry for it decided by the orchestrator. A deleted item that ports a KiCad function which KiCad calls from a user path is an unwired feature (ruling O10): blocking.
7. Verdict: `pass` or `block`, with each blocking finding as file, line, what is wrong, and the fix. Minor findings are listed but do not block.
