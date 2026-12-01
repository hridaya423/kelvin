# Kelvin UX audit (polish phase, P1)

Agent P1 wrote this file on 2026-12-01, on branch `polish/audit`, from `dev` at `d684056aa`. It describes the app as a user meets it. It proposes no redesign. Every picture named here was opened and looked at.

## Summary

- Surfaces captured: 335 named snapshot scenes at 1920x1080, 21 of them again at 1280x720, 6 3D scenes again after their load ended, 3 base pictures, and 106 step pictures from the 12 task walk-throughs and a keyboard-focus check. That is 471 pictures under `D:/kelvin/polish/audit/`.
- Themes: Kelvin has one interface theme, the dark theme "cold" (`crates/app/src/theme/colors.rs`, `Colors::cold`). `--theme light` gives the same pixels (`D:/kelvin/polish/audit/board-pic.png` and `D:/kelvin/polish/audit/board-pic-theme-light.png`). Therefore every picture is on the dark theme.
- Findings: 70. Severity 1: 6. Severity 2: 13. Severity 3: 35. Severity 4: 16.
- Tasks: 11 of the 12 tasks were completed in the app. Task 8 (route a track with a via) ended with a track and no visible via.

### The ten findings that cost the user most

1. **F1.** Ctrl+F opens "Find on the board", but the field does not get the focus. The typed text goes to the canvas as hotkeys. "R15" rotated nothing only because nothing was selected.
2. **F2.** In the command palette, the first match for "assign footprints" is an agent command. Enter opens a JSON form, not the Assign Footprints tool.
3. **F3.** Assign Footprints opens with the keyboard focus on "Delete Assignment".
4. **F4.** Engine errors reach the user raw, with UUIDs and command names: "id 8b4880ca-… is inside item 00000000-…; commands take …, and item.replace changes what is inside it".
5. **F5.** The route tool shows the error toast "Not routed / a route is in progress; fix, finish or cancel it first" at the start of each normal route.
6. **F6.** The via key V during routing shows a via ring at the cursor, but the layer stays on top_layer and the finished route has no visible via.
7. **F7.** The wire tool starts at the pointer when W is pressed and shows nothing. A user who then clicks the start pin ends a zero-length wire and the tool starts over.
8. **F9.** A click on a DRC or ERC violation zooms to about 960 % and replaces the violation list with the inspector. The message of the violation is no longer on screen.
9. **F11.** In the board view, Tab reaches no control. The toolbars, the view tabs, and the layer rows cannot take the keyboard focus.
10. **F12.** The menu bar exists only behind the "..." button at the end of the tool strip.

### What I could not reach

- **A real window.** All runs are headless (`--snap`, `--script`). Hover motion, press scale, popover growth, tooltip delays, inertia, frame times, and drag feel were not seen. A person at the desktop must judge them.
- **A light theme.** It does not exist.
- **Native file dialogs.** Headless runs answer them with a path. I saw the request ("Open Existing Project", filter "KiCad Project Files"), not the dialog.
- **The user's own libraries and settings.** Headless runs protect the user's settings (`kelvin_engine::project::protect_user_settings`). ERC reported 44 "Footprint link issue" warnings and DRC 41 "Footprint not found in libraries" warnings on the demo. A user with a normal library table may not see them. I did not treat these counts as findings.
- **The Python console.** It printed a Python traceback on this machine (F43). A machine with Kelvin's Python package would show more.
- **The 3D viewer after interaction**, the simulator after a run, the Gerber viewer with files, and the version-control flows past their first screen. Scenes exist for them; I captured the first screens only.
- **Screen reader output.** I read the accessibility tree from `--tree` only.

## Method

- Build: `cargo build --profile perf -p kelvin-app`, `CARGO_TARGET_DIR=C:/kelvin-build/target-speed-open`. The cold build took 15 min 35 s.
- Runner: `D:/kelvin/polish/audit/tools/cap.py`. One headless run of `kelvin-app.exe` for each picture: `--size WxH --scale 1 --snap <png>`, a `--scene` name or a `--script`, and `--tree` for the walk-throughs. Each run starts from a fresh copy of the project.
- Project: a copy of the KiCad demo `pic_programmer`, made fresh for each run in the scratch folder `C:/kelvin-build/tmp-polish-audit`. The tools expect that folder; `cap.py` names it. A copy of `video` was made too, but no picture uses it.
- Scenes: the app has 1,070 named scenes (`crates/app/src/shell/mod.rs:3352`). I chose 335 that cover each surface and each state kind. The list is in `D:/kelvin/polish/audit/tools/batch.py`.
- Walk-throughs: `D:/kelvin/polish/audit/tools/walk.py` runs a script up to step N and takes the picture after step N. Element keys came from `--tree`. The step scripts are `t01.py` to `t12.py` in the same folder.
- The tools, the raw notes (`notes.md`), and the `--tree` files of the walk-throughs are kept in `D:/kelvin/polish/audit/tools` and `D:/kelvin/polish/audit/trees`.
- A scene often sets the state directly (for example, it opens a dialog over the board view). Where a picture shows a scene artefact, the text says so.

## 1. Inventory

Folders are under `D:/kelvin/polish/audit/`. File names are `<group>__<scene>.png`. The column "Small" names the 1280x720 picture in `small/` where one exists.

### Shell and chrome

| Surface | Pictures | Small | What is there |
| --- | --- | --- | --- |
| Start screen, no project | `D:/kelvin/polish/audit/start-no-project.png` | `D:/kelvin/polish/audit/small/small__start-no-project.png` | Three columns in the middle of an empty window: actions (New Project, Clone Project from Repository, Open Project, Open Demo Project, New Jobset File, Open Jobset File, Unarchive Project, Calculator Tools, Image Converter, Plugin and Content Manager) and "Recent projects"; a template list with a search field and tabs All, User, System, Other; a new-project form (Project name, Folder, Browse…, "Create a new folder for the project", Create). Top bar: "Kelvin" and "Search or run a command Ctrl K". Status bar: "Grid 0.500 mm", "Kelvin keys". |
| First-run wizard | `D:/kelvin/polish/audit/start/start__start-wizard*.png` (7) | | Four steps: settings, libraries, privacy, finish. "Step 1 of 4", Back, Next, Cancel. |
| Project manager | `D:/kelvin/polish/audit/manager/manager__*.png` (16) | `D:/kelvin/polish/audit/small/small__manager-files.png` | The start screen columns over the open project, plus a file tree, editor buttons, jobsets, templates, clone dialogs, calculator, version-control menu. |
| Top bar | every editor picture | | Project name with a dot when edited; view tabs Board, Schematic, Gerber, 3D, Footprint, Symbol; search field at the right. |
| Tool strip | `D:/kelvin/polish/audit/board/board__board.png`, `D:/kelvin/polish/audit/sch/sch__sheet-plain.png` | `D:/kelvin/polish/audit/small/small__sheet-plain.png` | A floating row of icon buttons at the top centre: 15 on the board, 25 on the schematic, then "...". |
| Menus | `D:/kelvin/polish/audit/board/board__board-tools-flyout.png`, `D:/kelvin/polish/audit/sch/sch__schematic-tools-flyout.png` | | The "..." button opens File, Edit, Zoom, Transform, Select, Route, Place, Grid, Display, Editors with submenus. |
| Context menus | `D:/kelvin/polish/audit/board/board__context-*.png`, `D:/kelvin/polish/audit/sch/sch__context-symbol.png`, `D:/kelvin/polish/audit/sch/sch__symbol-context-menu.png`, `D:/kelvin/polish/audit/fped/fped__footprint-context-menu.png`, `D:/kelvin/polish/audit/3d/3d__3d-context-menu-loaded.png` | `D:/kelvin/polish/audit/small/small__context-footprint.png` | Long menus (up to about 38 rows) with keycaps and submenus. |
| Command palette | `D:/kelvin/polish/audit/palette/palette__*.png` (17) | `D:/kelvin/polish/audit/small/small__palette-empty.png` | Ctrl K. Suggested commands, categories, prefixes ("> commands", "/ menus", "@ parts", "# nets"), disabled rows with a reason, engine forms. |
| Status bar | every editor picture | | Grid, Zoom, active layer, cursor X and Y, the tool hint in the centre, "Page 1 of 2", "Kelvin keys", "Saved" or "Edited". |
| History pill | `D:/kelvin/polish/audit/tasks/t02-place-symbol__05-click-place.png` | | Bottom centre after an edit: "History", the last action, "You", undo and redo keycaps. |
| Toasts | `D:/kelvin/polish/audit/misc/misc__toast-long-title.png`, task pictures | | Bottom right: title, one line, "Undo Ctrl Z". |
| Busy states | `D:/kelvin/polish/audit/misc/misc__background-jobs.png`, `D:/kelvin/polish/audit/checks/checks__drc.png`, `D:/kelvin/polish/audit/3d/3d__3d.png`, `D:/kelvin/polish/audit/schdlg/schdlg__footprint-assignment-loading.png`, `D:/kelvin/polish/audit/misc/misc__autoplace-progress.png` | | Job cards with bars, a status-bar bar, "Building zone fills..." with Cancel, "Building the 3D view" with "Cancel Esc". |

