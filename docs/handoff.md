# Kelvin: handoff after the gardening of 2026-12-09

The handoff before this one (the stop of 2026-11-23 and the speed phase): `git show 270597329:docs/handoff.md`. The project: `AGENTS.md`. The full log of this phase: `docs/progress/v02-orchestrator.md` (entries of 2026-12-08 and 2026-12-09).

## 1. State

- Branch `v02`; the code was verified at `270597329` (section 4). The main checkout is `~/Honey/kelvin` on the MacBook. `origin/main` on GitHub is pushed to the same commit as a fast-forward (section 4). Never push the remotes `pc`, `mini` or `backup/pre-author-rewrite`. Commits are authored as GitHub user `hridaya423` (`-c user.name="Hridya Agrawal" -c user.email=66767013+hridaya423@users.noreply.github.com`).
- The gardening is finished: the test cut and two slop lanes are merged. The user stopped the last two lanes (C1, C2) on 2026-12-09 20:25 ("i dont need them. just stop and discard them"). Nothing of them is on `v02`.
- Build caches were cleaned on the user's order on all three machines on 2026-12-09 20:35 (the numbers are in the progress log). The final verification of section 4 then rebuilt `C:/kelvin-build/target-v02-v02m` on the PC from cold.

## 2. What the gardening did

The user's limits, word for word: "you dont remove any functionality whatsoever. you clean up dumb and incompetent work"; "absolutely 0 change for the user-facing part"; KiCad features stay in the code even when nothing calls them yet ("no u dont need to wire them. ill do it later").

