# Gardening lane g-app5: Papp-03, scene staging panics, tools forwarders, canvas_spike

Base: v02 `ba3133bca` on branch `t3/garden-app-dedupe-scenes` (no base branch to merge, per task).
Builds on the Windows PC through `pc-sh g-app5` (target `C:/kelvin-build/target-v02-g-app5`).
Disk rule: every build start checked `df -h /c` at 25 GB free or more (first check: 65 GB).

## Baseline (base code, PC run)

- `cargo test -p kelvin-app -- --list`: 1589 tests.
- `cargo check --workspace --all-targets`: exit 0, 170 warning lines (saved on the PC as `base-warnings.txt`).
- Full `cargo test -p kelvin-app`: 1511 passed, 1 failed, 51 ignored in the bin target
  (plus 20 passed in the small target). The failure is
  `shell::tools::route::autoroute::tests::esc_stops_while_an_autoroute_routes_beside_them`,
  a timing-sensitive test failing under load on the base; it is pre-existing.

## Papp-03 (item 1)

- Units: `Units::eda` and `Units::short_name` added in `shell/model.rs`;
  `setup::units_of`, inspector `units_of`, grid_list `user_unit` deleted for `eda`;
  the four `length_unit` bodies and vertex/search `unit_name` now call `short_name`.
  Strings unchanged: `short_name` says "mil", `setup::fields::units_label` says "mils".
- `typed_text`: one `pub(crate)` copy in `shell/model.rs`; the six local copies
  (`text_key` in lib_fields and fields_table renamed at the call) deleted.
- Dialogs: one `pub(crate) text` and `on` in `dialogs/mod.rs` (the sch.rs bodies;
  the `as_bool` copies give the same result for every input). Copies deleted in
  sch, sch/edit_text_and_graphics, sch/table_properties and the eleven pcb dialog
  files the scout lists, plus `dialogs/pcb/position_relative.rs`, a copy the scout
  missed (body differs only `unwrap_or("")` against `unwrap_or_default()`).
  `exchange_footprints` imports it `as text_of` because its own
  `const fn text(name, label) -> Control` builder keeps the name `text`.
- `root_file`/`output_directory`: the `shell/plot.rs` copies are now `pub(super)`;
  netlist and bom copies deleted. `fab_board::output_directory` and
  `plot_board::output_directory` differ (board-based) and stay.
- `atoi`: the symbol_viewer copy is `pub(crate)`; footprint_viewer's copy deleted.
- Deleted, no caller (`git grep -w` over `crates` and `xtask`): `open_embedded_files_of`,
  `delete_all_pages` (its one test deleted here), `text_field_count`, `check_box_count`,
  `path_shown`, `drawing_sheet_items`, `field_prims`, `place_board_block`.
- `#[cfg(test)]` now: `page_in`, `can_run_pcb_action`, `netlist_exporters`,
  `pick_tables_ready`, `builder_zoom`, `filter_rows_of_view`, `bounding_hulls`,
  `finish_zone_fill_for_test`. All remaining callers are tests.
- Deviation from the scout list, with evidence: `draft_files` is `#[cfg(test)]`, not
  deleted. The scout assumed Papp-09 deletes
  `the_embedded_files_page_stages_the_files_and_the_setup_ok_applies_them_and_cancel_applies_nothing`,
  but review commit `5e8cd5a33` restored that test as a guard; it still calls
  `draft_files`. Deleting the function would delete a guard.
- `shell/classified.rs` `field_names`: kept. It is macro-generated `#[cfg(test)]`
  for the four `classified!` users (`project_manager/mod.rs`, `shell/mod.rs` twice,
  `shell/palette.rs`); removing it changes the macro for those users. No caller of
  the generated method exists today.
- Tests deleted (3): the two report_dialog tests and
  `run_action_runs_the_selection_grid_and_menu_functions_that_kelvin_keeps_under_other_names`.
  `Report::page_count` went with them: after the deletions it had no caller anywhere,
  so it is deleted too (its never-used warning was previously grouped with
  `delete_all_pages`). Unused imports the deletions stranded were removed
  (`Value` in four dialog files, `Units` in setup/mod.rs and inspector.rs, `PathBuf`
  in netlist.rs and bom.rs).
- Verify (PC): `cargo check --workspace --all-targets` exit 0; warning lines 170 -> 156
  against the base file, removals only (bin target 63 -> 51 warnings, bin-test 51 -> 46).
  Test count 1589 -> 1586 (exactly the 3 deleted). `cargo xtask comments` 0 forbidden,
  exit 0. `cargo xtask action-audit` exit 0.
- Mutation check: `Units::short_name` "mm" changed to "cm" in `shell/model.rs`;
  the kept test `a_pin_number_that_two_rows_share_marks_both_rows_in_the_pin_table`
  (asserts `length_unit()` is "mm") failed as expected; the line was restored.
- Full test (PC): bin target 1509 passed, 0 failed, 51 ignored (the base timing
  failure passed this run); small targets unchanged.

## Scene staging panics (item 2)

Ruling: scenes panic on a staging error; only scene code changed, user-facing
paths keep their handling.