### Editors

| Surface | Pictures | Small | What is there |
| --- | --- | --- | --- |
| Schematic editor | `D:/kelvin/polish/audit/sch/sch__*.png` (32) | `D:/kelvin/polish/audit/small/small__sheet-plain.png`, `D:/kelvin/polish/audit/small/small__sheet-chooser.png`, `D:/kelvin/polish/audit/small/small__inspect-symbol.png` | Sheets panel (left), tool strip, Checks panel (right), inspector (right, on selection), symbol chooser, tools, labels, net navigator, find and replace. |
| Board editor | `D:/kelvin/polish/audit/board/board__*.png` (49) | `D:/kelvin/polish/audit/small/small__board-setup.png`, `D:/kelvin/polish/audit/small/small__route-tool.png` | Layers, Objects, Nets panel (left), tool strip, Checks panel (right), inspector, net inspector, search pane, route and draw tools, flyouts, layer presets. |
| Inspector | `D:/kelvin/polish/audit/inspect/inspect__*.png` (12) | `D:/kelvin/polish/audit/small/small__inspect-zone.png` | Property list for tracks, vias, footprints, pads, zones, text, dimensions, mixed selections, an inline error. |
| Symbol editor | `D:/kelvin/polish/audit/symed/symed__*.png` (21) | `D:/kelvin/polish/audit/small/small__symbol-open.png`, `D:/kelvin/polish/audit/small/small__symbol-pin-table.png` | Library tree (224 libraries), canvas, side panel of fields and pins, properties and pin table dialogs, checker. |
| Footprint editor | `D:/kelvin/polish/audit/fped/fped__*.png` (20) | `D:/kelvin/polish/audit/small/small__footprint-open.png` | Library tree, canvas, pad table, fields, checker, wizard, viewer. |
| 3D viewer | `D:/kelvin/polish/audit/3d/3d__*.png` (16; the `-loaded` files show the loaded view) | `D:/kelvin/polish/audit/small/small__3d.png` | Loading card, then the board on a light gradient; appearance panel; context menu; export dialog. |
| Gerber viewer | `D:/kelvin/polish/audit/fab/fab__gerber-empty.png` | | Empty state and a tool strip. |
| Drawing sheet editor | `D:/kelvin/polish/audit/misc/misc__ds-all.png`, `D:/kelvin/polish/audit/misc/misc__ds-empty.png`, `D:/kelvin/polish/audit/misc/misc__ds-error.png` | | |
| Simulator | `D:/kelvin/polish/audit/misc/misc__simulator*.png` | | Command field, Run Simulation, tabs, empty states. |

### Dialogs, by kind

Kelvin has two dialog systems (F14). "Form" dialogs are engine commands drawn as forms: the title shows the engine name ("Plot pcb.plot"), and the footer has a summary and a small primary button. "Classic" dialogs follow KiCad's layout: a sidebar or tabs, then Cancel and OK.

| Kind | Pictures |
| --- | --- |
| Item properties (form) | `D:/kelvin/polish/audit/bdlg/bdlg__footprint-properties.png`, `D:/kelvin/polish/audit/bdlg/bdlg__zone-properties.png`, `D:/kelvin/polish/audit/bdlg/bdlg__pad-properties.png`, `D:/kelvin/polish/audit/bdlg/bdlg__track-properties.png`, `D:/kelvin/polish/audit/bdlg/bdlg__via-properties.png`, `D:/kelvin/polish/audit/bdlg/bdlg__track-via-properties.png`, `D:/kelvin/polish/audit/bdlg/bdlg__board-footprint-properties.png` |
| Board edits (form) | `D:/kelvin/polish/audit/bdlg/bdlg__teardrops.png`, `D:/kelvin/polish/audit/bdlg/bdlg__cleanup-tracks.png`, `D:/kelvin/polish/audit/bdlg/bdlg__edit-tracks-vias.png`, `D:/kelvin/polish/audit/bdlg/bdlg__delete-items.png`, `D:/kelvin/polish/audit/bdlg/bdlg__swap-layers.png`, `D:/kelvin/polish/audit/bdlg/bdlg__change-footprints.png`, `D:/kelvin/polish/audit/bdlg/bdlg__update-footprints.png`, `D:/kelvin/polish/audit/bdlg/bdlg__import-netlist.png`, `D:/kelvin/polish/audit/bdlg/bdlg__reannotate.png`, `D:/kelvin/polish/audit/bdlg/bdlg__zone-manager.png`, `D:/kelvin/polish/audit/board/board__move-exact.png`, `D:/kelvin/polish/audit/board/board__create-array.png` |
| Setup (classic) | `D:/kelvin/polish/audit/bdlg/bdlg__board-setup*.png` (7), `D:/kelvin/polish/audit/schdlg/schdlg__schematic-setup*.png` (3), `D:/kelvin/polish/audit/bdlg/bdlg__rule-editor*.png` |
| Schematic tools (form) | `D:/kelvin/polish/audit/schdlg/schdlg__annotate.png`, `D:/kelvin/polish/audit/schdlg/schdlg__update-pcb.png`, `D:/kelvin/polish/audit/schdlg/schdlg__update-pcb-report.png`, `D:/kelvin/polish/audit/schdlg/schdlg__update-schematic-from-pcb.png`, `D:/kelvin/polish/audit/schdlg/schdlg__update-symbols.png`, `D:/kelvin/polish/audit/schdlg/schdlg__change-symbols.png`, `D:/kelvin/polish/audit/schdlg/schdlg__assign-netclass.png`, `D:/kelvin/polish/audit/schdlg/schdlg__rescue-symbols.png`, `D:/kelvin/polish/audit/schdlg/schdlg__export-netlist.png` |
| Schematic tools (classic) | `D:/kelvin/polish/audit/schdlg/schdlg__symbol-fields-table.png`, `D:/kelvin/polish/audit/schdlg/schdlg__footprint-assignment.png`, `D:/kelvin/polish/audit/schdlg/schdlg__bom-dialog.png`, `D:/kelvin/polish/audit/schdlg/schdlg__page-settings-schematic.png`, `D:/kelvin/polish/audit/schdlg/schdlg__sim-model-editor.png` |
| Checks | `D:/kelvin/polish/audit/checks/checks__*.png` (16) |
| Fab output (form) | `D:/kelvin/polish/audit/fab/fab__plot-board.png`, `D:/kelvin/polish/audit/fab/fab__plot-board-pdf.png`, `D:/kelvin/polish/audit/fab/fab__drill-files.png`, `D:/kelvin/polish/audit/fab/fab__placement-files.png`, `D:/kelvin/polish/audit/fab/fab__generate-bom.png`, `D:/kelvin/polish/audit/fab/fab__export-ipc2581.png`, `D:/kelvin/polish/audit/fab/fab__export-odb.png`, `D:/kelvin/polish/audit/fab/fab__export-vrml.png`, `D:/kelvin/polish/audit/fab/fab__print-board.png`, `D:/kelvin/polish/audit/fab/fab__produce-pcb.png`, `D:/kelvin/polish/audit/schdlg/schdlg__plot-schematic.png`, `D:/kelvin/polish/audit/schdlg/schdlg__print-schematic.png` |
| Preferences and libraries (classic) | `D:/kelvin/polish/audit/pref/pref__*.png` (20) |
| Confirmations and errors | `D:/kelvin/polish/audit/misc/misc__confirm-*.png` (7), `D:/kelvin/polish/audit/misc/misc__autosave-recovery.png` |
| Find | `D:/kelvin/polish/audit/bdlg/bdlg__find*.png`, `D:/kelvin/polish/audit/sch/sch__find-*.png` |
| Other tools | `D:/kelvin/polish/audit/misc/misc__image-converter*.png`, `D:/kelvin/polish/audit/misc/misc__vcs-*.png`, `D:/kelvin/polish/audit/misc/misc__remote-*.png`, `D:/kelvin/polish/audit/misc/misc__import-non-kicad*.png`, `D:/kelvin/polish/audit/misc/misc__embedded-files.png`, `D:/kelvin/polish/audit/misc/misc__job-execute.png`, `D:/kelvin/polish/audit/misc/misc__python-console.png`, `D:/kelvin/polish/audit/pref/pref__pcm*.png`, `D:/kelvin/polish/audit/palette/palette__about.png`, `D:/kelvin/polish/audit/palette/palette__hotkeys*.png` |

