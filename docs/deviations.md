# Deviations from KiCad 10.0.8

Kelvin is an exact port. This file lists each place where Kelvin does, on purpose, something other than KiCad 10.0.8. A place that is not in this file must behave as KiCad does.

## The rule

The relay's ruling of 2026-11-22 05:40, under the user's order of 2026-11-21 to decide for the user of Kelvin.

1. A deviation is allowed only where KiCad's behaviour does one of these:
   - it loses or corrupts the user's work;
   - it crashes;
   - it cannot exist outside KiCad's own program.
2. No file that Kelvin writes may differ because of a deviation. No number and no order in an output may differ because of it.
3. Everything else stays an exact port, with KiCad's faults.
4. Each deviation has one entry here, in the form below. The entry is written in the same commit as the code.
5. The orchestrator decides a new deviation. A lane that finds a case writes it under `## For the orchestrator` in its progress file and keeps the exact port until the answer.

## The form of an entry

```
### <short name>

- Lane: <owner>
- Reason class: <loses or corrupts work | crashes | cannot exist outside KiCad>
- KiCad source: <file and lines>
- KiCad does: <what>
- Kelvin does: <what, with the file and the function>
- Why: <the harm that the exact port would do>
- Test: <the test that pins Kelvin's behaviour>
- Outputs: <which files, numbers and orders stay equal to KiCad's>
- Decided: <date, by whom>
```

Each lane edits only its own section, so that merges stay clean.

## Lane board

### `pcb upgrade` of a board that does not load

- Lane: board (streams pcb-io and pcb-edit; the job handler is `crates/engine/src/jobs/upgrade.rs`)
- Reason class: crashes
- KiCad source: `pcbnew/pcbnew_jobs_handler.cpp`, `JobUpgrade` lines 2684 and 2685 (`BOARD* brd = getBoard( job->m_filename ); if( brd->GetFileFormatVersionAtLoad() < ... )`); `getBoard` lines 419 to 463 (it reports `Failed to load board` and returns `nullptr`)
- KiCad does: `JobUpgrade` calls a member of the null board and the process ends with the exit code 0xC0000005 (-1073741819). The check of `job == nullptr` on line 2676 is for the job, not for the board. Measured with `kicad-cli` 10.0.8 on the three boards of the corpus that Kelvin's parser refuses (`pcb-roundtrip`, `rejected by both 3`).
- Kelvin does: `pcb_upgrade` (`crates/engine/src/jobs/upgrade.rs`) takes the `None` of `get_board`, which has reported `Failed to load board: <reason>`, and returns `ERR_INVALID_INPUT_FILE` (3), the code that every other job of KiCad returns for the same report. The file is not touched.
- Why: a crash of the program loses the report and leaves a caller with no exit code that it can read.
- Test: `upgrading_a_board_that_does_not_load_reports_the_failure_and_ends_with_the_invalid_input_code` (`crates/engine/src/jobs/upgrade.rs`). The gate side is `crashes_like_kicad_on_a_board_that_does_not_load` (`xtask/src/pcb.rs`): `pcb-roundtrip` counts a board as refused by both only when KiCad ends with 0xC0000005 and Kelvin's parser refuses it, and names every other end as a failure.
- Outputs: a board that loads is upgraded as in KiCad, byte for byte. No file that Kelvin writes differs. Only the exit code and the report of a board that does not load differ.
- Decided: 2026-11-22 06:15, the orchestrator.

### `kicad-cli pcb drc` ends with 0xC0000005 on `issue24853` after some edits

- Lane: board (stream pcb-edit; the gate is `cargo xtask pcb-edit-oracle`, the list is `KNOWN_DRC_CRASHES` in `xtask/src/pcb_edit.rs`)
- Reason class: crashes
- KiCad source: cause not found; `kicad-cli pcb drc` ends with 0xC0000005 in 3 of 3 runs after the edits of sequence 272 of seed 1
- KiCad does: after those edits, `kicad-cli pcb drc` on the saved board of `qa/data/pcbnew/issue24853` crashes. The unedited board does not crash. The crash is not tied to one command and repeats at each run.
- Kelvin does: the DRC of the engine runs on the same board and ends with a report. The gate does not compare it with KiCad's, because KiCad gives none. `known_crash` (`xtask/src/pcb_edit.rs`) names the case only when the board is `issue24853`, the failing command is `kicad-cli pcb drc`, and the exit code is 0xC0000005; every other failure of KiCad fails the gate.
- Why: a crash of the program loses the report. A port that copied the crash would give the user no DRC result for a board that has one.
- Test: `a_known_case_needs_its_board_and_its_edit_and_a_crash_needs_the_exit_code_of_the_crash` (`xtask/src/pcb_edit.rs`).
- Outputs: every board that KiCad checks gives the same DRC report as in KiCad. No file that Kelvin writes differs. Only the case of this board after those edits has no KiCad report to equal.
- Decided: 2026-11-22 06:15, the orchestrator (cause not searched for, by order).

## Lane schematic

### Symbol Checker: a power symbol without pins

- Lane: schematic
- Reason class: crashes
- KiCad source: `eeschema/symbol_checker.cpp`, lines 257 to 285 (`CheckLibSymbol`, the power symbol block; `pinList[0]` at line 271)
- KiCad does: after the message "A Power Symbol should have only one pin" it reads `pinList[0]` and tests `pin->GetType()` and `pin->IsVisible()`. With no pin in the list the vector access is out of bounds (undefined behaviour, in practice a crash of the program).
- Kelvin does: `check_lib_symbol` (`crates/engine/src/sch/symbol_editor/checker.rs`) takes `pin_list.first()` and runs the two pin tests only when a pin exists.
- Why: the exact port would read memory that it does not own, in a checker that a person runs on a symbol that is half drawn.
- Test: `a_power_symbol_without_pins_reports_the_pin_count_and_does_not_read_a_missing_pin` (`crates/engine/src/sch/symbol_editor/tests.rs`).
- Outputs: the messages for every symbol that has a pin are the messages of KiCad, in KiCad's order. For a power symbol without pins the output is the messages before the read, which is what KiCad prints before it fails.
- Decided: 2026-11-22 06:05, the orchestrator.

### Simulator: Save Plot Data with traces of unequal length

- Lane: schematic
- Reason class: crashes
- KiCad source: `eeschema/tools/simulator_control.cpp`, lines 312 to 336 (`SIMULATOR_CONTROL::ExportPlotAsCSV`: `rowCount` from the first trace, then `GetDataY().at( curRow )` for every trace)
- KiCad does: the row count is the length of the first trace. A trace with fewer values makes `std::vector::at` throw `std::out_of_range`, which nothing catches, so the program ends and the file is half written.
- Kelvin does: `export_csv` (`crates/engine/src/sim/simulator/plot_tab.rs`) writes `nan` (the output of `%g`) for the missing value.
- Why: the exact port would end the program and leave a part of the file.
- Test: `the_csv_export_writes_nan_for_a_trace_with_fewer_rows_than_the_first` (`crates/engine/src/sim/simulator/tests.rs`).
- Outputs: every plot whose traces have equal length gives the file of KiCad (separator `;`, line end `\r\n`, `%g` numbers). The corpus has no plot with unequal traces.
- Decided: 2026-11-22 06:05, the orchestrator.

### Edit Table: the text of a covered cell

- Lane: schematic
- Reason class: corrupts work, cannot exist outside KiCad
- KiCad source: `eeschema/dialogs/dialog_table_properties.cpp`, lines 136 to 152 (the dialog fills each covered cell of the grid with `coveredColor.GetAsString()`, the button face colour of the desktop theme) and lines 322 to 345 (`TransferDataFromWindow` writes `m_grid->GetCellValue( row, col )` of every cell, covered or not, into `tableCell->SetText( txt )`). The reference for the behaviour is KiCad's own board dialog, `pcbnew/dialogs/dialog_table_properties.cpp`, lines 363 to 365 ("Don't insert grey colour value back in to table cell"): it sets the text to empty for a cell with a column span or a row span of 0.
- KiCad does: when the schematic dialog closes with OK, each cell that a merged cell covers (column span or row span 0) gets the colour string of the grid, for example `rgb(240,240,240)`, as its text. The string depends on the theme of the machine and on the dark mode of the desktop.
- Kelvin does: `table.edit` (`crates/engine/src/core/sch_table_edit.rs`, `edit_table`) writes the empty text into each covered cell, as the board dialog of KiCad does. The covered cell does not keep its old text and gets no colour text.
- Why: the exact port would write a text that no person typed into a cell that no person can see, and the text would change from one machine to the next. KiCad has no such value outside its own window system (`wxSystemSettings`).
- Test: `a_covered_cell_that_holds_text_is_empty_in_the_saved_file_after_table_edit` (`crates/engine/src/core/sch_table_cells_tests.rs`): a table with a merged cell whose covered cell holds text is edited with `table.edit`, saved, and read; the covered cell is empty.
- Outputs: a covered cell (span 0 in a column or a row) of an edited schematic table holds the empty text where the file of KiCad holds the colour text. Nothing else differs: the texts of the cells that are shown, the lines, the widths and the order of the cells are those of KiCad.
- Decided: 2026-11-22 11:03, the relay

## Lane checks

### DRC rule editor: an unsaved edit survives a change of the selected rule

- Lane: checks
- Reason class: loses work (the person loses what they typed when they click another rule)
- KiCad source: `pcbnew/drc/rule_editor/dialog_drc_rule_editor.cpp`, `RuleTreeItemSelectionChanged`, lines 369 to 420 and its three calls of `SetControlsEnabled( true )` (lines 607, 927, 934); `common/dialogs/rule_editor_dialog_base.cpp`, `onRuleTreeItemSelectionChanged` (lines 604 to 631), `SetContentPanel` (lines 388 to 397), `SetControlsEnabled` (lines 459 to 480); `pcbnew/drc/rule_editor/panel_drc_rule_editor.cpp`, `~PANEL_DRC_RULE_EDITOR` (lines 242 to 248)
- KiCad does: each change of the selected tree item builds a new `PANEL_DRC_RULE_EDITOR` and fills it from the stored rule data (`SetContentPanel`, `TransferDataToWindow`). The handler has no veto and no prompt. `SetControlsEnabled( false )`, which would disable the tree and the filter, has no caller in the dialog (the only three calls pass `true`), so the tree stays enabled while a rule has an unsaved edit. `SetContentPanel` destroys the old panel and the destructor stores nothing. The only marks are the " *" that `SetModified` appends to the text of the tree item and the enabled Save button. The values that were typed into the panel before the change and not saved are gone.
- Kelvin does: `select_rule_target` (`crates/app/src/setup/rule_editor/mod.rs`) keeps one draft per rule in `RuleEditor::drafts` until Save or Close. The tree marks a rule with an unsaved draft with an accent dot. Close asks about the rules with drafts ("Save Changes?"), and Yes applies the drafts.
- Why: the person who edits three rules in a row and saves at the end would lose the first two edits in the exact port, with no warning.
- Test: `an_unsaved_edit_of_a_rule_survives_a_change_of_the_selected_rule` (`crates/app/src/setup/rule_editor/tests.rs`).
- Outputs: the rule file that Save writes holds what the person saved, as in KiCad. No other file, number or order depends on the drafts.
- Decided: 2026-11-22 06:05, the orchestrator, on the condition that KiCad has no guard; lane checks read the path on 2026-11-22 and found none (lines above).

## Lane output

### Render PCB Job Options: the size of an unset job

- Lane: output
- Reason class: cannot exist outside KiCad (the toolkit of Kelvin has no query for the display size)
- KiCad source: `pcbnew/dialogs/dialog_render_job.cpp`, lines 212 to 220
- KiCad does: a job with no width and height shows the size of the display that holds the dialog (`wxDisplay::GetFromWindow`, `GetGeometry`).
- Kelvin does: the fields start at 1920 by 1080 (`DEFAULT_SIZE` in `crates/app/src/render_job/mod.rs`, with the note `Forced by Rune`). The job keeps its size unset (0 by 0) until the person changes a field. A field that the person types is written as typed.
- Why: Rune at the pinned revision gives an `AppSpec` app no display query. `on_window` gives a `WindowHandle` with `placement()` and `with_raw_handle` only. The app has no `winit` dependency, and the `windows` crate is a dev-dependency only. A query of the display size needs a new dependency or a Rune patch, and both are barred.
- Test: `crates/app/src/render_job/tests.rs` (the shown width and height of an unset job are 1920 and 1080; OK without a change leaves the job at 0 by 0; a changed field is written and the other stays unset).
- Outputs: a job with a set size is written and rendered as in KiCad. An unset job that the person saves without a change of the size is written unset, as in KiCad before the dialog. Edge: if the person types exactly 1920 or 1080 in a field of an unset job, that field stays unset.
- Decided: 2026-11-21, lane output proposed it (`docs/progress/project-manager.md`), accepted with the row. Ruling of 2026-11-22 05:46: use winit's current monitor if it needs no dependency and no Rune patch; else leave the size unset. Kelvin took the second way.

## Lane shell

### Import of a PADS Logic schematic with the extension `.asc`

- Lane: shell (the detection is in `crates/engine/src/import/schematic_format.rs`; the routing is in the app; lane interchange owns the importers)
- Reason class: loses work (the person cannot import the file by its type)
- KiCad source: `eeschema/sch_io/sch_io_mgr.cpp`, `SCH_IO_MGR::GuessPluginTypeFromSchPath` (lines 194 to 218); `eeschema/sch_io/sch_io.cpp` line 45 (`SCH_IO::CanReadSchematicFile` checks the extension only); `eeschema/sch_io/ltspice/sch_io_ltspice.h` line 48 and `eeschema/sch_io/pads/sch_io_pads.h` line 49 (both plugins take the extension `asc`)
- KiCad does: the search asks the LTspice plugin before the PADS plugin, and the LTspice plugin accepts every `.asc` file by its extension. A PADS Logic file with that extension goes to the LTspice reader.
- Kelvin does: `guess_schematic_file_type` keeps KiCad's order and answers LTspice for such a file. `import_file` (`crates/app/src/shell/import.rs`, the line that sets `kind`) then asks the PADS reader's own content check (`pads_can_read`) and, when it accepts the file, imports it as PADS Logic.
- Why: with the exact port a PADS Logic schematic named `.asc` does not import, and the person has no other way to name its type.
- Test: `a_pads_logic_file_with_the_asc_extension_imports_as_pads_logic_and_not_as_ltspice` (`crates/app/src/shell/dialog_tests.rs`): the guess stays LTspice, the import of the PADS file succeeds, the import of an LTspice file takes the LTspice route.
- Outputs: an LTspice file and a PADS file with another extension take the same reader as in KiCad. The project that the import writes is what the PADS reader writes for the file. No settings file differs.
- Decided: 2026-11-19, the orchestrator (`docs/handoff.md`).

