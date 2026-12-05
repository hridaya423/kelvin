# v0.2 fix lanes (audit plans 001 to 013)

The audit of 2026-12-05 produced thirteen plans in `plans/`. One lane executes one plan. The waves and the shared files are in `plans/README.md`. Read `docs/briefs/v02.md` first (the bar, the code rules, no window on the MacBook); this file wins where the two differ.

## Your lane

- Your lane name is `pNNN` (the plan number, for example `p004`). Your scope is your plan file and nothing else. Its "In scope" list is the list of files you may edit; a file outside it needs a reason in your progress file and the smallest edit.
- You work in the checkout you were started in. `~/Honey/kelvin-wt/<lane>` is a symlink to it (your task makes it), so the build scripts find it. Commit on the branch you are on. Do not push. Do not merge into `v02`.
- The plan names a branch (`lane/p001-attach-sec` and the like): ignore that name, keep your branch.
- Do not edit `plans/README.md` or another lane's plan: the orchestrator keeps the index. Six lanes editing one table would conflict.
- Keep `docs/progress/v02-<lane>.md` current: done (with the command and its real output), in work, remaining, decisions.

## Builds

- Every plan writes its commands as `~/kelvin-build/lane-cargo <lane> <args>`. Run them on the Windows PC instead: `~/kelvin-build/pc-sh <lane> 'cargo <args>'` (for example `~/kelvin-build/pc-sh p002 'cargo test -p kelvin-engine core::draft'`, `~/kelvin-build/pc-sh p002 'cargo xtask comments'`). `pc-sh` sends your worktree as it is (committed or not), sets the build directory and the environment, and checks the disk floors. Read the build directory from `$CARGO_TARGET_DIR` inside the command, never a typed path.
- The MacBook has under 20 GB free. Use `~/kelvin-build/lane-cargo <lane> ...` on it only for a step that must run on macOS (Metal, macOS-only code), and delete the lane's Mac build directory (`~/kelvin-build/target-<lane>`) when that step is done. Exit code 75 from either script means the disk floor: do not build there, write it in your progress file, go on with work that needs no build, and say so in your report.
- The Mac mini is the user's: no command there (`mini-sh` is off limits).
- One cargo command at a time per lane. Exit code 3221226505 on the PC means the machine ran out of memory under the other lanes' builds: wait two minutes and run the same command once more.
- Never end your turn to wait for a build, and never run a build in the background and stop. A `pc-sh` call blocks until its command ends; give it a long timeout (up to 10 minutes per call; for a longer run start it with `nohup` on the PC into a log file under `$TMP` and poll the log).
- The app renders headless on the PC: `~/kelvin-build/pc-sh <lane> '$CARGO_TARGET_DIR/debug/kelvin-app.exe --scene <name> --size 1440x900 --scale 2 --at 1 --snap $TMP/<file>.png <project>'`, then copy the PNG to the Mac with `scp win-pc:<path> ~/kelvin-build/tmp-<lane>/` and open it with the Read tool. The corpus on the PC is `D:/kelvin/ref/kicad/demos` and `D:/kelvin/ref/kicad/qa/data`; copy a project to `$TMP` before you open it. Judge every PNG you write, in both themes when the change is visible in both.
- `kicad-cli` on the PC only through `C:/kelvin-build/kcli`, on a copy of the project, with a timeout. Never run `codex sandbox` on the PC. No window on any desktop.

## Proof

- The plan's verification commands are the minimum. A step is done when its command ran and you read the output; write the numbers in the progress file.
- Timing and memory numbers taken on these loaded machines are indicative only (the user's rule of 2026-12-04). Where a plan sets a wall-time or frame-time target (8.33 ms, 50 ms, a footprint in MB), prove the change with facts that do not depend on load: byte-identical or pixel-identical output, allocated bytes computed from sizes, counts of passes or clones, CPU time before and after in one run each. Record one before and one after measurement and move on; no repeated runs to settle a number. The clean-machine benchmarks come later.
- Pixel parity for render work: write the baseline PNGs before the first edit, compare after every rendering step, 0 differing pixels on settled frames.
- KiCad parity is the floor: no file that KiCad also writes changes by a byte. A lane that touches a writer runs the matching gate on a sample.
- No comments in Rust code (`cargo xtask comments` must pass). No new dependency without a line in your report that says why the standard library and the present dependencies cannot do it.

## When the plan and the code disagree

- Run the plan's drift check first. The plans were written against `7a14361b8`; line numbers may be off by a few lines, which is not a mismatch.
- If a step cannot work as written because the code differs from the plan's description, do not improvise a different design and do not stop the whole lane: write what you found (file, line, what the plan assumed) in the progress file, skip that step, finish the other steps, and name the skipped step first in your report. A plan's STOP condition stops that step, not your other steps.
- A decision the plan leaves open and that changes what a user or an agent can do (a refused call, a changed default, a removed feature): take the option that keeps today's behaviour for the user, record it, and name it in your report.
- Do not ask the user questions. Start no subagents.

## Report

End your turn only when every step is done or written down with its reason. Last message: the commits (first..last), each step with done or skipped and its evidence, test results with real counts, the PNGs you judged, every decision you took, and what a reviewer should attack first.