### Error and empty states seen

| State | Picture | Text the user reads |
| --- | --- | --- |
| No symbol open | `D:/kelvin/polish/audit/symed/symed__symbol-empty.png` | "No symbol is open / Type to filter the tree. Press Down, then Enter, to open a symbol." |
| No footprint open | `D:/kelvin/polish/audit/fped/fped__footprint-empty.png` | "No footprint is open / Pick a footprint in the library tree to edit it." |
| Symbol does not exist | `D:/kelvin/polish/audit/symed/symed__symbol-missing.png` | "Device:Nothing_Here did not open / Library Device has no symbol Nothing_Here. Pick another symbol in the tree." |
| Chooser, no match | `D:/kelvin/polish/audit/sch/sch__sheet-chooser-none.png` | "No symbol matches "zzzzqq". The search reads names, descriptions and keywords." |
| Checks not run | `D:/kelvin/polish/audit/checks/checks__checks-not-run.png` | "Not checked yet / Run ERC to show the electrical rules check markers here and on the canvas." |
| No Gerber files | `D:/kelvin/polish/audit/fab/fab__gerber-empty.png` | "No Gerber files are open / Drop Gerber, drill, job, or zip files here. Kelvin also opens them from its command line." |
| Not under version control | `D:/kelvin/polish/audit/misc/misc__vcs-changes.png` | "Not under version control / This project is not in a Git repository. Adding it creates one in the project folder." and a button. |
| Simulator, not run | `D:/kelvin/polish/audit/misc/misc__simulator.png` | "Run the simulation / Press Run Simulation, or Enter in the command field." |
| Export failed | `D:/kelvin/polish/audit/fab/fab__export-failed.png` | "Failed to create file 'D:/kelvin/tmp/no-such-directory/board.hyp': The system cannot find the path specified. Type another output file." |
| Save failed | `D:/kelvin/polish/audit/misc/misc__confirm-error.png` | "Error / The file could not be saved. / The disk is full or the file is read only." |
| Inspector bound | `D:/kelvin/polish/audit/inspect/inspect__inspect-error.png` | "Clearance: Value must be greater than or equal to 0 mm" |
| Board setup bound | `D:/kelvin/polish/audit/bdlg/bdlg__board-setup-error.png` | "Minimum drill size must be at least 0.0508 mm." |
| Library table row | `D:/kelvin/polish/audit/pref/pref__symbol-libraries-error.png` | "Library must have a nickname." |
| Engine form failed | `D:/kelvin/polish/audit/palette/palette__palette-form-failed.png` | "the item has no property named "Colour of the moon"; item.properties lists them" |
| Package install failed | `D:/kelvin/polish/audit/pref/pref__pcm-progress-failed.png` | "Version 2.1.0 of package org.example.bom not found!" |
| Python console | `D:/kelvin/polish/audit/misc/misc__python-console.png` | A Python traceback, then "ModuleNotFoundError: No module named 'kipy' / The Python process ended." |

## 2. Task walk-throughs

Pictures are in `D:/kelvin/polish/audit/tasks/`. A step picture shows the screen after that step. "Actions" counts key presses, clicks, and typed strings.

### T1. Open a project — completed, 2 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 0 | Start Kelvin with no project | Start screen (`D:/kelvin/polish/audit/tasks/t01-open__00-start.png`). |
| 1 | Click "Open Project" | A native dialog "Open Existing Project", filter "KiCad Project Files", in `Documents\KiCad\10.0\projects` (from `--tree`; `D:/kelvin/polish/audit/tasks/t01-open__01-click-open-project.png`). |
| 2 | Pick `pic_programmer.kicad_pro` | The board view at 209 % (`D:/kelvin/polish/audit/tasks/t01-open__02-pick-file.png`). |

Where a new user stops: nowhere. The project opens on the Board view, not on the Schematic. A user who starts a design from the schematic must change the tab.

### T2. Find and place a symbol — completed, 6 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 0 | Click the "Schematic" tab | The sheet at 111 %. |
| 1 | Press A | "Choose Symbol (26 items loaded)", the list "-- Already Placed --" (`D:/kelvin/polish/audit/tasks/t02-place-symbol__01-press-A.png`). |
| 2 | Type "lm358" | The match list. |
| 3 | Press Enter | The chooser closes. No symbol is at the cursor. The status bar centre says "Place Symbols · click to place Amplifier_Operational:LM358; R turns it, X and Y mirror it" (`D:/kelvin/polish/audit/tasks/t02-place-symbol__03-enter.png`). |
| 4 | Move the pointer | The symbol follows the pointer. |
| 5 | Click | U?A is placed. Toast "Place symbol / 1 item changed / Undo Ctrl Z". History pill. The status bar says "Edited". The tool goes on: "click to place the next unit of Amplifier_Operational:LM358" (`D:/kelvin/polish/audit/tasks/t02-place-symbol__05-click-place.png`). |
| 6 | Press Escape | The tool ends (`D:/kelvin/polish/audit/tasks/t02-place-symbol__06-escape.png`). |

Where a new user stops: after step 3, the screen shows no symbol until the pointer moves (F25). After step 5, the tool asks for the next unit because "Place all units" is on by default; a user who wanted one op-amp must know to press Escape.

### T3. Wire two pins — completed, 5 actions after a zoom

| Step | Action | What the user sees |
| --- | --- | --- |
| 1 | Zoom in with the wheel | At 111 % the pins of J1 are about 4 px apart. At 842 % they can be hit. |
| 2 | Point at pin 1, press W | The tool is on. The wire has started at the pointer, but nothing on screen shows it (`D:/kelvin/polish/audit/tasks/t03-wire-b__02-press-W-on-pin1.png`). |
| 3 | Move to pin 6 | The wire follows (`D:/kelvin/polish/audit/tasks/t03-wire-b__03-move-to-pin6.png`). |
| 4 | Click pin 6 | The wire ends at the pin. Toast "Add wire / 1 item changed" (`D:/kelvin/polish/audit/tasks/t03-wire-b__04-click-pin6.png`). |

First try (`D:/kelvin/polish/audit/tasks/t03-wire__*.png`): W, then a click on pin 1, as with a drawing tool. The click ended a zero-length wire. The status bar went back to "Draw Wires · click where it starts" (`D:/kelvin/polish/audit/tasks/t03-wire__03-click-pin1.png`). Nothing said what happened (F7).