### Settings folder: Kelvin's own folder, and KiCad's folders as a source of the first-run import

- Lane: shell (MacBook, 2026-12-03)
- Reason class: cannot exist outside KiCad's own program, and loses the user's work.
- KiCad source: `common/settings/settings_manager.cpp` (`SETTINGS_MANAGER::calculateUserSettingsPath`, `GetPreviousVersionPaths`), `common/paths.cpp` (`PATHS::GetUserSettingsPath`), `common/startwizard/startwizard_provider_settings.cpp`.
- KiCad does: the settings are in `<config root>/kicad/<version>`. The first-run wizard offers the folders of earlier versions under that root, never the folder of the running version.
- Kelvin does: the settings are in `<config root>/kelvin/<version>` (`KELVIN_CONFIG_DIR`). `KICAD_CONFIG_HOME` overrides the root as before. The first-run wizard lists KiCad's folder of the same version first, then the earlier versions of Kelvin and of KiCad (`start_wizard::previous_version_paths`), and selects the import when a KiCad folder is found. The import copies the files with `SETTINGS_MANAGER::MigrateFromPreviousVersion`, unchanged; Kelvin writes nothing into a folder of KiCad.
- Why: KiCad's folder belongs to the user's KiCad. With one shared folder, each of the two programs rewrites `kicad_common.json`, the application settings and the library tables of the other at every exit, and a first run of Kelvin can never be told from a run of KiCad. The user's order of 2026-12-03: "by default make it use own folder", "as part of onboarding it should say, do you want to bring in your kicad settings".
- Test: `settings_manager::tests::user_settings_path_follows_the_platform`; `start_wizard::tests::a_kicad_folder_of_this_version_is_the_first_source_and_is_selected` (app).
- Outputs: none. The content of each settings file is as before; only the folder differs.
- Decided: 2026-12-03, the user.

### Help and Getting Started: the page opens online with no local file search

- Lane: shell
- Reason class: cannot exist outside KiCad (the help files are part of KiCad's installation; Kelvin has none, and Rune at the pinned revision gives no locale name)
- KiCad source: `common/tool/common_control.cpp`, `COMMON_CONTROL::ShowHelp` (lines 294 to 364)
- KiCad does: it searches the installation for the local help file (`SearchHelpFileFullPath`) and opens it; when it finds none, it asks in a dialog whether to open `https://go.kicad.org/docs/<version>/<language>/<name>/`, with the language from the locale of the program.
- Kelvin does: `address` and `open_help` (`crates/app/src/shell/web_help.rs`) open the online page of the open editor at once, with the language `en`. The version is `10.0`.
- Why: a local file search finds nothing, because Kelvin ships no documentation, and a question whose only useful answer is yes only delays the page. The language `en` is the one language that every page of the site has.
- Test: `help_and_getting_started_open_the_documentation_page_of_the_open_editor_and_the_help_menu_runs_them` (`crates/app/src/shell/view_action_tests.rs`).
- Outputs: no file, number or order. The page is the one that KiCad opens for an installation without local help and the English locale.
- Decided: 2026-11-22 06:15, the orchestrator. Condition: no test and no scene opens the page (rule 30).

## Lane views

### Migrate Buses: the proposed new label

- Lane: views
- Reason class: loses work (a person who accepts the proposal loses the width of the bus)
- KiCad source: `eeschema/dialogs/dialog_migrate_buses.cpp`, lines 135 to 171 (`getProposedLabels`); `eeschema/sch_connection.cpp`, lines 140 to 173 (`ConfigureFromLabel`)
- KiCad does: `getProposedLabels` reads `VectorStart()` and `VectorEnd()` of a connection that `ConfigureFromLabel` configured. `ConfigureFromLabel` never sets the two fields, so both are 0 and the proposal is `<prefix>[0..0]` for every bus.
- Kelvin does: `proposals` (`crates/engine/src/core/sch_bus_migration.rs`) takes the lowest start and the highest end of the real vectors of the labels and writes `<prefix>[<highest end>..<lowest start>]`, KiCad's own format string. For `DATA[0..7]` and `ADR[0..7]` the proposals are `DATA[7..0]` and `ADR[7..0]`.
- Why: the range `[0..0]` makes a bus of one member. KiCad's code shows what it means to compute.
- Test: `a_bus_with_labels_of_different_texts_is_listed_for_migration_with_the_widest_range_and_accepting_a_name_sets_every_label` (`crates/engine/src/core/sch_text_tests.rs`: the labels `DATA[0..7]` and `ADR[11..4]` get the proposals `DATA[11..0]` and `ADR[11..0]`).
- Outputs: the text is a proposal in a dialog. A label that the person accepts is written as any label is.
- Decided: 2026-11-22, the orchestrator; accepted by the relay at 05:40.

### Ray traced picture of 36 pixels or less: KiCad never ends

- Lane: views
- Reason class: crashes (the program never ends and the memory grows)
- KiCad source: `3d-viewer/3d_rendering/raytracing/render_3d_raytrace_base.cpp`, lines 1668 to 1702 (`RENDER_3D_RAYTRACE_BASE::initializeBlockPositions`); `3d-viewer/3d_rendering/raytracing/raypacket.h`, line 32 (`RAYPACKET_DIM` is 8)
- KiCad does: the loop `while(1)` leaves only when `blockPos.x >= (unsigned int) m_windowSize.x - ( 4 * RAYPACKET_DIM + 4 )` and the same for y. For a window of 36 pixels or less the unsigned subtraction wraps to a number near 4 billion, no block position reaches it, and each pass pushes one more position into `m_blockPositionsFast`. Measured on 2026-11-22 with the wrapper of the command line program on a copy of `qa/data/pcbnew/custom_pads.kicad_pcb` in the scratch folder of the lane: `pcb render --quality basic --width 32 --height 32` was stopped at the time limit of 60 s in two runs (exit code 124 after 78 s and after 75 s, no output file); the same board at 200 by 200 pixels ended with exit code 0 and wrote its picture. The program has no message for this case. The user files of KiCad were unchanged after the runs (`user-files-check`).
- Kelvin does: `real_buffer` (`crates/render/src/model3d/raytrace_buffer.rs`) returns no value when a side of the window is not above 36 pixels. `job_export_render` (`crates/cli/src/cli/pcb_render.rs`) then reports `Invalid image dimensions` and ends with the code for wrong arguments, as KiCad does for a width or height of 0 or less. The Export Image command of the 3D viewer (`crates/app/src/viewer3d/export.rs`, `capture_3d`) divides the size by 4 for the ray tracer window and refuses a picture under 148 by 148 pixels with the message `The ray traced picture needs at least 148 by 148 pixels.`.
- Why: the exact port is a program that never ends. A person loses the session to a command that cannot finish.
- Test: `a_picture_of_36_pixels_or_less_is_refused_where_kicad_never_ends_and_one_of_37_pixels_gets_past_the_size_check` (`crates/cli/src/cli/pcb_render.rs`) and the assertion for a size of 100 by 100 in the test of `capture_3d` (`crates/app/src/viewer3d/export.rs`).
- Outputs: no file differs. Every size above the limit gives the picture that KiCad gives. For the sizes below, KiCad gives no file at all.
- Decided: 2026-11-22 16:11, the orchestrator, with the proof read (two timed runs and the source lines).

## Lane interchange

### EasyEDA and JLCEDA footprint libraries: a footprint on the back side is saved on the front side

- Lane: interchange
- Reason class: crashes
- KiCad source: `pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr.cpp`, lines 3516 to 3525 (`FootprintSave`: `footprint->Flip(...)` of a footprint that is not on `F_Cu`); `pcbnew/pad.cpp`, lines 1551 and 1557 (`PAD::Flip` calls `GetBoard()->FlipLayer`); `pcbnew/pcb_io/pcb_io_mgr.cpp`, lines 201 to 240 (`ConvertLibrary`, the path of `kicad-cli fp upgrade`)
- KiCad does: the footprint that the EasyEDA reader returns has no parent board, and a back-side footprint reaches `PAD::Flip`, where `GetBoard()` is null. The program ends with exit code -1073741819 (0xC0000005) on 4 libraries of the corpus: the `BackupProjects` zip of `easyedajlcedapro` and 3 files of `easyedajlcedastd` (`BackupProjects` zip, `PCB_PCB_ESP32-PICO-D4 smart watch_2023-09-02.json.fp`, `PCB_USBMETER-PD QC修改版_2023-09-02.json.fp`). A Python call of `FootprintSave` on the same footprint ends the process too (exit status 139).
- Kelvin does: `saved_footprint` (`crates/engine/src/import/common/pcbnew_jobs_handler.rs`) flips a back-side footprint about its position with the flip context of an empty board (the layer map of a board with two copper layers), as `FOOTPRINT::Flip` would with a board. `convert_library` writes the result like any other footprint.
- Why: the exact port is a process that ends without a message and without the library. The person loses the whole conversion, also the footprints of the front side.
- Test: `a_footprint_on_the_back_side_is_saved_on_the_front_side_where_kicad_crashes_in_the_flip` (`crates/engine/src/import/common/pcbnew_jobs_handler_tests.rs`). The gate `import-compare` names the 4 crashes in the constant `KICAD_CRASHES` (`xtask/src/import_compare.rs`) and fails on a crash outside the list.
- Outputs: a front-side footprint is equal to KiCad's (Python route of rule 28 (b): 22 of 22, 22 of 22 and 18 of 18 files equal on the three libraries that KiCad's Python can enumerate). A back-side footprint has no KiCad output to differ from: KiCad writes no file for these 4 libraries, so no file can differ. A library that KiCad converts without a crash is equal as before.
- Decided: 2026-11-22 11:41, the orchestrator.

### Local history: the swap of the trimmed history folder

- Lane: interchange (the history code is the vcs slice of this lane)
- Reason class: loses or corrupts work
- KiCad source: `common/local_history.cpp`, lines 2092 to 2094 (`EnforceSizeLimit`: `wxRenameFile( hist, backupOld ); wxRenameFile( trimPath, hist ); wxFileName::Rmdir( backupOld, ... )`)
- KiCad does: the result of both `wxRenameFile` calls is ignored. When the second call fails after the first succeeded, the project has no `.history` folder and the next call removes `.history_old`, which holds the whole history. When the first call fails (a file of the folder is open, a common case on Windows), the second call and the removal run anyway.
- Kelvin does: `enforce_size_limit` (`crates/engine/src/vcs/history_limit.rs`) stops with `false` when the first rename fails and removes only the trim folder. When the second rename fails it renames the old folder back, then removes the trim folder. `recover_interrupted_swap` runs at the start of each call: a missing `.history` with a present `.history_old` is restored, and leftovers are removed only when `.history` exists.
- Why: with the exact port a failed rename in the swap can delete the history that the size limit was meant to keep small. The history is the person's only copy of earlier saves.
- Test: `a_leftover_old_folder_that_cannot_be_removed_leaves_the_history_whole_and_the_next_call_removes_it` and `an_interrupted_swap_that_lost_the_history_folder_is_restored_from_the_old_one` (`crates/engine/src/vcs/tests_savers.rs`). The rollback after a failed second rename has no test: the trim folder exists only inside `enforce_size_limit`, between `rebuild` and the second `rename`, so a test cannot make only that rename fail without a new abstraction (a hook between the two renames), which the code rules refuse for one test.
- Outputs: when the swap succeeds, the trimmed history is the one that KiCad writes (`cargo xtask vcs` 21 of 21 against real `git`). No other file differs.
- Decided: 2026-11-22 11:41, the orchestrator; the `Test:` line says why the rollback has no test.

### IPC API `InteractiveMoveItems`: a cancelled move

- Lane: interchange
- Reason class: corrupts the user's work
- KiCad source: `pcbnew/tools/edit_tool_move_fct.cpp` (`EDIT_TOOL::doMoveSelection`: on cancel it does not revert a commit that an API client owns); `api/proto/board/board_commands.proto` (the comment of `InteractiveMoveItems` says that the tool rolls the commit back)
- KiCad does: the user cancels the move, and the items stay at the place where the cursor left them, with no undo entry.
- Kelvin does: the items go back to their start place and nothing is staged in the client's commit, as the comment in the proto file says.
- Why: a cancel that moves items changes the board against the user's order, and no undo entry takes it back. No file differs after a move that the user accepts.
- Test: the `kelvin-api` test of the commit and history of `InteractiveMoveItems` and the `kelvin-app` test that drives the move tool over the socket.
- Decided: 2026-11-24, the orchestrator.

## Lane plugins

### Python line readers, FILE_OUTPUTFORMATTER, SafeReadFile, GAL_SET and PLOT_PARAMS: calls that end the process or open an assert dialog

- Lane: plugins
- Reason class: crashes
- KiCad source: `common/richio.cpp` (`FILE_LINE_READER::FILE_LINE_READER`, `FILE_OUTPUTFORMATTER::FILE_OUTPUTFORMATTER`, `SafeReadFile`: `THROW_IO_ERROR`; `LINE_READER` limits: `THROW_IO_ERROR`)
- KiCad does: the SWIG wrapper of pcbnew has no handler for the `IO_ERROR` of these constructors and of `ReadLine`. The Python process of KiCad ends at once (exit code 127 in the oracle) for a missing file, a directory, an empty name or a line over the limit; `SafeReadFile` does the same for a missing file, a directory and an empty file. The same happens for a `GAL_SET` position outside the bitset (`std::out_of_range` in `set` and `Contains`). `PLOT_PARAMS.GetDXFPlotMode` runs `wxFAIL` and stops on an assert dialog in a debug build.
- Kelvin does: `FILE_LINE_READER`, `FILE_OUTPUTFORMATTER`, `SafeReadFile` and the line-length limits of `ReadLine` raise `RuntimeError` with KiCad's message. `GAL_SET.set` and `GAL_SET.Contains` raise `IndexError` for a position outside the bitset. `PLOT_PARAMS.GetDXFPlotMode` returns FILLED, the value of KiCad's release build.
- Why: a script that opens a missing file would end the whole interpreter and lose the script's unsaved state. No file differs: every call that KiCad survives gives the same result.
- Test: `cargo xtask pcbnew-compare` holds every call of these classes that the oracle survives (`LINE_READER.*`, `FILE_OUTPUTFORMATTER.*`, `GAL_SET.*`, `PLOT_PARAMS.*`); the crash cases cannot run in the oracle.
- Decided: 2026-11-23, lane plugins (proposed; the orchestrator confirms).

