# Progress: six small faults (stream `fix-small-faults`, agent PF)

Branch `fix/small-faults` from `dev` `13a380db9`. Start 2026-12-01, time limit 4 hours. Build directory `C:/kelvin-build/target-speed-drag`, profile `perf` only. Scratch `C:/kelvin-build/tmp-fix-small` (`b.sh` and `bl.sh` run cargo with the 21 GB guard; `waitrun.sh <log> <cargo args>` waits for 21 GB free, then runs cargo detached).

## State

| Item | State |
| --- | --- |
| 1 Delete frame, `set_selected_footprints` | code and test written, not yet built |
| 2 Opacity panel fault | code and test written, not yet built |
| 3 Picks after open against picks after a rebuild | not started |
| 4 `complex_hierarchy` opens differently twice | done, no code change (KiCad does the same) |
| 5 Empty Gerber view line | code and test written, not yet built |
| 6 Symbol chooser second row | code and test written, not yet built |

## Item 1: the selection repaints only the fields that it changes

A field's output depends on the selection only through `text_lod`: a field of a selected footprint is always `LOD_SHOW` (`force_show_fields_when_fp_selected`), and an unselected one takes the level of its layers (`LOD_HIDE` or `LOD_SHOW`). So the selection changes a field only when its level without the selection is `LOD_HIDE` on one of its layers. For every other field the repaint wrote the same primitives again, glyphs included.

`BoardScene::set_selected_footprints` now repaints the fields of the changed footprints for which `Painter::selection_changes_field` is true (the new function asks `unforced_text_lod` for each view layer of the text: `text_view_layers` is the layer list and private-layer filter that `paint_text` used inline). Test: `rebuild::tests::a_selection_changed_in_place_draws_the_content_of_a_whole_build` (the preview board, three visibility states, four selections, the drawn digest equals a whole build with that selection).

## Item 2: the opacity panel fault

Cause. `BoardScene::step_layer_alpha` changes `settings.colors` only. `settings_for(view)` builds the settings again from the theme in `build` (`set_view`, display options, flip), in `patched`, and for an edit in `State::prepare_board_rebuild_beside` (a fresh `ViewOptions`). Each of them put the theme's alpha back. The layer panel kept the stepped value until `read_layer_alphas` ran after `install_board`, so the panel and the picture disagreed (frame path) or both went back to the theme value (rebuild path). A44 hid it with `State.layer_alphas_stepped`, which sent the next view change to the frame path.

Fix. `ViewOptions.stepped_alphas` holds the alpha of each layer that a step changed. `step_layer_alpha` records it, `settings_for` applies it, `set_palette` clears it (a new colour theme replaces the colours, as in KiCad), the fresh view of a rebuild takes it from the shown `Pcb` (`Pcb::stepped_alphas`). `layer_alphas_stepped` is gone. Test: `board_rebuild_tests::a_stepped_layer_opacity_stays_through_display_changes_edits_and_undo_in_the_drawing_and_the_layer_list`, for the frame path and the background path.

## Item 4: `complex_hierarchy` opens differently twice

No code change. KiCad's writer leaves out the uuid of a teardrop zone (`pcb_io_kicad_sexpr.cpp` line 2893: `if( !aZone->IsTeardropArea() )` before `FormatUuid`), so a file holds none, and the reader gives the zone a new random `KIID` at each load. Kelvin does the same, and the earlier notes record it (`docs/progress/engine-core.md` line 163, `design-blocks.md` line 91, `finish-pyapi3.md` line 113). It is KiCad's behaviour, and the saved file does not hold the uuid, so no file that Kelvin writes changes.

## Item 5: the line in the empty Gerber view

Cause. The crosshair of the canvas (`tools::cursor`, small cross of 80 px) is drawn from `ui.pointer`. The empty Gerber view has no canvas slot, so no hover event clears `ui.pointer`, and the pointer of the board stays (here at the Gerber tab, x 347, y 29: the cross reaches y 0 to 70, and the top bar hides the horizontal arm). Fix in `shell/stage.rs`: the stage draws the crosshair only when it shows a canvas (Gerber with files, the editors, a schematic with sheets, a drawn board). Test: `find_things_tests::the_empty_gerber_view_draws_no_crosshair_at_a_pointer_that_the_board_left_behind`.

## Item 6: the second row of the symbol chooser

Cause. The libraries of the project add their own cache symbols (`pic_programmer.kicad_sym` holds `C` and `R` with no description and 2 pins, as the other project libraries do), and the flat result list shows the description in place of the library. KiCad lists both too, each under its own library node of the tree. Kelvin's flat list has no node, so a row whose name another row repeats now names its library in the description cell (`Device: Unpolarized capacitor`; with no description, only the library). Rows with a unique name, the tree of an empty query, and the footprint browser stay as they were. Test: `chooser::tests::rows_of_one_name_from_two_libraries_name_their_library_and_other_rows_stay_as_they_were`.