### T4. Annotate and run ERC — completed, 7 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 1–3 | Ctrl K, "annotate", Enter | "Annotate Schematic schematic.annotate" (`D:/kelvin/polish/audit/tasks/t04-annotate-erc__03-enter.png`). Scope, Order, Options, Numbering; "Annotate or Clear Annotation reports here." |
| 4 | Click "Annotate" | "Annotation complete.", "1 action". Toast "Annotate / 124 items changed". Title dot, "Edited" (`D:/kelvin/polish/audit/tasks/t04-annotate-erc__04-click-annotate.png`). The demo was already annotated (F8). |
| 5 | Escape | The dialog closes. |
| 6 | Click "Run ERC" in the Checks panel | "Electrical rules checked / 0 errors, 44 warnings." The tooltip "Electrical Rules Checker" stays over the panel (`D:/kelvin/polish/audit/tasks/t04-annotate-erc__06-run-erc.png`, F15). |

Where a new user stops: the palette is the only route shown on screen; the Annotate command has no button in the schematic view.

### T5. Assign footprints — completed, 10 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 1–2 | Ctrl K, "assign footprints" | Three rows: "Assign footprints  Engine · symbol.assign_footprints" (selected), "Assign Footprints...  Tools · symbol.assign_footprints", "Assign footprints automatically  Engine · …" (`D:/kelvin/polish/audit/tasks/t05-assign-fp__02-type-assign.png`). |
| 3 | Enter on the first row | A form "assignments required" with the help 'A list of {"reference": "R1", "footprint": "Resistor_SMD:R_0805_2012Metric"}, applied in order.' (`D:/kelvin/polish/audit/tasks/t05-assign-fp__04-wait.png`, F2). |
| 3' | Down, Enter (second row) | "Assign Footprints" window. The focus ring is on "Delete Assignment" (`D:/kelvin/polish/audit/tasks/t05-assign-fp__05-wait-tool.png`, F3). Filters are off: "No Filtering: 15472 matching footprints", first row "Reverb_BTDR-1H" for capacitor C1. |
| 4–5 | Click the search field, type "CP_Radial_D10" | 7 matches (`D:/kelvin/polish/audit/tasks/t05-assign-fp__07-type-cp-radial.png`). |
| 6 | Click "CP_Radial_D10.0mm_P5.00mm" | Preview and description. |
| 7 | Click "Assign" | C1 gets the footprint. "63 symbols, 1 changed" (`D:/kelvin/polish/audit/tasks/t05-assign-fp__09-click-assign.png`). |
| 8 | Click "OK" | The window closes. History "Assign footprints · You". No toast (F31). |

### T6. Update the board from the schematic — completed, 5 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 1–2 | Ctrl K, "update pcb" | "Update PCB from Schematic...  F8" is the first row (`D:/kelvin/polish/audit/tasks/t06-update-pcb__02-type-update.png`). |
| 3 | Enter | "Update PCB from Schematic board.update_from_schematic". "Perform dry run reports what Update PCB would do. Update PCB makes the changes." (`D:/kelvin/polish/audit/tasks/t06-update-pcb__04-wait.png`). |
| 4 | Click "Update PCB" | 66 report lines, most "Processing symbol '…'", two amber "No net found for component J1 pad SH". Footer "2 warnings". The dialog stays open (`D:/kelvin/polish/audit/tasks/t06-update-pcb__05-click-update.png`, F36). |
| 5 | Escape, click "Board" | The board. The tooltip "Show the board Ctrl 1" stays over the Layers panel (`D:/kelvin/polish/audit/tasks/t06-update-pcb__07-board-tab.png`). |

### T7. Move and rotate a footprint — completed, 5 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 1 | Click on C2 near its reference text | "Footprint text of C2 (C2)" is selected; the whole board dims (`D:/kelvin/polish/audit/tasks/t07-move-rotate__01-click-C2.png`). |
| 2 | Press R | Toast "Not done / id 8b4880ca-db5a-4633-9ff6-03dd4ebffa70 is inside item 00000000-0000-0000-0000-000054032b95; commands take 00000000-0000-0000-0000-000054032b95, and item.replace changes what is inside it" (`D:/kelvin/polish/audit/tasks/t07-move-rotate__02-press-R.png`, F4). |
| 3–5 | M, move, click | The parent footprint moves. Toast "Move items / 1 item changed". |
| 1' | Click on the body of C2 | The footprint is selected; the inspector shows "C2 Footprint" (`D:/kelvin/polish/audit/tasks/t07b-rotate-body__01-click-C2-body.png`). |
| 2' | Press R | C2 turns 90° about its anchor at pad 1. Toast "Rotate items" (`D:/kelvin/polish/audit/tasks/t07b-rotate-body__02-press-R.png`). |

### T8. Route a track with a via — not completed as intended, 5 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 1 | Point at pad 1 of C1 (VCC), press X | The net lights up; the board dims; a red preview. Toast "Not routed / a route is in progress; fix, finish or cancel it first" (`D:/kelvin/polish/audit/tasks/t08-route-via__01-hover-pad-press-X.png`, F5). |
| 2 | Move | The preview follows. Status "Route Single Track · Walk around". |
| 3 | Press V | A grey via ring follows the cursor (`D:/kelvin/polish/audit/tasks/t08-route-via__03-press-V.png`). The layer in the status bar stays "top_layer". |
| 4 | Move | The new segment is still red (top layer) (`D:/kelvin/polish/audit/tasks/t08-route-via__04-move-2.png`). |
| 5 | Double-click | The route ends. Toast "Routing / 4 items changed". No via ring is visible at the end (`D:/kelvin/polish/audit/tasks/t08-route-via__06-escape.png`, F6). |

### T9. Fill zones, run DRC, go to a violation — completed, 4 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 1 | Press B | Toast "Fill all zones / 64 items changed" (`D:/kelvin/polish/audit/tasks/t09-fill-drc__01-press-B.png`). |
| 2–3 | Click "DRC", click "Run DRC" | "Design rules checked / 0 errors, 41 warnings." Yellow markers on the canvas. Counters Violations 41, Unconnected 0, "Parity not run", Ignored 4 (`D:/kelvin/polish/audit/tasks/t09-fill-drc__03-run-drc.png`). |
| 4 | Click a violation row | The canvas zooms to 962 % on C2 and selects it. The inspector takes the right column. The Checks panel shrinks to its header (`D:/kelvin/polish/audit/tasks/t09-fill-drc__06-click-violation.png`, F9). |

### T10. Find a net or a part by name — completed with the palette, 2 actions each

| Step | Action | What the user sees |
| --- | --- | --- |
| 1–2 | Ctrl K, "U3" | "Parts: U3 7805 TO-220-3_Horizontal_TabDown" (`D:/kelvin/polish/audit/tasks/t10-find__02-type-U3.png`). |
| 3 | Enter | U3 is selected; the view zooms to 865 % (`D:/kelvin/polish/audit/tasks/t10-find__03-enter.png`). |
| 4–5 | Ctrl K, "#VPP" | Nets VPP (6 pads), /VPP_ON (3), /VPP/MCLR (5) (`D:/kelvin/polish/audit/tasks/t10-find__05-type-net.png`). |
| 6 | Enter | The net is highlighted. The inspector still shows U3 (`D:/kelvin/polish/audit/tasks/t10-find__06-enter-net.png`). |
| 7 | Escape, Ctrl+F | "Find on the board" bar with Aa, Word, .*, More (`D:/kelvin/polish/audit/tasks/t10-find__07-ctrl-f.png`). |
| 8 | Type "R15" | The field stays empty. Toast "Select something first." (`D:/kelvin/polish/audit/tasks/t10-find__08-type-find.png`, F1). |

### T11. Change a property of several selected items — completed, 6 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 0 | Drag a box from the edge of J1 | J1 moves. Toast "Move items / 1 item changed" (`D:/kelvin/polish/audit/tasks/t11-multi-edit__01-box-select.png`, F29). |
| 1 | Click a track | The track is selected. |
| 2 | Shift-click a second track | A pick menu: "Track [VPP] on bottom_layer, length 1.524…", "Track [VPP] on bottom_layer, length 3.5921 mm", "Select All", "Show More Choices..." (`D:/kelvin/polish/audit/tasks/t11-multi-edit__02-shift-click-track-2.png`). |
| 3 | Click "Select All" | "2 objects selected"; Start X and Start Y "Mixed" (`D:/kelvin/polish/audit/tasks/t11-multi-edit__03-menu-select-all.png`). |
| 4–6 | Click Width, type 0.8, Enter | Width 0.8 mm. History "Edit Properties · You". No toast (`D:/kelvin/polish/audit/tasks/t11-multi-edit__06-enter.png`). |

