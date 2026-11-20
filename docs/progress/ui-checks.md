# ui-checks

Lane checks. Brief: `docs/briefs/ui.md`, section ui-checks. Own files: `crates/app/src/shell/checks.rs` and `crates/app/src/shell/checks/`. Engine side: `crates/engine/src/core/checks.rs`, `pcb/drc/`, `sch/erc/`, `progress_reporter.rs`.

Gate: `cargo test -j 4 --release -p kelvin-app` (release only, orchestrator rule of 2026-11-19 06:08), `--snap` PNG files judged by eye; for slice 2, a report saved from the panel equals `kicad-cli pcb drc` and `sch erc` output on five projects, and exclusions written by the panel load in KiCad's order.

## Slice 1 (2026-11-19 06:20 to 07:30)

Scope: both checkers with KiCad's options (refill zones, report all track errors, test schematic parity), progress and cancel, the tabs (violations, unconnected items, schematic parity, ignored tests), severity filters with counts, next and previous marker, markers on both canvases with KiCad's shapes and colours.

Decisions:

- One run path. The panel and the `drc.markers` and `erc.markers` queries run the same engine code: an owned input taken from the engine (`DrcInput`, the ERC's `LoadedSchematic` from `erc_input`), run on the panel's thread with a progress reporter, giving an owned outcome (`DrcMarkers`, `ErcMarkers`) with the markers of every severity. The severity filter then filters that outcome without a new run, as `DIALOG_DRC::UpdateData` filters the providers. Filtering the full list keeps KiCad's order, because both providers filter first and then sort stably by severity. The engine test `reporter_cancels_and_filters_after_the_run` proves the filtered lists equal the queries for five filters.
- The app's own copies of the run (`run_drc`, `run_erc`, `top_names`, `erc_input`, JSON parsing of the report) are removed. They differed from the queries: no drawing sheet, no rule file text from the editor, no schematic parity, no annotation check.
- Progress: a port of `PROGRESS_REPORTER_BASE` (phase message, phase progress, cancel). DRC: the phase message of each provider is KiCad's first `reportPhase` text; cancel is checked between providers. ERC: KiCad's `AdvancePhase` texts of `ERC_TESTER::RunTests`; cancel between tests (KiCad's ERC never stops on cancel; Kelvin stops at the next test). A cancelled run shows what it found, as KiCad's lists do after a cancel, and the status line says so.
- Refill zones: the panel runs the engine command `zone.fill` (an undoable step, as `FillAllZones` pushes "Fill Zone(s)") and then starts the DRC on the filled board.
- The pages are tabs in the panel, as KiCad's notebook pages: ERC shows Violations and Ignored; DRC shows Violations, Unconnected, Parity and Ignored. Each tab shows the count of KiCad's page title (`updateDisplayedCounts`: the filtered count, `N+` past the error limit, "not run" for parity without the test). The badges count every severity, as the dialog's severity check boxes do.
- The DRC options are the dialog's two check boxes and the gear menu's "Report all errors for each track", shown only for DRC with a board, disabled while a check runs. The dialog's "All" check box is not ported: the three severity toggles cover it.
- Board markers: `PCB_PAINTER::draw( PCB_MARKER* )`. A marker whose colour layer is hidden is not drawn. An excluded marker draws only its shadow outline (the painter has no case for `LAYER_DRC_EXCLUSION`), and `LAYER_DRC_EXCLUSION` is hidden by default (`lset.cpp`).
- Next and previous marker: KiCad's `common.Checker.nextMarker` (F8) and `prevMarker` (Shift+F8) actions, on the shown tab's filtered list (`RC_TREE_MODEL::NextMarker`), in the panel header and the command palette.
- A DRC row names the footprint of its first item (by footprint or pad uuid) at the right; an ERC row names the symbol's reference. The message is the row's tooltip and the detail below the list.

Snapshots judged by eye (`D:/kelvin/snaps/checks/`): `pic-drc-1x.png`, `pic-drc-2x.png`, `pic-checks-1x.png`, `pic-checks-not-run-1x.png`, `pic-checks-filtered-1x.png`, `pic-checks-parity-1x.png`, `pic-checks-ignored-1x.png`, `pic-running-drc-1x.png` (progress at 0.1 s), `ch-checks-sheet-1x.png`, `ch-checks-sheet-2x.png` (schematic markers). Defects found and fixed: the truncated DRC segment, sections that hid later pages (now tabs), the truncated "Unconnected" tab, the cut-off filter status, the truncated phase text and the doubled progress label.

## Open

- DRC phases inside a provider (KiCad's second and later `reportPhase` texts) and `reportProgress` inside provider loops: the cancel waits for the running provider.
- Marker path shapes (`LAYER_DRC_SHAPES`, drawn for a brightened marker).
- The zone refill runs on the interface thread.
- ERC "Show all errors" is not ported.
- KiCad's ERC dialog check box defaults come from the saved settings; the panel starts with errors and warnings.
- `LAYER_BOARD_OUTLINE_AREA` is also hidden by default in `lset.cpp`; the layers panel (not this lane's file) shows it.

## Slice 2 (2026-11-19, done)

Scope: exclusions with comments, the right-click menus of `DIALOG_DRC::OnDRCItemRClick`, `DIALOG_ERC::OnERCItemRClick` and `OnIgnoredItemRClick`, delete markers (`OnDeleteOneClick`, `OnDeleteAllClick`), save report (`OnSaveReport`).

Decisions:

- One source of truth: the project file. A command (`drc.exclude`, `drc.include`, `drc.set_severity`, `erc.*`) changes the project file as an undoable step; the lists of the last run follow the file through `DrcMarkers::apply_settings` and `ErcMarkers::apply_settings` (engine), which `State::sync_check_settings` calls after every engine change (`refresh`). So an exclusion made in the panel, in a setup dialog, or by undo and redo shows the same. A marker keeps its place in the list when it becomes excluded (as `ValueChanged` keeps it in KiCad's tree).
- A test that the user ignores removes its markers from the lists and the sheets (as the dialogs remove them from the board and the screens). A test that is set back to error or warning brings no marker back before the next run (KiCad also needs a new run); the panel says so in a toast.
- Exclude all violations of a rule (DRC only, a rule that is not implicit) is one undo step of one command for each marker, without comments, as `ID_ADD_EXCLUSION_ALL` sets them. `DrcMarker::rule` names the rule; `ViolatingRule::implicit` is new.
- The comment text entry of `WX_TEXT_ENTRY_DIALOG` is an inline field in the detail of the marker (the design bar: inline before modal). Enter or the button keeps it, Escape or Cancel drops it.
- The pointer actions have buttons: Exclude or Remove exclusion, Add or Edit comment, Delete in the detail of the shown marker; Save report, Delete all markers and Delete exclusions too under the list. The menu has what a button cannot do (rules, severities, setup pages).
- Delete marker and delete all markers are not commands: no marker is stored, the lists only forget it (a new run lists it again), as the dialog's buttons delete markers that the next run makes again. KiCad's question "Delete exclusions too?" is the button "Delete exclusions too".
- Save report writes the report of the shown checker with the filter and options of the panel, in the format of the file's extension (`.json` JSON, else the report text, default `.rpt`). It runs the check again in the engine (`DrcInput::report`, `erc_report_file`), so the file equals `kicad-cli` and the `drc.report` and `erc.report` queries by construction.
- "Edit violation severities", "Edit pin-to-pin conflict map" and "Edit connection grid spacing" open the setup dialog on that page.

Not done in slice 2: "open the rule" and the clearance and constraints resolution reports (slice 3 with the inspection tool); the keyboard route to the right-click menu (the buttons cover exclusion and delete; severity needs the setup page from the palette).

Evidence (2026-11-19 17:20): `cargo test -j 4 --release -p kelvin-app` after the merge of dev-next: 95 tests, the five new `edit_tests` pass (exclusion with comment, undo and redo, project file; ignore a test; severity change; delete one and all; saved report equals the `erc.report` query in both formats). Snapshots judged by eye in `D:/kelvin/snaps/checks/`, 1x and 2x: `s2-detail-*` (buttons in the marker detail), `s2-comment-*` (inline comment field), `s2-excluded-*` (excluded row with the hollow dot, comment line, Remove exclusion), `s2-menu-*` (right-click menu). Defect found and fixed: the third action under the list ("Delete exclusions too") was cut off at the right; the row now wraps.

The saved report is `DrcInput::report` and `erc_report_file`, the code behind `drc.report` and `erc.report`; the `cli-jobs-compare` gate compares that code with `kicad-cli` (see lane-checks.md for its numbers).


## Slice 2b: triage (2026-11-19 18:40)

Orchestrator review of the slice 2 snapshots (`s11-checks-menu.png`, `s11-checks-detail.png`): the menu scene opened at the top left over the Layers panel; two menu labels were cut off; the rows of one rule differ only by the reference at the right.

Who, how often, shortest path. The user is an engineer who has just run ERC or DRC and must decide, marker by marker, what to fix, what to exclude, and which test to loosen. A run lists 40 to 1,000 markers of one to ten rules; the same rule fills most of the list. The task repeats at every design session and at every release check. The shortest path is the keyboard loop: F8 to the next marker (the canvas travels to it), read one line that says what is different about this marker, then act on it (the buttons of the detail, or the menu) and press F8 again. The pointer path is a click on a row, and a right-click for the menu. KiCad's dialog is a flat tree of rows that all read the same; it is the list of functions, not the model.

Decisions:

- Rows: the reference (`C2`, `R14`) leads, in the strong weight, because it is what the user scans for; the muted text after it is the part of the message that the other markers of the rule do not share. The cut keeps the word before the first difference and shows an ellipsis (`…library 'Capacitor_THT'`, `actual 0.2296 mm)`). A rule that has a run of two or more markers gets a header row with its title and the count. A single marker of a rule shows the rule title as its text, with no header. The order of the markers stays KiCad's, so F8 and Shift+F8 walk the list in the order that the dialog uses; a header never breaks that order.
- The menu takes the width of its longest label, 280 to 440 points. Labels are shorter than KiCad's: `Make ‘rule’ an error`, `Ignore ‘rule’`, `Exclude every ‘rule’ violation`. The full rule title stays in the detail of the marker.
- The menu opens at the pointer (a right-click) or at the bottom left of the focused row (the Menu key or Shift+F10, which Rune routes to the row's secondary press). Marker rows are focusable for this. The snapshot scene opens the menu at the first row, as the pointer would.

### Slice 2b: states, snapshots, design-slop audit (2026-11-19)

States designed and snapshotted (`D:/kelvin/snaps/checks/`, 1x and 2x): `s2b-detail` (selected marker with its actions), `s2b-comment` (inline comment field), `s2b-excluded` (excluded row, comment line, remove exclusion), `s2b-menu` (menu at the row), `s2b-drc` (DRC grouped list); the slice 1 files `pic-checks-not-run`, `pic-running-drc`, `pic-checks-filtered`, `pic-checks-parity`, `pic-checks-ignored` cover not run, running, filtered, parity and ignored. Long text: rows truncate with an ellipsis, the detail wraps. Many rows: the list scrolls and each rule has a header. Keyboard: F8 and Shift+F8 walk the list; rows are focusable; the Menu key opens the menu at the row.

design-slop audit (audit mode) of the s2b files. No decorative stacking, no card repetition, no fake proof, no copy tics. The panel uses one surface, one accent colour and the severity marks that KiCad's lists use.

| Priority | Class | Finding | Evidence | Result |
| --- | --- | --- | --- | --- |
| P1 | Quality defect | Menu opened over the Layers panel; two labels cut off | `s11-checks-menu.png` | Fixed: menu at the row, width from the longest label, shorter labels |
| P1 | Quality defect | Rows of one rule read the same | slice 2 `s2-detail` | Fixed: header per rule, reference first, text that tells the markers apart |
| P2 | Quality defect | "Delete exclusions too" cut off at the right | `s2-excluded` | Fixed: the action row wraps |
| P2 | Quality defect | Reference column ragged, `R14` cut off | `s2b-excluded` before the fix | Fixed: reference column 54 points wide |
| P3 | Finish | Gap of about 50 points between a two-character reference and the muted text | `s2b-excluded-1x` | Kept: the column aligns the text of all rows; a narrower column cuts `R14` and `C100` |

Largest remaining fault: none that blocks the task. Not done: the context menu is not tested with the keyboard in a snapshot (the scene opens it at the first row as a pointer would).

## Slice 3: resolution reports and library compare (2026-11-19, done; see "Slice 3: done" below)

Sources: `pcbnew/tools/board_inspection_tool.cpp` (`InspectDRCError`, `InspectClearance`, `reportClearance`, `InspectConstraints`, `DiffFootprint`), `DRC_ENGINE::EvalRules` with a reporter (`drc_engine.cpp`), `eeschema/tools/sch_inspection_tool.cpp` (`DiffSymbol`).

Who, how often, shortest path. The user is an engineer who has a violation they do not accept ("why is the clearance 0.3 mm here? which rule won?"), or who edits a custom rule and wants to see which items it reaches. Per session the user opens a report a few times; each time the user wants one answer: the resolved value and the rule that set it. The shortest path from a marker is one key: a marker is shown, the user presses the key for "Inspect violation" (or picks it in the marker menu), and the report for that violation appears under the marker detail in the panel, with the answer line first. From the canvas the path is the selection: one or two items selected, then Inspect > Clearance Resolution or Constraints Resolution (KiCad keymap names), the same report shows in the panel. KiCad opens a separate dialog with one tab for each page; Kelvin shows the pages as tabs inside the checks panel (inline before modal), because the user compares the report with the list and the canvas at the same time.

Decisions:

- One engine path. `EvalRules` gets KiCad's reporter path (a list of HTML lines, as `REPORTER::Report` receives them) and the inspection tool's reports are engine queries, so the app and the agent API show the same text. The app turns the small HTML subset (`h7`, `ul`, `li`, `i`, `b`, `a`, `&nbsp;`) into structured rows; it keeps no HTML.
- Units: the engine's own messages use millimetres, as `DRC_ENGINE` (`UNITS_PROVIDER( pcbIUScale, EDA_UNITS::MM )`); the tool's lines use the frame's units, which a query parameter sets.
- Delivery order: (a) engine reporter path of `EvalRules`, `EvalZoneConnection` and `ProcessAssertions`; (b) the three inspection reports as queries; (c) the panel: Inspect violation in the marker menu and the detail, Inspect actions on the selection; (d) `FootprintNeedsUpdate` with a reporter for the footprint compare, and its panel page; (e) the symbol compare. Each step is committed when it compiles.

### Slice 3: done (2026-11-19)

Delivered: (a) reporter path of `EvalRules`; (b) `pcb.inspect_clearance`, `pcb.inspect_constraints`, `pcb.inspect_violation`, `pcb.diff_footprint` and `sch.diff_symbol` as engine queries; (c) panel pages for each, `Inspect violation` in the marker menu and the marker detail; (d) `FootprintNeedsUpdate` with a reporter (`footprint_diff.rs`), shared with the DRC parity test, so the report and the DRC verdict always agree (tested); (e) the symbol compare with the ERC flag set (`diff_report.rs`).

Snapshots judged (`D:/kelvin/snaps/checks/`): round 1 `s3-*`, round 2 `s3b-*`, round 3 `s3c-inspect-clearance-1x`, `s3c-inspect-diff-1x`, `s3c-inspect-symbol-1x`, `s3c-inspect-empty-1x`, `s3c-inspect-violation-1x` and `-2x` (RoyalBlue54L-Feather, 305 markers, the hardest list), plus `s3b-menu-1x`, `s3b-inspect-constraints-1x`.

Faults found by looking, and corrected:

| Priority | Class | Finding | Result |
| --- | --- | --- | --- |
| P1 | Quality defect | The marker menu covered the row it acts on (orchestrator, 21:00) | Fixed: the menu opens beside the row; the row keeps its selected state (`s3b-menu-1x`) |
| P1 | Quality defect | With a long list the report opened below the window edge; the last lines and the Close button were out of reach | Fixed: the panel shrinks to the window, the part below the list scrolls, the report sits above the marker detail (`s3c-inspect-violation-1x`) |
| P1 | Quality defect | A board report opened in the ERC tab | Fixed: `show_inspection` selects the checker of the report |
| P2 | Quality defect | A long identifier (`CP_Axial_L18.0mm_...`) was clipped | Fixed: zero-width break after `_` |
| P2 | Quality defect | The marker detail offered `Clearance Resolution` for a thermal-relief marker; the press showed a toast with no report | Fixed: the entry is hidden for `starved_thermal`. KiCad's `InspectDRCErrorMenuText` offers it, but its `InspectDRCError` has no case for it and returns without a report |
| P3 | Finish | Message start with three full stops (orchestrator, 21:00) | The code already used the ellipsis character; the three dots in the picture were the font glyph |

design-slop audit (audit mode) of the `s3c` files: one surface, one accent, no cards inside cards, no gradients, no icons as decoration, bullets are small squares, heading weight carries the hierarchy, no copy tics. No finding above P3. Kept: the report area shows about 230 points on a 900 point window when a marker detail and a 300-marker list are open together; the area scrolls and Close stays at its top.

Keyboard: the actions are in the keymap (`pcbnew.InspectionTool.inspectClearance`, `inspectConstraints`, `diffFootprint`, `eeschema.InspectionTool.diffSymbol`) and in the palette; the marker menu opens with the Menu key at the row; Close, tabs and buttons are focusable.

Decisions and differences from KiCad (all recorded, none hidden):

- KiCad's two-item clearance report uses an interactive picker; Kelvin takes the current selection ("Select two items, then run Clearance Resolution" toast, KiCad wording) and runs.
- `Fix violation` (`ID_FIX_VIOLATION`) is not ported; it belongs to the router lane's command set.
- Pin, field and group order follows the order of the file; KiCad iterates pointer-ordered sets, so the order of equal-rank lines can differ.
- The `$CONFIG` link of the library messages shows a toast: no library manager exists in this build.
- The Visual tab of the footprint compare and of the symbol compare is not ported.
- The ERC bus-syntax-help entry is not ported.
- The symbol compare reads the project `sym-lib-table` only; global tables are not read, as in the kicad-cli ERC port.
- `footprint_diff` returns no answer on an orientation failure; the report then prints no "No relevant differences" line, as KiCad.

Gate numbers (release, `-j 4`): app 124 passed, 0 failed; engine 1,421 passed, 0 failed, 2 ignored; cli and xtask suites all pass (no failure in `checks-enginetest.log`); `cargo xtask comments`: 0 forbidden; DRC oracle gate unchanged at 301 equal; reference tree `git status --short --ignored`: empty.