### Python LSET: addLayer and removeLayer with a negative position

- Lane: plugins
- Reason class: crashes
- KiCad source: `include/base_set.h` (`BASE_SET::set`, `BASE_SET::reset`: `pos >= size()` with a negative `size_t` resizes the bit set to a huge size)
- KiCad does: `LSET.addLayer(-1)` and `LSET.removeLayer(-1)` end the Python process of KiCad (the resize of the bit set fails).
- Kelvin does: both raise `MemoryError`.
- Why: a script that passes an unset layer would end the whole interpreter. No file differs: every call that KiCad survives gives the same result.
- Test: `cargo xtask pcbnew-compare` holds every `LSET` call that the oracle survives (`lset.*`); the crash cases cannot run in the oracle.
- Decided: 2026-11-23, lane plugins (proposed; the orchestrator confirms).

## Lane shell

### Python UTILS_STEP_MODEL: the box and the file of a STEP model without OpenCascade

- Lane: shell (finish)
- Reason class: cannot exist outside KiCad's own program (also: crashes)
- KiCad source: `pcbnew/python/scripting/pcbnew_utils_3d.cpp` (`UTILS_STEP_MODEL::GetBoundingBox` with `BRepBndLib::Add`, `Translate` and `Scale` with `transformDoc` (`BRepBuilderAPI_GTransform`, `ShapeCustom::ScaleShape`), `SaveSTEP` with `STEPCAFControl_Writer`)
- KiCad does: the box is OpenCascade's box of the exact surfaces. `Translate` and `Scale` rebuild each shape through `BRepBuilderAPI_GTransform`, which turns every surface into a B-spline, so the box of a model with curved faces follows the control points: after `Translate(0,0,0)` the box of KiCad's own library models grows by up to 12.8 mm (133 of 299 models), after `Scale` on 28 of 299. `SaveSTEP` writes the exact surfaces and closes the documents, so every call on the model after it ends the process. A script that gives a number that is not a double to `Translate` or `Scale` gets a `TypeError`; `Scale(0)`, `Scale(inf)` and `Scale(1e300)` end the process.
- Kelvin does: the box is the box of the triangles of Kelvin's STEP loader and of the extreme points of its edge curves, widened by 1e-7 times the scale (KiCad's shape tolerance). `Translate` and `Scale` keep an exact scale and offset, so the box moves exactly. `SaveSTEP` writes triangular planar faces (one solid for each colour group, the colour as a styled item), and the model stays usable after it. The file is larger than KiCad's (up to 16 MB for a library model). `Scale(0)`, `Scale(inf)` and a `NaN` give the same `SaveSTEP` result `False` as an unwritable file, and a box that follows the arithmetic.
- Why: the user decided on 2026-11-24 that Kelvin does not link OpenCascade. The box of KiCad depends on its surface classes and cannot be the same in any other program.
- Test: `cargo xtask pcbnew-compare --step` (13 stock models, 10 moves each, saved and reloaded: 333 of 333 calls equal on `interf_u`; the gate compares the box of Kelvin with the untouched box of KiCad moved exactly, with Kelvin's box inside KiCad's to 1e-6 and KiCad's box larger by at most 20 % of the longest side; measured on 299 stock models: Kelvin's box is never larger than KiCad's, KiCad's is larger on 44 by at most 17.8 %; the gate prints how often the box of KiCad differs from that); engine tests `the_box_of_a_cube_in_inches_is_its_corners_in_millimetres` and `a_saved_cube_loads_again_with_its_box_scaled_and_moved_and_keeps_its_red_top`.
- Outputs: a file from `SaveSTEP` loads again in Kelvin and in KiCad's Python (40 of 40, the two boxes equal to 3e-13). The file differs from KiCad's file by its faces, as its geometry has no exact surfaces.
- Decided: 2026-11-24, the user (no OpenCascade); the orchestrator confirms the entry.

## Polish wave 2

### Annotate that changes no reference: no modified flag and no undo entry

- Lane: polish/words (agent PB)
- Reason class: none of the three. The polish brief (`docs/polish/ranked.md` wave 2, item 7, finding F8 of `docs/polish/audit.md`) orders it: "annotate on an annotated design reports nothing changed and does not mark the file edited. Keep KiCad's file result."
- KiCad source: `eeschema/annotate.cpp` `SCH_EDIT_FRAME::AnnotateSymbols` (`aCommit->Modify` for every symbol of the scope, then `OnModify()`)
- KiCad does: records every symbol of the scope in the commit, so an annotation that changes nothing still makes an undo entry and marks the schematic modified.
- Kelvin does: `modify_symbol` in `crates/engine/src/core/sch_annotate.rs` records a symbol through `Commit::modify_changed`, so only symbols whose reference changes are recorded. The same function serves Clear Annotation and the increment, so a clear of a cleared schematic records nothing too. An annotation that changes nothing has an empty diff; the app says "Nothing changed: the design was already up to date." (`crates/app/src/shell/words.rs`, `REPORTS_NO_OP`).
- Why: an edited flag and an Undo for nothing tell the user that the design changed, and a save then rewrites an equal file.
- Test: engine test `annotation_records_every_symbol_as_kicad_and_counts_the_changed_ones` (`core/sch_annotate/tests.rs`, now: an annotation that changes nothing records nothing and leaves the schematic unmodified); app picture `D:/kelvin/polish/words/after/t04-annotate-erc__04-click-annotate.png`.
- Outputs: the messages, the `changed` count and the saved file are KiCad's. A symbol whose reference changes is recorded as before.
- Decided: the polish brief of the orchestrator, 2026-12-01.

## Polish wave 5

### Symbol and footprint choosers: ranking and loading

- Lane: polish find (agent PD)
- Reason class: none of the three; the orchestrator's polish brief of 2026-12-01 (Wave 5, pains 8 and 21) orders it. The orchestrator confirms the entry.
- KiCad source: `common/lib_tree_model.cpp` (`LIB_TREE_NODE::AssignIntrinsicRanks`, `SortNodes`, `UpdateScore`), `common/lib_tree_model_adapter.cpp` (`UpdateSearchString`)
- KiCad does: the chooser loads every library before it opens, scores each item by KiCad's matchers and sorts by score, then by name. A plain query such as "cap", "capacitor" or "0603" puts a part whose description or a longer name matches before the basic device.
- Kelvin does: the chooser opens at once and lists what is loaded; the libraries load in the background and the list completes when they are loaded (`chooser_search` in `crates/engine/src/library/search.rs`). Items pass KiCad's matcher filter, then rank by the worst level of the typed words: the whole query is the name, a word is the name, a whole word in the name, a whole word in the keywords, a name prefix, a part of the name, a whole word in the description, anything else; then by the shorter name, KiCad's score, and KiCad's name order. The matched letters of the name are marked. KiCad's `search` stays as it was for every other caller.
- Why: the user of a chooser types the basic part ("r", "cap", "led", "0603") and expects it first; the old chooser blocked the window for up to 0.8 s at the first key.
- Test: `chooser_search_tests::the_choosers_put_the_exact_and_the_whole_word_match_first_and_the_basic_part_for_a_plain_query` (40 queries), `chooser_search_tests::a_chooser_row_marks_each_typed_word_in_the_name`.
- Outputs: none. No file and no command output changes; only the order of the chooser's list on screen.
- Decided: 2026-12-01, the orchestrator's polish brief.

## Polish wave 6b

### Context menu of the board and schematic canvas: opens on the press when the right button drag is "none"

- Lane: polish/feel-chrome-2 (agent PL)
- Reason class: none of the three; the orchestrator's brief for wave 6b (item 6) orders it.
- KiCad source: `common/tool/tool_dispatcher.cpp` (`TOOL_DISPATCHER::DispatchWxEvent`, the right button up with no drag opens the context menu), `common/tool/action_menu.cpp`
- KiCad does: opens the context menu when the right button comes up and the pointer did not drag.
- Kelvin does: when the Mouse setting of the right button drag is "none" (`input_mouse_right` 0), the menu opens when the right button goes down (`El::secondary_on_down`, `menu_on_press` in `crates/app/src/shell/stage.rs`). A release more than 6 points from the press chooses the item under the pointer; a release that did not move leaves the menu open. With pan or zoom set, the menu opens on the release as in KiCad.
- Why: a press, drag and release over an item is the quick way to choose from a context menu on Windows and macOS, and no drag means nothing else with this setting.
- Test: `chrome_feel_tests::a_right_press_opens_the_menu_at_once_and_a_release_over_an_item_after_a_drag_chooses_it`, `a_plain_right_click_with_the_setting_none_opens_the_menu_on_the_press_and_leaves_it_open`, `with_the_pan_setting_the_menu_still_opens_on_the_release`.
- Outputs: none. No file and no command output changes.
- Decided: the brief of wave 6b, 2026-12-01.

## Lane router

### The router's time limits inside `board.autoroute` count work, not time

- Lane: pf-router
- Reason class: none of the three; `board.autoroute` is Kelvin's own command (KiCad has no autorouter). The entry exists because the same code serves the interactive router, where KiCad's behaviour is a wall-clock limit.
- KiCad source: `pcbnew/router/time_limit.cpp`; `pns_shove.cpp` (shove time limit, 1000 ms), `pns_walkaround.cpp` (cluster, 100 ms), `pns_topology.cpp` and `pns_diff_pair` topology (branch following, 500 ms)
- KiCad does: ends a step of the router when the wall clock passes the limit.
- Kelvin does: the same in the interactive router. Inside `board.autoroute` only (`time_limit::deterministic()`, set in `route` of `crates/engine/src/core/pcb_route_auto.rs` and nowhere else; the flag is per thread and restored on return), a limit of N ms is N times 500 collision pairs (`router/time_limit.rs`).
- Why: with a wall clock, the same call on a loaded machine gives other copper.
- Test: `the_same_autoroute_after_an_undo_gives_the_same_copper` (`core/route_safety_tests.rs`); `pns-regressions` and `route-oracle` run the interactive path with the flag off.
- Outputs: no output of the interactive router changes. The copper of `board.autoroute` has no KiCad counterpart.
- Decided: 2026-12-08, the orchestrator.

## Results that KiCad itself does not repeat

These are not choices of Kelvin. KiCad orders some results by the heap addresses of its objects, so two runs of KiCad can give different results, and no program outside KiCad can give the same order. Kelvin uses a fixed order. A gate may take such a result as equal apart from order only with the proof of rule 28 (f) of `docs/briefs/lanes.md`: two runs of KiCad that differ on the same input. This part of the file is the one place where an order in an output can differ; each entry names the proof.

