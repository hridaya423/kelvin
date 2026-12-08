# Gardening: scout brief

The user, 2026-12-08: clean the codebase of slop, bloat and weak structure, and keep only tests that prove their purpose ("i dont want it to feel complete slop cause that is what this codebase has started to become"). Scouts (Claude Sonnet 5.5) read one area and write work packages. Executors (Muse Ember 1.1) carry them out later, one package each; Claude Sonnet 5.5 reviews each result. Executors are capable but literal: a package must name files, items and the exact change, and how to verify it.

## Before you read code

1. Read `AGENTS.md` (porting rules, code rules, the "Verification" test bar) and rule 41 of `docs/briefs/lanes.md`.
2. Load the skills `ponytail`, `code-deslop` and `architect` with the Skill tool and apply them as your lenses.
3. Read-only: do not edit, build, run, commit or push. Use `git log`, `git grep`, `rg`, and reading.

## Hard limits on what a package may change

- Ported KiCad code keeps KiCad's behaviour, rounding, order and names (snake_case of KiCad's). Mirroring KiCad's structure is not bloat. No package changes any output, file Kelvin writes, or number.
- No package changes public behaviour of the MCP, CLI, plugin API or file formats.
- No new dependency. No new abstraction unless it removes demonstrated duplication.
- The comment rule stays (no comments except the port line, licence, `// Forced by ...`).

## What to find, in this order of value

1. **Tests that fail the bar** (AGENTS.md "Verification"): per test file, list each test to delete by name with its code (C1 gate repeat, C2 restates the code, C3 asserts that cannot fail, C4 repeats another test, C5 UI handler walkthrough), and each kept test with weak asserts that needs a stronger assert (say which). Then the helpers and fixtures that only deleted tests use. Where a file has more than 40 tests you may give the rule and the list of keepers instead of every cut.
2. **Dead code**: items with no caller (check with `git grep` across `crates/` and `xtask/`, and `#[allow(dead_code)]`), options nothing sets, code for a case no file or test shows.
3. **Duplication**: the same helper written twice or more (path helpers, mm/nm conversion, test scaffolds, JSON plumbing); name the one to keep and every copy.
4. **Over-engineering**: one-implementation traits, wrappers that only delegate, layers with one caller, config never changed (Kelvin's own code only; not ports).
5. **Slop**: defensive code against impossible states, swallowed errors (`let _ =` on a Result that matters, `.ok()` that hides a failure the user should see), copy-paste variants, names that narrate, `unwrap` on user input.
6. **Structure** (`architect`): files over 1,000 lines with a clean split, modules that import across the boundaries of the `AGENTS.md` layout table, logic in `crates/app` that belongs in the engine. List these as findings for the orchestrator; they become packages only when the change is mechanical.

## Output

Write `~/kelvin-build/gardening/<area>.md` (create the folder if missing). Contents:

- `## Summary`: lines read, tests in the area, tests to cut, lines removable (estimate), top 5 findings.
- `## Packages`: numbered `P<area>-01`, `P<area>-02`, ... Each package is one executor's job of about 300 to 1,500 changed lines, touching files no other package of your area touches. Each has: **Files**, **Change** (exact items by name: delete these tests/functions, merge X into Y, strengthen assert in test Z to `assert_eq!(...)`), **Keep** (what must not be touched), **Verify** (the cargo commands: `cargo check --workspace --all-targets` and the crate's tests, plus any gate named in `AGENTS.md` that covers the files), **Risk** (low/medium, why).
- `## For the orchestrator`: structural findings and anything that needs a decision, with evidence.

Every claim of "no caller", "duplicate" or "gate covers it" names the grep or the gate file you checked. Finish your whole area; do not stop at a sample.
