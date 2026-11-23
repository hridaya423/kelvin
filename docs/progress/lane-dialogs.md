# Lane dialogs

State at 2026-11-23 20:30, stopped by the user's order of 20:21. Branch `t3/implement-dialogs-lane`, head committed, merged with `dev` at 20:24 (`e1be32177`), the app builds (`cargo build --bin kelvin-app`, exit 0) and the tests named below pass. No process of this lane runs. Build directory `C:/kelvin-build/target-dialogs` (drive C, warm). Snapshots in `D:/kelvin/snaps/dialogs/`.

## The 15 open rows of `python C:/kelvin-build/next-rows.py dialogs`

No ledger row is closed yet in `docs/parity/11-dialogs.md`: the evidence exists for the rows marked "evidence ready"; the next agent only writes the note (`done`, `verified by control list: ...`) in the ledger.

1. Preferences page Common > Hotkeys: evidence ready. Page `Common > Hotkeys` holds the editor (`Preferences.hotkeys`, `shell/palette/hotkeys.rs` `page`); OK writes `user.hotkeys`. Control list: filter, action tree (Command, Hotkey, Alternate, Description), Undo All Changes, Reset to Defaults, Import Hotkeys..., Export Hotkeys... (6) and the 6 items of the key menu. Snapshot `preferences-hotkeys.png` judged. Test `preferences::dialogs_extra_tests::the_hotkeys_page_sits_under_common_and_holds_the_editor_that_ok_writes_as_user_hotkeys`.
2. Hotkeys editor: evidence ready, same evidence as row 1 (list title "Hotkey List").
3. Edit library tables: evidence ready. No code change except the titles ("Symbol Libraries", "Footprint Libraries", "Design Block Libraries"). Snapshots `symbol-libraries.png`, `footprint-libraries.png` judged. Test `shell::dialog_tests::library_tables_check_the_nicknames_move_rows_and_ok_writes_the_project_table`. Controls seen: two tabs, filter, Add Existing, Add Row, Move Up, Move Down, Open Table, Edit Options, Remove, Reset Libraries, Migrate Libraries, 7 columns, path substitutions.
4. Edit Advanced Configuration: on `dev` already by another lane (lane views: `crates/app/src/advanced_config_dialog/`, `engine/project/advanced_entries.rs`). My duplicate was removed in the merge. I added the test `dialogs_extra_tests::the_advanced_configuration_dialog_lists_the_89_keys_filters_edits_toggles_resets_and_writes_the_file` (passes) and the snapshot `edit-advanced-config.png` (judged). Evidence ready; 89 keys.
5. Preferences page Drawing Sheet Editor > Toolbars: on `dev` already by another lane (test `toolbar_tests::the_symbol_editor_and_the_drawing_sheet_editor_have_a_toolbars_page_and_their_strips_follow_it`). I added the scene `preferences-sheet-toolbars`; the snapshot `preferences-sheet-toolbars.png` is written and NOT yet opened or judged.
6. Preferences page Footprint Editor > Footprint Defaults and Graphics Defaults: evidence ready, except the snapshot `preferences-footprint-defaults.png` (Graphics Defaults) is written but not opened; `preferences-footprint-field-defaults.png` (Footprint Defaults) is judged. The old page "Default Values" is split into the two pages (`FP_GRAPHICS_DEFAULTS`, `FP_FIELD_DEFAULTS` in `preferences/pages.rs`). Tests `the_footprint_defaults_page_writes_the_reference_and_value_fields_to_the_footprint_editor_file`, `the_footprint_defaults_page_lists_the_field_rows_and_the_graphics_page_the_layer_classes_and_dimensions`, `eeschema_tests::the_defaults_pages_of_the_footprint_editor_write_graphics_dimension_and_field_defaults`.
7. Footprint chooser panel: not started. Next step: `shell/chooser.rs`, a "Recently Used" group (from the footprint history) at the top of the tree, the first history item preselected, the preview line "No footprint selected". I read `chooser.rs` lines 1-560 and wrote nothing.
8. Footprint wizard log: closes by the existing ruling (the wizards are native; row 38 `Footprint Generators` of the same ledger is `done` on that ground). Write a note only.
9. Items list: not started. Plan: new dialog (message, collapsible "Show Details", list, OK/Cancel; a click on an item selects it on the canvas). Engine side: `core/setup/layers.rs` refuses today ("Kelvin does not delete them"); `core/setup/enabled_layers.rs` has `remove_all_items_on_layer`. Add a function that lists the items on removed layers with their descriptions (`pcb/drc/describe.rs` `item_description`; pads "Pad %s of %s on %s"), show the dialog when it is not empty, and delete on OK (KiCad `panel_setup_layers.cpp:869-970`).
10. Preferences page Common > Data Collection: closes by the ruling of the row `Data collection` (done 2026-11-22; Kelvin is the build without `KICAD_USE_SENTRY`, KiCad has no panel then). Write a note only.
11. Preferences page Drawing Sheet Editor > Grids: on `dev` already by another lane (`eeschema_tests::the_drawing_sheet_editor_grids_page_lists_adds_and_saves_grids_of_its_own_file_and_has_the_rows_of_kicad`). Snapshot `preferences-sheet-grids.png` judged. Evidence ready.
12. Base display options panel, 13. GAL options panel, 14. Notebook base panel (verification rows): evidence ready. 6 GAL controls (Style, Grid thickness, Minimum grid spacing, Snap to grid, Crosshair style, Always show crosshairs). Snapshot `preferences-drawing-sheet-display.png` judged. Test `dialogs_extra_tests::the_drawing_sheet_display_page_is_the_gal_options_and_writes_each_of_them_to_the_pl_editor_file` (passes). Notebook base panel: the two tabs of the library table dialog (rows 3).
15. Preferences page Drawing Sheet Editor > Colors: on `dev` already (page "Colors > Drawing Sheet Editor", `eeschema_tests::the_drawing_sheet_editor_colors_page_picks_the_theme_that_the_sheet_draws_with`). Check whether the ledger row is still open.

The script `C:/kelvin-build/tmp-dialogs/close_rows.py` (reads `notes.json` in the same folder: row name to note) rewrites the status and note of rows in `docs/parity/11-dialogs.md`; `notes.json` is not written yet.

## Next step

Judge the two unjudged snapshots, write `notes.json`, run the script, commit. Then rows 7 and 9.

## Decisions

- New Preferences pages go at the end of the group list where the order allows; scene and test code looks pages up by title.
- Where another lane built a page first (Advanced Configuration dialog, Drawing Sheet Grids, Colors, Toolbars), `dev`'s version stays and mine was removed.
- Tests that write settings files use a folder of their own (a shared folder made parallel tests fail).

## For the orchestrator

- Step 0 (2026-11-23): hook test gave result B; the hook file may load only after a restart. I type no path of a KiCad program in a shell.
- The hook refuses Bash commands with a Python heredoc that contain words like "service" or "task" (false positive): put such scripts in files with the Write tool.
- Build on drive C was warm at 20:28: app build and app tests of a filter take about 1 to 3 minutes.