### T12. Export Gerber and drill files — completed, 12 actions

| Step | Action | What the user sees |
| --- | --- | --- |
| 1–3 | Ctrl K, "plot", Enter | "Plot pcb.plot". Two layers are ticked: F.Cu and F.CrtYd (`D:/kelvin/polish/audit/tasks/t12-fab__04-wait.png`). |
| 4 | Click "Copper", then six layer boxes | 8 of 20 ticked. "Copper" replaced the ticks; it did not add to them (`D:/kelvin/polish/audit/tasks/t12-fab__05-tick-fab-layers.png`). |
| 5 | Enter | 8 files written. The dialog closes. Toast "Plot / Wrote 8 files into C:\…\pic_programmer." History "Set plot settings · You"; the status bar says "Edited" (`D:/kelvin/polish/audit/tasks/t12-fab__07-wait-plot.png`, F37). |
| 6 | Click where "Generate Drill Files..." was | The dialog is gone; the click selects the GND zone (`D:/kelvin/polish/audit/tasks/t12-fab__08-generate-drill.png`). |
| 7–9 | Ctrl K, "drill", Enter | "Generate Drill Files pcb.drill" at the right side of the window (`D:/kelvin/polish/audit/tasks/t12b-drill__03-enter.png`). |
| 10 | Enter | Toast "Generate Drill Files / Wrote 5 files into …" (`D:/kelvin/polish/audit/tasks/t12b-drill__05-wait.png`). |

## 3. Findings

Severity: 1 blocks or misleads; 2 costs real time or causes doubt; 3 friction or inconsistency; 4 cosmetic. Confidence: high (seen directly and repeated), medium (seen once, or the cause is not certain), low (inference).

### Input that goes to the wrong place

**F1. Find bar does not take the focus.** Board view. Ctrl+F opens "Find on the board", but the field has no focus; typed letters go to the canvas as hotkeys. "R15" gave the toast "Select something first." because R is Rotate. With a selection, the letters would edit the design. Evidence: `D:/kelvin/polish/audit/tasks/t10-find__07-ctrl-f.png`, `D:/kelvin/polish/audit/tasks/t10-find__08-type-find.png`, T10 steps 7–8. Severity 1. Confidence high.

**F2. The palette ranks agent commands above the human tool.** Palette. For "assign footprints", the first row is "Assign footprints Engine · symbol.assign_footprints". Enter opens a form that asks for JSON ("A list of {"reference": "R1", …}"). The tool the user wants is the second row. Evidence: `D:/kelvin/polish/audit/tasks/t05-assign-fp__02-type-assign.png`, `D:/kelvin/polish/audit/tasks/t05-assign-fp__04-wait.png`, T5 step 3. Severity 1. Confidence high.

**F3. Assign Footprints opens with the focus on a destructive button.** The focus ring is on "Delete Assignment". Enter or Space would clear the footprint of C1. Evidence: `D:/kelvin/polish/audit/tasks/t05-assign-fp__05-wait-tool.png`. Severity 1. Confidence high (focus ring seen; the key press was not tried).

**F7. The wire tool starts without a sign.** Schematic. W with the pointer on a pin starts a wire there and shows nothing until the pointer moves. A click on the same pin then ends a zero-length wire and resets the tool to "click where it starts". Evidence: `D:/kelvin/polish/audit/tasks/t03-wire__03-click-pin1.png`, `D:/kelvin/polish/audit/tasks/t03-wire-b__02-press-W-on-pin1.png`. Severity 2. Confidence high. KiCad behaves the same for W; the missing feedback is Kelvin's.

### Messages that do not help

**F4. Raw engine errors in toasts.** Board view. R on a selected footprint text shows "Not done / id 8b4880ca-db5a-4633-9ff6-03dd4ebffa70 is inside item 00000000-…-000054032b95; commands take …, and item.replace changes what is inside it". It names UUIDs and engine commands. It does not say what to do. Rotating a footprint text is a normal KiCad action. Evidence: `D:/kelvin/polish/audit/tasks/t07-move-rotate__02-press-R.png`. Severity 1. Confidence high.

**F5. Error toast at the start of each route.** Board view, route tool. X on a pad shows "Not routed / a route is in progress; fix, finish or cancel it first" while the route starts normally. The text is lower case and names no action. Evidence: `D:/kelvin/polish/audit/tasks/t08-route-via__01-hover-pad-press-X.png`, `D:/kelvin/polish/audit/tasks/t08-route-via__02-move-1.png`. Severity 1. Confidence high.

**F13. "Produce PCB" shows format strings.** The dialog shows "from %s", "Details: %s", and "Sends production files to manufacturer from KiCad", with only "OK". Evidence: `D:/kelvin/polish/audit/fab/fab__produce-pcb.png`. Severity 2. Confidence high.

**F16. The save error names no file and no recovery.** "Error / The file could not be saved. / The disk is full or the file is read only." Only "OK". Evidence: `D:/kelvin/polish/audit/misc/misc__confirm-error.png`. Severity 2. Confidence high.

**F17. Engine form errors in engine words.** "the item has no property named "Colour of the moon"; item.properties lists them". Evidence: `D:/kelvin/polish/audit/palette/palette__palette-form-failed.png`. Severity 3. Confidence high.

**F18. New project form: wrong error and a placeholder that looks like a value.** The name field shows "my-board" in grey; it is a placeholder. "Create" looks enabled with no name. The error says "Enter a project name and a folder." while the folder is filled, and a second line repeats "Enter a project name.". Evidence: `D:/kelvin/polish/audit/manager/manager__manager-error.png`, `D:/kelvin/polish/audit/start-no-project.png`. Severity 2. Confidence high.

**F19. Package install failure gives no next step.** "Version 2.1.0 of package org.example.bom not found!" in red. Evidence: `D:/kelvin/polish/audit/pref/pref__pcm-progress-failed.png`. Severity 3. Confidence high.

**F20. Library table error is far from its field.** "Library must have a nickname." sits in the footer; the red cell is in the table. OK stays enabled. Evidence: `D:/kelvin/polish/audit/pref/pref__symbol-libraries-error.png`. Severity 3. Confidence high.

**F43. The Python console shows a raw traceback.** It shows paths of the build worktree and "ModuleNotFoundError: No module named 'kipy' / The Python process ended." with no next step. Evidence: `D:/kelvin/polish/audit/misc/misc__python-console.png`. Severity 2. Confidence medium: the cause can be this machine's Python setup; the presentation is the finding.

### State changes the user did not make

**F8. A no-op annotation reports 124 changes.** On the annotated demo, with "Keep existing annotations", Annotate reports "Annotation complete." and the toast "Annotate / 124 items changed". The title gets the edited dot. Evidence: `D:/kelvin/polish/audit/tasks/t04-annotate-erc__04-click-annotate.png`, `D:/kelvin/polish/audit/tasks/t04-annotate-erc__05-escape.png`. Severity 2. Confidence high.

**F37. Plotting marks the board edited.** After Plot, History says "Set plot settings · You" and the status bar says "Edited". Evidence: `D:/kelvin/polish/audit/tasks/t12-fab__07-wait-plot.png`. Severity 3. Confidence medium: KiCad also stores plot settings in the board file.

**F38. Opening a library footprint records an edit.** The footprint editor opens SOIC-8 and the History pill shows "Edit footprint · You" with undo keys, while the status bar says "Saved". Evidence: `D:/kelvin/polish/audit/fped/fped__footprint-open.png`; the scene only opens the footprint (`crates/app/src/footprint_editor/mod.rs:593`). Severity 3. Confidence medium.

### Results that are not shown