- `setup/mod.rs` `scene_removed_layer_items`: `board.add_text` and `board.add_line`
  now `expect("scene board-setup-removed-layer-items: ...")`.
- `shell/plot_board.rs` `scenes::mask`: `mask_paste.set` expects.
- `shell/tools/point_edit.rs`: the named `sheet.add`/`sheet_pin.add` staging in
  `hierarchical_sheet_scene`, plus the eight sibling guards in the same file's
  scene functions (`board.add_rectangle`, `board.add_arc`, `board.add_polygon`,
  `board.add_line`, `shape.add`, `line.add`, and the two-call rectangle/polygon
  guard), now expect with the command as the step. The production
  `cancel` in the same file (`history_apply`) is untouched.
- `shell/tools/break_card.rs` `scene`: `.ok()` became
  `expect("scene break-track-locked: board_item.lock")`.
- `*scenes.rs` staging `let _ =` became `expect("scene <name>: <step>")`:
  database_settings (fixture dir and database file), embedded_files (open and
  footprint fixture dir and files), fields_table `inherited` (`item.set`),
  library_tables `nested` (vendor table write), preferences `theme_files`
  (theme directory), agentbar `user_deletes_u2` (`item.delete`), route
  `scene_shoves` (`route.cancel`), sim_model_dialog (library, IBIS and embedded
  fixture files), start_wizard `put` (fixture dir and file), and
  `shell/scene_table.rs` `schematic-setup-embedded` (`sch.add_embedded_file`).
- Left alone, with the reason: teardown `remove_file`/`remove_dir_all` in scene
  files (cleanup after the picture; a missing file there is the expected path),
  the `let _ =` lines inside `embedded_files/scenes.rs` test functions, and every
  production-path drop.
- Verify (PC): check exit 0, warnings identical to item 1; count stays 1586;
  comments 0; action-audit exit 0. `cargo build --bin kelvin-app` exit 0, and
  three scenes ran headless with `--scene <name> --snap <png>`, each exit 0 with
  a non-empty PNG on the PC: `board-setup-removed-layer-items` (95,066 bytes),
  `plot-board-mask` (93,554 bytes), `schematic-setup-embedded` (95,887 bytes).
- Full test (PC): bin target 1507 passed, 2 failed under load
  (`esc_stops_while_an_autoroute_routes_beside_them`, the base timing failure, and
  `the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces`).
  Both pass alone (2 passed in 9.90 s), so neither is this change.

## Tools forwarders (item 3)

In `shell/tools/mod.rs`, 134 one-line `pub fn` forwarders whose body is one call
to a sibling module function with the same arguments in the same order became
`pub use` lines in place (aliases where the names differ; the six that were
already `#[cfg(test)]` kept the gate on the `pub use` line). No behaviour change.

Kept as functions (17): `pick_hover`, `move_board_block`, `moved_edit` (they add
`Mods::default()`), `start_probe` and `start_tune` (they pass `Active::Probe` or
`Active::Tune`), `start_drill_origin`, `start_grid_origin` and `set_drill_origin`
(they pass the `"drill"` or `"grid"` kind string), `start_reference` (bool to
enum), `start_symbol_place_shape` (adds `false` and `Some(..)`),
`sheet_draw_scene_cursor` (`V2::new(at.0, at.1)`), `commit_move` (sibling is
`pub(in crate::shell)`), `finish_symbol_draw` and `drop_sheet_file` (siblings are
`pub(super)`), `filter_rows_of_view` (body is a method call, not a sibling call),
and the multi-call bodies the sweep left alone (`selected_sheet_symbol`,
`steppable_selection`, `route_action`).

One conversion needed its gate made explicit: `bounding_boxes` forwarded to
`bounding_boxes::boxes`, but its only callers are tests
(`shell/view_action_tests.rs`), so the `pub use` is `#[cfg(test)]`, like
`bounding_hulls` from Papp-03. Without the gate the re-export itself warns as
unused in the bin build.

Verify (PC): check exit 0; warnings strictly below item 2 (bin target 51 -> 50,
the `bounding_boxes` never-used warning gone, nothing new); count stays 1586;
comments 0; action-audit exit 0. Full test: all targets pass
(bin 1509 passed, 0 failed, 51 ignored).

## canvas_spike (item 4)

Deleted `crates/app/src/bin/canvas_spike.rs` (311 lines, a development spike no
user reaches) and its `[[bin]]` entry in `crates/app/Cargo.toml` — the one
Cargo.toml change in this lane, for this item only. `git grep canvas_spike`
afterwards finds no code, script or manifest reference. Docs that named it were
updated in place, keeping their historical text and adding the deletion:
`docs/progress/canvas.md` (the build and headless-run commands it gave are
replaced by a deletion note), `docs/polish/audit-2.md`,
`docs/progress/lane-checks.md`, `docs/progress/v02-orchestrator.md` and
`progress.md`.

Verify (PC): check exit 0 with warnings identical to item 3; test count stays
1586 (the spike bin carried no tests); comments 0; action-audit exit 0.
Full test: all targets pass (bin 1509 passed, 0 failed, 51 ignored; the spike
bin's empty test target is gone from the run).

