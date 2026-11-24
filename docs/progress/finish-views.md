# Finish: views

## Closed
- Text Item Properties (`11-dialogs.md`): generated field text is read-only; double click on a field of an unselected symbol, sheet or label.
- Common settings effect on the session (`11-dialogs.md`): the tools that ask first are primed, the symbol and power chooser follows `First hotkey selects tool`, more WX_GRID tables are striped, a real stand-in PDF viewer starts.
- Search (`04-actions-common.md`): default sort on column 0, Drills sort on numeric keys, missing library symbol test. Pane placement is in `docs/polish-list.md`.
- Footprint viewer (`12-programs.md`): the Resistor_SMD STEP models are in the install; the 3D tab draws the body.
- Drawing Sheet Editor Toolbars (`11-dialogs.md`): placement difference only, moved to `docs/polish-list.md`.
- Pl editor color settings (`11-dialogs.md`), 2026-11-24: the colour pages list every theme file as `GetColorSettingsList` does (`theme_files` in `shell/layers_panel/colors.rs` over `SettingsManager`; `State.ui.theme_files`, `user_theme_file`). A pick chooses the file and the swatch edits write to it. Schematic, PCB and Drawing Sheet Editor colour pages, the Colours list in the Drawing Sheet Editor, and Use theme of the Symbol Editor. Tests `preferences/theme_file_tests.rs`; snapshot `D:/kelvin/snaps/views/preferences-theme-files.png`. The Gerber and Footprint Editor pages still offer Follow the PCB editor theme and Classic. The override-item-colours flag still lives in `user.json`.

## Open, with the reason
- Drawing Sheet Editor start (`05-actions-apps.md`): the window of the second process needs the desktop session.
- Spacemouse (`11-dialogs.md`, `12-programs.md` x2): no 3Dconnexion device.

## Tests on HEAD, 2026-11-24
- `the_symbol_chooser_places_all_units_in_turn_...` (sheet_draw): passes. Not reproduced at `62d688f1e`, at `3c9db6701`, in `cargo test --workspace --exclude kelvin-engine --exclude xtask` form, or 25 runs in a loop. One cause of a false failure found: two worktrees share one build directory, and cargo fingerprints use workspace-relative paths, so after a build of an older checkout the next build reuses stale engine artifacts. `touch crates/*/src/lib.rs` before the first build fixes it.
- Seven other tests of `kelvin-app` fail deterministically on `dev` (also at `3c9db6701`): `shell::dialog_tests::{preferences_edit_the_settings_of_their_page_and_ok_hands_the_schematic_options_to_the_session, preferences_of_the_3d_viewer_reach_the_live_settings_and_clamp_the_ranges, the_excellon_page_of_the_gerber_viewer_writes_the_defaults_for_drill_files_without_a_header, the_gerber_display_page_hands_d_codes_page_limits_and_the_forced_opacity_to_the_view_on_ok, the_pcb_display_origin_and_api_pages_write_their_settings_to_the_files_of_kicad, the_simulator_page_sets_the_wheel_actions_of_the_plot_and_resets_them_to_the_defaults_of_kicad}` and `shell::board_display_tests::ok_in_the_preferences_applies_the_pcb_display_options_to_the_open_board`. They call `preferences_page(7)`, `(19)`, `(8)` and so on with fixed indices, and the page list in `preferences/pages.rs` has moved since. Not fixed here (another lane's tests).
