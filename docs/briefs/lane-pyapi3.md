# Lane `pyapi3`: the Python package `pcbnew`, a part of the large classes

Read `AGENTS.md` and `lanes.md` first; their rules apply, rule 24 (search before each row), rule 31 (the session boundary) and rule 32 (a lane does not stand still) among them. Build directory: `C:/kelvin-build/target-pyapi3` (drive C since 2026-11-23 19:55, the relay's order: drive D is the slow disk; the floor is 11 GB free on drive C). Scratch folder: `C:/kelvin-build/tmp-pyapi3`. Lane index: `docs/progress/lane-pyapi3.md`. Every cargo command: `CARGO_TARGET_DIR=C:/kelvin-build/target-pyapi3 TMP=C:/kelvin-build/tmp-pyapi3 TEMP=C:/kelvin-build/tmp-pyapi3 KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo ...`. Your first build is cold: about 7 minutes for the engine test program. Build the app only if a row needs it: drive C is tight, and each build directory must stay small.

The user raised the cap of child agents to fifteen on 2026-11-23 19:58 (the user's words: "cap is going to be raised to 15. and use C more ykwim? ++ and feel free to use macbook + mac mini both. i need this finished up as fast as possible"). This lane is one of the new ones. **The user's stop:** the model limit ends at 05:00 on 2026-11-24. Work until 05:00; commit each working step at once (never more than about 30 minutes of uncommitted work); keep your lane index current at each commit (done, open, the next step, gate numbers) so that a new agent can go on from it alone. After 05:00 start no work, also not on a sweep message: answer with the one line "stopped by the user's order of 2026-11-23 until the user says go".

## Step 0, before any other command

1. The hook. Make the folder `.claude` in your worktree and copy `C:/kelvin-build/lane-settings.local.json` to `.claude/settings.local.json`. Then test it: run `C:/kelvin-build/tmp-pyapi3/no-such-folder/kicad-cli.exe --version`. Result A: the call is refused with `Refused by the Kelvin hook`. Result B: the call fails with "no such file". Write the result under `## For the orchestrator` of your lane index. With result B, go on (the hook loads at the next start of the session): start a KiCad program only through `cargo xtask`, `C:/kelvin-build/kcli` and `C:/kelvin-build/kpy`, never by its path.
2. Make the scratch folder. Make the lane index with the headings `## For the orchestrator`, `## Done`, `## Remains`.

## How this lane works (prototype mode, section "Prototype mode" of `AGENTS.md`)

- Your rows: `python C:/kelvin-build/next-rows.py pyapi3`. Largest first. Each row has one owner; a row that is not in that list is not yours.
- Before each row: `git grep` on `dev` and `git log dev -- <file>` for the files you will touch. Another lane may have built a part already; then you add only what lacks.
- A row is `done` when the feature works: you ran it, its test passes, and where a KiCad oracle exists the gate passes. The goal of the user is 100 % with no `unverified: ` note (see `AGENTS.md`); so close each row verified at once.
- Compile before each commit. Commit after each row. Do not push. The orchestrator merges your head into `dev` on a compile check about every 15 minutes; merge `dev` into your branch before each commit in a shared file and at least once an hour.
- Do not end your turn. Write no long report. A real block is one line under `## For the orchestrator` and you go to the next row. When your list is empty, write `no row left` there as the first line and go on with the `unverified: ` rows of your stream; the orchestrator sends you rows.
- No helper agent. No Docker command. No window on the desktop. No network.

## Scope

The stream `py3-extra`: two rows of the Python package `pcbnew` (`crates/api/python/pcbnew/`), moved on 2026-11-23 20:02 so that the package is built by class in several lanes at one time. They came from the list check of the Python API against `dir(pcbnew)` of KiCad 10.0.8:

- Python scripting: pcbnew package, the missing members of `BOARD` (125), `BOARD_ITEM` (27), `BOARD_CONNECTED_ITEM` (15), `EDA_ITEM` (33), `BOARD_DESIGN_SETTINGS` (38), `NETINFO_ITEM`, `NETINFO_LIST`, `NET_SETTINGS` (27), `NETCLASS` (72), `TITLE_BLOCK`, `UNITS_PROVIDER`, `SETTINGS_MANAGER` (40)
- Python scripting: pcbnew package, the missing members of `EDA_SHAPE` (52), `EDA_TEXT` (34), `PCB_SHAPE` (12), `PCB_TEXT` (11), `PCB_TEXTBOX` (21), `PCB_FIELD` (10), the dimension classes (about 45), `PCB_GROUP` (9), `PCB_REFERENCE_IMAGE` (6), `TEXT_ATTRIBUTES` (6), `PCB_PLOT_PARAMS` (9), `TEMPLATE_FIELDNAME`, `IPC356D_WRITER`, and the list classes `TRACKS`, `PADS`, `DRAWINGS` (13 each)

Lane pyapi keeps `CONNECTIVITY_DATA`, `PLOTTER`, `SHAPE_ARC` and the shape classes. Lane pyapi2 has the missing members of `FOOTPRINT`, `PAD`, `PADSTACK` and of `ZONE`. Lane plugins keeps: the five plugins, the other SWIG classes, the footprint library and plugin functions, the export, settings and text functions, the footprint library IO classes, the board item base and marker classes. Lane checks has the row `board read calls`. Do not build a class or a member that belongs to another lane's row; if you need one, read it from `dev` after their merge.

Read first: `docs/progress/lane-pyapi.md` (lane pyapi built a generic named query `KelvinQuery`: proto `board_commands.proto`, handler `crates/api/src/pcb/query.rs`, `Session.query` in Python; use it for members that read the board, and add no second mechanism), `docs/briefs/lane-plugins.md` (section Why and the scopes: how the package reaches the engine through the IPC API), `docs/progress/lane-plugins.md`, `docs/progress/pcbnew-coverage.md` (the generated list of missing names; it joins with `merge=ours`, do not edit it by hand).

The gate: `cargo xtask pcbnew-compare` (the calls are in `xtask/fixtures/pcbnew/`; `--extra` runs only the calls of `extra_calls.py`; KiCad's Python is the oracle and runs only through `C:/kelvin-build/kpy`, then `sh C:/kelvin-build/user-files-check`). A run on one board takes more than 9 minutes: run it as a background task with the oracle cache `KELVIN_PCBNEW_ORACLE_CACHE=C:/kelvin-build/tmp-pyapi3/oc` and build the next class beside it. Add the calls of each new member to a fixture file of your own (`xtask/fixtures/pcbnew/pyapi3_calls.py`, read by the gate as `extra_calls.py` is) so that the lanes do not edit one file. A row closes when every member of its classes exists and all calls are equal on the four boards of the gate. Where the server lacks a call, use the named query or add the message in `crates/api/src` as a Kelvin extension.

Work by class: one class, its members, its calls, its gate run on one board, commit; then the next class. Do not hold a whole row uncommitted.

Shared files with lanes pyapi, pyapi2, pyapi3, plugins and checks: `crates/api/python/pcbnew/*.py`, `crates/api/src/pcb/`, `xtask/fixtures/pcbnew/*.py`. Put each class in the file where KiCad's SWIG interface has it; merge `dev` before each commit there; keep commits small.
