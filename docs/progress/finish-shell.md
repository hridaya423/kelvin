# finish-shell

Branch `t3/shell-symbol-properties`. Five `unverified: ` rows. State at commit `53741ab23`.

## Ready for the desktop run

The orchestrator runs each test with `C:/kelvin-build/run-interactive-tests.cmd one <name>`. The test program is `kelvin_app` built from this branch. After a pass, remove the `unverified: ` text of the row.

| Row | Test | Needs |
| --- | --- | --- |
| Show Datasheet (`04-actions-common.md` 182) | `shell::datasheet::tests::interactive_show_datasheet_opens_a_local_file_in_the_program_of_the_system` (run name: `interactive_show_datasheet`) | The default program of `.txt`. It writes `kelvin-datasheet-<pid>.txt` in the scratch folder, opens it through `State::launch_document` (the code of `Show Datasheet`: `explorer <file>`), waits up to 20 s for a visible window whose title holds the file name, closes it with WM_CLOSE, and checks that it is gone. No network. |
| Drawing Sheet Editor second window (`05-actions-apps.md` 67) | `shell::shell_interactive_tests::interactive_edit_drawing_sheet_starts_a_second_kelvin_with_the_title_of_the_sheet_file` (run name: `interactive_edit_drawing_sheet`) | A `kelvin-app.exe` built from this branch: `KELVIN_APP`, else beside the test program, else the staged package. It builds the command with `drawing_sheet_editor_command` (the code of Ctrl+Y), replaces the program (`current_exe` is the test program), starts it with `APPDATA`, `HOME` and the like set to a scratch folder, waits up to 60 s for a visible window of that process titled `kelvin-ds-<pid> — Drawing Sheet Editor`, and ends the process by its id. |

Change that the second test needed: Kelvin had one fixed window title (`Kelvin`). The drawing sheet editor now sets the title of KiCad (`PL_EDITOR_FRAME::UpdateTitleAndInfo`: `*` when modified, the file name without extension or `[no drawing sheet loaded]`, then ` — Drawing Sheet Editor`): `drawing_sheet_editor::window_title`, set in `drawing_sheet_editor::poll`.

New helpers in `shell/send_input.rs`: `top_windows`, `visible_titles_containing`, `wait_for_title_containing`, `close_windows_titled_containing`, `process_window_titles`, `wait_for_process_window_title`. `explorer_windows` uses `top_windows` now.

## Row 3: `SaveCopyOfDocument` (`12-programs.md` 120), open until the desktop run

The open part needs two things.

1. KiCad's own `.kicad_prl` copy. KiCad writes it in `PCB_EDIT_FRAME::SavePcbCopy`, which first runs `SaveProjectLocalSettings` and so writes the live state of the open board window. Only a running pcbnew process holds that state, and its API server answers `SaveCopyOfDocument`. No headless route exists: `kicad-cli` and the `pcbnew` Python module have no API server and no `SETTINGS_MANAGER::SaveProjectCopy`.
2. The 295-board run of `cargo xtask api-compare` for the new check of the `.kicad_prl` copy. A full run needs about 20 minutes. Done 2026-11-26 on this branch (`api-compare` on `ed0d82eeb`): `boards: 295, over 4000000 bytes: 9, kicad-cli failed: 3, unreadable: 0`, `responses: 168430, equal: 168430`, `failures: 0`. So only part 1 stays open.

Script for part 1, in the desktop session: `C:/kelvin-build/tmp-shell/savecopy-oracle.cmd` (copy in the repository: `xtask/fixtures/savecopy/`). Do not run it from session 0.

- It copies `C:/kelvin-build/kicad-config` to `savecopy-run/config` and sets `api.enable_server` there only. `KICAD_CONFIG_HOME` points to the copy, so the shared private folder stays unchanged. `KICAD_CACHE_HOME` is `C:/kelvin-build/kicad-cache`, `TMP` and `TEMP` are `savecopy-run/tmp` (the API socket is `savecopy-run/tmp/kicad/api.sock`). The user's `%APPDATA%/kicad` is not used.
- Three cases, each on copies of the demo project in scratch: `pic_noprl` (pic_programmer, no `.kicad_prl`), `pic_prl` (pic_programmer plus `pic_programmer.kicad_prl` with active layer B.Cu, high contrast, tracks opacity 0.5, one layer hidden) and `interf_u`.
- Per case: `savecopy_oracle.py kicad` starts `D:/KiCad/bin/pcbnew.exe <board>`, waits up to 240 s for the API server (kipy from `C:/kelvin-build/kipy-venv`), calls `Board.save_as(copy.kicad_pcb, overwrite, include_project)`, then ends pcbnew with `taskkill /PID <id>` (without `/F`) and kills it after 30 s. `savecopy_oracle.py kelvin` does the same call against `kelvin api serve` (`KELVIN_EXE`, default `C:/kelvin-build/target-shell/debug/kelvin.exe`, built from this branch). I ran the Kelvin half in session 0: it works.
- Compare step: `savecopy_compare.py <savecopy-run>` runs at the end of the script and writes `savecopy-result.txt`. For `.kicad_pcb` and `.kicad_dru` it compares bytes. For `.kicad_pro` and `.kicad_prl` it lists each JSON key that differs. Run it again by hand: `C:/kelvin-build/kipy-venv/Scripts/python.exe -I C:/kelvin-build/tmp-shell/savecopy_compare.py C:/kelvin-build/tmp-shell/savecopy-run`. It ends with `RESULT: <cases> cases, <n> differences`; exit code 0 means equal.
- After the run: `sh C:/kelvin-build/user-files-check` (the script cannot run it).
- Expected risk: the live state that KiCad flushes (visible layers, opacity, selection filter, layer presets) can differ from the source values that Kelvin keeps. A difference in `.kicad_prl` or `.kicad_pro` is a real finding for `crates/api/src/pcb/document.rs` and `LocalSettings`, not a script fault.

## Row 4a: Apply Design Block Layout (`14-unassigned.md` 128), closed

Oracle: the nine `ApplyDesignBlockLayout*` cases of `qa/tests/pcbnew/test_multichannel.cpp` (KiCad's expected data). Each runs through `design_block.apply_layout` in `crates/engine/src/core/design_block/apply_qa_tests.rs` (`qa_apply_design_block_layout_*`, 9 tests). All nine pass; no engine code change was needed (two first attempts failed on the harness: the group command refuses a group of one item, and the area of a group is the hull of its members). One more test shows that a tuning pattern of the block is copied whole. The old note said that generators were not copied: that was out of date. The summary message versus the dialog went to `docs/polish-list.md`. The QA cases build the block inside the board; the tests save the block to a block library and use a linked group, and they widen the group outline with corner items where the QA test sets a fixed area.

## Row 4b: gEDA picture import (`14-unassigned.md` 615), closed

The oracle already existed (2026-11-24, lane interchange): wxPython of KiCad's own Python gives the PNG that `wxImage::SaveFile` writes. `sch::wx_image::tests` (4) and `import::geda::picture_tests` (3) pass: byte-identical on 27 fixtures. Row 615 repeated the old note; it now points to the oracle.
