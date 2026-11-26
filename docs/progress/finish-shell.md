# finish-shell

Branch `t3/shell-symbol-properties`. Five `unverified: ` rows. State at commit `53741ab23`.

## Rows 1 and 2: passed on the desktop 2026-11-26 (rows closed)

The orchestrator runs each test with `C:/kelvin-build/run-interactive-tests.cmd one <name>`. The test program is `kelvin_app` built from this branch. After a pass, remove the `unverified: ` text of the row.

| Row | Test | Needs |
| --- | --- | --- |
| Show Datasheet (`04-actions-common.md` 182) | `shell::datasheet::tests::interactive_show_datasheet_opens_a_local_file_in_the_program_of_the_system` (run name: `interactive_show_datasheet`) | The default program of `.txt`. It writes `kelvin-datasheet-<pid>.txt` in the scratch folder, opens it through `State::launch_document` (the code of `Show Datasheet`: `explorer <file>`), waits up to 20 s for a visible window whose title holds the file name, closes it with WM_CLOSE, and checks that it is gone. No network. |
| Drawing Sheet Editor second window (`05-actions-apps.md` 67) | `shell::shell_interactive_tests::interactive_edit_drawing_sheet_starts_a_second_kelvin_with_the_title_of_the_sheet_file` (run name: `interactive_edit_drawing_sheet`) | A `kelvin-app.exe` built from this branch: `KELVIN_APP`, else beside the test program, else the staged package. It builds the command with `drawing_sheet_editor_command` (the code of Ctrl+Y), replaces the program (`current_exe` is the test program), starts it with `APPDATA`, `HOME` and the like set to a scratch folder, waits up to 60 s for a visible window of that process titled `kelvin-ds-<pid> — Drawing Sheet Editor`, and ends the process by its id. |

Change that the second test needed: Kelvin had one fixed window title (`Kelvin`). The drawing sheet editor now sets the title of KiCad (`PL_EDITOR_FRAME::UpdateTitleAndInfo`: `*` when modified, the file name without extension or `[no drawing sheet loaded]`, then ` — Drawing Sheet Editor`): `drawing_sheet_editor::window_title`, set in `drawing_sheet_editor::poll`.

New helpers in `shell/send_input.rs`: `top_windows`, `visible_titles_containing`, `wait_for_title_containing`, `close_windows_titled_containing`, `process_window_titles`, `wait_for_process_window_title`. `explorer_windows` uses `top_windows` now.

## Row 3: `SaveCopyOfDocument` (`12-programs.md` 120), fixed, waits for the rerun of the desktop oracle

Desktop run 2026-11-26 (real pcbnew, 3 cases): 9 differences, the same three in each case. Each is traced in KiCad's source.

1. `.kicad_pro` `/meta/filename`: Kelvin was wrong. `PROJECT_FILE::SaveToFile` (`common/project/project_file.cpp`) sets `meta.filename` to `m_project->GetProjectName()` of the open project. `SaveProjectCopy` only changes the file name with `SetFilename`, which does not touch `meta.filename`. The copy keeps the name of the source project. Fix: `write_copy` in `crates/api/src/pcb/document.rs` passes the stem of the source project.
2. `.kicad_prl`: Kelvin was wrong. `PCB_EDIT_FRAME::SavePcbCopy` calls `SaveProjectLocalSettings` first. When the project file exists, it runs `SaveProject`, which writes the live local settings to the source project and clears the modified flag (the desktop run shows a new `pic_programmer.kicad_prl` in the source folder). `PROJECT_LOCAL_SETTINGS` has `aCreateIfDefault = false`, so the later `SaveToFile` of `SaveProjectCopy` returns before it writes (`JSON_SETTINGS::SaveToFile`: not modified, not forced, no file). What decides it: a project file on the disk. The earlier `api-compare` expected a copy of the source values; that was a reading of `SaveProjectCopy` without `SavePcbCopy`. A board with no project file on disk was not seen; Kelvin writes no project files then, as before. Kelvin does not write the live settings to the source folder (a headless session has none).
3. `.kicad_pcb`:
   - Line endings: KiCad on Windows writes the board in text mode, so the lines end with CRLF. `kicad-cli pcb upgrade` on this machine does the same (20,973 CR in `interf_u`). Kelvin writes the copy with `jobs::upgrade::text_mode`, which is CRLF on Windows only, as the upgrade jobs do. After the CR is removed, the two `pic_programmer` boards were already equal.
   - 3D model paths (`interf_u`, 21 lines): not part of SaveCopy. After the load, the pcbnew frame calls `DIALOG_MIGRATE_3D_MODELS::AutoMigrateByFilename` only when `Pgm().IsGUI()` (`pcbnew/pcb_edit_frame.cpp` line 1916). The comment there says that CLI and scripting loads must not change the board. Proof: `kicad-cli pcb upgrade --force` on `interf_u` keeps 19 `KICAD6_3DMODEL_DIR` references and writes no `KICAD10_3DMODEL_DIR` one. Kelvin's headless load keeps them too, so no Kelvin change. The third case is `microwave` now (no WRL reference).

`api-compare` (`xtask/src/api/document_script.rs`) expected the opposite of 1 and 2. It expects KiCad's behaviour now. Result with the fix: `cargo xtask api-compare` on the 295 boards: responses 168,264, equal 168,264, failures 0.

Check against the files of the desktop run (Kelvin half run in session 0 with the fixed `kelvin.exe`, then `savecopy_compare.py`): `pic_noprl` and `pic_prl`: `.kicad_pcb` byte-identical (664,679 bytes), `.kicad_pro` byte-identical, no `.kicad_prl` on both sides: `RESULT: 2 cases, 0 differences`.

The `unverified: ` note stays until the rerun is equal. Copy the new `xtask/fixtures/savecopy/savecopy-oracle.cmd` (case `microwave`) into the desktop folder before the rerun.

## Row 4a: Apply Design Block Layout (`14-unassigned.md` 128), closed

Oracle: the nine `ApplyDesignBlockLayout*` cases of `qa/tests/pcbnew/test_multichannel.cpp` (KiCad's expected data). Each runs through `design_block.apply_layout` in `crates/engine/src/core/design_block/apply_qa_tests.rs` (`qa_apply_design_block_layout_*`, 9 tests). All nine pass; no engine code change was needed (two first attempts failed on the harness: the group command refuses a group of one item, and the area of a group is the hull of its members). One more test shows that a tuning pattern of the block is copied whole. The old note said that generators were not copied: that was out of date. The summary message versus the dialog went to `docs/polish-list.md`. The QA cases build the block inside the board; the tests save the block to a block library and use a linked group, and they widen the group outline with corner items where the QA test sets a fixed area.

## Row 4b: gEDA picture import (`14-unassigned.md` 615), closed

The oracle already existed (2026-11-24, lane interchange): wxPython of KiCad's own Python gives the PNG that `wxImage::SaveFile` writes. `sch::wx_image::tests` (4) and `import::geda::picture_tests` (3) pass: byte-identical on 27 fixtures. Row 615 repeated the old note; it now points to the oracle.