**F6. The via does not appear.** Route tool. V shows a via ring at the cursor, but the status bar layer stays "top_layer", the next segment stays red, and the end of the route has no via ring. Evidence: `D:/kelvin/polish/audit/tasks/t08-route-via__03-press-V.png`, `D:/kelvin/polish/audit/tasks/t08-route-via__04-move-2.png`, `D:/kelvin/polish/audit/tasks/t08-route-via__06-escape.png`. Severity 1. Confidence medium: the scripted timing can differ from a hand; the screen gave no sign either way.

**F9. A click on a violation loses the list.** The canvas zooms to 962 %, the inspector replaces the right column, and the Checks panel shrinks to its header. The violation's message is no longer on screen. Evidence: `D:/kelvin/polish/audit/tasks/t09-fill-drc__06-click-violation.png`. Severity 2. Confidence high.

**F25. The placed symbol is not drawn until the pointer moves.** After Enter in the chooser, the canvas shows nothing at the cursor. Evidence: `D:/kelvin/polish/audit/tasks/t02-place-symbol__03-enter.png`. Severity 3. Confidence high.

**F26. Net highlight leaves the old selection in the inspector.** After "#VPP" Enter, the net is lit and the inspector still shows U3. Evidence: `D:/kelvin/polish/audit/tasks/t10-find__06-enter-net.png`. Severity 3. Confidence high.

**F27. Big zoom jumps.** A palette part pick (865 %), a violation click (962 %), and a selection scene (962 %) zoom far in. The board context is gone. Evidence: `D:/kelvin/polish/audit/tasks/t10-find__03-enter.png`, `D:/kelvin/polish/audit/tasks/t09-fill-drc__06-click-violation.png`, `D:/kelvin/polish/audit/board/board__selection.png`. Severity 3. Confidence high.

**F31. Some edits give a toast and some do not.** Place, wire, move, rotate, annotate, and fill give a toast with Undo. Assign Footprints and an inspector edit give none. Evidence: `D:/kelvin/polish/audit/tasks/t05-assign-fp__10-click-ok.png`, `D:/kelvin/polish/audit/tasks/t11-multi-edit__06-enter.png`, against `D:/kelvin/polish/audit/tasks/t02-place-symbol__05-click-place.png`. Severity 4. Confidence high.

**F36. Update PCB on a matching board gives no summary.** The report is 66 lines of "Processing symbol …". No line says that the board already matched. Evidence: `D:/kelvin/polish/audit/tasks/t06-update-pcb__05-click-update.png`. Severity 3. Confidence high.

### Reach and discoverability

**F10. Tool hints live only in the status bar centre.** "Draw Wires · click to bend; double-click, Enter or a pin ends it; / turns the corner; Shift+Space changes the line mode" is 12 px text at the bottom, far from the cursor. Evidence: `D:/kelvin/polish/audit/tasks/t03-wire-b__02-press-W-on-pin1.png`, `D:/kelvin/polish/audit/sch/sch__sheet-tool-label.png`. Severity 3. Confidence high.

**F11. Keyboard focus does not reach the editor chrome.** In the board view, Tab focuses nothing. The tree has 9 focusable elements, all in the Checks panel. The tool strip, view tabs, layer rows and eyes, and the search field are not focusable. Evidence: `D:/kelvin/polish/audit/tasks/tk-focus-board__01-tab-1.png`, `D:/kelvin/polish/audit/tasks/tk-focus-board__02-tab-2.png`, `--tree` of the board view. Severity 2. Confidence high.

**F12. The menu bar is hidden.** The menus (File, Edit, Zoom, Transform, Select, Route, Place, Grid, Display, Editors) open only from "..." at the end of the tool strip. The picture shows no "Help" entry in that list, although `crates/app/src/shell/palette/menubar.rs` defines a Help menu. Evidence: `D:/kelvin/polish/audit/board/board__board-tools-flyout.png`. Severity 2. Confidence high.

**F21. Twenty-five unlabeled icons.** The schematic tool strip has 25 icon buttons; the board strip has 15. The names exist only as tooltips. Evidence: `D:/kelvin/polish/audit/sch/sch__sheet-plain.png`, `D:/kelvin/polish/audit/board/board__board.png`. Severity 3. Confidence high.

**F22. Annotate, ERC setup, and Assign Footprints have no button in the schematic view.** The walk-throughs reached them only through the palette or menus. Evidence: T4, T5. Severity 3. Confidence medium (the "..." menus may hold them).

**F23. The Gerber viewer's empty state has no open command.** It says to drop files or use the command line. Evidence: `D:/kelvin/polish/audit/fab/fab__gerber-empty.png`. Severity 2. Confidence high.

**F24. "Kelvin keys" is unexplained.** The status bar shows "Kelvin keys". It is text, not a control. The switch lives in the palette ("Switch between Kelvin and KiCad keys", Alt K). Evidence: `D:/kelvin/polish/audit/board/board__board.png`, `--tree` of the status bar, `D:/kelvin/polish/audit/palette/palette__palette-empty.png`. Severity 3. Confidence high.

**F28. Unfinished commands are visible.** The palette lists "Rescue — Kelvin does not have this command yet." Evidence: `D:/kelvin/polish/audit/palette/palette__palette-menus.png`. Severity 3. Confidence high.

**F29. A box drag that starts on a courtyard moves the part.** On a dense board, a drag from J1's edge moved J1. Evidence: `D:/kelvin/polish/audit/tasks/t11-multi-edit__01-box-select.png`. Severity 3. Confidence high. KiCad does the same.

**F30. The pick menu for overlapping items.** The rows differ only in a truncated length ("length 1.524…", "length 3.5921 mm"). "Show More Choices..." uses three dots. The menu stays open while the inspector already edits the first item. Evidence: `D:/kelvin/polish/audit/tasks/t11-multi-edit__02-shift-click-track-2.png`. Severity 3. Confidence high.

**F32. The symbol chooser's button says "OK".** Evidence: `D:/kelvin/polish/audit/sch/sch__sheet-chooser.png`. Severity 4. Confidence high.

**F33. "Place all units" is on by default.** After one LM358 the tool asks for the next unit. Evidence: `D:/kelvin/polish/audit/tasks/t02-place-symbol__05-click-place.png`. Severity 3. Confidence medium (a KiCad setting).

### Two names for one thing

**F34. One concept, two names.** Evidence and pairs:
- "PCB Editor", "Schematic Editor" buttons in the project manager, and the tabs "Board", "Schematic" (`D:/kelvin/polish/audit/manager/manager__manager-files.png`).
- "Output directory" in Plot, "Output folder" in Generate Drill Files (`D:/kelvin/polish/audit/tasks/t12-fab__04-wait.png`, `D:/kelvin/polish/audit/tasks/t12b-drill__03-enter.png`).
- "Restore Defaults" and "Reset to Defaults" in the same button row (`D:/kelvin/polish/audit/pref/pref__preferences-hotkeys.png`, `D:/kelvin/polish/audit/palette/palette__hotkeys.png`).
- "Drill Files (.drl)..." in the palette, "Generate Drill Files" as the dialog title.
- "Exclude From Bill of Materials" in the inspector, "Exclude from bill of materials" in Footprint Properties (`D:/kelvin/polish/audit/bdlg/bdlg__footprint-properties.png`).
- Layer names: "F.Silkscreen" and "top_layer" in the Layers panel; "F.SilkS", "F.Cu", "F.CrtYd" in Plot (`D:/kelvin/polish/audit/tasks/t12-fab__04-wait.png`).

Severity 3. Confidence high.

**F70. The Net Inspector shows an escape code in a net name.** It lists "/VPP{slash}MCLR"; the palette lists the same net as "/VPP/MCLR". Evidence: `D:/kelvin/polish/audit/board/board__net-inspector.png`, `D:/kelvin/polish/audit/tasks/t10-find__05-type-net.png`. Severity 2. Confidence high.