| Result | KiCad source | What differs | Proof and gate |
| --- | --- | --- | --- |
| ERC markers of the pointer-order types: `different_unit_net`, `no_connect_connected`, `pin_not_connected`, `net_not_bus_member`, `multiple_net_names`, `power_pin_not_driven`, `wire_dangling` (`POINTER_ORDER_TYPES` in `xtask/src/erc.rs`) | `eeschema/connection_graph.h` line 267 (`std::set<SCH_ITEM*> m_drivers`) and line 309 (`std::set<SCH_ITEM*> m_items`) | which item of a net or subgraph a marker names, the count of `net_not_bus_member` and `pin_not_connected` on a few files, and the order of markers. Kelvin walks these sets in the order of the file and, where KiCad walks an R-tree, in R-tree order (`geom/rtree.rs`, `Cursor`). | `cargo xtask erc-proof <file> <runs>` runs the KiCad program several times on a private copy and keeps the runs in `D:/kelvin/oracle/erc-work/pointer-proof/<file>/`. A type is proven by a file whose runs differ among themselves in it: `different_unit_net` (`io_driver_8x`), `no_connect_connected` (`vme-wren`), `pin_not_connected` (`issue6588`, `issue17870` 16 runs, `netlists/video/graphic` 4 runs, `rams` 16 runs), `net_not_bus_member` (`issue25406`, `cm5_minima/USB`), `multiple_net_names` (`issue22694`), `power_pin_not_driven` (`bus_junctions`, `io_driver_8x`), `wire_dangling` (`erc_wire_endpoints`, `issue17870`). Gate `erc-compare` (`equals_a_proof_run`): a file is "equal apart from KiCad's pointer order" when each type equals that type in one kept run; gate 12 of 2026-11-19: equal 360, pointer order 61, different 1, no oracle 2 |
| ERC markers of the type `multiple_net_names` in `sch erc` of the jobset and of `cli-jobs-compare` (`One-Air-Max`, 2 cases) | `eeschema/connection_graph.h` line 267 | the item that the second `[multiple_net_names]` marker names (`#PWR066` in KiCad, `#PWR091` in Kelvin) | `cargo xtask erc-proof One-Air-Max 3` (2026-11-22): the 3 runs of KiCad on `demos/openair-max/One-Air-Max.kicad_sch` differ among themselves in `multiple_net_names` and in no other type. `cli-jobs-compare "sch erc"` compares a report apart from the items of the pointer-order types: 4 equal, 2 equal apart from order, 0 different |
| DRC reports of `kicad-cli pcb drc` and of a jobset: the order of the markers of the providers that KiCad runs on its thread pool (copper clearance, hole clearance, solder mask, zone connections) | `pcbnew/drc/drc_test_provider_copper_clearance.cpp` lines 704 to 706, 944 to 998, 1011 and 1237 (`GetKiCadThreadPool`, `submit_loop`); `drc_test_provider_solder_mask.cpp` lines 758 to 760; `drc_test_provider_zone_connections.cpp` lines 346 to 347 | the order of the markers in a report, and which markers fill an error limit when both reports hold the limit. Kelvin runs each provider on one thread and reports in board order. | three runs of the KiCad program on `microwave` (runs 1 and 3 agree, run 2 swaps two markers; `D:/kelvin/tmp/checks-mw`). Gates: `reorderable` (`xtask/src/cli_jobs.rs`, paths of `pcb drc` and of `out/drc/` and `out/erc.rpt`) compares the same violations in another order as "equal apart from the violation order"; `cargo xtask drc-compare` compares markers as multisets; a type that both reports hold at the error limit is compared by count (`xtask/src/drc.rs`) |
| DRC marker items of `solder_mask_bridge` and `creepage` (`RACE_CHOSEN_ITEMS` in `xtask/src/drc.rs`) | `pcbnew/drc/drc_test_provider_solder_mask.cpp` lines 758 to 760 (thread pool); `drc_test_provider_creepage.cpp` and `drc_creepage_utils.cpp` (graph built on the pool, connections ordered by pointer) | which items a marker names | `solder_mask_bridge`: three runs of the KiCad program on each of seven boards (2026-11-18, `D:/kelvin/tmp/maskrace`) named different items in the same markers, and one-thread runs (`MaximumThreads=1`) equal Kelvin on all seven. `creepage`: `cargo xtask drc-proof qa/data/pcbnew/issue20480 4` (2026-11-22): the 4 runs of KiCad differ among themselves in the type `creepage` and in no other; the runs are in `D:/kelvin/oracle/drc-runs/qa/data/pcbnew/issue20480/issue20480/proof0.json` to `proof3.json`. The gate compares both types by item count
| DRC marker items of `length_out_of_range`, `skew_out_of_range`, `diff_pair_uncoupled_length_too_long` and `too_many_vias` (`POINTER_ORDERED_ITEMS` in `xtask/src/drc.rs`) | `pcbnew/drc/drc_test_provider_matched_length.cpp` lines 338 and 382 (`std::set<BOARD_CONNECTED_ITEM*>`; `checkViaCounts` names the last item of that set); `drc_test_provider_diff_pair_coupling.cpp` lines 272 and 584 | which item a marker names first. Kelvin orders these sets by the order of the file. | `cargo xtask drc-proof <board> <runs>` (2026-11-22; it names the types whose markers differ between runs, the item names and positions included): `skew_out_of_range`: `skew_group_matched_drc`, `skew_within_diff_pairs_drc` and `issue18045/test_proj`, 6 runs each, the type differs in each; `length_out_of_range` and `diff_pair_uncoupled_length_too_long`: three runs on `demos/vme-wren` (`proof0.json` to `proof2.json` in `D:/kelvin/oracle/drc-runs/demos/vme-wren/vme-wren/`) have the same count of markers (34 and 6) and different items in both types (the type `connection_width` differs too, which the gate already masks). The gate compares these three types by item count. `too_many_vias` (2026-11-24): four runs of the KiCad program on each of the fixtures `via-count` (board `qa/data/pcbnew/issue5830`) and `geometry` (board `qa/data/pcbnew/issue23550`) name different items in the same markers (`via-count`: the `GND` marker names the via `a4a27297`, `fd1d9652` or `bbbf73cd`, and a run of 2026-11-20 named a track for each `too few` marker where the runs of 2026-11-24 name a pad; `geometry`: runs 1, 3 and 4 name the vias `bd4fe635` and `dbcfe91a`, run 2 names the tracks `dfb8c4b4` and `17bcac06`); the runs are in `D:/kelvin/oracle/drc-runs/fixtures/drc-rules/<fixture>/proof0.json` to `proof3.json`. The gate compares the type by item count |
| The length of a `fromTo()` rule (`# path-chosen: <rule>` in the fixture header of `drc-rules`) | `pcbnew/connectivity/from_to_cache.cpp` lines 76 to 206 (`uniquePathBetweenNodes` takes the first path in `CN_ITEM::m_connected` order); `connectivity_items.h` line 243 (`std::lower_bound` on `CN_ITEM*`) | the path, and so the length in the message of the marker. Kelvin keeps the connected items in the order of creation. | three runs of the KiCad program on `demos/vme-wren` (2026-11-18) gave 16.2388, 16.2388 and 16.2074 mm for `length_DDR_CMD_IC13_To_IC5` and 17.5883, 17.5883 and 17.6196 mm for a second net; the fixture `nets` gave 25.2856 to 25.3813 mm over its runs. The gate masks `actual N mm` of the listed rules in both reports and compares the rule, the items and the count; `pair_run_variance` (`xtask/src/drc.rs`) pairs an extra marker with a missing one through the runs in `D:/kelvin/oracle/drc-runs/` |
| The crossing marker of `TestBoardOutlinesGraphicItems` (open Edge.Cuts shapes) | `pcbnew/convert_shape_list_to_polygon.cpp` line 1217 (`std::set<PCB_SHAPE*> openShapes`) and line 693 | which shape of the chain a crossing marker names, and the gap in its message. Kelvin takes the shape that comes first in the file. | three runs of the KiCad program on `qa/data/pcbnew/issue24078` (2026-11-18, `D:/kelvin/tmp/outline24078`) named each of the three curves once (`4f2a43e9` with a gap, `78b64bdc` and `95a055db` without); stored in `D:/kelvin/oracle/drc-runs/qa/data/pcbnew/issue24078/issue24078/`; `pair_run_variance` pairs the markers |
| The switchers of the layer presets and of the 3D viewports (Ctrl+Tab in the board view and in the 3D viewer, Alt+Tab in the 3D viewer) | `common/dialogs/eda_view_switcher.cpp` (the popup ends when the held key is released, `wxGetKeyState`); `3d-viewer/3d_viewer/eda_3d_viewer_frame.cpp` `TryBefore` | how the popup ends. Rune reports a key and its modifiers and no key release, and Windows takes Alt+Tab, so the popup stays open: Tab or Down and Shift+Tab or Up move the choice, Enter or a click applies it, Escape closes it. Ctrl+Shift+Tab also opens the viewport switcher. The list, its order of use and the applied result are KiCad's. | tests `ctrl_tab_opens_the_switcher_on_the_last_used_preset_tab_walks_the_list_and_enter_applies_it` and `ctrl_tab_in_the_3d_viewer_lists_the_layer_presets_in_the_order_of_use_and_enter_applies_the_chosen_one` (2026-11-23); no file differs. |
| ERC marker of the type `bus_to_net_conflict` in `qa/data/eeschema/erc_test_dynamic_power_symbol_subsheet.kicad_sch` (1 case, 2 differences) | `eeschema/connection_graph.h` line 267 (`CONNECTION_SUBGRAPH::m_items`, a `std::set<SCH_ITEM*>`); `eeschema/connection_graph.cpp` | the item that the marker names: KiCad names the label `REF_NODE`, Kelvin names the wire `79105409`. The first item of the set is the one with the lowest heap address, and no program outside KiCad can compute that. | `cargo xtask erc-proof erc_test_dynamic_power_symbol_subsheet 10` (2026-11-22): 10 runs of KiCad agree with each other, so the type is not proven unstable on this machine; the order still depends on heap addresses. `cargo xtask erc-compare` lists the case under `KNOWN_DIFFERENT`. Decided: 2026-11-23 12:59, the orchestrator (rule 37). Kelvin keeps its stable order. |
| Repeat Last Item (Insert) on a group of the schematic | `eeschema/tools/sch_edit_tool.cpp` `RepeatDrawItem`; `eeschema/sch_item.cpp` `SCH_ITEM::Duplicate`; `eeschema/sch_group.cpp` `SCH_GROUP::Clone` | KiCad's copy of a group holds the member pointers of the source, so the copy lists the same members and a saved file would hold two groups over the same member uuids (the user's grouping is corrupted). Kelvin copies each member (new uuid, moved by the offset) and puts them in a new group. | engine test `a_repeated_group_copies_its_members_into_a_new_group` (`core/sch_repeat/tests.rs`). Accepted by the orchestrator, 2026-11-23. |
| Update Schematic from PCB: the clean-up after a pin swap | `eeschema/tools/backannotate.cpp` `applyPinSwaps` (`m_frame->Schematic().CleanUp( aCommit )`); `eeschema/schematic.cpp` `SCHEMATIC::CleanUp` | KiCad cleans the screen of the sheet that the editor shows (`GetCurrentScreen()`), not the screen of the symbol; a pin swap in a symbol of another sheet leaves its own wires untidy and merges wires of the sheet on view. A command has no sheet on view. Kelvin cleans the screen of the symbol. KiCad adds no junction here (a pin has no connection point, so `TrimOverLappingWires` and `AddJunctionsIfNeeded` on the swapped pins do nothing), and Kelvin adds none. | engine tests `a_pin_swap_on_the_board_moves_the_pins_of_the_symbol_when_the_preference_allows_it` and `a_pin_swap_adds_no_junction_and_merges_the_wires_of_its_own_sheet` (`core/sch_back_annotate_swaps_tests.rs`, root sheet only). Decision of lane schematic, 2026-11-23; corrected 2026-11-24; the orchestrator may reverse it. |
| Custom rules editor (Setup, Board Setup, Custom Rules): two rules of one name, one condition and one layer source | `pcbnew/drc/rule_editor/drc_rule_saver.cpp` `GenerateRulesText` (groups the entries by rule name, condition and layer source and writes each group as one rule); `drc_rule_loader.cpp` `LoadFromString` | KiCad rewrites two rules with the same name and condition as one rule with both constraints, so a saved file differs in structure from the loaded one (`qa/data/pcbnew/issue20480`: two `mains1` rules). Kelvin keeps the index of the source rule on each loaded entry (`source_rule`) and groups by it too, so the two rules save as two rules; the footer notice of a merge does not appear for them. The mode `Mode::KiCad` of the engine keeps KiCad's grouping. | engine test `kelvin_mode_saves_two_rules_of_one_name_and_condition_as_two_rules` (`pcb/drc/rule_editor/tests.rs`); `cargo xtask rule-editor` (2026-11-23): Kelvin as loaded 54 same, 0 different (was 53, 1). Order of the orchestrator, 2026-11-23 09:52. |
| PNS regression player (`xtask/src/pns/pns_log_file.rs`): the `net` field of a logged item | `qa/tools/pns/pns_log_file.cpp` `parseCommonPnsProps`; `pcbnew/router/pns_item.cpp` `ITEM::Format` | KiCad 10 writes `net NAME` and reads the field with `wxAtoi`, so each net of a log that 10.0.8 wrote becomes 0 in KiCad's own player and no logged item equals a routed item. The Kelvin player takes the name (also with spaces) first and the number as a fallback for old logs. | `cargo xtask pns-regressions`: `STRICT SUMMARY: 9/10` on the logs of `xtask/fixtures/pns/`; no file of the user and no output of Kelvin changes (a test tool). Decision of lane checks, 2026-11-23; the orchestrator may reverse it. |
| Sheets of a file that Import Sheet or Draw Sheet from File brings in: the file names of its sub-sheets | `eeschema/sheet.cpp` `SCH_EDIT_FRAME::LoadSheetFromFile` (the loop over `loadedSheets` that makes names relative to `Prj().GetProjectPath()`) | KiCad writes the name of each first-level sub-sheet relative to the project folder, also when the sheet that holds it lies in another folder, where the name then points to a wrong file. Kelvin writes it relative to the folder of the screen that holds the sheet (the copy in the project folder for Draw Sheet from File, the current sheet's file for Import Sheet). The two are equal when that screen lies in the project folder. | engine tests `a_sheet_drawn_from_a_file_of_another_folder_takes_its_sub_sheets_from_there_with_a_relative_file_name_and_new_page_numbers` and `an_imported_sheet_with_sub_sheets_adds_the_sheet_and_loads_its_file_where_the_source_keeps_it` (`core/sch_import_tests.rs`). Lane schematic, 2026-11-24. |
| Tuning path assembly from a via (`find_lines_from_via`): the order of the colliding segments and arcs | `pcbnew/router/pns_topology.cpp` `TOPOLOGY::findLinesFromVia` over `NODE::QueryColliding`, `pcbnew/router/pns_node.h` `NODE::OBSTACLES` (`std::set<OBSTACLE>`) | KiCad walks the obstacles in the order of the heap addresses of the items, which no file stores and which changes between runs. The order decides the orientation of the assembled line that holds an arc, and with it the arc re-polygonization of the via clip (`clipLineToVia`): `drc_skew` pattern `8dbb7323` has a start point 166 nm off and a saved skew of +13 nm in KiCad against -18 nm. Kelvin visits the arcs first, then the segments, each in item order. This order gives the saved result of the KiCad 10.0.8 GUI on `drc_skew` (3 of 3 patterns equal) and the same result as before on `jetson` (167 of 167), `vme-wren-qa` and `vme-wren-demo` (89 of 89 each) and the other oracle boards. | engine test `topology_assemble_tuning_path_from_a_fanout_via_starts_with_the_arc` (`router/tests/tuning_path.rs`); `cargo xtask generators-gui`. Lane checks, 2026-11-25. |
| Two-finger trackpad scroll on the canvas (macOS only) | `common/view/wx_view_controls.cpp` `WX_VIEW_CONTROLS::onWheel`; `common/view/zoom_controller.cpp` | a scroll with point-precise deltas (a trackpad) pans the canvas and Cmd with the scroll zooms, when the scroll settings are the mouse ones (zoom modifier none); KiCad zooms on any wheel delta, so a two-finger scroll on a Mac zooms by a large step. A notched mouse wheel and the Trackpad preset of the Mouse page keep KiCad's behaviour; pinch zooms as in KiCad. Decision of the Mac install stage 1 (2026-12-01), for the orchestrator to keep or drop: the commit is separate. | `crates/app/src/canvas/wheel.rs` test `a_precise_scroll_pans_and_command_scroll_zooms_on_macos_while_a_notched_wheel_keeps_the_scroll_settings` (macOS only); scripted `--script` wheel and magnify events on `pic_programmer`, 2026-12-01 |

The owner lanes complete this table (source lines, the name of each proof) in their ledger slice for this file.

## Polish wave 6b

### Canvas feel: hover look, cursor shapes, handle look

- Lane: polish feel canvas (agent PK)
- Reason class: none of the three; the orchestrator's polish brief of 2026-12-01 (Wave 6b, the feel of the canvas) orders it. The orchestrator confirms the entry.
- KiCad source: `common/tool/selection_tool.cpp` (no hover look in the select tool), `common/tool/actions.cpp` and `common/tool/tool_manager.cpp` (`SetCurrentCursor`: the select tool shows KiCad's own cross-hair or the arrow by the setting, the draw tools show the pencil cursor, the move shows the moving cursor), `pcbnew/tools/pcb_point_editor.cpp` and `eeschema/tools/sch_point_editor.cpp` (square handles with no hover or pressed look).
- KiCad does: the item under the pointer shows nothing until it is clicked; the cursor of the canvas is the same for every state of the select tool; a handle looks the same at rest, under the pointer and while it is dragged.
- Kelvin does: the select tool draws a quiet outline (the box of a footprint, a pad, a text, a schematic item; a halo along a straight track) round the item that a click would pick (`crates/app/src/shell/tools/hover.rs`); the cursor is the arrow in the select tool, the move cross while a move or a footprint placement runs, the text bar in the text tools, the magnifier in Zoom to Area, the grabbing hand during a pan, the cross everywhere else, and the resize arrows over the handles of a rectangle (`crates/app/src/shell/tools/cursors.rs`); a handle grows by one point under the pointer and fills with the accent colour while it is dragged (`point_edit::overlay`).
- Why: the polish brief orders the answer of the item under the pointer within one frame and a distinct cursor for every tool; none of this changes what a click selects or what a tool does.
- Test: `select::tests::the_pointer_over_an_item_hovers_it_in_both_editors_and_leaving_it_clears_the_hover`, `cursors::tests::each_tool_has_its_cursor_and_the_select_tool_has_the_arrow`, `cursors::tests::a_pan_shows_the_grabbing_hand_and_the_arrow_comes_back_after_it`.
- Outputs: none. No file and no command output changes; the pictures on screen and the pointer shape differ.
- Decided: 2026-12-01, the orchestrator's polish brief.

### Keys jump and the pointer glides to a violation

- Lane: polish feel canvas (agent PK)
- Reason class: none of the three; the polish brief of 2026-12-01 (Wave 6b, item 7) orders it.
- KiCad source: `pcbnew/drc/drc_tool.cpp` and `eeschema/tools/erc_tool.cpp` (the view centres on the marker at once; KiCad has no animation).
- KiCad does: the view jumps to the violation.
- Kelvin does: a violation chosen with the pointer glides to its place in about 0.18 s; one chosen with a key (Enter in the list, the next-marker keys, a keystroke in the rule editor) jumps (`State::click_violation`, `travel_to_violation_scrolling`).
- Why: motion explains a change only when the pointer causes it; a key never animates.
- Test: `checks::run_tests::a_jump_to_a_violation_started_by_a_key_jumps_and_one_started_by_the_pointer_glides`.
- Outputs: none.
- Decided: 2026-12-01, the orchestrator's polish brief.

## Lane ship (v0.2)

### Restoring an auto-save copy is atomic

- Lane: ship
- Reason class: loses or corrupts work.
- KiCad source: `common/eda_base_frame.cpp` (`doAutoSaveRecovery`, `wxCopyFile` onto the user's file).
- KiCad does: copies the auto-save file over the board or schematic in place. A process that dies during the copy leaves a truncated file with a newer time than the copy, so the recovery is not offered again.
- Kelvin does: writes the copy to a sibling temporary file, flushes it and renames it over the file (`crates/app/src/autosave.rs` `restore` and `keep_both`, `kelvin_engine::atomic_file::copy`).
- Why: the truncated file is the user's only board.
- Test: `kill_mid_save::a_process_killed_during_autosave_save_or_restore_leaves_whole_files`.
- Outputs: the restored bytes equal the auto-save file.
- Decided: 2026-12-04, the v0.2 ship brief.

### Every write of a user file is atomic

- Lane: ship
- Reason class: loses or corrupts work.
- KiCad source: the writers that call `wxFFile`, `std::ofstream` or `FILE_OUTPUTFORMATTER` on the target (the rule editor, the hotkeys file, the project archive, the legacy library writers, auto-save files, the regulator and simulator files).
- KiCad does: truncates the file and writes it in place in several of these places.
- Kelvin does: routes them through the port of `KIPLATFORM::IO::AtomicWriteFile` (`crates/engine/src/atomic_file.rs`), which also keeps symbolic links and permissions. `pcb stitch` writes through it too.
- Why: `kill -9` during `kelvin pcb upgrade --force` of `jetson-agx-thor-baseboard` left an empty board in 4 of 8 trials before the change.
- Test: `atomic_file::tests`, `kill_mid_save`.
- Outputs: the same bytes as before.
- Decided: 2026-12-04, the v0.2 ship brief.

### No writer replaces a read-only file

- Lane: ship
- Reason class: loses or corrupts work.
- KiCad source: `libs/kiplatform/os/common/io.cpp` (`CommitTempFile`, lines 180 to 260); the editors test first (`pcbnew/files.cpp` line 982 `IsWritable`, `eeschema/files-io.cpp` line 844 `IsFileWritable`).
- KiCad does: the editors refuse to save a read-only file. The writer under them does not: it renames the new file over the old one (POSIX needs only a writable folder; on Windows it clears the read-only bit first), so `kicad-cli` replaces a read-only file. Measured with `kicad-cli` 10.0.8 on Windows, 2026-12-04: `pcb upgrade --force` and `sch upgrade --force` on files with the read-only attribute both ended with exit code 0 and changed the files; the attribute stayed.
- Kelvin does: `kelvin_engine::atomic_file::write` refuses a target that this user may not write (`access(W_OK)`, the read-only attribute on Windows), after it resolved a symbolic link. Every writer of Kelvin goes through it, the command line too: the upgrade jobs end with their save error.
- Why: a read-only file is the user's statement that it must not change; Kelvin refused it on the command line before it made its writes atomic.
- Test: `atomic_file::tests::a_read_only_file_is_refused_with_the_error_of_the_system_also_behind_a_link`, `jobs::upgrade::tests::a_forced_upgrade_of_a_read_only_file_is_refused_and_leaves_the_file`.
- Outputs: a writable file gets the same bytes. A read-only file is left as it was.
- Decided: 2026-12-04, the v0.2 ship brief and its critic.

### The first save of a project backs it up

- Lane: ship
- Reason class: loses or corrupts work.
- KiCad source: `common/settings/settings_manager.cpp` (`GetBackupRootForProject`, `BackupProject`, `TriggerBackupIfNeeded`), `common/settings/common_settings.cpp` (`auto_backup.*`).
- KiCad does: makes no copy of the files as they were before this program first changed them. It backs up after a save: with the incremental format (the default) into the local history, with the zip format into the backup folder.
- Kelvin does: when a project opens, a background thread keeps the files as they are, once per project, and a save that comes first waits for it and says so. It follows KiCad's settings: off with `auto_backup.enabled`; with the incremental format a commit of the local history, tagged `Save_before-kelvin_1`, which KiCad's size limit keeps, in the folder that `auto_backup.location` names; with the zip format `<name>-before-kelvin-<time>.zip` in KiCad's backup folder for that location, a name that KiCad's retention does not count. Where the history cannot hold the files (a linked project file, no `git`, a history that stays locked for 10 s) the zip is written instead (`crates/engine/src/project/first_save.rs`).
- Why: an engineer who opens an only copy in a new program can return to it.
- Test: `project::first_save::tests`, `shell::saving::tests::a_save_that_finds_the_backup_still_running_says_so_and_saves_when_it_is_ready`.
- Outputs: no file that KiCad writes changes. The local history holds one more commit, or the backup folder one more zip.
- Decided: 2026-12-04, the v0.2 spec, Pillar 5, and its critic.

### A recovery is offered only for work that the files do not have

- Lane: ship
- Reason class: loses or corrupts work.
- KiCad source: `common/local_history.cpp` (`HeadNewerThanLastSave`, line 1374), `kicad/kicad_manager_frame.cpp` (lines 987 to 1013).
- KiCad does: offers the head of the local history whenever it is newer than every `Last_Save_*` tag, also when there is no tag at all, and makes Restore the default. It never looks at the files on disk. A history whose saves were never tagged (Kelvin 0.1 wrote such histories) or files that changed since (another program, `git pull`) are replaced by older ones on Enter.
- Kelvin does: `LocalHistory::recovery_offer` (`crates/engine/src/vcs/recovery_offer.rs`) offers only when a commit before the head carries a save mark, the head holds something that the files do not have, and not every file of that unsaved work was written over after the auto-save. Written over means that its bytes are no longer those that were on disk when the auto-save was made, which each auto-save records in `kelvin-disk-under-autosave` in the history folder (`<project>/.history`, or under the user's settings folder when the history is kept there); where there is no record for the head, the work is offered. No file time takes part in either decision. When restoring would also replace a file whose bytes are neither those of the auto-save nor those of the last marked save, the dialog names the files and both times, and Keep Current Files is the default. The `.kicad_prl` file, which holds only view state, is never named as changed. A file that was on disk as the project opened and is gone counts as such a file too, and the dialog says that it was deleted; the dialog names every such file. KiCad's history never drops a deleted file and KiCad's restore writes all of them again. Kelvin's recovery leaves alone each file that was not on disk as the project opened and of which the auto-save holds the same contents as the last marked save: it is neither named nor written, so an old deletion or rename stays and does not move the default. The commit keeps it, and the restore from the history list writes it, as KiCad does. Each auto-save records the files that the project opened with; where there is no record for the head, every file counts as opened. The schematics and boards of the open project are written to the history store as the project opened them (memory holds only their ids), and the first history commit of a session, from an auto-save or a save, marks those contents as saved. Every other file of the project folder, also a document of another project in it, is marked as it is on disk at that commit, so a change to it between the open and that commit counts as saved. A held document that a recorded save has written since, and that this session did not edit, is marked as that save left it. A save records the schematics and boards that it wrote; the others keep their last saved bytes. Every save marks the history with what it wrote in the project folder. A save of only the project file, the rules file, a library table or a library of the project is a project save, and the edits that it did not write are auto-saved again after it. A save from the editor also notes each file that it writes, and the hash of its contents, in `kelvin-save-journal` in the history folder, and removes the note after its history commit. When a crash or an error stops a save, the files on disk that match the note from its start are the session's own: they are not named as changed, and a restore leaves alone each of them of which the auto-save holds nothing newer than what it held when the save started.
- Why: the default answer of KiCad's dialog replaced newer saved files with older auto-saved ones.
- Test: `autosave::tests::a_history_of_version_01_that_never_marked_a_save_is_not_offered_over_the_work_saved_since`, `autosave::tests::a_crash_between_the_writes_of_a_save_keeps_what_was_written_and_offers_the_rest`, the tests beside them, and `shell::attach::tests::a_save_by_an_agent_is_a_saved_state_and_not_a_change_from_outside`.
- Outputs: no design file differs. The history folder holds `kelvin-disk-under-autosave`, during a save `kelvin-save-journal`, and in its store the documents as opened. The local history holds a commit "Saved files" where the files or the documents as opened differed from its head. A save commit holds the last saved contents of each document that the save did not write, and a save that wrote no schematic and no board is a "Project Save" commit.
- Decided: 2026-12-04, the v0.2 ship brief and its critic.

### The update check of Kelvin has its own switch

- Lane: ship
- Reason class: loses or corrupts work (the user's setting for KiCad).
- KiCad source: `common/startwizard/startwizard_provider_privacy.cpp` (`NeedsUserInput`, `Finish`), `common/settings/kicad_settings.cpp` (`system.check_for_kicad_updates`).
- KiCad does: its setup wizard writes `system.check_for_kicad_updates` and `pcm.check_for_updates` to `kicad.json` and the two `do_not_show_again` prompts to `kicad_common.json`; the preference page writes the same keys.
- Kelvin does: Kelvin shares KiCad's settings folder, so its own switch is `update.enabled` in `kelvin.json`. The wizard asks while that key is absent, and no request goes out before it is `true`. Neither the wizard nor Preferences writes `check_for_kicad_updates` or the two prompts, so KiCad still asks its own questions. `pcm.check_for_updates` stays KiCad's key, written by the wizard and by Preferences as KiCad does: it is the setting of the shared Plugin and Content Manager.
- Why: unticking Kelvin's box switched off KiCad's update check, and the request to GitHub went out before the question was asked.
- Test: `update_notice::tests::no_request_goes_out_before_the_question_of_the_first_run_is_answered_with_yes`, `preferences::program_tests::the_kelvin_update_check_is_kelvins_own_switch_and_never_the_setting_of_kicad`.
- Outputs: `kicad.json` and `kicad_common.json` keep their values for these keys.
- Decided: 2026-12-04, the v0.2 ship brief and its critic.

### A history restore refuses a lock file of another user

- Lane: ship
- Reason class: loses or corrupts work.
- KiCad source: `common/local_history.cpp` (`checkForLockedFiles`, lines 2126 to 2171; `RestoreCommit`).
- KiCad does: counts a lock file only when `LOCKFILE( originalFile ).Valid()` holds, and `Valid()` is false for a lock file that exists already, so a restore writes over files that another user holds open.
- Kelvin does: refuses the restore for a lock file of another user or of an unknown owner, and ignores the locks of this user on this host, which Kelvin holds while it offers the recovery (`crates/engine/src/vcs/local_history.rs` `locked_files`).
- Why: the other user's open files change under them and their next save loses the restore or the restore loses their work.
- Test: `vcs::tests_history::a_restore_refuses_a_lock_file_and_an_unknown_commit`.
- Outputs: none.
- Decided: 2026-12-04, the v0.2 ship brief.

## Lane smooth (v0.2)

### Pointer moves that the router has not taken yet are coalesced to the latest

- Lane: smooth (`crates/app/src/shell/tools/route/loan.rs`, `send_move`)
- Reason class: event delivery, not router behaviour (the orchestrator's ruling I4 of round 4, 2026-12-04: "pointer coalescing under the real clock is event delivery"). The router, its steps and its outputs stay an exact port.
- KiCad source: `pcbnew/router/pns_line_placer.cpp` line 1555 (`LINE_PLACER::Move` feeds `MOUSE_TRAIL_TRACER::AddTrailPoint`); `pcbnew/router/router_tool.cpp` `performRouting` (one `Move` per motion event that wx delivers).
- KiCad does: it runs the router once for each motion event that reaches it. The OS already merges motion events while the program is busy: macOS keeps only the latest mouse-moved event, and Windows synthesizes `WM_MOUSEMOVE`. So the moves that KiCad's router sees already depend on how long each `Move` takes.
- Kelvin does: in a window with the real clock, a route move runs on the router thread. While it runs, the newer pointer positions wait as one, the latest, and that one runs next. Scripted runs (`--script`, `--scene`, headless) and the command and MCP API run every move in order (`s.loads_wait`).
- Why: a move that waits for every earlier move queues the head ever further behind the pointer on a large board (jetson: a move takes tens to hundreds of ms under load), which is the frozen route that the lane removes. KiCad's own input is merged in the same way, by the OS.
- Evidence (the second critic's review of 2026-12-04, `critic/smooth-2.md` I4): the committed track depends on the trail. On jetson, from the same start pad to the same final pointer (double click at 796,466), scripted runs give different first segments for three paths: `dense` (120 moves) `126,101 → 129,104 → 133.417,104 → 135.892,101.525`; `single` (one move) `126,101 → 127.175,102.175 → 134.355,102.175 → 135.005,101.525`; `detour` `126,101 → 129.4,104.4 → 133.017,104.4 → 135.892,101.525`. The last four segments are equal. Real-clock runs, 3 of 3: the router took 97 to 98 of the 120 moves and committed the same track as `dense`. On a slow board the posture of the first segment can still differ from what KiCad would show for the same hand motion, because Kelvin's move takes longer than KiCad's.
- Test: `pointer_moves_on_the_router_thread_coalesce_to_the_latest_and_show_what_the_ui_thread_shows` (`crates/app/src/shell/tools/route/worker_tests.rs`): the coalesced head equals the head of a direct route over the first and the latest move.
- Outputs: for a given sequence of moves no file, number or order differs. Scripts and the API take every move.
- Decided: 2026-12-04, the orchestrator (round 4 of lane smooth, item 5).

## Lane drccrash

### Expression chains longer than KiCad's stack

- Lane: drccrash
- Reason class: crashes (KiCad's own process dies).
- KiCad source: `common/text_eval/text_eval_parser.cpp` (`EVAL_VISITOR::operator()`, which calls `Accept` on both operands, and the `std::unique_ptr<NODE>` destructors), `common/libeval_compiler/libeval_compiler.cpp` (`COMPILER::prepareTree`).
- KiCad does: walks the expression tree recursively. The Lemon parsers bound the nesting of parentheses, prefix operators and right operands, but a left-associative chain such as `1+1+…+1` in a board text or `c || c || …` in a rule condition reduces as it goes and builds a tree as deep as the chain is long. `kicad-cli` 10.0.8 dies on such input: `pcb drc` and `pcb export svg` on `pic_programmer` with a board text `@{1+1+…+1}` of 5,000 or 50,000 terms, and `pcb drc` with a rule condition of 100,000 `1 > 2 ||` terms, end with exit 127 and no output (measured on the PC on 2026-12-04).
- Kelvin does: evaluates the left spine of a text expression in a loop (`EvalVisitor::evaluate`, `crates/engine/src/text_eval/visitor.rs`), drops it in a loop (`Drop for Node`, `crates/engine/src/text_eval/parser.rs`), and clears the rule tree's visit marks in a loop (`prepare_tree`, `crates/engine/src/libeval/codegen.rs`). The order of evaluation and of error returns is KiCad's, so the result is the one KiCad's recursion computes when its stack is large enough.
- Why: the recursion aborted Kelvin's DRC and plots on such a board too (exit 134, "has overflowed its stack", macOS).
- Test: `text_eval::tests::a_text_expression_chain_that_overflows_kicads_stack_evaluates`, `libeval::tests::a_condition_chain_that_overflows_kicads_stack_evaluates`.
- Outputs: none differ on input that KiCad finishes; on the input above KiCad writes nothing.
- Decided: proposed by lane drccrash on 2026-12-04 for the orchestrator (rule 37); listed in `docs/progress/v02-drccrash.md`.

## Lane bugs (v0.2): unbounded nesting in user files

KiCad has no bound in these four readers; it crashes or does not answer. The orchestrator confirms the entries; they are one commit.

### Nested text markup

- Lane: bugs
- Reason class: crashes
- KiCad source: `include/markup_parser.h`, `common/markup_parser.cpp`
- KiCad does: the PEGTL grammar parses the inside of each markup twice for each level, so about 40 levels of `~{` never finish, and deeper nesting runs out of stack.
- Kelvin does: `crates/engine/src/font/markup.rs` remembers where each markup ends, and reads a markup below level 100 as text.
- Why: one text item in a file would stop the program.
- Test: `libeval::tests_nesting::nested_markup_parses_in_the_time_of_its_length_and_keeps_its_stack`
- Outputs: every text of 100 levels or fewer gives the same nodes as KiCad.

### Nested lists in an s-expression file

- Lane: bugs
- Reason class: crashes
- KiCad source: `common/dsnlexer.cpp` and the parsers that read it, which recurse on the grammar of each format
- KiCad does: no file format of KiCad nests past a few tens of lists; a parser that skips an unknown section reads any depth.
- Kelvin does: `crates/engine/src/sexpr.rs` `parse` refuses a file with more than 1,000 open lists (`TooDeep`), because it builds the whole tree and dropping a tree of 200,000 levels overflows the stack.
- Why: a damaged or hostile file would end the process and the unsaved work in it.
- Test: `libeval::tests_nesting::a_file_of_nested_lists_is_refused_without_a_stack_overflow`
- Outputs: no file that KiCad writes nests that deep.

### Nested VRML nodes

- Lane: bugs
- Reason class: crashes
- KiCad source: `plugins/3d/vrml/v2/vrml2_base.cpp` and `vrml2_transform.cpp` (each node reads its children by recursion)
- KiCad does: the 3D model reader runs out of stack.
- Kelvin does: `crates/engine/src/pcb/model3d/vrml/v2.rs` `read_node` fails the model below 256 levels.
- Why: opening the 3D view of a board with such a model would end the process.
- Test: `libeval::tests_nesting::a_vrml_model_of_nested_groups_is_refused_without_a_stack_overflow`
- Outputs: none.

### A SPICE library that includes itself

- Lane: bugs
- Reason class: crashes
- KiCad source: `eeschema/sim/spice_library_parser.cpp` `SPICE_LIBRARY_PARSER::parseFile`
- KiCad does: follows `.include` with no memory of the files it is inside, until the stack ends.
- Kelvin does: `crates/engine/src/sim/library.rs` `parse_file` reports an include of a file that is being read and goes on with the next line.
- Why: one wrong line in a library would end the process.
- Test: `libeval::tests_nesting::a_spice_library_that_includes_itself_reports_it_and_keeps_its_models`
- Outputs: a library without a cycle gives the same models in the same order.

## Lane parity

### A schematic opened without a project file: the save names the bus aliases it drops

- Lane: parity
- Reason class: loses or corrupts work
- KiCad source: `eeschema/files-io.cpp` 207-210 (`SCH_EDIT_FRAME::OpenProjectFiles`, the comment "Do not allow saving a project if one doesn't exist": `if( !pro.Exists() && !legacyPro.Exists() && !( aCtl & KICTL_CREATE ) ) Prj().SetReadOnly();`), `common/settings/settings_manager.cpp` 1242-1243 (`SaveProject` returns false for a read-only project), `eeschema/schematic.cpp` (`AddBusAlias` keeps the aliases in memory, `updateProjectBusAliases` writes them only into the project), `eeschema/files-io.cpp` 1451-1455 (only Save As with "Create a new project for this schematic" creates the project: `Prj().SetReadOnly( !createNewProject ); SaveProjectAs(...)`).
- KiCad does: a KiCad 9 schematic opened without `<name>.kicad_pro` or `<name>.pro` gets a read-only project; the save writes the sheets in the KiCad 10 format, which keeps bus aliases only in the project file, and writes no project file. The aliases are gone from disk without a message. A schematic beside a legacy `<name>.pro` is not affected: its project is writable, and the save writes the migrated `.kicad_pro` with the aliases (Kelvin does the same, see `core/sch_project.rs`).
- Kelvin does: the files stay as KiCad writes them, and the loss is no longer silent.
  - App: Save, Save All and the save of "Save changes before closing?" of such a schematic first show "Save without a project file?", which names the number and the names of the aliases; "Create project file" (the default) runs the engine command `project.create`, which writes `<name>.kicad_pro` and `<name>.kicad_prl` as KiCad's Save As with "Create a new project for this schematic" writes them and opens the project, then saves; "Save without them" saves as KiCad does; "Cancel" writes nothing and keeps the editor open.
  - Agents (MCP `save` on the default surface and on `--full-tools`, attached agents through the same `save`): the save writes as KiCad does; each save that writes a sheet while the aliases have no project file to go to (KiCad rewrites every sheet of a KiCad 9 schematic on each save) carries a warning with their names and, on the default surface, a `next` hint that runs `edit` with `project.create`. The command is listed by `search` and run by `edit`; it adds no tool.
- Why: the exact port silently deletes bus aliases, which changes the netlist of the design (on the jetson demo, 7505 netlist lines).
- Test: `core::bus_aliases_tests::a_save_without_a_project_drops_the_bus_aliases_as_kicad_does_and_its_warning_names_them_and_the_recovery_call`, `core::bus_aliases_tests::project_create_writes_the_project_file_with_the_bus_aliases_and_the_sheets_and_the_save_after_it_keeps_them`, `mcp::a_save_of_a_schematic_without_a_project_warns_of_its_bus_aliases_and_project_create_keeps_them`, `ax::tests::a_save_that_drops_bus_aliases_warns_and_its_hint_runs_project_create_so_the_next_save_keeps_them`, `shell::project_less_save_tests` (Save, "Save without them", and the close prompt).
- Outputs: every file Kelvin writes equals KiCad's: "Save without them" and the agent `save` write the same sheets as KiCad's save and no project file. The project file of `project.create` is a port of KiCad's Save As; its bytes are `unverified: ` against KiCad (Save As runs only in KiCad's GUI, and no agent machine runs it).
- Decided: 2026-12-04, the orchestrator ("a deviation is allowed, but no file Kelvin writes may differ from KiCad's").

### Schematic formatting lengths outside their limits

- Lane: bench
- Reason class: loses or corrupts work
- KiCad source: eeschema/dialogs/panel_setup_formatting.cpp (TransferDataFromWindow), eeschema/schematic_settings.cpp (the PARAM_SCALED limits of drawing.default_text_size, drawing.default_line_thickness, drawing.pin_symbol_size)
- KiCad does: the Formatting page validates only the connection grid; a default text size, line width or pin symbol size outside its PARAM_SCALED limits is stored, and the next load of the project drops it for the default.
- Kelvin does: `schematic_formatting.set` refuses such a value with its range in mil and mm (`check_length` in `crates/engine/src/core/setup/sch_formatting.rs`).
- Why: the stored value is lost without a word at the next load, and the setup page already reads the default back, so the command would answer "applied" for a change that does not exist.
- Test: `schematic_formatting_writes_the_drawing_keys_and_the_design_reads_them` in `crates/engine/src/core/setup/tests.rs`.
- Outputs: every accepted value is stored as KiCad stores it; a refused call writes nothing.

## Lane p003

### A request body is not resent to another server on a redirect

- Lane: p003
- Reason class: none of the three. The harm is that a secret reaches a server the user did not name; the orchestrator ruled it a deviation.
- KiCad source: `common/remote_provider_client.cpp` (`defaultHttpHandler`, the POST of the token, revocation and session bootstrap requests), `common/kicad_curl/kicad_curl_easy.cpp` 316 (`CURLOPT_FOLLOWLOCATION`)
- KiCad does: libcurl follows a 307 or 308 to any scheme, host and port and sends the body again (measured with libcurl 8.7.1; KiCad ships 8.18.0). The body holds the refresh token, the access token, or the authorization code with its verifier.
- Kelvin does: `crates/engine/src/http_lib/transport.rs` `request` ends such a redirect before it connects to the other server, for every request with a body (the remote provider's requests and the JLC part search of `parts/fetch.rs`). The user sees `refused to resend the request body from <scheme://host:port> to <scheme://host:port>`.
- Why: one redirect from a provider, or from anyone who answers an `http` request on the way, would hand the account's tokens to another server.
- Test: `http_lib::transport::tests::a_body_is_never_resent_to_another_server`
- Outputs: no file that Kelvin writes differs. A redirect that stays on the same server is followed as before.
- Decided: 2026-12-05, the orchestrator.

## Lane pf-fill

### A split-owner cycle in the polygon union ends instead of overflowing the stack

- Lane: pf-fill
- Reason class: crashes
- KiCad source: `thirdparty/clipper2/Clipper2Lib/src/clipper.engine.cpp` 3115 to 3160 (`ClipperBase::CheckSplitOwner`, called from `DeepCheckOwner`), reached through `Clipper64::Execute` into a `PolyTree64`
- KiCad does: `CheckSplitOwner` recurses into `split->splits` with no visited set. When the split lists of two or more outrecs refer to each other, the recursion never ends and the process dies on a stack overflow (a KiCad build with clang and `-O1` exits with signal 11 inside `CheckSplitOwner`; the Rust port aborts the same way). Input that does it: a `Xor` with `NonZero` fill and `PreserveCollinear(false)` over subject paths `(36,27) (63,27) (63,45) (72,45)`, `(27,18) (27,45) (63,45)`, `(27,45) (54,45) (54,36) (54,45) (18,45) (45,45) (45,36)` and clip path `(27,45) (72,45) (9,45) (9,36)`. About 9 in 5 million lattice-scale random cases do it; the corpus does not.
- Kelvin does: `Clipper64::check_split_owner` in `crates/engine/src/geom/clipper/build.rs` keeps a stack of `(splits_owner, recursive_split_sets)` pairs, where the counter grows each time the scan marks an outrec. A call that finds its own pair on the stack runs the same scan over the same lists with the same marks, so it would never end; the call returns `false` (no owner found through this branch) and the caller goes on with the next split. The pair holds the whole state of a scan: within one recursion `outrec` is fixed, the split lists are not changed, and the only state that changes is the set of `recursive_split` marks, which only grows, so its size says which marks are set; a repeated pair is therefore the same scan again, and an input that ends in KiCad never repeats a pair.
- Why: a cycle in the split lists ends a fill, a DRC run or a plot in a crash of the whole program, and the user loses the open board.
- Test: `geom::clipper::tests::split_owner_cycles_end_instead_of_overflowing_the_stack` (runs the minimal input above and the nine inputs of the fuzz run that overflow KiCad's C++ build, each on a thread with a 512 KiB stack).
- Outputs: a call whose pair is not on the stack runs the exact scan of KiCad, so every input that does not crash KiCad gives the same tree, the same owners and the same order. Only an input that overflows KiCad's stack reaches the new branch; for it the exact port has no output. `unverified: ` that no corpus board reaches the branch, until `zones-compare` and `drc-compare` ran on the head build with a count of 0 guard hits on the whole corpus.
- Decided: 2026-12-06, the orchestrator.

## Lane pf-ux

### One test of the connection type of a remote address

- Lane: pf-ux
- Reason class: none of the three. Kelvin drives the `git` program where KiCad calls libgit2, the type decides which credentials are offered, and KiCad's own two tests disagree, which makes it ignore a chosen SSH key; the orchestrator ruled it a deviation.
- KiCad source: `common/git/kicad_git_common.cpp` 800-821 (`KIGIT_COMMON::GetConnType`: prefix tests, and "ends with .git" means SSH), `common/dialogs/git/dialog_git_repository.cpp` 178-205 and 245-301 (`isValidHTTPS`, `isValidSSH`, `updateURLData`: "contains" tests, then a colon before the first slash means SSH; a failed match leaves the choice as it was, which starts at HTTPS).
- KiCad does: the first test serves the stored remote and its credentials, the second the selection of the repository dialog.
- Kelvin does: `address_conn_type` (`crates/engine/src/vcs/remote.rs`) serves both: the trimmed address, by its scheme (`https`, `http`: HTTPS; `ssh`, `git+ssh`: SSH; any other: Local); without a scheme, on Windows only, Local for an address that git reads as a drive path there (any one character, then `:`, and every part between `/` and `\` a name Windows accepts: no `: < > " | ? *` or control character, no trailing space or `.` except `.` and `..`, no device name `AUX`, `CON`, `CONIN$`, `CONOUT$`, `NUL`, `PRN`, `COM1` to `COM9`, `LPT0` to `LPT9`, also with spaces, an extension or a stream after it), as git's `url_is_local_not_ssh` does with `core.protectNTFS` at its default; else SSH for `git@` or a colon before the first slash, else Local.
- Why: with two tests a key chosen in the dialog is stored and then not used, and the one test that was ported alone sent a local folder `/home/ada/board.git` to `ssh://`.
- Test: `vcs::tests_remote::connection_types_and_remote_addresses_follow_kicad` (every row of the table), `vcs::tests_remote::the_clone_command_returns_the_name_and_the_projects_of_the_repository`
- Outputs: no file that Kelvin writes differs. A clone passes the typed address on as KiCad does, except where a user name is typed for SSH or HTTPS (as before this entry).
- Decided: 2026-12-07, the orchestrator.

| Address | KiCad `GetConnType` | KiCad dialog | Kelvin | Where Kelvin differs, and what the user sees |
| --- | --- | --- | --- | --- |
| `/home/ada/board` | Local | unchanged (HTTPS at first) | Local | the dialog shows Local, with no user, password or key fields |
| `/home/ada/board.git` | SSH | unchanged (HTTPS at first) | Local | the dialog and the panel show Local; no key is offered for a folder |
| `D:/remotes/board` | Local | SSH | Windows: Local. macOS, Linux: SSH | Windows: the dialog shows Local; no key is offered for a folder. Elsewhere `git` reads `D` as a host name |
| `D:\remotes\board` | Local | SSH | Windows: Local. macOS, Linux: see the row above | as the row above |
| `d:board` | Local | SSH | Windows: Local. macOS, Linux: SSH | Windows: a path on drive D, as `git` reads it |
| `d:con`, `d:a:b`, `d:trailing.` | Local | SSH | SSH | on every platform host `d`, as `git` reads it |
| `ada@host:repo` | Local | SSH | SSH | the chosen key is used (KiCad stores it and does not use it) |
| `ada@host:repo.git` | SSH | SSH | SSH | none |
| `git@host:repo` | SSH | unchanged (HTTPS at first) | SSH | the dialog shows SSH and the key fields |
| `ssh://host/repo` | SSH | unchanged without `user@` | SSH | the dialog shows SSH |
| `git+ssh://host/repo` | SSH | unchanged without `user@` | SSH | the dialog shows SSH |
| `https://host/repo` | HTTPS | HTTPS | HTTPS | none |
| `git+https://host/repo` | Local | HTTPS | Local | no password fields; the address reaches `git` unchanged, which has no such transport and says so |
| `file:///home/ada/board` | Local | SSH | Local | the dialog shows Local |
| ` https://host/repo` (leading space) | Local | HTTPS | HTTPS | the space is removed and the stored password is used |

## Lane pf-ax

### An agent's checked save does not overwrite a file that another program wrote

- Lane: pf-ax
- Reason class: loses or corrupts work
- KiCad source: `pcbnew/files.cpp`, `PCB_EDIT_FRAME::SavePcbFile`; `eeschema/files-io.cpp`, `SCH_EDIT_FRAME::SaveProject`
- KiCad does: it writes its own copy over the file, whatever the file on disk holds by then.
- Kelvin does: `do` with `save: true` writes nothing when the size or write time of a file that the save would write differs from what Kelvin read at open or wrote at its last save, and names the file (`note_design_files`, `checked_save_holds` in `crates/engine/src/ax/saved.rs`). The save of the user, the `save` tool without `checked`, and `do` with `verify: "none"` write as KiCad does.
- Why: an agent that saves over a change made outside Kelvin loses that work, and nobody is there to see it.
- Test: `attack3_a_track_added_on_disk_by_another_program_is_not_overwritten` (`crates/cli/src/replay.rs`), `a_checked_save_holds_for_a_later_edit_and_for_a_file_another_program_wrote` (`crates/engine/src/ax/tests/saved.rs`).
- Outputs: no file that Kelvin writes differs. The save either writes what the exact port writes or writes nothing.
- Decided: 2026-12-08, the orchestrator (order after the third critic, c-ax3).

## Lane pf-exports

### A sheet file that did not load completely is never written over

- Lane: pf-exports
- Reason class: loses or corrupts work
- KiCad source: `eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr.cpp`, `SCH_IO_KICAD_SEXPR::loadHierarchy` (the `catch( const IO_ERROR& ioe )` of a sub-sheet: the message is queued and loading goes on); `eeschema/files-io.cpp`, `SCH_EDIT_FRAME::SaveProject` and `saveSchematicFile`.
- KiCad does: a sub-sheet with an error holds the items read before the error (none, for a file that cannot be read at all). The next save writes that screen over the file, so everything behind the error is gone.
- Kelvin does: the load is KiCad's. The file is not written by any save: the user's save and Save All, the agent `save` and `do` with `save: true`, the attached agent's save, a plugin run of the CLI, the autosave copy (a recovery would copy the partial sheet over the file), Save As onto the same file, and Save Current Sheet Copy As onto it (`Schematic::kept_from_writing` in `crates/engine/src/sch/hierarchy.rs`). Every other file is written. The reply and the app name the file with its load error. An edit of such a sheet stays unsaved. Save As to a new name writes what was loaded; after the user repairs the file and opens it again, it saves as usual. A sub-sheet whose file is missing is created, as in KiCad. `sch upgrade` refuses a sheet with an error.
- Why: one bad item (one picture that cannot be read is enough) makes the next Save delete the rest of the user's sheet without a question.
- Test: `core::incomplete_sheet_tests` (all), `ax::tests::an_agent_save_names_the_half_loaded_sheet_and_leaves_its_file`, `autosave::tests::a_half_loaded_sheet_gets_no_recovery_copy_and_the_app_save_leaves_its_file_and_says_so`.
- Outputs: every file that Kelvin writes equals KiCad's. Only the one sheet is not written.
- Decided: 2026-12-08, the orchestrator.

## Lane rv-fix

### A hatched zone whose hole grid does not end is not filled

- Lane: rv-fix
- Reason class: crashes
- KiCad source: `pcbnew/zone_filler.cpp`, `ZONE_FILLER::addHatchFillTypeOnZone`, lines 3892 to 3897 and 3992 to 4012.
- KiCad does: `gridsize = thickness + aZone->GetHatchGap()` is a divisor and the step of two `int` loops, with no check. KiCad's dialog does not make a pitch of zero or less; a file can hold one. Measured with `kicad-cli` 10.0.8 on Windows, 2026-12-08, `pcb drc --refill-zones`, an 8 or 10 mm zone: pitch 0 does not finish (stopped at 90 s). A negative pitch walks away from the end of the loop until the counter wraps: -20 mm gives a fill in 0.5 s, -5 mm (186 thousand holes) in 4 s, -3 mm (515 thousand) in 16 s, -2 mm (1.16 million) in 63 s, -0.7 mm (9.4 million) is not done at 90 s.
- Kelvin does: the same loops with the same wrap, so a negative pitch gives KiCad's fill. It does not fill a zone whose pitch is zero, or whose negative pitch makes more than 2,000,000 holes: that zone keeps its previous fill, the other zones are filled, and the zone is named in the reply of the fill and stitch commands, in the report of the plot, export and DRC jobs, in the fab bundle and panel reports, and in the app (`add_hatch_fill_type_on_zone`, `MAX_WRAPPED_HOLES` in `crates/engine/src/pcb/zone_fill/hatch.rs`).
- Why: the fill takes the memory of the machine, or never returns, and the unsaved work goes with the program. A large grid cannot be stopped once it runs: the commands and the command line have no cancel and no time limit, and the cancel of Fill All Zones and of a DRC with refill is read between the stages of a fill, never inside the hatch routine (measured 2026-12-08: a cancel at 200 ms, the fill of the -3 mm grid returned after 16 s). The orchestrator's order is to refuse only pitch 0 on each path that can cancel and restore the previous fill; no path can, so the bound holds on all of them.
- Test: `a_hatched_zone_whose_hole_grid_does_not_end_keeps_its_fill_and_the_other_zones_are_filled`, `a_negative_hatch_pitch_that_kicad_finishes_gives_the_fill_of_kicad` (`crates/engine/src/pcb/drc/tests_zone_filler.rs`).
- Outputs: no change for any file for which KiCad's fill ends in a few minutes. The bound lies between the grid KiCad finished in 63 s (1.16 million holes) and the one it had not finished at 90 s (9.4 million): a grid just over 2,000,000 holes, which KiCad would still finish after some minutes, is refused.
- Decided: 2026-12-08, the orchestrator (release review rv-astra, B5 and its follow-up).

## Lane rv-fix3

### A relative library URI starts at the project folder, in the commands too

- Lane: rv-fix3
- Reason class: cannot exist outside KiCad
- KiCad source: `common/libraries/library_manager.cpp`, `LIBRARY_MANAGER::ExpandURI` (line 991) and `loadNestedTables`; `common/settings/settings_manager.cpp`, `SETTINGS_MANAGER::LoadProject` (`wxSetWorkingDirectory` when `wxTheApp->IsGUI()`).
- KiCad does: a relative URI of a row, in the global, project or a nested table, is made absolute against the working directory of the process. A `Table` row too: `ExpandURI` returns an absolute path, so the later `MakeAbsolute` against the parent table's folder changes nothing. In the GUI the working directory is the folder of the open project. `kicad-cli` leaves it where the caller stood, and with no project open it is the folder the program was started from (on Windows the user settings folder after a project closes).
- Kelvin does: `LibraryTableRow::resolved_uri` (`crates/engine/src/project/library_table.rs`) starts at the project folder (`KIPRJMOD`) in the app and in the commands, as KiCad's GUI does. With no project open it starts at the folder of the table. Kelvin does not change its working directory.
- Why: the two other answers depend on where a program was started, not on any file of the user. One engine serves many projects in one process, so it has no one working directory.
- Test: `library::tables::tests::a_relative_uri_of_a_global_or_nested_table_starts_at_the_project_folder`.
- Outputs: equal to KiCad's GUI for every project. They differ from `kicad-cli` only when a table holds a relative URI and `kicad-cli` is started outside the project folder, where it does not find the library.

## Lane weird

### A bus alias that reaches itself does not recurse for ever

- Lane: weird
- Reason class: crashes
- KiCad source: `eeschema/sch_connection.cpp`, `SCH_CONNECTION::ConfigureFromLabel` (lines 183 to 205)
- KiCad does: it expands each alias in a bus group, also an alias that is already being expanded, until the stack overflows (`sch erc`, `sch export netlist`, `bom`, `svg`, `pdf`).
- Kelvin does: a member that names an alias already on the expansion path expands to nothing; every other member expands as in KiCad (`configure_expanding` in `crates/engine/src/sch/connectivity/connection.rs`). No message: this code has no reporter.
- Why: the exact port ends the program, and the user cannot open the schematic.
- Test: `a_bus_alias_that_reaches_itself_expands_the_rest_of_its_members` (`crates/engine/tests/weird_bus_alias.rs`).
- Outputs: no change for any file KiCad can process.
- Decided: 2026-12-08, the orchestrator.

### A byte that is not UTF-8 in a board or footprint is read as Latin-1

- Lane: weird
- Reason class: loses or corrupts work
- KiCad source: `pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp` (`FROMUTF8()` on the token text)
- KiCad does: it loads the file, turns a string that holds such a byte into the empty string without a message, and the next save writes `""`.
- Kelvin does: each byte that is not part of a UTF-8 sequence is read as the Latin-1 character of that value, and the save writes it as UTF-8 (`latin1_where_not_utf8` in `crates/engine/src/richio.rs`). A file that is valid UTF-8 loads exactly as before.
- Why: the exact port deletes the user's text.
- Test: `a_board_byte_that_is_not_utf8_is_read_as_latin1_and_saved_as_utf8` (`crates/engine/src/jobs/upgrade.rs`), `utf8_text_borrows_valid_bytes_and_reads_the_others_as_latin1` (`crates/engine/src/richio.rs`).
- Outputs: they differ from KiCad only for a file with such a byte.
- Decided: 2026-12-08, the orchestrator.

## Lane rv-fix4

### A board with more than 64 copper layers is refused, not crashed on

- Lane: rv-fix4
- Reason class: crashes
- KiCad source: `pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp`, `PCB_IO_KICAD_SEXPR_PARSER::parseLayers` lines 2303 to 2343: a copper layer that `LSET::NameToLayer` does not name gets `( i + 1 ) * 2` as its id, with no limit against `PCB_LAYER_ID_COUNT` (128).
- KiCad does: `kicad-cli` 10.0.8 `pcb export gerbers` on a board with 66 copper layers ends with `Unhandled exception class: class std::bad_alloc` (measured 2026-12-08). With 64 copper layers it plots the board.
- Kelvin does: the load fails with `Layer '<name>' is past the 128 layers of a board` (`Parser::parse_layers`, `crates/engine/src/pcb/board.rs`).
- Why: the exact port would index past the layer table and end the program.
- Test: `a_layer_number_past_the_layer_set_is_a_load_error_not_a_panic` (`crates/engine/src/pcb/layer.rs`).
- Outputs: every board that KiCad loads loads here; no file differs. An `In<N>.Cu` of 63 or more is no deviation: `kicad-cli` reports `Failed to load board` for `In63.Cu`, `In64.Cu` and `In100.Cu`, and loads `In62.Cu`. After that message `pcb upgrade` on `In63.Cu` or `In100.Cu` does not end within 120 s, and neither does `pcb drc` on `In63.Cu`; the file is not changed.
- Decided: open, for the orchestrator.

## Lane userdata (v0.2): a failure is reported instead of losing the user's data in silence

### A restore whose rollback fails keeps the replaced files

- Lane: userdata
- Reason class: loses or corrupts work
- KiCad source: `common/local_history.cpp`, `LOCAL_HISTORY::RestoreCommit` ("Overlay failed, rolling back from backup").
- KiCad does: it ignores the result of the rollback `overlaySnapshotFiles`, removes `_restore_backup_*` and returns false with a trace message only.
- Kelvin does: `restore_commit_leaving` (`crates/engine/src/vcs/local_history.rs`) removes the backup only when the rollback succeeded. Otherwise the folder stays and the error says that the rollback failed and names the folder.
- Why: the rollback runs right after a write failed, so it can fail for the same reason, and the folder is then the copy of the files as they were.
- Test: `vcs::tests_history::a_restore_whose_rollback_fails_keeps_the_originals_and_names_their_folder`.
- Outputs: a restore that succeeds, or that rolls back, writes what KiCad writes.
- Decided: 2026-12-08, the orchestrator (pre-approved class).

### A history snapshot with a file that could not be written or added is not committed

- Lane: userdata
- Reason class: loses or corrupts work
- KiCad source: `common/local_history.cpp`, `LOCAL_HISTORY::commitInBackground` (`fp.Write`, `wxCopyFile` and `git_index_add_bypath` are not checked) and its caller `RunRegisteredSaversAndCommit` (the save tag follows in every case).
- KiCad does: it commits what the history folder holds, so the snapshot has the old bytes of the failed file under the title of the new save, and tags it `Last_Save_*`.
- Kelvin does: `commit_in_background` (`crates/engine/src/vcs/history_savers.rs`) returns the first failure. Nothing is committed or tagged; `wait_for_pending_save` and a tagged `run_registered_savers_and_commit` return false, the message goes to stderr, and a failed autosave shows the app's "Autosave failed" message.
- Why: a later restore of that snapshot would put old work over new work, with a date and a title that say it is the new work.
- Test: `vcs::tests_savers::a_history_write_or_add_that_fails_makes_no_commit_no_save_mark_and_says_so`.
- Outputs: when every write and add succeeds, the commits and tags are as before.
- Decided: 2026-12-08, the orchestrator (pre-approved class).

### A schematic whose embedded files do not read is reported and not written over

- Lane: userdata
- Reason class: loses or corrupts work
- KiCad source: `eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr_parser.cpp`, `ParseSchematic`, `case T_embedded_files` (`m_parseWarnings.push_back`); `GetParseWarnings` is read only for symbol libraries and boards, not for a schematic.
- KiCad does: the warning is never shown. The next save writes the schematic without the files that did not read.
- Kelvin does: the load goes on (`read_into`, `crates/engine/src/sch/sch_read.rs`), the sheet gets the load error of "A sheet file that did not load completely is never written over" above, for a root sheet too, and `parse_schematic` (`sch upgrade`, sheet import, paste) refuses the text.
- Why: embedded fonts, worksheets and datasheets are deleted by a save, with no message.
- Test: `core::incomplete_sheet_tests::an_embedded_files_block_that_does_not_read_is_reported_and_its_sheet_is_never_written_over`.
- Outputs: a schematic that reads is written as before. Only the sheet with the error is not written.
- Decided: 2026-12-08, the orchestrator (pre-approved class).

### A footprint that a library conversion cannot save is named

- Lane: userdata
- Reason class: loses or corrupts work
- KiCad source: `pcbnew/pcb_io/pcb_io_mgr.cpp`, `PCB_IO_MGR::ConvertLibrary` (the warning `Footprint "%s" can't be saved. Skipped`); `pcbnew/pcbnew_jobs_handler.cpp`, `JobExportFpUpgrade` passes `nullptr` as the reporter.
- KiCad does: `kicad-cli fp upgrade` skips the footprint, prints nothing and ends with 0 (measured with 10.0.8 on a name of 300 characters).
- Kelvin does: `convert_library` (`crates/engine/src/import/common/pcbnew_jobs_handler.rs`) gives KiCad's own warning to the job's reporter. The exit code stays 0.
- Why: the new library lacks a footprint and nothing says so.
- Test: `import::common::pcbnew_jobs_handler::tests::a_footprint_that_a_library_conversion_cannot_save_is_named`.
- Outputs: the library files and the exit code are KiCad's. One warning line is added for each skipped footprint.
- Decided: 2026-12-08, the orchestrator (pre-approved class).

### A global library table that the setup cannot write is named

- Lane: userdata
- Reason class: loses or corrupts work
- KiCad source: `common/startwizard/startwizard_provider_libraries.cpp`, `STARTWIZARD_PROVIDER_LIBRARIES::Finish` and `ApplyDefaults` (the results of `table.Save()` and `CreateGlobalTable` are ignored).
- KiCad does: the setup ends as if the tables were written.
- Kelvin does: `finish_libraries` and `apply_library_defaults` (`crates/engine/src/project/start_wizard.rs`) return the tables that were not written, and the app shows them ("Library tables not written").
- Why: the user believes that the libraries are set up or migrated.
- Test: `project::start_wizard_tests::a_library_table_that_the_wizard_cannot_write_is_named`.
- Outputs: the tables are written as before.
- Decided: 2026-12-08, the orchestrator (pre-approved class).

### A project backup that fails or leaves a file out is reported

- Lane: userdata
- Reason class: loses or corrupts work
- KiCad source: `pcbnew/files.cpp` and `eeschema/files-io.cpp`, the calls of `TriggerBackupIfNeeded` with a `WX_STRING_REPORTER` that nothing shows; `kicad/kicad_manager_frame.cpp`, the call with `NULL_REPORTER`.
- KiCad does: no message. The user believes that backups are made.
- Kelvin does: the project manager shows "Project backup failed" with the cause (`back_up`, `crates/app/src/project_manager/mod.rs`) and writes it to stderr. A backup that left a file out is still written, `BackupOutcome::Written` lists the file in `unread`, and `project.backup` returns that list.
- Why: the user finds out only when the backup is needed.
- Test: `project::manager_tests::a_backup_that_leaves_a_file_out_names_it`; `project_manager::control_tests::a_project_backup_that_fails_in_the_background_reaches_the_user` (app).
- Outputs: the archive has the same entries and bytes. A backup that succeeds shows nothing and returns what it returned before.
- Decided: 2026-12-08, the orchestrator (pre-approved class).

### A settings file that does not parse is kept before it is written over

- Lane: userdata
- Reason class: loses or corrupts work
- KiCad source: `common/settings/json_settings.cpp`, `JSON_SETTINGS::LoadFromFile`, `catch( nlohmann::json::parse_error& )`, which calls `migrateFromLegacy` on the `.json` file; then, with `m_deleteLegacyAfterMigration`, `SaveToFile` and `wxRemoveFile( path )`.
- KiCad does: it takes the broken file for a legacy file, saves the defaults and removes the path, with trace messages only. Read in the source, not measured.
- Kelvin does: before it writes over a settings file that does not parse, `try_save_to_file` (`crates/engine/src/settings/json_settings.rs`) copies it to `<name>.unreadable` (then `-1`, `-2`); when the copy fails, nothing is written. The app names such files at start ("Settings not read").
- Why: one wrong character loses every setting, color theme or hotkey list in that file.
- Test: `settings::tests::a_settings_file_that_does_not_parse_is_kept_aside_before_it_is_written_over`.
- Outputs: a settings file that parses is written as before, and no copy is made.
- Decided: 2026-12-08, the orchestrator (pre-approved class).

### A sheet name with a character that Windows refuses does not hide its plot

- Lane: weird
- Reason class: loses or corrupts work
- KiCad source: `eeschema/sch_plotter.cpp`, `SCH_PLOTTER::createPlotFileName` (line 838), and `common/common.cpp`, `EnsureFileDirectoryExists` (line 648).
- KiCad does: on Windows, with a sheet named `OSD3358: SIP A` (oresat-c3), `wxFileName` reads `oresat-c3-OSD3358:` in the plot's name as a volume. `kicad-cli sch export svg` creates a folder `oresat-c3-OSD3358\out` below the working directory and writes the plot there into an NTFS alternate data stream (measured 2026-12-08). The user's output folder holds no plot.
- Kelvin does: on Windows only, `ReplaceIllegalFileNameChars` (`common/string_utils.cpp`, characters `\/:"<>|*?`, replaced by `_`) is applied to the sheet names in the file name (`SchPlotSession::written_file_name`, `crates/engine/src/sch/plot/job.rs`). The plot is a real file in the chosen folder, and `Plotted to` names that path. The chosen folder's name is not changed. macOS and Linux keep KiCad's names.
- Why: the exact port writes an empty file `oresat-c3-OSD3358` with the plots in hidden streams while the log says that each sheet was plotted.
- Test: `oresat_c3_plots_of_a_sheet_named_with_a_colon_are_real_files_on_windows` (`crates/engine/tests/weird_sheets.rs`).
- Outputs: the contents of every plot, also the file name written inside it, stay equal to KiCad's.
- Decided: orchestrator, 2026-12-08, option (b), Windows only.

## Lane gardening (v0.2): a failed settings save is reported

### Installed packages list and color theme: a failed save is reported

- Lane: gardening (g-app2)
- Reason class: loses or corrupts work
- KiCad source: `pcm.cpp` lines 925 to 946 (the save of the list of installed packages, its result ignored); `common/settings/json_settings.cpp`, `JSON_SETTINGS::SaveToFile` (a failed write is traced only).
- KiCad does: no message. The user believes that the packages are pinned or installed, or that a color theme is saved, when the file was not written.
- Kelvin does: the Plugin and Content Manager shows "Could not save the list of installed packages: {error}" (`pcm_pin` in `crates/app/src/pcm_dialog/mod.rs`; the apply and install-from-file work in `crates/app/src/pcm_dialog/work.rs` pushes the same words as a `Report::Error`). The color theme saves return the error (`write_override_item_colors` and `restore_user_theme_in` in `crates/app/src/shell/layers_panel/colors.rs`); the callers toast "The color theme could not be written: {error}" (`close_preferences` in `crates/app/src/preferences/mod.rs`) or name the setting that could not be saved (`toggle_override_item_colors`).
- Why: the user believes a setting was saved.
- Test: `preferences::common_tests::cancel_writes_the_old_colours_back_to_the_user_theme_file_and_removes_a_file_that_the_session_made` (the theme write-back); the PCM toast and report lines are verified by throwaway probes run by the lane (a folder under a regular file), not kept.
- Outputs: every file is written as before, with the same bytes and order. A save that succeeds shows nothing new. Only the report of a failed save differs.
- Decided: 2026-12-09, the orchestrator (pre-approved class).

### Background thread that does not start: the failure is reported

- Lane: gardening (slop-b)
- Reason class: the user waits for a program that never starts
- KiCad source: none. The agent bar, the ghost diff and the MCP attach server are Kelvin features with no KiCad counterpart, so KiCad has no behaviour to port here.
- KiCad does: nothing, because the features do not exist in KiCad.
- Kelvin does: a failed thread start is reported where the result was dropped before. The ghost diff sets its DRC state to `Unavailable` with "the checking thread did not start: {error}" (`crates/app/src/shell/ghost_diff.rs`), which the status line shows as "DRC near the change did not run: ...". An agent launch returns the spawn error from `Process::start` (`crates/app/src/shell/agentbar/run.rs`, after killing the child) and the agent bar shows "{agent} did not start: {error}. Check {program}." An attach connection whose thread does not start prints "kelvin: `kelvin mcp --attach` cannot serve a connection, its thread did not start: {error}" to stderr (`crates/app/src/shell/attach/wire.rs`) and the listener serves the next connection.
- Why: the dropped result left the ghost diff in "checking" for ever, left the agent program waiting on a prompt that was never written or unread output, and left an MCP client connected to a server that never answers.
- Test: none kept. A thread spawn failure cannot be forced in a test without a fault-injection seam, which this package does not add; the three sites were verified by reading the poll and launch paths that consumed the dropped results.
- Outputs: no file Kelvin writes differs. A thread that starts shows nothing new. Only the report of a failed start differs.
- Decided: 2026-12-09, the orchestrator (package `slop-ab.md`, lane B item 1).

### Probe report that cannot be written: the failure is reported

- Lane: gardening (slop-b)
- Reason class: loses or corrupts work
- KiCad source: none. The `kprobe` timing probe is Kelvin diagnostics with no KiCad counterpart.
- KiCad does: nothing, because the probe does not exist in KiCad.
- Kelvin does: when `KPROBE_OUT` names a file that cannot be written, the probe prints "kprobe: could not write the report to {path}: {error}" instead of "kprobe: report written" (`crates/engine/src/kprobe.rs`).
- Why: the probe claimed the report was written when it was lost, and the measurement the user asked for was gone with no sign.
- Test: none kept. The probe runs only under `KPROBE_REST` and `KPROBE_OUT` in a timed app run; the lane verified the branch by reading `first_full_frame`.
- Outputs: the report bytes are unchanged on success, and the success line is unchanged. Only the report of a failed write differs.
- Decided: 2026-12-09, the orchestrator (package `slop-ab.md`, lane B item 1).
