# Kelvin UX audit 2 (polish phase, PI)

Agent PI wrote this file on 2026-12-01, on branch `polish/audit-2`, from `dev` at `43b9bf0aa`. It judges the merged app after the polish agents PA (focus), PB (words), PC (visual system), PD (find things) and the speed change of the command thread. Waves 4 (PG) and 6 (PH) were not merged when the build was made, so their items show as not fixed.

Every picture named here was opened and looked at. Paths are relative to `D:/kelvin/polish/audit-2/`. The first audit's pictures, with the same names, are under `D:/kelvin/polish/audit/`.

## Summary

- Build: `cargo build --profile perf --bin kelvin-app` from `dev` (14 min 44 s, most of it waiting for the shared build folder's lock). All pictures come from a copy of the binary.
- Captures: 335 scenes plus 3 base pictures at 1920x1080, 21 pictures at 1280x720, 6 loaded 3D scenes, 42 task step pictures (T1 to T12 and the focus check), 66 menu pictures (every menu entry that is a dialog or a tool was opened once, at least one entry of each of the 10 menus), 5 `--tree` dumps. The tools are in `C:/kelvin-build/tmp-polish-audit2/tools` (copies of the first audit's tools; `cap.py` names the paths).
- F1 to F70: **32 fixed, 19 partly fixed, 19 not fixed, 0 made worse.** Of the 19 not fixed, 3 are KiCad's behaviour on purpose (F29, F33) or may be the demo's data (F63), and 10 belong to wave 4 (F6, F7, F10, F25, F26, F27, F31, F36, F52, F57; PG had not merged).
- New findings: 23 (G1 to G24, G7 withdrawn). Rank 1 (misleads or damages work): 3. Rank 2 (costs time on every use): 8. Rank 3 (looks unfinished): 12.
- Themes: still one theme, dark. Not part of this audit.
- Limits: all runs are headless. Hover, press, pointer shape, tooltip delay, scroll feel and motion were not seen. The Alt tap that opens the menu bar cannot be sent by the script tool (`unknown key Alt`); F10 opens it and was seen (`menus/f10-menu.png`). The first-run wizard shows a red "library tables could not be found" line on this machine because the stock libraries are not under the expected path; the line is not judged.

What the merge got right (so that nobody loses it): the focus ring that walks the top bar in reading order (`tasks/tk-focus-board__02-tab-2.png`), the find bar that holds typed text (`tasks/t10-find__09-enter-find.png`: "1 of 2", R15 selected), the human tool ranked above the engine command in the palette (`tasks/t05-assign-fp__02-type-assign.png`), one primary button style, centred dialogs with one header and footer, the menu bar with Help and shortcuts (`menus/mm-00-17-File.png` and the menu pictures), the error texts that name file and cause.

## 1. Verdicts for F1 to F70

Verdict words: fixed, partly (what is left), not fixed, worse. "New" means a picture of `audit-2`; "old" a picture of `audit`.

| F | Verdict | Evidence and what is left |
| --- | --- | --- |
| F1 | fixed | `tasks/t10-find__07-ctrl-f.png`, `tasks/t10-find__08-type-find.png`: the field has the caret, "R15" is in the field, no toast. `tasks/t10-find__09-enter-find.png`: "1 of 2", R15 selected. |
| F2 | fixed | `tasks/t05-assign-fp__02-type-assign.png`: "Assign Footprints…" (Tools) first; the two engine rows follow, tagged "Engine command". |
| F3 | fixed | `tasks/t05-assign-fp__05-wait-tool.png`: the ring and caret are in the search field. |
| F4 | fixed | `tasks/t07-move-rotate__02-press-R.png`: R on the reference text gives Orientation 90° and "Rotate items / 1 item changed." No UUID. |
| F5 | fixed | `tasks/t08-route-via__01-hover-pad-press-X.png`: no toast; status "Route Single Track · Walk around". |
| F6 | not fixed | `tasks/t08-route-via__03-press-V.png`, `04-move-2.png`: a grey ring and cross at the cursor; status layer stays `top_layer`; the segment stays red. `06-escape.png`: toast "Routing / 4 items changed", no via visible. Wave 4. |
| F7 | not fixed | `tasks/t03-wire-b__02-press-W-on-pin1.png`: nothing marks the wire start on pin 1. Wave 4. |
| F8 | fixed | `tasks/t04-annotate-erc__04-click-annotate.png`: toast "Nothing changed: the design was already up to date."; title has no dot. Left: the dialog still says "1 action" (G17). |
| F9 | fixed | `tasks/t09-fill-drc__06-click-violation.png`: zoom 429 % (was 962 %), the list stays, the inspector folds to one line "Inspector · C2", the full message shows under the row. |
| F10 | not fixed | `tasks/t03-wire-b__02-press-W-on-pin1.png`: the hint is still 12 px text in the status bar centre. Wave 4. |
| F11 | fixed | `tasks/tk-focus-board__01-tab-1.png`, `02-tab-2.png`: Tab rings the Menus button, then the Board tab. |
| F12 | fixed | `menus/mm-00-17-File.png`, `menus/f10-menu.png`: 10 menus with Help, entries with shortcuts. See G4 and G5 for what the new menu bar costs. |
| F13 | not fixed | `fab/fab__produce-pcb.png`: "from %s" and "Details: %s" still show. PB kept them on purpose; they are still on screen. |
| F14 | partly | `bdlg/bdlg__footprint-properties.png` and `bdlg/bdlg__board-setup.png` now share header and footer. Left: Produce PCB, the confirmations, the hotkey list ("Save"), the wizard and Assign Footprints keep their own look (G13). |
| F15 | fixed | `tasks/t06-update-pcb__07-board-tab.png`, `tasks/t04-annotate-erc__06-run-erc.png`: no tooltip after the click. |
| F16 | partly | `misc/misc__confirm-error.png`: names the file and cause and says "Save it to another folder with Save As…". The modal has only OK; the Save As button is on the toast. |
| F17 | partly | `palette/palette__palette-form-failed.png`: title "Set property · Engine command" is clean. The form is still the agent schema (raw id, "field", "property"). See F39. |
| F18 | fixed | `start-no-project.png`, `manager/manager__manager-error.png`: placeholder "Name, for example my-board", Create disabled, one line "Enter a project name." |
| F19 | fixed | `pref/pref__pcm-progress-failed.png`: "The repository no longer offers version 2.1.0 of BOM Helper. Press Refresh, then pick a version from the list." |
| F20 | partly | `pref/pref__symbol-libraries-error.png`: the cell says "Nickname required" and the footer says "Row 224: …". The text is still in the footer, away from the cell; OK stays enabled. |
| F21 | not fixed | `sch/sch__sheet-plain.png`: still about 28 icons with no label. The three step icons (annotate, ERC, assign) look like their neighbours. |
| F22 | fixed | `sch/sch__sheet-plain.png`, `small/small__sheet-plain.png`: Annotate, ERC and Assign Footprints have buttons at the end of the strip. They are icons only (F21). |
| F23 | fixed | `fab/fab__gerber-empty.png`: button "Open Autodetected File(s)…". |
| F24 | fixed | `board/board__board.png`: "Kelvin keys" is a 76x24 button (`trees/tree-board.json`, key `status-keymap`). |
| F25 | not fixed | `tasks/t02-place-symbol__03-enter.png`: no symbol at the cursor after Enter. Wave 4. |
| F26 | not fixed | `tasks/t10-find__06-enter-net.png`: the net is lit and fitted at 862 %; the inspector still shows U3. |
| F27 | not fixed | `tasks/t10-find__03-enter.png` (865 %), `tasks/t10-find__06-enter-net.png` (862 %), `tasks/t10-find__09-enter-find.png` (862 %). The jump from the Checks list is fixed (F9); the other three jumps are not. |
| F28 | partly | `palette/palette__palette-menus.png`: "Rescue" is gone from the `/` search. `menus/mm-00-02-File.png` area: "Rescue" is still in the board File menu, disabled. |
| F29 | not fixed | KiCad does the same. Not a fault. Not re-run. |
| F30 | partly | `tasks/t11-multi-edit__02-shift-click-track-2.png`: rows still read "length 1.524…" and "length 3.5921…"; the part that differs is cut. The "Show More Choices…" dots are now the real character. |
| F31 | not fixed | `tasks/t05-assign-fp__10-click-ok.png`: History entry, no toast. `tasks/t11-multi-edit__06-enter.png`: inspector edit, no toast. Wave 4. |
| F32 | not fixed | `small/small__sheet-chooser.png`: the button still says "OK". PD left the word to PB. |
| F33 | not fixed | KiCad setting. Not a fault. |
| F34 | partly | Output folder, PCB Editor, layer names are one form now (`fab/fab__plot-board.png`). `palette/palette__hotkeys.png` still has "Restore Defaults" and "Reset to Defaults" in two rows, on purpose (`docs/polish/glossary.md`). |
| F35 | fixed | `fab/fab__plot-board.png`, `tasks/t04-annotate-erc__03-enter.png`: titles "Plot", "Annotate Schematic"; no engine id. |
| F36 | not fixed | `tasks/t06-update-pcb__05-click-update.png`: still "All 66 / Warnings 2 / Infos 64" and 66 "Processing symbol" lines; no summary line. Wave 4. |
| F37 | not fixed | `tasks/t12-fab__07-wait-plot.png`: History "Set plot settings · You", status "Edited". |
| F38 | fixed | `fped/fped__footprint-open.png`: status "Saved", no History pill. |
| F39 | partly | `palette/palette__palette-form.png`: unit text now says "in mm", tag "Engine command". The form still shows `00000000-…-000054032b86` in "ids", and the labels "dx" and "dy". |
| F40 | fixed | `palette/palette__palette-empty.png`, `bdlg/bdlg__footprint-properties.png`: the keycap reads "Enter". |
| F41 | fixed | One accent primary, one neutral secondary, one quiet text button in `start/start__start-wizard.png`, `fab/fab__plot-board.png`, `bdlg/bdlg__board-setup.png`. |
| F42 | not fixed | `pref/pref__symbol-libraries.png`, `palette/palette__hotkeys.png`, `schdlg/schdlg__footprint-assignment.png`: the action rows are still bare words with no frame. |
| F43 | fixed | `misc/misc__python-console.png`: one sentence with the fix; the traceback is under "Details". |
| F44 | partly | US spelling is consistent. History still reads "Edit Properties · You" next to sentence-case titles (glossary: kept on purpose). Title Case in the inspector against sentence case in dialogs is the glossary's rule. |
| F45 | partly | Board numbers have 4 decimals in the inspector and status bar (`board/board__selection.png`), the zoom reads "%" in 3D. The edit field of the same value has 3 decimals (G1). |
| F46 | fixed | 2 literal `.radius(n)` calls are left outside the theme (`crates/app/src/viewer3d/models_panel.rs:395`, `crates/app/src/bin/canvas_spike.rs:191`, since deleted in gardening lane g-app5); 66 before. |
| F47 | fixed | `3d/3d__3d-loaded.png`: the view sits on the chrome ground. |
| F48 | partly | The menus, palette and pick menu use the real ellipsis. About 60 button labels in code still use "..." (G16). |
| F49 | partly | Bright is editable, grey is read-only (`inspect/inspect__inspect-zone.png`). The rule holds, nothing on screen says it. |
| F50 | fixed | `small/small__context-footprint.png`: the menu stops at the window edge with a fade. Left: no scroll mark (G4 for the menu bar). |
| F51 | partly | `small/small__selection.png`, `board/board__selection.png`: the last row is no longer cut by the button; labels end in "…" ("Exclude From Bill of Ma…"). At 1280x720 only 8 rows show and nothing says that more exist. |
| F52 | not fixed | `board/board__board.png`, `small/small__default.png`: the Checks card "Not checked yet" is in the right column of every editor. Wave 4. |
| F53 | partly | `tasks/t04-annotate-erc__06-run-erc.png`: "The current con…Capacitor_THT'". The end that differs stays; the verb is cut. The kind is in the group header. |
| F54 | fixed | `fped/fped__footprint-open.png`: "SOIC-8-1EP_3.9x4.9...27mm_EP2.71x3.7mm". |
| F55 | partly | Toast titles wrap, pin table headers fit (`small/small__symbol-pin-table.png`). Hotkey and chooser descriptions still end in "…". |
| F56 | fixed | `small/small__sheet-plain.png`: one row. |
| F57 | not fixed | `tasks/t03-wire-b__04-click-pin6.png`: the toast covers "PC-DATA-IN". |
| F58 | fixed | Plot, Generate Drill Files, Zone Properties open in the centre (`small/small__plot-board.png`, `small/small__drill-files.png`). |
| F59 | fixed | `board/board__selection.png`: empty fields read "Empty" in a muted style. See G19. |
| F60 | partly | `inspect/inspect__inspect-zone.png`: hatch rows stay, in grey, for a solid fill. They still take 5 rows. |
| F61 | not fixed | `symed/symed__symbol-open.png`: "Resistor" is still drawn across the body. |
| F62 | fixed | `bdlg/bdlg__footprint-properties.png`: "0 of 49" is grey. |
| F63 | not fixed | `small/small__plot-board.png`: "2 of 20", top layer and courtyard ticked. May be the demo's plot settings. |
| F64 | fixed | `start/start__start-wizard.png`: "Step 1 of 3"; Back is hidden on page 1. |
| F65 | partly | `start/start__start-wizard-settings-invalid.png`: the radio is no longer disabled, but "Import settings from a previous version (none found)" is still the selected choice; Next is disabled with no reason beside it. |
| F66 | fixed | `pref/pref__preferences.png`: no environment names. `3d/3d__3d.png`: "Building the 3D view". The raw BOM command stays (KiCad). See G16. |
| F67 | partly | `trees/tree-board.json`: no button under 24 px. `trees/tree-sch.json`: the sheet disclosure arrow is 16x16. Text inputs inside forms measure 20 px high (`trees/tree-fp.json`). |
| F68 | partly | Form chips and Checks boxes have names. `trees/tree-board.json` still has unnamed `tab-Layers`, `tab-Objects`, `tab-Nets`, layer eyes and swatches, `sheet-back`, `sheet-forward`, `checks-previous`, `checks-next`, and 115 library rows in `trees/tree-fp.json`. |
| F69 | fixed | `tasks/tk-focus-start__01-tab-1.png`, `03-tab-3.png`: the field box and the checkbox row have the accent ring. |
| F70 | fixed | `board/board__net-inspector.png`: "/VPP/MCLR". |

Counts: fixed 32 (F1 to F5, F8, F9, F11, F12, F15, F18, F19, F22 to F24, F35, F38, F40, F41, F43, F46, F47, F50, F54, F56, F58, F59, F62, F64, F66, F69, F70); partly 19 (F14, F16, F17, F20, F28, F30, F34, F39, F44, F45, F48, F49, F51, F53, F55, F60, F65, F67, F68); not fixed 19 (F6, F7, F10, F13, F21, F25 to F27, F29, F31 to F33, F36, F37, F42, F52, F57, F61, F63); worse 0.

## 2. The ten tasks again

Pictures are in `tasks/`. "Actions" are as in audit 1.

| Task | Result | Steps that still cost the user |
| --- | --- | --- |
| T1 Open a project | works, 2 actions | `t01-open__02-pick-file.png`: the project opens on the Board. No change. |
| T2 Place a symbol | works, 6 actions | Step 3 (`t02-place-symbol__03-enter.png`): nothing at the cursor until the pointer moves (F25). Step 5: the tool still asks for the next unit (F33). |
| T3 Wire two pins | works, 4 actions | `t03-wire-b__02-press-W-on-pin1.png`: no mark of the start (F7). `__04-click-pin6.png`: the toast covers a label (F57). |
| T4 Annotate, ERC | works, 7 actions | Better: the no-op says "Nothing changed". Left: the dialog says "1 action" while the toast says nothing changed (G17). No button for Annotate in the view, but the strip has the step icons (F21). |
| T5 Assign footprints | works, 10 actions | Step 2 now ranks the tool first. Step 3' opens with the focus in the search. New cost: the search field is cut by the dialog edge (G6), and the list starts at "No Filtering: 15472" with a reverb module for a capacitor (G9). The OK press leaves no toast (F31). |
| T6 Update PCB | works, 5 actions | `t06-update-pcb__05-click-update.png`: 66 lines and no summary (F36). |
| T7 Move, rotate | works, 5 actions | Step 2 rotates the text (F4 fixed). Left: M on a text moves the whole footprint (PB's note; KiCad moves the text). |
| T8 Route with a via | still not as intended | No toast at X (F5 fixed). V gives a grey ring and the layer stays top (F6). |
| T9 Fill, DRC, go to violation | works, 4 actions | Step 4 keeps the list and the message (F9 fixed). |
| T10 Find by name | works, 3 actions with Ctrl+F | `t10-find__09-enter-find.png`: "1 of 2", R15 selected, then the zoom is 862 % (F27). The palette route still jumps to 865 % and leaves the old inspector after a net pick (F26). |

## 3. New findings

Rank 1: misleads or damages work. Rank 2: costs time on every use. Rank 3: looks unfinished. Likely code is in `crates/app/src`.

### Rank 1

**G1. An edit field shows fewer digits than the value it edits.** The inspector shows `110.4900 mm` and `78.8670 mm`; the Footprint Properties dialog shows `110.49` and `78.867` for the same fields. PC's note says a finer value (for example 78.86712) loses its digits when the user runs the form unchanged, and KiCad fills its fields with full precision. A silent rounding in a design file is damage, and the two formats of one number break "one number format per quantity". Pictures: `bdlg/bdlg__board-footprint-properties.png`, `board/board__selection.png`. Rule: principles 7 and 8 (exact results). Code: `shell/model.rs:450` `field_length` and its call sites in `dialogs/pcb/*`. Confidence: medium (the loss was not run; the code path and PC's note say so). KiCad's behaviour is full precision, so this is a fault of the port.

**G2. The top bar marks "Board" while the project manager covers the board.** `manager/manager__manager-files.png` shows the manager over an empty canvas with the "Board" tab lit. Keys and the Checks column belong to the view under the manager; the user cannot tell. Rule: principles 3 (no hidden mode). Code: `shell/hud.rs` (the `view-{name}` tabs read `s.view`, not the manager state). Confidence: high.

**G3. "Delete All" in Assign Footprints sits in the same row and the same style as "Assign".** `tasks/t05-assign-fp__05-wait-tool.png`: Assign, Auto Assign, Delete Assignment, Delete All, Previous Unassigned are one run of identical text buttons. Delete All clears 63 assignments with one click. Undo exists in the footer, but the dialog gives no sign that it is destructive. PA moved the focus off these buttons; the look still invites the slip. Rule: principles 4 (destructive results). Code: `footprint_assignment/view.rs` `toolbar`, `button`. Confidence: high.

### Rank 2

**G4. Submenus of the new menu bar are longer than a 1280x720 window.** `menus/ms-Selection-1280.png`: the Selection menu stops at "Change Side / Flip", 24 of 66 entries; `menus/ms-Place-1280.png` loses "Grid Origin", "Reset Grid Origin", "Auto-Place Footprints". No scroll mark shows. At 1920x1080 the same Selection menu fills the window to the bottom (`menus/mm-*` pictures, `menu_a` set). The open menu also covers the Layers panel. Rule: principles 7 (nothing clipped at 1280x720). Code: `shell/palette/menubar.rs` `bar_rows`, the menu container in `shell/palette/menu.rs`. Confidence: medium (scroll by wheel was not tried; F50's fix says menus scroll).

**G5. The "Selection" menu is a dump of the canvas context menu.** `menus/mm-02` set and `pairs/menu_a`: 66 rows between Edit and View, with Cut, Copy, Paste, Delete, Select All, Properties and Move that Edit or the canvas already offer, and no KiCad menu has it. A KiCad user looks in Edit, Place, Route and does not find "Move with Reference…" or "Drag 45 Degree Mode" there; the same command lives in two menus. Rule: principles 6 (KiCad names stay where a user looks). Code: `shell/palette/menubar.rs:1130` (`Row::Submenu` with `SELECTION_MENU`), `shell/palette/menu.rs:822`. Confidence: medium. The coverage test PD wrote is the cause: the menu exists to satisfy a test.

**G6. The search field of Assign Footprints is cut by the dialog edge.** `tasks/t05-assign-fp__05-wait-tool.png` (1920x1080) and `small/assign-1280.png` (1280x720): the field reads "Search f…" and its box leaves the dialog. The toolbar has 160 px for the field after 6 buttons and 3 filters. At 09 the typed text "CP_Radia…" is cut. The field has the focus on open, so the user types into a field they cannot see. Rule: principles 7. Code: `footprint_assignment/view.rs` `toolbar` (a fixed `width(Some(160.0))` after a row without wrap). Confidence: high.

**G7. Withdrawn.** No picture showed the fault. The number stays unused so that the notes still match.

**G8. The footer sentence of Plot hides where the files go.** `small/small__plot-board.png`: "Writes pic_programmer-top_layer.gtl, pic_programmer-F_Courtyard.gbr and pic_programmer-job.gbrjob into C:\kelvin-buil…". At 1280 the path is cut after 4 words. The old audit praised this sentence; it is now the part that fails first. Rule: principles 3 (show the facts where the decision is made). Code: `shell/palette/form_export.rs:195` (`Writes {} into {}.`), footer text style with one line limit. Confidence: high.

**G9. Assign Footprints starts with no filter and a reverb module as the first candidate for a capacitor.** `tasks/t05-assign-fp__05-wait-tool.png`: "No Filtering: 15472 matching footprints", C1 selected, first row `Reverb_BTDR-1H`. The program knows the symbol's footprint filters and its current footprint (`Capacitor_THT:CP_Axial_…`). Rule: principles 3 (start from what the program knows). Code: `footprint_assignment/view.rs`, `fp_refresh`. Confidence: medium (KiCad's CvPcb filters by the symbol's filters when the symbol has them; C1 may have none).

**G10. The wheel zoom of PD's "dialogs do not block the canvas" only reaches the canvas; every other input still stops at the scrim.** `docs/progress/polish-find-things.md` item 6 says "partial". A user who opens Footprint Properties cannot select the next footprint, pan by key or read the inspector. Evidence: `bdlg/bdlg__board-footprint-properties.png` (scrim over the canvas) next to `board/board__selection.png` (the same data in the inspector). Rule: principles 3 (show the facts where the decision is made). Code: the modal scrim in `shell/dialogs` and PD's wheel pass-through. Confidence: medium. Listed so that the partial state is not forgotten.

**G11. The Find bar covers the canvas top and the tool strip's lower edge.** `tasks/t10-find__07-ctrl-f.png`: the bar sits under the tool strip and over the board; a hit at the top of the board is hidden by it. It shows "1 of 2" and Word, Aa, .*, More, but no key to go to the next hit is named. Rule: principles 3. Code: `find_bar::open` and its layout. Confidence: low (no hit at the top was tried).

**G12. The wizard and Produce PCB use another type scale.** `start/start__start-wizard-libraries.png`: body text about 15 px; every other dialog uses 13 px (`bdlg/bdlg__board-setup.png`). `fab/fab__produce-pcb.png` and `misc/misc__confirm-error.png` use 16 px body and a large pill OK. Rule: principles 7 (one scale). Code: `start_wizard/view.rs`, `shell/confirm.rs` `html_message_box`. Confidence: high.

### Rank 3

**G13. Three dialog looks remain beside the shared one.** Confirmations (`misc/misc__confirm-*.png`: no header bar, icon, "Yes" "No"), Produce PCB (`fab/fab__produce-pcb.png`), the hotkey list ("Save" as the primary, `palette/palette__hotkeys.png`), Assign Footprints (OK at the left of the footer, `tasks/t05-assign-fp__09-click-assign.png`). The Enter keycap on the primary shows in form dialogs and not in classic ones (`bdlg/bdlg__board-setup.png`: "OK" with no keycap). Rule: principles 7. Code: `shell/confirm.rs`, `footprint_assignment/view.rs`, `palette/hotkeys.rs`. Confidence: high.

**G14. The sentence "Building the board…. Large boards take a while." ends in four dots.** `3d/3d__3d.png`. `viewer3d/stage.rs:158` joins `viewer.stage()` (which ends in "…") to `". Large boards…"`. Rule: principles 7. Confidence: high.

**G15. The progress bar shows full and cyan after a failed install.** `pref/pref__pcm-progress-failed.png`: "Install BOM Helper — Failed" and an overall bar that is complete. Rule: principles 1 (progress is real). Code: `preferences/pcm*` progress card. Confidence: medium (the scene may set the bar).

**G16. About 60 hard-coded button labels use "...", and PD's new Gerber button is one.** Tree labels: "Annotate Schematic...", "Assign Footprints...", "Run DRC...", "Generate Drill Files...", "Open Autodetected File(s)...", "Open External File...". `grep` finds `Button::new("Browse...")`, `"Add File..."`, `"Extract File..."`, `"Save as preset..."` in `footprint_assignment/view.rs:370`, `embedded_files/view.rs:63`, `fields_table/panel.rs:287`, `image_converter/view.rs:191`, `bom_dialog/view.rs:172`, and `dialogs/pcb/*` tables. The glossary says only menus, palette and context menus convert at display time. Rule: principles 6 and the glossary. Fix in one place: run every `Button` label through `chrome::ellipsis` (`shell/chrome.rs:70`). Pictures: `fab/fab__gerber-empty.png`, `fab/fab__plot-board.png`. Confidence: high.

**G17. Two lines of one dialog disagree.** `tasks/t04-annotate-erc__04-click-annotate.png`: toast "Nothing changed", dialog footer "1 action", message tab "Actions 1". Code: `sch_annotate` report and the dialog footer. Confidence: high.

**G18. A column of `0.0000 mm`.** `board/board__net-inspector.png`: the Via Length and Die Length columns show "0.0000 mm" in 100 rows, and the Total Length column "204.7069 mm". The decimals are KiCad's `MessageTextFromValue` rule (PC chose it). The noise is the cost: the eye cannot find the non-zero value. KiCad shows the same digits; a quiet zero would be an addition, not a deviation. Rule: principles 3 (secondary information is quiet). Confidence: medium.

**G19. "Empty" reads as a value.** `board/board__selection.png`: "Datasheet Empty", "Description Empty", "Name Empty". A label with that word is a legal text value in a field. A muted em dash or a placeholder in the field's own style would not be mistaken. `symed/symed__symbol-open.png` shows "Footprint Empty hidden", two words in one row. Rule: principles 3. Code: inspector row builder (PC's change for F59). Confidence: medium.

**G20. The Gerber viewer's empty state shows 20 live-looking tools.** `fab/fab__gerber-empty.png`: a full tool strip over "No Gerber files are open". Nothing in it works before a file loads. Rule: principles 3 (disabled controls say why). Code: `gerbview/panel.rs`. Confidence: medium.

**G21. The first-run wizard disables its import choice with no reason, on page 2.** `start/start__start-wizard-libraries.png`: "Import tables from the previous version" is grey with a note below that does not say why it is off. Rule: principles 3 (a disabled control says why). Code: `start_wizard/view.rs`. Confidence: medium.

**G22. The three step icons of the schematic strip look like tools.** `small/small__sheet-plain.png`: Annotate, ERC and Assign Footprints use the same grey 28 px icons as Draw Text and Draw Rectangles. They are different (they open a dialog). PD put them in a "fixed group" but nothing sets the group apart. Rule: principles 3. Code: the strip builder in `shell/sheet_strip.rs`. Confidence: medium.

**G23. The check list truncates the verb.** `tasks/t04-annotate-erc__06-run-erc.png`: "The current con…Capacitor_THT'". The cut is in the middle (an improvement), but at the 300 px column the rule "start and differing end" hides the words "does not include the footprint library". Rule: principles 7. Code: the Checks row text in `checks/`. Confidence: high.

**G24. Hover, pressed and disabled states could not be judged.** The new menu entries, the status-bar "Kelvin keys" button, the Find bar buttons, the footer buttons and the "Open Autodetected File(s)…" button may lack a hover or pressed state. The headless tool cannot show them. This is a gap of this audit. The brief for PH (wave 6) should hold a list of these controls.

### Counts by rank

Rank 1: G1, G2, G3 (3). Rank 2: G4, G5, G6, G8, G9, G10, G11, G12 (8). Rank 3: G13 to G24 (12). G7 is withdrawn. Total 23 findings.

## 4. Clashes between the agents' work

- PC's one-button rule and PD's new buttons: PD's Gerber "Open Autodetected File(s)…" button went through the shared function, but its label uses "..." (G16).
- PB's "Engine command" tag and PD's menu coverage test: the Selection menu (G5) lists commands that the palette hides for being engine commands.
- PA's focus order and PC's right column: Tab reaches the Checks column last; the folded "Inspector · C2" bar is one stop with its own key (Alt I). Fine.
- PC's 24 px targets and PD's strip: the strip's 28 px buttons are above the floor; the sheet disclosure arrow is not (F67).
- PA removed three KiCad hotkey-feedback toasts and put a status mark in their place. The mark fades after 1.2 s; at 1280x720 the field is at the bottom edge. Not seen in a picture of this audit (the mark is time-based). Unverified.
- PB's text "Output folder" is used in Plot, Drill, Export Netlist and Plot Schematic (`schdlg/schdlg__export-netlist.png`, `schdlg/schdlg__plot-schematic.png`). Consistent.

## 5. Surfaces the first audit did not capture

- The menu bar: 10 menus, 66 entries opened (`menus/`); per view (`menus/mv-*`): the footprint editor has no Route, the symbol editor no Route or Tools, the Gerber viewer five menus, the 3D viewer five. Each menu entry of the board that opens a dialog gave a dialog; 7 entries gave a toast ("The board has no generators.", "Select the items first.", "No board problems found.").
- The Hotkey List, About Kelvin, the PCM manager, Configure Paths, Footprint and Design Block Libraries, Preferences pages and the Advanced Configuration page: seen in `menus/mm-08-*`, `menus/mm-09-*`, `pref/`. No new fault beyond G12, G13, G16.
- The footprint editor, symbol editor, 3D viewer, Gerber viewer, project manager and wizard: seen at 1920x1080 and 1280x720. Faults: F61, G2, G14, G20, G21.

## 6. The ten changes with the largest effect now

1. **Make every edit field show the full value (G1).** It stops a silent rounding in the design file. One call site rule in `field_length`.
2. **Finish wave 4 (F6, F7, F25, F26, F27, F31, F36, F52, F57).** Nine of the 19 open F items. The wire start, the placed symbol, the via and the Checks column are what the user meets in the first hour.
3. **Fix the Assign Footprints toolbar (G6, G3, G9).** The field the user types in is cut off, Delete All looks like Assign, and the list starts unfiltered.
4. **Make the menu bar fit a 1280x720 window and cut the Selection menu (G4, G5).** Put each command in the menu that KiCad has for it; keep the context menu as the context menu.
5. **Mark the active view right when the manager is open (G2).** One line in `shell/hud.rs`.
6. **Run every button label through `chrome::ellipsis` (G16).** One edit closes about 60 labels and the glossary's rule.
7. **Put the jumps right (F26, F27).** A palette pick or a Find hit should frame the item with its surroundings, as F9 does for violations, and a net pick should show the net in the inspector.
8. **Close the three old dialog looks (G13, G12, F13).** Produce PCB, the confirmations and the hotkey list take the shared header and footer; remove the `%s` text.
9. **Give the strip's step icons a different look and a label (F21, G22).** Annotate, ERC and Assign Footprints are the three actions of the first hour.
10. **Frame the text-button rows (F42).** Library tables, hotkeys, Assign Footprints and the simulator use rows of bare words; use the quiet button.

## 7. Method notes

- Pictures: `D:/kelvin/polish/audit-2/{start,manager,sch,schdlg,board,inspect,bdlg,checks,fab,palette,symed,fped,3d,pref,misc,small,tasks,menus,trees}`.
- Pairs with the first audit: `C:/kelvin-build/tmp-polish-audit2/pairs/` (made by `tools/pair.py`; scratch only).
- T5 steps 8 to 10 and T11 steps 0 to 2 were re-run with changed keys: the first audit's script used the key `input` for the search field, which no longer exists as a single element after PA's change; the field is `input` inside `fp-search` (`tools/t05.py` in scratch).
- Judged by eye: all pictures named above. Not judged: motion, hover, pressed, pointer shape, scroll feel, the Alt tap.
