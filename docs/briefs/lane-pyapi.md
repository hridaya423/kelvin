# Lane `pyapi`: the Python package `pcbnew`, the large classes

Read `AGENTS.md` and `lanes.md` first; their rules apply, rule 24 (search before each row), rule 31 (the session boundary) and rule 32 (a lane does not stand still) among them. Build directory: `C:/kelvin-build/target-pyapi` (drive C since 2026-11-23 19:55, the relay's order: drive D is the slow disk; the floor is 11 GB free on drive C). Scratch folder: `C:/kelvin-build/tmp-pyapi`. Lane index: `docs/progress/lane-pyapi.md`. Every cargo command: `CARGO_TARGET_DIR=C:/kelvin-build/target-pyapi TMP=C:/kelvin-build/tmp-pyapi TEMP=C:/kelvin-build/tmp-pyapi KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo ...`. Your first build is cold: about 7 minutes for the engine test program and 12 minutes for the app.

The user raised the cap of child agents from eight to ten on 2026-11-23 (the user's words: "can you make sure it is working as much as possible bro. like you can raise it to about 2 more lanes. so 10 lanes. i want it done ASAP"). At most ten child agents run at one time; never an eleventh. This lane is one of the two new ones.

## Step 0, before any other command

1. The hook. Make the folder `.claude` in your worktree and copy `C:/kelvin-build/lane-settings.local.json` to `.claude/settings.local.json`. Then test it: run `C:/kelvin-build/tmp-pyapi/no-such-folder/kicad-cli.exe --version`. Result A: the call is refused with `Refused by the Kelvin hook`. Result B: the call fails with "no such file". Write the result under `## For the orchestrator` of your lane index. With result B, type no path of a KiCad program in a shell until the orchestrator answers.
2. Make the scratch folder. Make the lane index with the headings `## For the orchestrator`, `## Done`, `## Remains`.

## How this lane works (prototype mode, section "Prototype mode" of `AGENTS.md`)

- Your rows: `python C:/kelvin-build/next-rows.py pyapi`. Largest first. Each row has one owner; a row that is not in that list is not yours.
- Before each row: `git grep` on `dev` and `git log dev -- <file>` for the files you will touch. Another lane may have built a part already; then you add only what lacks.
- A row is `done` when the feature works: you ran it, its test passes, and where a KiCad oracle exists the gate passes. The goal of the user is 100 % with no `unverified: ` note (see `AGENTS.md`); so close each row verified at once.
- Compile before each commit. Commit after each row. Do not push. The orchestrator merges your head into `dev` on a compile check about every 15 minutes; merge `dev` into your branch before each commit in a shared file and at least once an hour.
- Do not end your turn. Write no long report. A real block is one line under `## For the orchestrator` and you go to the next row. When your list is empty, write `no row left` there as the first line and go on with the `unverified: ` rows of your stream; the orchestrator sends you rows.
- No helper agent. No Docker command. No window on the desktop. No network.

## Scope

The stream `py-extra`: five rows of the Python package `pcbnew` (`crates/api/python/pcbnew/`), moved from lane plugins on 2026-11-23 18:33. They came from the list check of the Python API against `dir(pcbnew)` of KiCad 10.0.8:

- Python scripting: pcbnew package, `CONNECTIVITY_DATA`, `CN_DISJOINT_NET_ENTRY`, `PLOTTER` and `UTILS_STEP_MODE
- Python scripting: pcbnew package, `SHAPE_ARC`, `SHAPE_LINE_CHAIN_BASE`, `SHAPE_SIMPLE` and the missing members
- Python scripting: pcbnew package, the missing members of `FOOTPRINT` (101), `PAD` (109), `PADSTACK` (79), `PCB
- Python scripting: pcbnew package, the missing members of `ZONE` (82), `ZONE_SETTINGS` (23), `ZONE_FILLER` (1),
- Python scripting: pcbnew package, the missing members of `EDA_SHAPE` (52), `EDA_TEXT` (34), `PCB_SHAPE` (12), 

Lane plugins keeps: the five plugins, the other SWIG classes, the footprint library and plugin functions, the export, settings and text functions, the footprint library IO classes, the board item base and marker classes, the missing members of `BOARD`. Lane checks has the row `board read calls`. Do not build a class or a member that belongs to one of those rows; if you need one, read it from `dev` after their merge.

Read first: `docs/briefs/lane-plugins.md` (section Why and the scopes: how the package reaches the engine through the IPC API), `docs/progress/lane-plugins.md`, `docs/progress/pcbnew-coverage.md` (the generated list of missing names; it joins with `merge=ours`, do not edit it by hand).

The gate: `cargo xtask pcbnew-compare` (the calls are in `xtask/fixtures/pcbnew/calls.py` and `read_calls.py`; KiCad's Python is the oracle and runs only through `C:/kelvin-build/kpy`, then `sh C:/kelvin-build/user-files-check`). Add the calls of each new member to the fixture; a row closes when every member of its classes exists and all calls are equal on the four boards of the gate. Where the server lacks a call, add the message in `crates/api/src` as a Kelvin extension, as lane plugins does.

Shared files with lanes plugins and checks: `crates/api/python/pcbnew/*.py`, `crates/api/src/pcb/`, `xtask/fixtures/pcbnew/*.py`. Put each class in the file where KiCad's SWIG interface has it; merge `dev` before each commit there; keep commits small.

## Scope move of 2026-11-23 20:02

Two rows left your lane so that the package is built in three lanes at one time: the missing members of `FOOTPRINT`, `PAD`, `PADSTACK` and of `ZONE` went to the new lane pyapi2; the missing members of `EDA_SHAPE`, `EDA_TEXT`, `PCB_SHAPE` went to the new lane pyapi3 (with the missing members of `BOARD` from lane plugins). Yours stay: `CONNECTIVITY_DATA`, `PLOTTER`, `UTILS_STEP_MODEL`, and `SHAPE_ARC` with the shape classes. The new lanes use your named query `KelvinQuery`; keep its interface stable and describe it in `docs/progress/lane-pyapi.md`.
