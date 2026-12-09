# Test cut tc-app2 (crates/app)

Lane file: 367 actions (246 NUKE, 79 MERGE, 42 SLOW-TIER).

## Counts

- Tests before: 1574 (`cargo test -p kelvin-app -- --list` on PC)
- Tests after: 1300
- Fall: 274 = 246 nukes + 28 merge fall (44 members into 16 tests), 0 NUKE rescues. Release-run tests still count as ignored.

## Rescued NUKE tests

None. Scans: keyword scan for crash/hang/safety/save/plugin pins found no
qualifying pin (the one do-not-panic test, simulator ngspice-missing, asserts
the missing-program state too and its adding commit names no crash); unique
coverage scan found only test-local helpers (`kicad_3d_context_menu`,
`check_kinds_of`, `scene_pads`) whose sole caller was the deleted test.

## Merges done (16 groups, 44 members into 16 tests)

- number-step (3) -> stepping_a_number_field
- display-origin-transform (2) -> display_origin_transforms_and_their_round_trip
- reorderable-lists (4) -> reorderable_lists
- board-prune-obscured (4) -> stackup_and_obscured_cases
- draw-constrained-ctrl (2) -> constrained_draw_cases
- dimension-follow-geometry (4) -> dimension_follow_cases
- measure-strings-and-ticks (2) -> dimension_strings_and_ticks
- refusal-words (2) -> refusal_words
- simulator-completion (2) -> completions_for_the_last_word
- simulator-format (2) -> the_units_and_form_follow_the_ending_of_the_range
- spnav-transform (3) -> spacemouse_pan_and_rotation_transforms
- sheet-segment-geometry (6) -> wire_segment_cases
- sheet-zoom-repaint (2) -> sheet_zoom_repaint
- sim-model-apply (2) -> the_simulation_model_editor_applies_a_parameter
- pin-wire-drag (2) -> pin_wire_drag_place_and_cancel
- board-pick-engine-app-agreement (2 of 3) -> the_pick_of_the_app_and_the_engine_agree_when_layers_are_hidden_or_dimmed; the third member is SLOW-TIER and stays apart as the release-run case

## Merges kept apart (35 members, setup differs)

- sch-display-flags (5): each flag needs a different scene injection (ERC
  markers injected by hand, directive labels need the Jetson board, simulation
  mark needs a selected symbol), so no one table holds them.
- sch-highlight-state (5): five different triggers into the highlight state.
- analysis-form-commands (2): different demos and page sequences.
- sync-selection-mail (3): board and schematic modes with different setups.
- carry-preserves-other-edits (3): three different tools carry the edit.
- allow-free-pads (3): move tool versus two property fields.
- meander-place-one-undo (2): different corpus boards.
- offset-dialog-vector (2): changed-vector dialog edit versus untouched dialog.
- point-drag-angle-snap (2): polygon corner versus line end setups.
- point-drag-editors (4): sheet, symbol and footprint editors.
- arc-edit-mode-cycle (2): schematic versus board editors.
- tab-window-state-partition (2): different files and setups.

## Mutations (one line broken, merged test failed with its case label, restored)

- number_step.rs `base * if tens { 10.0 }` -> 11.0: stepping_a_number_field failed, label arrows_step_by_the_base_and_shift_by_ten.
- origin.rs `value - f64::from(origin)` -> `value + ...`: display_origin_transforms_and_their_round_trip failed, label the_display_origin_shifts....
- reorderable.rs `(self.selected_enabled + 1)` -> `(self.selected_enabled)`: reorderable_lists failed, label add_puts_the_chosen_item....
- board_prune.rs `left >= 1` -> `left >= 2`: stackup_and_obscured_cases failed, label an_opaque_item_above_hides....
- draw.rs Line angle_snap arm guard -> ortho: constrained_draw_cases failed, label the_angle_snap_setting_limits....
- draw_dimension.rs `bounds.width() < bounds.height()` -> `>`: dimension_follow_cases failed, label an_orthogonal_dimension_measures....
- measure.rs `-dy.atan2(dx)` -> `dy.atan2(dx)`: dimension_strings_and_ticks failed, label dimension_strings_read_as_kicad_writes_them.
- words.rs refusal() drops sentence() period: refusal_words failed, label a_reference_names_the_item.
- complete.rs `signal.split(" (")` -> `signal.split("  (")`: completions_for_the_last_word failed, label the_last_word_completes_to_the_vectors....
- format.rs `"Voltage"` -> `"Volts"`: the_units_and_form_follow_the_ending_of_the_range failed, label the_units_follow_the_ending_of_the_range.
- spnav.rs `0.0005f32` -> `0.0006f32`: spacemouse_pan_and_rotation_transforms failed, label a_pan_moves_the_camera....
- sheet_draw.rs forced-side `(true, false)` -> `(false, true)`: wire_segment_cases failed, label a_wire_from_a_sheet_pin_leaves_horizontally....
- shell/mod.rs repaint threshold `>= sheets::REPAINT_ZOOM_STEP` -> `>= 10.0`: sheet_zoom_repaint failed, label a_sheet_with_a_named_group_draws_again....
- sim_model_dialog/mod.rs `"evaluate_params"` -> `"evaluate_param"`: the_simulation_model_editor_applies_a_parameter failed, label the_simulation_model_editor_evaluates_an_expression....
- palette/menu.rs PinHelper `"wire"` -> `"wires"`: pin_wire_drag_place_and_cancel failed, label pin_wire_starts_the_drag....
- tools/board.rs high-contrast retain `!= HighContrastMode::Normal` -> `==`: the_pick_of_the_app_..._dimmed failed, label a_hidden_layer_is_left_out_of_the_pick... (assert_same message)

## Gates on PC

- `cargo check --workspace --all-targets`: pass.
- `cargo test -p kelvin-app`: 1192 passed, 1 failed, 81 ignored (bin target, 242 s). The failure, `vcs::tests_dialogs::the_restore_dialog_lists_snapshots_shows_the_details_and_restores_the_selected_one`, is not in this lane, was not touched, and passes alone (6.1 s): load flakiness.
- All 16 merged tests pass individually.
- xtask: test-bar 0, file-size 0, dup-fn 0, dead-pub 0, swallow 0, comments 0 problems. Entries fixed for this lane's files only (7 stale test-bar entries removed, 5 file-size lengths lowered, 1 stale file-size entry removed).
- Zero-test files removed with their `#[cfg(test)]` declarations: tool_events_tests.rs, sheet_toolbar_tests.rs, placed_item_tests.rs, switcher3d_tests.rs, stage_tests.rs. Empty test mods removed in props.rs, menubar.rs (2), viewer3d/appearance.rs, viewer3d/stage.rs, palette/form_export.rs (near_end_tests).
