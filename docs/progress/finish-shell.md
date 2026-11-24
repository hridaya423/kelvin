# Finish: shell

Branch `t3/shell-symbol-properties`. Build directory `C:/kelvin-build/target-shell` (debug). Brief: `docs/briefs/finish.md`.

## Closed

- Page Settings, drawing sheet file (`11-dialogs.md:214`): embedded drawing sheet works; tests in the engine and the app; interactive test for the operating-system dialog.
- Automatically refill zones (`11-dialogs.md:96`): `zones-compare` on the whole corpus passed.
- Mouse settings (`11-dialogs.md:245-247`) and the wheel (`13-core.md:157`): pointer tests in `shell/mouse_drag_tests.rs`.
- Grid helper and snapping (`13-core.md:165`): pointer tests for the fixed length mode and the anchor snap of a polygon side, the repaint timer for a pending extension proposal, the snap marker in the point editor, the reference-only end points of a persistent clone.
- Setup rules (`11-dialogs.md:116`): `drc-rules` gate ran on the whole fixture set (see Gates).
- Edit in Text Editor, Open in file explorer, Plugin settings: tests start the real process (`start`, `start_editor`) and the plugin manager test; interactive test for the theme folder below.
- Grid settings per editor (`11-dialogs.md`): the per-file `grid_units` and `units_of`; per-editor unit test.
- Color settings, 3 rows: live preview of the schematic colours on a sample sheet, Cancel restores the user theme file (and removes a file that the session made); tests in `preferences/common_tests.rs` and `schematic_color_tests.rs`.
- Select Connection and Expand Connection: pins of the answer are tagged, emphasised and carry handles; test `select_connection_adds_the_pins_of_the_answer_by_their_uuid_and_the_other_commands_leave_them_alone`.
- Scripting Console (`02-actions-pcb.md:216`): note turned into a line of `docs/polish-list.md`.

## Open

- Eeschema display options, net collision marker width (`11-dialogs.md:181`): the setting `selection.drag_net_collision_width` has no reader. KiCad draws it from `SCH_DRAG_NET_COLLISION_MONITOR` (`sch_drag_net_collision.cpp`, 698 lines), which needs the net codes of the dragged items at each cursor motion (preview net assignments) and the live connection graph. Kelvin's Drag preview (`item.drag`, key G) does not compute those. Needs its own slice in the schematic rows.
- Rendering rows `13-core.md:159` and `:162` (speed rows): not worked, by order.

- DRC (not my rows): `drc-rules` shows 2 fixtures different, `geometry` and `via-count`. The violation `too_many_vias` names another track of the same net than KiCad does (for example `Track [/Va_N] on In9.Cu, length 0.1320 mm` in KiCad, `Track (arc) ... length 0.4147 mm` in Kelvin). Cause: the item order of a connection in `pcb/drc/matched_length.rs` (`file_order` against KiCad's `std::set` of pointers). Owner: the DRC rows.
- `shell::tools::sheet_draw::tests::the_symbol_chooser_places_all_units_in_turn_repeats_copies_when_asked_and_asks_again_otherwise` fails on `dev` without my changes (`left: [2, 3]`, `right: [1, 2, 3]`): the unit rows of the chooser come from the WIP commit `2566317ec` (not checked); owner: the schematic rows.
- Fixed on the way: `PAGES` held the page `Symbol Editor / Toolbars` twice (merge of two lanes); the second copy is removed and six `dialog_tests` and one `board_display_tests` test that name pages by index pass again.

## Interactive tests (run `C:/kelvin-build/run-interactive-tests.cmd one <name>`; the app test binary must hold them)

- `interactive_browse_for_a_drawing_sheet_file_takes_the_path_that_is_typed_into_the_dialog_and_embeds_it` (`crates/app/src/shell/shell_interactive_tests.rs`; helper `shell/send_input.rs`)
- `interactive_open_theme_folder_opens_the_colors_folder_of_the_settings_in_the_file_explorer` (`shell_interactive_tests.rs`)
- `interactive_the_key_state_of_windows_keeps_a_held_key_repeating_and_drops_a_repeat_after_the_release` (`crates/app/src/shell/auto_repeat.rs`)

## Gates

- `zones-compare`, whole corpus: boards 159 equal, 0 different; zones 6769 equal, 0 different, 0 open; 2154 s.
- `drc-rules`: fixtures equal 31, different 2, errors 0 (see Open).
