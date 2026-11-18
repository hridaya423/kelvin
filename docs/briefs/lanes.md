# Briefs: the seven lanes

The user set this rule on 2026-11-18: at most seven child agents run at one time. So the 49 streams of 2026-11-17 are regrouped into seven lanes. One agent works one lane. A lane holds several scopes; a scope is one old stream. The goal did not change: the whole product, full parity with KiCad 10.0.8, nothing deferred.

| Lane | Brief | Area |
| --- | --- | --- |
| `board` | `lane-board.md` | board editing, router, zones, sync, footprint editor |
| `schematic` | `lane-schematic.md` | libraries, schematic editing, text variables, variants, symbol editor, simulation |
| `checks` | `lane-checks.md` | DRC, ERC, properties, the rule editor, the checks panel |
| `output` | `lane-output.md` | plots, fab output, barcodes, jobs, fonts |
| `shell` | `lane-shell.md` | the app shell, palette, tools, inspector, layers, setup, project manager, dialogs |
| `views` | `lane-views.md` | 3D model data and viewer, schematic canvas items, Gerber viewer, drawing-sheet editor, calculator |
| `interchange` | `lane-interchange.md` | importers, the IPC API, version control |

## Rules for every lane

The rules of `AGENTS.md` and of `README.md`, section "Rules for every stream", apply. For a UI scope the rules of `ui.md`, section "Rules for these streams", apply too. The rules below replace them where they differ.

1. **Your branch and worktree.** You work in the worktree that your task started in, on its branch (`git branch --show-current`); this is the lane branch. Commit there. Do not push. Do not merge into `dev` or `dev-next`. Do not delete a branch or a worktree.
2. **Step 0: bring the old work in.** Your lane brief lists the old stream branches in merge order. Merge each one into the lane branch with `git merge --no-ff <branch>`. The last commit of a branch can be "WIP: uncommitted work at the stop of 2026-11-17": it was never built; read its diff, finish or revert each half-written change, and say what you did in the progress file of its scope. Conflicts are expected in the registries (`COMMANDS`, `QUERIES`, `crates/engine/src/lib.rs`, `core/mod.rs`, `xtask/src/main.rs`, `shell/mod.rs`): keep both sides, in KiCad's order where the file has one. When two branches added the same function, keep one and update the callers. After the last merge: build, run the tests of rule 6, fix what the merges broke, commit, and report "lane base" with the test numbers and the head. The orchestrator merges that head into `dev-next`.
3. **One scope at a time, in rounds.** Work the scopes in the order of your brief. In one round, take one scope to its next slice (a part with its own gate numbers), then go to the next scope. After the last scope, start the next round. A scope marked "blocks" comes first in each round until what it blocks can start. A scope is finished when every row of `docs/parity.md` that names it is done or has a written reason; then drop it from the rounds and say so.
4. **Each scope keeps its own files.** The brief of a scope (owned paths, KiCad sources, slices, gate) is the file that your lane brief names for it. Keep `docs/progress/<scope>.md` current in the same commits as the code: what is done, what remains, the gate numbers. The parity ledger reads these files. Keep `docs/progress/lane-<lane>.md` as a short index: the round, the scope in work, the next three steps, the last report.
5. **Reports.** Report after each slice: scope, gate numbers, tests, the head, what remains. Before a report, run `git merge dev-next` and the tests again. Then continue with the next scope without waiting; the orchestrator merges in the background and writes to you only when something is wrong or when another lane needs something from you.
6. **Builds.** One build directory per lane: `C:/kelvin-build/target-<lane>` (seeded; NTFS compression is on). Every cargo command: `CARGO_TARGET_DIR=C:/kelvin-build/target-<lane> TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo ... -j 4`. Engine work: `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` (debug profile); a long gate may use the release profile of `xtask`. App work: release profile only (`cargo test --release -p kelvin-app`). One cargo or `kicad-cli` process at a time in the lane. Oracle output, snapshots and scratch data go under `D:/kelvin/<scope>` and `D:/kelvin/snaps/<scope>`.
7. **Waiting.** Register each background job with `t3_background_wait` and do the next step of the same scope while it runs (read the KiCad source of the next slice, write the next file). Do not end your turn while a job of yours runs.
8. **Memory.** Commit before every build. A process that dies with exit code 3221226505 ran out of commit memory: wait two minutes and run it again. A message "PAUSE" from the orchestrator means: start no process, commit, write the next three steps in `docs/progress/lane-<lane>.md`, end your turn.
9. **No helpers.** Start no sub-agent, no delegate, and no workflow. The limit of seven agents is the user's.
10. **The user's desktop.** Open no window for a test or a benchmark: render headless to PNG. Do not drive the KiCad window. Stop no process that is not yours. Change no system setting. Never run `kicad-cli` on a file inside `D:/kelvin/ref`.
11. **Other lanes.** Stay inside the paths of your scopes. For a shared file, make the smallest edit (one row, one arm, one field, appended). If you need a function that another lane owns, write the need in your report; do not write a second copy.
12. **The user is away.** Ask nothing. Decide, record the decision in the progress file, continue.
