# Lane `dialogs`: the dialogs and preference pages of the list check

Read `AGENTS.md` and `lanes.md` first; their rules apply, rule 24 (search before each row), rule 31 (the session boundary) and rule 32 (a lane does not stand still) among them. Build directory: `D:/kelvin/build/target-dialogs` (drive D, rules 33 and 34 of `lanes.md`: floor 60 GB free, the build guard gives out the engine build slots; a build that waits is not a fault, run it again). Scratch folder: `C:/kelvin-build/tmp-dialogs`. Lane index: `docs/progress/lane-dialogs.md`. Every cargo command: `CARGO_TARGET_DIR=D:/kelvin/build/target-dialogs TMP=C:/kelvin-build/tmp-dialogs TEMP=C:/kelvin-build/tmp-dialogs KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo ...`. Your first build is cold: about 7 minutes for the engine test program and 12 minutes for the app.

The user raised the cap of child agents from eight to ten on 2026-11-23 (the user's words: "can you make sure it is working as much as possible bro. like you can raise it to about 2 more lanes. so 10 lanes. i want it done ASAP"). At most ten child agents run at one time; never an eleventh. This lane is one of the two new ones.

## Step 0, before any other command

1. The hook. Make the folder `.claude` in your worktree and copy `C:/kelvin-build/lane-settings.local.json` to `.claude/settings.local.json`. Then test it: run `C:/kelvin-build/tmp-dialogs/no-such-folder/kicad-cli.exe --version`. Result A: the call is refused with `Refused by the Kelvin hook`. Result B: the call fails with "no such file". Write the result under `## For the orchestrator` of your lane index. With result B, type no path of a KiCad program in a shell until the orchestrator answers.
2. Make the scratch folder. Make the lane index with the headings `## For the orchestrator`, `## Done`, `## Remains`.

## How this lane works (prototype mode, section "Prototype mode" of `AGENTS.md`)

- Your rows: `python C:/kelvin-build/next-rows.py dialogs`. Largest first. Each row has one owner; a row that is not in that list is not yours.
- Before each row: `git grep` on `dev` and `git log dev -- <file>` for the files you will touch. Another lane may have built a part already; then you add only what lacks.
- A row is `done` when the feature works: you ran it, its test passes, and where a KiCad oracle exists the gate passes. The goal of the user is 100 % with no `unverified: ` note (see `AGENTS.md`); so close each row verified at once.
- Compile before each commit. Commit after each row. Do not push. The orchestrator merges your head into `dev` on a compile check about every 15 minutes; merge `dev` into your branch before each commit in a shared file and at least once an hour.
- Do not end your turn. Write no long report. A real block is one line under `## For the orchestrator` and you go to the next row. When your list is empty, write `no row left` there as the first line and go on with the `unverified: ` rows of your stream; the orchestrator sends you rows.
- No helper agent. No Docker command. No window on the desktop. No network.

## Scope

The stream `dialogs-extra`: 17 rows, moved from lane views on 2026-11-23 18:33. Lane views found them in its list check of every dialog class and preference page of the KiCad source against `docs/parity/11-dialogs.md`. A row with the status `partial` has a part in Kelvin already: find it first. Ten more rows of that list check went to lanes schematic (the symbol chooser rows, Schematic data sources, two preference pages) and interchange (the Git dialogs, Restore from Local History, Generate Database Connection): they are not yours.

- Edit library tables
- Hotkeys editor
- Hotkey list
- Footprint chooser panel
- Footprint wizard log
- Edit Advanced Configuration
- Items list
- Base display options panel
- GAL options panel
- Notebook base panel
- Drawing sheet editor display options
- Preferences page Footprint Editor > Footprint Defaults and Graphics Defaults
- Preferences page Drawing Sheet Editor > Grids
- Preferences page Drawing Sheet Editor > Colors
- Preferences page Drawing Sheet Editor > Toolbars
- Preferences page Common > Hotkeys
- Preferences page Common > Data Collection

Each row is a port of the KiCad dialog: read its `*_base.cpp` (the controls, the choices, the defaults) and its `dialog_*.cpp` or `panel_*.cpp` (what OK does, the validation, the events). Build it with the form and page code that the app has (`crates/app/src/dialogs`, `crates/app/src/preferences`, `crates/app/src/shell/palette/form.rs`); add no second form system. Reach: the menu entry or the Preferences tree opens it as in KiCad; `cargo test -p kelvin-app menu_reach` must pass.

A GUI row has no KiCad oracle. By the relay's ruling of 2026-11-23 17:02 it is verified when all three exist in the repository: (i) its control list, the choices of each choice control and the default values were compared with KiCad's source (write the count of controls in the note); (ii) its snapshot was written with `--snap`, opened and judged against `docs/design-bar.md` (name the file in the note); (iii) a test opens the dialog on a known item, changes the fields, applies, and the written file is correct. Then the note starts `verified by control list: `. Close each row this way at once; write no `unverified: ` note.

Shared files with lanes shell, views, interchange and schematic: `crates/app/src/preferences/` (`mod.rs`, `pages.rs`), `crates/app/src/shell/kicad_action.rs`, `crates/app/src/shell/palette/`. Merge `dev` before each commit there; keep commits small; a new dialog goes into a file of its own.
