# Finish brief (2026-11-24)

The user's order of 2026-11-24: finish parity with KiCad as fast as possible. Missing functions only. No speed work. No lane process.

This brief replaces `docs/briefs/lanes.md` and the lane briefs. Do not read them for process. `AGENTS.md` still holds the porting rules, the code rules and the machine rules.

## Your place

- Your task names a worktree, a branch and a short name `<name>`. Work only in that worktree. Never edit the main checkout `C:/Users/mukes/.t3/projects/kicadrust`.
- Every cargo command sets `CARGO_TARGET_DIR=C:/kelvin-build/target-<name>`, `TMP=C:/kelvin-build/tmp-<name>` and `TEMP=C:/kelvin-build/tmp-<name>`. Create the scratch folder first.
- Run one cargo process at a time, in the foreground, with a timeout under 600 s. A cold build takes longer than one call: start the same command again until it ends.
- Build only the packages that your rows need (`cargo te`, `cargo test -p kelvin-app <filter>`, `cargo xtask <gate>`). The build directories of all agents share one disk.
- Start `kicad-cli` only through `C:/kelvin-build/kcli` and KiCad's Python only through `C:/kelvin-build/kpy`. Never run them on a file inside `D:/kelvin/ref`: copy the project to your scratch folder first.
- Stop only a process that you started, by its process id.
- Start no child agent.

## Your rows

- Open rows: `python C:/kelvin-build/next-rows.py <lane> 99`, run in your worktree, for each lane that your task names.
- Rows with an `unverified: ` note: `python C:/kelvin-build/unverified.py <lane>`.
- Before you build a row, test what the code already has. Other agents built parts of several rows. Run `git log --oneline -5 -- <file>` on the files of the row.

## How a row closes

1. The feature works as KiCad's code says. You ran it and saw the correct result.
2. A test covers it and passes. Where the row has a KiCad oracle gate, the gate passes on the files that the feature touches.
3. An `unverified: ` note that names a gate: run the gate on the whole corpus now and remove the note when it passes. The machine is free; long gates are allowed.
4. A difference of wording or look only is not a difference. Add one line to `docs/polish-list.md` and remove the note.
5. Set the status cell of the ledger row to `done`. Leave no `unverified: ` text in the row.
6. A row that needs a device, another operating system, the user's desktop session or the network stays open. Write one line with the reason in `docs/progress/finish-<name>.md`. Do not spend time on it.

A row that only compiles is not `done`. Do not close a row that you did not run.

## Commits

- Compile before each commit. Run `cargo xtask comments` before each commit.
- Commit on your branch after each row. Do not push. Do not merge into `dev`. The orchestrator merges your branch.
- Keep `docs/progress/finish-<name>.md` current: rows closed, rows left with the reason. Keep it short.

## End

Work through all your rows without a stop. Ask the user nothing. Decide and record. Your last message lists the rows that you closed and the rows that stay open, each with one reason.