The audit: `~/kelvin-build/gardening/audit/` (`final.tsv` holds the verdict of each of the 5,511 tests: NUKE 794, MERGE 898 in 234 groups, release run 222; `calibration.md` holds the Sonnet calibration of Ember's verdicts). The rulings that every lane followed: `~/kelvin-build/gardening/decisions.md` (O1 to O10). The review method: `~/kelvin-build/gardening/tasks/orchestrator-review.md`. Each lane's review log: `~/kelvin-build/gardening/reviews/<lane>-pc.log`.

Merged lanes, each with its numbers in its merge commit on `v02` (`git log --first-parent 10e46f52c..v02`):

| Lane | Merge | What |
| --- | --- | --- |
| tc-app2 | `941d5356e` | app tests: 246 deleted, 44 merged into 16, 42 to the release run |
| tc-app1 | `cb0561350` | app tests: 287 deleted, 63 merged into 19, 22 to the release run |
| tc-rest | `07b185fc5` | render, ax, api, cli, xtask tests: 43 deleted, 41 merged into 12, 41 to the release run; `cargo xtask release-tests` |
| slop-a | `242e7879b` | 48 copied-function pairs merged into one owner each (equal for every input), 165 kept with reasons |
| slop-b | `fe3cf890a` | 22 silenced errors fixed, 42 kept with reasons; API origin bug and Gerber gate stderr fixed with tests |
| tc-eng2 | `db4b46b46` | engine tests |
| tc-eng3 | `a16f857a2` | engine tests: 125 deleted, 204 merged into 58, 14 to the release run |
| tc-eng1 | `e80707cab` | engine tests: 47 deleted, 209 merged into 56, 93 to the release run |

One change the user can see, from slop-b: a failed start of the agent thread, the ghost-DRC thread or the attach thread is now reported; before, it failed silently. Everything else has no user-facing change.

What the reviews put back (Ember read several kinds of test as weak: asserts inside a helper, crash and stack guards, generators, settings and user-file guards): about 21 tests, the interactive bench, 11 generators (`#[ignore = "generator: ..."]` measurement probes and baseline writers), and the 8 menu reach guards (`crates/app/src/shell/menu_reach_tests.rs`). The list per lane is in the review commits on each lane branch and in the progress log entry of 19:40.

## 3. Open items

1. **Unwired KiCad ports.** The wiring list for the user is every line of `xtask/checks/dead-pub.txt` whose reason starts with `unwired KiCad port` (83 lines; each names the KiCad file and function that calls it), plus the `kept unwired port` lines and the decisions O2, O3 and the "Unwired or unfinished" and `toggle_visual_ab` items of `decisions.md`. Nothing on that list is deleted; the user wires them later.
2. **Stashed, never compiled:** `git stash list` on the MacBook holds "unverified: restored KiCad-parity/logic tests + orphan helper cleanup". It restores 14 tests that the cut deleted and that meet the bar of `AGENTS.md` (8 context-menu tests that read KiCad's own source files, 4 Gerber viewer file-sort tests, 2 support-card timing tests that keep the other settings of `kelvin.json`, the 3D look settings test), deletes the helpers that only deleted tests used, and removes 5 test files that the cut left empty. The user stopped this work. To resume: `git stash pop`, then `cargo check --workspace --all-targets` and `cargo test -p kelvin-app` on the PC through `~/kelvin-build/gardening/tasks/pc-review.sh`.
3. **108 compiler warnings** that the test cut left in `kelvin-app` (unused test helpers and imports, the 5 empty test files). The stash in item 2 removes them. List: `~/kelvin-build/gardening/reviews/v02-diag.log` against the base list `gbase-diag.log`.
4. **Lanes C1 and C2, stopped, not merged.** C1 (the 235 `dead-pub` items checked against KiCad, `release_tests.rs` under 150 lines) had no commit. C2 (split 7 shell files by pure moves) has 9 commits on branch `t3/c2`, not reviewed; its uncommitted edits and C1's are on branches `wip/c1` and the worktrees are removed. Package: `~/kelvin-build/gardening/tasks/lane-c.md`.
5. **Flaky tests on Windows** (a file handle released late): `vcs::tests_savers::a_leftover_old_folder_that_cannot_be_removed_leaves_the_history_whole_and_the_next_call_removes_it` (line 337), `vcs::tests_dialogs::the_restore_dialog_lists_snapshots`, and three app temp-folder tests noted by slop-a (agentbar settle, autosave restore, attach hello).
6. **Worktrees removed on 2026-12-09** (the user: "merge/delete all the excessive worktrees"): every MacBook worktree of the repository (70, 8.6 GB) and every PC checkout except `D:/kelvin/build/v02-interactive`, which `run-interactive-tests.cmd` uses. Nothing was merged: each was already in `v02`, superseded (`t3/pf-open-frame-speed`, landed through `t3/pf-open-utf8`), marked never-merge (`t3/p014-atlas`) or discarded (C1, C2). Uncommitted edits were saved first as branches `wip/c-router3`, `wip/parity`, `wip/p014b`, `wip/c1`. All branches stay.
7. **Older open items** from the release plan: `docs/plans/2026-12-09-release/EXECUTION.md` (175 packages, not started).

## 4. Final verification and push

Run on the PC on 2026-12-09 from 20:37, on `v02` at `270597329` (the code of this push; the push adds only this file), cold build, through `~/kelvin-build/gardening/reviews/v02-final.sh`. Step logs were in `C:/kelvin-build/final-v02/` (deleted with the caches).

| Step | Result | Time |
| --- | --- | --- |
| `cargo check --workspace --all-targets` | pass | 146 s |
| test-bar, dead-pub, file-size, dup-fn, swallow, comments, theme-check, kicad-cli-check, font-oracle | all 0 problems | |
| engine unit tests | 2,490 pass, 0 fail, 133 ignored | 235 s |
| app tests | 903 pass, 0 fail, 96 ignored | 309 s |
| other crates | 405 pass, 0 fail, 44 ignored | 189 s |
| engine integration tests | 97 pass, 0 fail | 143 s |
| roundtrip | 767 byte-identical, 351 legacy, 1 failed (`fakeboard.kicad_pcb`, the known one) | 48 s |
| netlist-compare | every format 0 different | 128 s |
| erc-compare | 360 equal, 61 equal apart from KiCad's pointer order, 0 different, 1 known different | 127 s |
| drc-compare | 301 boards equal, 0 different | 390 s |
| pns-regressions | 10/10 | 2 s |
| render3d-compare | 60/60 within 2 % coverage | 109 s |

Every number equals the baseline from before the gardening. `cargo xtask release-tests` and `network-check` did not run: the user stopped the run ("is the check needed? ... pls cancel") while the release run was going.

## 5. How to work here

- PC runs go through `~/kelvin-build/gardening/tasks/pc-review.sh <lane> <script> <log>` (one orchestrator build at a time; parallel builds failed with os error 1450). A chain longer than 2 hours starts under `nohup` (`v02-final.sh` is the model).
- Disk floor on drive C of the PC: 11 GB free before a build (the user, 2026-12-09: "u can do 10 gb floor").
- No window on any desktop; the Mac mini only through its shell; `kicad-cli` only through `C:/kelvin-build/kcli` or `xtask`.

## 6. Suggested skills

`handoff` (receive), `code-deslop` and `ponytail` if the gardening resumes, `architect` for the shell file splits of C2, `prose` for any written deliverable.