**F35. The palette and dialog titles show engine identifiers.** "Plot pcb.plot", "Annotate Schematic schematic.annotate", "Update PCB from Schematic board.update_from_schematic", "Footprint Properties footprint.set_properties", palette rows "Engine · symbol.assign_footprints". Evidence: `D:/kelvin/polish/audit/tasks/t04-annotate-erc__03-enter.png`, `D:/kelvin/polish/audit/fab/fab__plot-board.png`, `D:/kelvin/polish/audit/bdlg/bdlg__footprint-properties.png`. Severity 3. Confidence high.

**F39. Engine forms show the agent schema.** "Move items item.move": an "ids required" field holding a raw UUID, fields "dx" and "dy", and a description in nanometres while the fields take millimetres. Evidence: `D:/kelvin/polish/audit/palette/palette__palette-form.png`. Severity 2. Confidence high.

### Visual consistency

**F14. Two dialog systems.** Form dialogs have the engine name in the title, a footer summary ("1 changed · footprint"), and a small borderless primary button with a broken glyph. Classic dialogs have a sidebar or tabs and "Cancel" "OK". Evidence: `D:/kelvin/polish/audit/bdlg/bdlg__footprint-properties.png` against `D:/kelvin/polish/audit/bdlg/bdlg__board-setup.png`. Severity 3. Confidence high.

**F40. The Enter glyph renders as an empty box.** The palette footer and every form dialog's primary button use U+21B5 (`crates/app/src/shell/palette.rs:418`, `palette/form.rs:1617`, `palette/form.rs:1621`). The fonts lack it, so a box shows. Evidence: `D:/kelvin/polish/audit/palette/palette__palette-empty.png`, `D:/kelvin/polish/audit/fab/fab__plot-board.png`. Severity 3. Confidence high.

**F41. Five styles of primary button.** Accent fill ("Create", "Annotate", "Update PCB"), white fill ("OK" in Board Setup, "Next" in the wizard), framed ("Run DRC...", "Generate Drill Files..."), borderless text with a box glyph ("Plot", "Apply"), and plain text in rows ("Add Existing Add Row Move Up…"). In Plot, the primary "Plot" is the weakest control on the dialog. Evidence: `D:/kelvin/polish/audit/start-no-project.png`, `D:/kelvin/polish/audit/tasks/t04-annotate-erc__03-enter.png`, `D:/kelvin/polish/audit/bdlg/bdlg__board-setup.png`, `D:/kelvin/polish/audit/start/start__start-wizard.png`, `D:/kelvin/polish/audit/fab/fab__plot-board.png`, `D:/kelvin/polish/audit/pref/pref__symbol-libraries.png`. Severity 3. Confidence high.

**F42. Text buttons with no frame.** Library tables ("Add Existing Add Row Move Up Move Down Open Table Edit Options Remove"), the hotkeys page (10 buttons in two rows), the simulator ("Open workbook Save workbook Save as..."), Assign Footprints' top row. They read as a sentence. Evidence: `D:/kelvin/polish/audit/pref/pref__symbol-libraries.png`, `D:/kelvin/polish/audit/pref/pref__preferences-hotkeys.png`, `D:/kelvin/polish/audit/misc/misc__simulator.png`. Severity 4. Confidence high.

**F44. Case and spelling mix.** Title Case in the inspector and menus ("Minimum Island Area", "Cross-probe Selected Items"), sentence case in forms. History shows "Edit Properties · You" next to "Move items". UK "colours" in the palette, US "Center on Cross-probe" in the Checks panel. Evidence: `D:/kelvin/polish/audit/inspect/inspect__inspect-zone.png`, `D:/kelvin/polish/audit/tasks/t11-multi-edit__06-enter.png`, `D:/kelvin/polish/audit/palette/palette__palette-empty.png`. Severity 4. Confidence high.

**F45. Number formats differ.** Search pane "110.4900 mm" (4 decimals), inspector "84.582 mm" (3). Board zoom "209%", 3D "Zoom 1.00". Orientation "180" with no degree sign in the schematic inspector, "90°" on the board. Evidence: `D:/kelvin/polish/audit/board/board__search-pane.png`, `D:/kelvin/polish/audit/3d/3d__3d-loaded.png`, `D:/kelvin/polish/audit/sch/sch__context-symbol.png`. Severity 4. Confidence high.

**F46. Corner radii outside the tokens.** The code has 66 literal `.radius(n)` calls outside `crates/app/src/theme` with 10 values (1, 1.5, 2, 3, 4, 5, 6, 7, 8, 12). Evidence: `grep -rnoE "\.radius\([0-9.]+\)" crates/app/src`. Severity 4. Confidence high for the code; the visual effect was not measured.

**F47. The 3D view is the only light surface.** It draws KiCad's lavender-to-white gradient inside the dark chrome. Evidence: `D:/kelvin/polish/audit/3d/3d__3d-loaded.png`. Severity 3. Confidence high.

**F48. ASCII punctuation in labels.** "-- Already Placed --", "Show More Choices...", "Browse..." next to "Browse…". Evidence: `D:/kelvin/polish/audit/sch/sch__sheet-chooser-empty.png`, `D:/kelvin/polish/audit/tasks/t11-multi-edit__02-shift-click-track-2.png`, `D:/kelvin/polish/audit/start-no-project.png`. Severity 4. Confidence high.

**F49. Two weights for values with no meaning.** The zone inspector shows some values bold white ("0", "Solid fill", "0.508") and others grey ("0°", "1 mm"). Evidence: `D:/kelvin/polish/audit/inspect/inspect__inspect-zone.png`. Severity 4. Confidence medium.

### Space, truncation, and layout

**F15. Tooltips stay after a click.** "Electrical Rules Checker", "Design Rules Checker", and "Show the board Ctrl 1" stay over the panel after the click, and cover "Cross-probe Selected Items" and the Layers panel. Evidence: `D:/kelvin/polish/audit/tasks/t04-annotate-erc__06-run-erc.png`, `D:/kelvin/polish/audit/tasks/t09-fill-drc__05-wait-more.png`, `D:/kelvin/polish/audit/tasks/t06-update-pcb__07-board-tab.png`. Severity 3. Confidence high.

**F50. The context menu runs off a small window.** At 1280x720, rows after "Paste" are cut off with no scroll sign. At 1920x1080 the footprint menu reaches the bottom edge. Evidence: `D:/kelvin/polish/audit/small/small__context-footprint.png`, `D:/kelvin/polish/audit/board/board__context-footprint.png`. Severity 2. Confidence high.

**F51. The inspector clips its last rows.** "Exclude From Bill of Materials" is cut by the "Footprint properties..." button. The zone inspector fades out at "Thermal Relief Gap" with about 330 px of empty space below the Checks panel. Evidence: `D:/kelvin/polish/audit/board/board__selection.png`, `D:/kelvin/polish/audit/inspect/inspect__inspect-zone.png`, `D:/kelvin/polish/audit/small/small__inspect-zone.png`. Severity 3. Confidence high.

**F52. The Checks panel is always open.** It takes the right column in every editor. On the board view it shows the ERC tab. Under a selection it shrinks to a header. Evidence: `D:/kelvin/polish/audit/board/board__board.png`, `D:/kelvin/polish/audit/sch/sch__context-symbol.png`. Severity 3. Confidence high.

**F53. Check messages truncate at the start.** Rows read "…library 'Capacitor_THT'"; the kind of problem is cut off. Evidence: `D:/kelvin/polish/audit/checks/checks__checks-detail.png`, `D:/kelvin/polish/audit/tasks/t04-annotate-erc__07-wait.png`. Severity 3. Confidence high.

**F54. Library trees truncate the part that differs.** Fourteen rows read "SOIC-8-1EP_3.9x4.9mm_P1.27mm_EP2.41x…". Evidence: `D:/kelvin/polish/audit/fped/fped__footprint-open.png`. Severity 3. Confidence high.

**F55. Other truncation.** Toast title "Update or change footprints fr…" (`D:/kelvin/polish/audit/misc/misc__toast-long-title.png`); chooser description "DIP-8/S…" (`D:/kelvin/polish/audit/sch/sch__sheet-chooser.png`); library description "Amplifiers for current sensors (shunt" (`D:/kelvin/polish/audit/pref/pref__symbol-libraries.png`); hotkey description "Show 3D models eve…" (`D:/kelvin/polish/audit/pref/pref__preferences-hotkeys.png`); pin table header "Orientati…" at 1280x720 (`D:/kelvin/polish/audit/small/small__symbol-pin-table.png`). Severity 4. Confidence high.

