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

## Rows 3 to 5

See the sections below.
