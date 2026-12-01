# Polish wave 5: find things (agent PD)

Branch `polish/find-things`, from `dev` at `4afe71465`. Build directory `C:/kelvin-build/target-speed-open`, profile `perf`. Scratch `C:/kelvin-build/tmp-polish-find` (tools in `tools/`: `cargo.sh` checks the disk floor and sets the environment; `cap.py` and `shots.py` take the pictures; the start build is `bin/start.exe`). Pictures under `D:/kelvin/polish/find/{before,after}/{1920x1080,1280x720}`.

## Items

| Item | State | Change | Test |
| --- | --- | --- | --- |
| 1. Menus (F12, pain 4) | done | A menu button replaces the mark at the start of the top bar and opens the whole KiCad menu bar as one menu (Help included). A tap of Alt (alone, under 0.8 s, cancelled by any other key or a canvas press) or F10 opens it with the focus on the first menu; arrows, Home, End and letters walk it, Right and Enter open a submenu, Left and Escape close it. Each item shows its shortcut. A coverage test found 283 context-menu commands that KiCad's menu bar never lists; a new "Selection" menu after Edit lists the canvas context menu of the view (unavailable items disabled, the tool-only commands in "While a Tool Runs"). Group enter and leave were only in the schematic palette; they now apply in every view | `palette::menu::tests::every_command_of_a_context_menu_is_also_in_the_menu_bar_and_in_the_palette`, `find_things_tests::the_menu_button_alt_and_f10_open_the_menu_bar_and_the_keyboard_walks_it` |
| 2. Icon buttons (F21, F22) | done | Tool-strip buttons already show name and shortcut after 0.2 s. Kelvin's strips have no long-press groups; the one group button ("More tools") now opens on right-click too. The schematic strip has a fixed group: Annotate, ERC, Assign Footprints | `find_things_tests::the_schematic_strip_has_annotate_erc_and_assign_footprints_and_the_empty_gerber_view_offers_open` |
| 3. Choosers (pains 8, 21, T2, T5) | done | The chooser searches only loaded libraries and loads the rest in the background (the list says so while it loads); file stamps are checked at open, not at each key; the preview is rebuilt only when the item changes. Ranking: exact name, whole word in name, whole word in keywords, name prefix, part of name, whole word in description (deviation entry in `docs/deviations.md`). Matched letters are marked; each row shows the pin or pad count | `chooser_search_tests::the_choosers_put_the_exact_and_the_whole_word_match_first_and_the_basic_part_for_a_plain_query` (40 queries), `a_chooser_row_marks_each_typed_word_in_the_name`; timing: ignored test `the_time_from_the_key_to_the_open_chooser_and_from_each_letter_to_the_list` |
| 4. Checks (pain 25, F9, F52, F53, T9) | done | Rows were already grouped by rule with counts. Ctrl+click toggles a row, Shift+click picks a range, a header picks its group; the row menu offers "Exclude N violations" / "Remove N exclusions" as one undo step. Right-click on a marker of the canvas opens the menu of its row. A grouped row shows the whole message from its start (truncation only cuts the end). A click on a violation frames it with at least 10 mm around it (shared `State::go_to` in `shell/stage.rs`), and the right column folds the inspector to one line so the full list and message stay on screen | `checks::run::edit_tests::ctrl_and_shift_pick_several_rows_and_one_menu_choice_excludes_them_all_as_one_undo_step`, `a_right_click_on_a_marker_of_the_canvas_opens_the_menu_of_its_row`, `a_click_on_a_violation_frames_it_with_its_surroundings_and_keeps_the_list_and_message_on_screen`, `a_row_keeps_the_start_of_its_message_so_the_kind_of_problem_is_never_cut` |
| 5. Small finds (F23, F24, pain 16) | done | The empty Gerber view has an Open button. The status bar's "Kelvin keys" is a control (hover, tooltip with the command and Alt+K, a click switches). The 3D view lists the models it did not find ("N 3D models not found", the paths tried in the tooltip); Footprint Properties marks each model row it cannot find with "Not found: <path tried>" | `find_things_tests::the_status_bar_says_which_keys_are_on_and_a_click_switches_them`, `footprint_properties_names_the_path_it_tried_for_a_missing_model`, `viewer3d::tests::the_3d_view_lists_each_model_it_did_not_find_with_the_path_it_tried` |
| 6. Dialogs (pain 5) | partial | Properties of items already open in the right-column inspector, which never blocks the canvas. Palette forms and KiCad dialogs open on a modal scrim; the wheel (zoom, and pan by wheel gestures) now reaches the board or schematic canvas through it. Clicks, keys and middle-drag stay blocked: a click would change the selection under an open dialog, and the scrim's click-outside closes the dialog | `find_things_tests::the_wheel_zooms_the_board_under_an_open_dialog_and_the_dialog_stays` |

## Measurements

Chooser, headless runtime, perf profile, full stock libraries (start code):
symbols open 6.7/1.9/2.8 ms, first key 528 ms cold, 70 to 107 ms warm, later keys 16 to 151 ms; footprints open 4.1/2.7/2.5 ms, first key 836 ms cold, 82 to 86 ms warm, later keys 19 to 36 ms. After: see "Proof" below.

## Proof

- Full suite on `e0e1` (before the preview fix): 1558 passed, 6 failed, 28 ignored. Failing: the known `a_dropped_svg_...`; `import::tests::the_whole_path_...` and `net_collision::tests::a_drag_that_would_join_...` need `KELVIN_REF` (set by cargo, not by a direct run of the test binary; they fail the same way on the start build); three chooser preview tests failed from the deferred preview and are fixed (the preview is deferred only when the app has a waker). Rerun pending.
- 2026-12-01 11:00: drive C at 19 GB free, under the 21 GB floor; cargo waits. Before pictures taken with `bin/start.exe`.
- Pending: after pictures, snaps on both adapters, frame times, `cargo check --workspace --all-targets`, comments check.

## Text changes for PB

- Symbol chooser button "OK" should read "Place".
- New texts: menu "Selection", submenu "While a Tool Runs", disabled reason "Not available for the current selection or tool", "Loading the libraries: the list completes when they are loaded.", "Exclude N violations", "Remove N exclusions", "N 3D models not found", "Not found: <path>", the menu button's name "Menus".
- Palette gaps left for PB (palette listing is PB's): `eeschema.InteractiveEdit.changeSymbol`, `eeschema.InteractiveEdit.updateSymbol`, `pcbnew.TableEditor.editTable` are in context menus but not in the palette, because the palette hides engine commands that open a dialog.

## Findings beyond the items

- A test run prints `agents cannot attach on port 47913` when another test binary holds the port.