**F56. The schematic tool strip wraps at 1280x720.** Six icons move to a second row below the first. Evidence: `D:/kelvin/polish/audit/small/small__sheet-plain.png`. Severity 4. Confidence high.

**F57. Toasts cover the canvas corner.** The toast covers the label "PC-DATA-IN" after a wire. Evidence: `D:/kelvin/polish/audit/tasks/t03-wire-b__04-click-pin6.png`. Severity 4. Confidence high.

**F58. Dialog positions differ.** Plot opens in the centre; Generate Drill Files opens at the right; Zone Properties opens beside an inspector that shows the same properties. Evidence: `D:/kelvin/polish/audit/tasks/t12-fab__04-wait.png`, `D:/kelvin/polish/audit/tasks/t12b-drill__03-enter.png`, `D:/kelvin/polish/audit/bdlg/bdlg__zone-properties.png`. Severity 4. Confidence high.

### Empty and odd values

**F59. Empty fields are blank.** Datasheet, Description, Library Description, and Keywords show nothing in the inspector. The symbol editor shows "Empty hidden" for the same case. Evidence: `D:/kelvin/polish/audit/sch/sch__context-symbol.png`, `D:/kelvin/polish/audit/symed/symed__symbol-open.png`. Severity 4. Confidence high.

**F60. Zone hatch rows show for a solid fill.** Hatch Orientation, Width, Gap, and Minimum Hole Ratio are listed while Fill Mode is "Solid fill". Evidence: `D:/kelvin/polish/audit/inspect/inspect__inspect-zone.png`. Severity 4. Confidence medium.

**F61. The symbol editor draws a hidden field over the body.** The description "Resistor" lies across the symbol and the reference. Evidence: `D:/kelvin/polish/audit/symed/symed__symbol-open.png`. Severity 3. Confidence medium (it can be a "show hidden fields" setting).

**F62. A neutral count in the warning colour.** Footprint Properties shows "0 of 49" private layers in amber. Evidence: `D:/kelvin/polish/audit/bdlg/bdlg__footprint-properties.png`. Severity 4. Confidence high.

**F63. Plot starts with an odd layer set.** F.Cu and F.CrtYd are ticked; B.Cu and Edge.Cuts are not. Evidence: `D:/kelvin/polish/audit/tasks/t12-fab__04-wait.png`. Severity 3. Confidence medium: the set may come from the demo's saved plot settings.

### First run and setup

**F64. The wizard's step count does not match its list.** "Step 1 of 4"; "What happens next" lists 3 steps. "Back" shows on step 1. Evidence: `D:/kelvin/polish/audit/start/start__start-wizard.png`. Severity 3. Confidence high.

**F65. A disabled choice is selected.** "Import settings from a previous version (none found)" is the selected radio. Evidence: `D:/kelvin/polish/audit/start/start__start-wizard-settings-invalid.png`. Severity 3. Confidence high.

**F66. Jargon in settings and tools.** "A variable WGPU_ADAPTER_NAME or WGPU_POWER_PREF in the environment wins." (`D:/kelvin/polish/audit/pref/pref__preferences.png`); "Load OpenGL: board" while loading 3D (`D:/kelvin/polish/audit/3d/3d__3d.png`); BOM generator as a raw command line 'python "D:\KiCad\bin\scripting\plugins\bom_csv_grouped_by_value.py" "%I" "%O.csv"' (`D:/kelvin/polish/audit/schdlg/schdlg__bom-dialog.png`); "Attempt Finish Selected (Autoroute)" (`D:/kelvin/polish/audit/board/board__context-footprint.png`). Severity 3. Confidence high.

### Pointer targets and accessibility

**F67. Small targets.** "Run ERC" and "Run DRC" are 65x20 px. Layer swatches are 22 px wide and one is 10 px tall. Layer eyes are 24x24 px. Tool buttons are 28x28 px. Evidence: `--tree` of the board view (`D:/kelvin/polish/audit/trees/tree-board.json`). Severity 3. Confidence high.

**F68. Controls without an accessible name.** Segmented choices in forms (`arg-scope-0`, `arg-format-0`) have no label; the Checks panel checkboxes have no key; the search field has no name. Evidence: `D:/kelvin/polish/audit/trees/t04-annotate-erc__03-enter.json`, `t12-fab__04-wait.json`. Severity 3. Confidence high.

**F69. Focus on text fields is hard to see.** On the start screen Tab moves the focus to "Search templates" and then "Project name"; the tree marks it visible, but the picture shows only a caret. Evidence: `D:/kelvin/polish/audit/tasks/tk-focus-start__01-tab-1.png`, `D:/kelvin/polish/audit/tasks/tk-focus-start__03-tab-3.png`. Severity 4. Confidence low (the picture is at scale 1; a ring may be faint, not absent).

## 4. What is good

These work well and must not be lost.

- **The command palette.** Ctrl K finds commands, menus, parts (@), and nets (#) in one field. It shows keycaps, categories, and suggested commands. Disabled rows say why ("Revert — The project has no unsaved changes."). Evidence: `D:/kelvin/polish/audit/palette/palette__palette-empty.png`, `D:/kelvin/polish/audit/palette/palette__palette-menus.png`, `D:/kelvin/polish/audit/tasks/t10-find__05-type-net.png`.
- **Undo is visible.** Each edit shows a toast with "Undo Ctrl Z" and a History pill. No confirmation dialog stands in front of a reversible edit. Evidence: `D:/kelvin/polish/audit/tasks/t02-place-symbol__05-click-place.png`.
- **Empty states that tell the next step.** The symbol editor, the footprint editor, the chooser with no match, version control, the simulator, and "Not checked yet" in Checks. See the table in section 1.
- **Errors that recover.** "Failed to create file '…/board.hyp': The system cannot find the path specified. Type another output file." Inline bounds in the inspector and Board Setup. Autosave recovery names the file and both times and offers "Restore Auto-saved / Keep Current / Keep Both / Cancel Open". "Save Changes?" names the file. Evidence: `D:/kelvin/polish/audit/fab/fab__export-failed.png`, `D:/kelvin/polish/audit/inspect/inspect__inspect-error.png`, `D:/kelvin/polish/audit/misc/misc__autosave-recovery.png`, `D:/kelvin/polish/audit/misc/misc__confirm-unsaved.png`.
- **Fab dialogs say what they will write.** "Writes pic_programmer-top_layer.gtl, … into C:\…" in Plot and Drill, and the result toast "Wrote 8 files into …". Evidence: `D:/kelvin/polish/audit/fab/fab__plot-board.png`, `D:/kelvin/polish/audit/tasks/t12-fab__07-wait-plot.png`.
- **Busy states with a way out.** "Building the 3D view … Cancel Esc", "Building zone fills..." with Cancel, background job cards, and "The symbols stay usable while the libraries load." Evidence: `D:/kelvin/polish/audit/3d/3d__3d.png`, `D:/kelvin/polish/audit/checks/checks__drc.png`, `D:/kelvin/polish/audit/misc/misc__background-jobs.png`, `D:/kelvin/polish/audit/schdlg/schdlg__footprint-assignment-loading.png`.
- **The inspector edits in place**, shows "Mixed" for multiple selections, and checks bounds inline. Evidence: `D:/kelvin/polish/audit/tasks/t11-multi-edit__03-menu-select-all.png`.
- **Dense, calm canvas chrome.** Floating panels, a quiet dark palette, the mono face for coordinates and references, tabular figures in the status bar. Evidence: `D:/kelvin/polish/audit/board/board__board.png`.
- **Speed.** Most headless runs, from start to snapshot, took under 2 s on the demo.
- **The update dialogs explain the dry run.** "Perform dry run reports what Update PCB would do. Update PCB makes the changes." Evidence: `D:/kelvin/polish/audit/tasks/t06-update-pcb__04-wait.png`.
