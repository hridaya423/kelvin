# v02 userdata: silent loss or misreport of the user's data

Source: `~/kelvin-build/gardening/engine.md`, "For the orchestrator", "Bugs found". Branch `t3/userdata-loss-fixes`, from v02 `275d0c626`.

## Done

All items were reproduced on `275d0c626` first (temporary test module, 12 of 12 failed). Each permanent test was seen to fail with its fix broken.

| Item | KiCad 10.0.8 | Fix | Test |
| --- | --- | --- | --- |
| 1 restore rollback | silent, deletes the backup (`local_history.cpp`, `RestoreCommit`) | backup kept and named | `vcs::tests_history::a_restore_whose_rollback_fails_...` (deviation) |
| 2 history write / `git add` | silent, commits and tags (`commitInBackground`) | no commit, no tag, false, "Autosave failed" | `vcs::tests_savers::a_history_write_or_add_that_fails_...` (deviation) |
| 3 recovery records | Kelvin's own code, no KiCad counterpart | stale record removed, "Autosave failed"; journal failure shown after the save | `vcs::tests_savers::a_recovery_record_that_cannot_be_written_...` |
| 4 `embedded_files` | warning collected, never shown for a schematic | sheet marked not completely loaded, never written over | `core::incomplete_sheet_tests::an_embedded_files_block_...` (deviation) |
| 5a skipped footprint | CLI prints nothing, exit 0 (measured) | KiCad's own warning | `...::a_footprint_that_a_library_conversion_cannot_save_is_named` (deviation) |
| 5b report file | `can't open file` (measured) | ported | `...::imported_design_rules_and_a_report_...` |
| 6 Eagle and PADS `.kicad_dru` | `can't open file` (measured) | ported | same test |
| 7a wizard tables | silent | failures returned and shown | `project::start_wizard_tests::a_library_table_that_the_wizard_cannot_write_is_named` (deviation) |
| 7b `jobs/project_files.rs:93` | silent (`JSON_SETTINGS::SaveToFile`, trace only) | not a bug: writes a default `.kicad_prl` only when none exists, so nothing of the user's is lost | none |
| 7c LTspice device libraries | `wxFFile` open failure logs (read from wx, not measured) | `can't open file` in the import reports | `import::ltspice::tests::a_device_library_that_cannot_be_copied_...` |
| 7d `.gitignore` | `wxFFile` append, logs on open failure (read, not measured) | appends as KiCad does (the old code rewrote the whole file), message in `vcs.init` `errors` | `vcs::tests::a_gitignore_that_cannot_be_written_...` |

## Batch 2 (app scout)

Source: `~/kelvin-build/gardening/app.md`, "Errors that need a decision". Items 2 to 4 were reproduced on `2d6fb0712` first (a failing test each); item 1 was read from the code. Each test was then seen to fail with its fix broken.

| Item | KiCad 10.0.8 | Fix | Test |
| --- | --- | --- | --- |
| 1 project backup | silent (string reporter never shown, `NULL_REPORTER`) | toast "Project backup failed"; a file left out of the zip is listed in `unread` | `project::manager_tests::a_backup_that_leaves_a_file_out_names_it`, `project_manager::control_tests::a_project_backup_that_fails_...` (deviation) |
| 2 unreadable settings | saves defaults and removes the file (`JSON_SETTINGS::LoadFromFile`, read) | copy kept as `.unreadable` before a write; toast at start | `settings::tests::a_settings_file_that_does_not_parse_...` (deviation) |
| 3 "Saved" after a failed copy save | no counterpart | "Not saved" with the cause | `symbol_editor::tests::a_symbol_save_to_the_schematic_that_fails_...` |
| 4 Preferences reset | `ClearDoNotShowAgainDialogs` (`panel_maintenance.cpp`) | ported | `confirm::tests::the_reset_buttons_of_preferences_...` |

## Seen, not changed

- A manual save whose history commit fails shows no message in the app (stderr only; the files are saved, no snapshot or tag is made). `commit_save` also returns false for a folder without a project file, so its result cannot drive a message as it is.
- KiCad's `LIBRARY_TABLE::Save` keeps a `.bak` of the old table; `finish_libraries` does not.
- KiCad loads a board or a library symbol whose `embedded_files` do not read, with a warning; Kelvin refuses the whole load. Nothing is lost.
- A backup copy cut short by a full disk would be copied back by the rollback (same in KiCad). Not reproduced.
- A backup that fails while the app quits reaches stderr only: no window is left for a message.
- "Settings not read" does not appear in a headless run, so no snapshot of it was judged.
- Reset dialog state: KiCad's `doClearDialogState` also clears the remembered dialog control values; Kelvin's reset keeps `palette.dialogs` until the app restarts.

## Gates

On the PC, 2026-12-08. The app suite and the workspace check ran on `916744435`; the engine suite, roundtrip and comments ran on `9b88aec5d`, and no engine or xtask file changed after it.

- `cargo check --workspace --all-targets`: exit 0.
- `cargo test -p kelvin-engine --lib`: 3481 passed, 0 failed, 38 ignored. An earlier run on batch 1 had one failure under load, `pcb::model3d::stock::tests::a_fetch_keeps_only_verified_readable_models_and_the_board_then_finds_them` (os error 123), which passed alone.
- `cargo test -p kelvin-app --bin kelvin-app`: 2029 passed, 2 failed, 51 ignored. The two fail the same way with `crates/` at `275d0c626`: `shell::plugins::preview::tests::a_preview_of_older_parameters_or_an_older_design_is_dropped`, `shell::plugins::tests::an_edited_plugin_reaches_the_open_panel`. Two more failed once under load and passed alone: `shell::simulator_tests::the_plot_fills_while_the_run_goes_...`, `shell::tools::route::autoroute::tests::frames_run_under_16_ms_...`.
- `cargo xtask roundtrip`: 767 byte-identical, 351 legacy, 1 failed (the known `fakeboard.kicad_pcb`).
- `cargo xtask comments`: 0 forbidden.

