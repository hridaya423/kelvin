# g-eng3 gardening lane

Branch `t3/g-eng3` from v02 `3edb42aef`. Packages in order: Pengine-10, Pengine-11, Pengine-12, Pengine-13, Pengine-03. One commit per package.

## Baseline

- PC, base `3edb42aef`: `cargo test -p kelvin-engine --lib -- --list` = 3522 tests.
- `cargo te` on base: 3483 passed, 1 failed, 38 ignored, in 1736.65s under load from other lanes. The failure is pre-existing on the base: `core::route_run_tests::fuzz_autoroute_adds_no_violation_and_repeats`. Baseline te log warnings: 34 `warning` lines.

## Pengine-10 (probes in core and ax, one copy_dir)

Decisions:

- `crates/engine/src/core/sch_save_as.rs` copy_dir left in place: its body differs (flat copy of files only, no recursion), package says leave one that differs.
- `crates/engine/src/ax/tests/profile.rs` deleted with its `mod profile;` line per package (C3 timing probe, no assert).
- Deleted tests birth commits checked (`git log --diff-filter=A -S<name>`): engine_time and parallel_cluster born in `bb1f9cc32` "Speed: the engine part of an edit command"; corpus_runs born in `236eee805` (autoroute fixes commit, but the test is an ignored manual corpus probe, not the pin for those fixes); route_steps born in `c996d5627`; a_profile_of_one_edit born in `9b529a3dd`. None names a failure of the test itself.
- `route_run_tests.rs` helpers `corpus_boards` and `copy_project` deleted with the corpus probe (only caller).
- Shared `copy_dir` added to `test_ref.rs` with the `edit_speed_tests.rs` body (skips `~*` and `*.lck`); the save/checks/inspection/altium/sync copies had identical effect on the corpus dirs.
- Strengthened: `item_replace_that_gives_pads_new_uuids_then_a_snap` and `item_replace_that_swaps_two_pad_uuids_then_a_snap` now call `check(&engine, "after the snap")` after the snap, as neighbours do.
- Verify on PC: `cargo check --workspace --all-targets` exit 0, no warning in a touched file (170 warning lines workspace-wide, all in untouched files); `cargo te` 3483 passed, 0 failed, 29 ignored (listed 3512, exactly 10 under the 3522 baseline: 9 ignored probes + `route_steps_are_well_formed`; the baseline's one failure, the autoroute fuzz test, passed here); `cargo xtask comments` 0 forbidden.
- Mutation for the strengthened tests: removed the `table.still_holds(board, &ids).is_some()` guard in `BoardLineage::items` (`crates/engine/src/core/lookup_carry.rs`); both tests failed ("the carried item table differs from a fresh one"); restored, both pass.

## Pengine-11 (ERC and DRC tests that repeat the corpus gates)

Gate runs first, per fixture, on the PC (base tree has Pengine-10 only):

- `cargo xtask erc-compare <fixture>` (corpus `qa/data/eeschema` + demos `.kicad_sch`, oracle = stored kicad-cli JSON): equal, exit 0, for issue9367; issue10926_1, issue12814, ERC_dynamic_power_symbol_test; issue19646 (1 pointer-order of 4 matched); erc_pin_not_connected_basic, issue7203, issue11926 (pointer-order-equal), issue10430, erc_directive_label_not_connected, issue23346; erc_multiple_pin_to_pin; all 9 NoConnect fixtures; issue6588; issue1768; netlists/multinetclasses; ground_pin_test_error/ok/mixed/no_ground_net/earth.
- `cargo xtask drc-compare <fixture>` (corpus `qa/data/pcbnew`, oracle = stored kicad-cli JSON): `boards: equal 1, different 0`, exit 0, for via_dangling, keepout_disallow, issue24924/keepout_self_exclude, keepout_no_clearance, incorrect_text_mirroring_drc, issue24340, issue24525, issue24355. None of these oracles contains a loosely compared type (connection_width, creepage, solder_mask_bridge, diff_pair_uncoupled, length_out_of_range, skew_out_of_range, too_many_vias).

Deleted (19 tests; gate assertion is exact equality with KiCad's markers, stronger than the tests' counts):

- ERC: erc_global_labels, erc_hierarchical_schematics, erc_bus_member_label_local_pins, erc_label_not_connected, erc_multiple_pin_to_pin, erc_no_connect, erc_stacking_pins, issue1768_shared_pin_different_nets, erc_marker_deduplication_multinetclasses, erc_ground_pin_comprehensive, erc_ground_pin_error_message.
- DRC: via_dangling_rule, keepout_disallow_vias_and_tracks, keepout_footprint_excludes_itself, keepout_no_clearance_inflation, incorrect_text_mirror, annular_overlap_issue24340, table_and_barcode_on_edge_cuts_issue24525, hole_clearance_issue24355.
- Helpers only those tests used: `main_type`, `keepout_board` in `pcb/drc/tests.rs`; trimmed its PCB_* imports to PCB_FIELD_T and dropped the mm_to_iu import.

Kept, against the package list, with reasons:

- `erc_ground_pin_toggle`: its IGNORE-to-0 assert checks severity configurability itself; neither the gate (`--severity-all` fixed) nor the kept `erc_ground_pins` covers it.
- `false_negative_regressions`: boards issue5750 and issue18878 carry `solder_mask_bridge`, which drc-compare compares loosely (items masked to a count); package rule keeps the test.

Strengthened: `solder_mask_bridge_single_error` now asserts exact counts `assert_eq!((single, all), (10, 25))` (was `all >= single`). Mutation: `reported_any_track |= first_is_track;` to `reported_any_track = false;` in `crates/engine/src/pcb/drc/solder_mask.rs` made single 25 and the test failed; restored, passes. (An earlier try at mutating `take_error_slot` had no effect and was reverted.)

Verify on PC: `cargo check --workspace --all-targets` exit 0, 170 warning lines (same total as after Pengine-10; none new in touched files); `cargo te` 3464 passed, 0 failed, 29 ignored (listed 3493, exactly 19 under 3512); `cargo xtask erc-compare` exit 0 (equal 360, pointer-order 61, known different 1, different 0); `cargo xtask drc-compare` exit 0 (301 equal, 0 different, 6 no oracle); `cargo xtask comments` 0 forbidden.

## Pengine-12 (router tests and dead router items)

- Deleted test `router/tests/meander.rs::meander_settings_default_settings` (C2 defaults) and the 36 unreferenced router items the package lists (each re-checked with `git grep -nw <name> -- crates xtask`: only its definition hit; `meandered_line` had the two definitions in the two placer files). Kept `toggle_corner_mode`, `start_dragging`, `clear_view_decorations` per package (orchestrator).
- Orphaned by the deletions and removed: `entry_marker` in `pns_itemset.rs` (only `filter_marker` called it); unused imports `CollisionSearchOptions`/`NodeId` and `CornerMode` in `pns_line/mod.rs`, `RouterIface` and `BTreeSet` in `pns_logger.rs`, `EdaColor`/`DebugDecorator`/`NodeId`/`World` in `pns_utils.rs`, `ANY_T` in `pns_via.rs`.
- Verify on PC: `cargo check --workspace --all-targets` exit 0, warning lines 170 with a warning set identical to after Pengine-11 (diff of sorted `^warning` lines empty); `cargo te` 3463 passed, 0 failed, 29 ignored (listed 3492, exactly 1 under 3493); `cargo xtask pns-regressions` exit 0 (`SUMMARY: 10/10 tests cases PASSED`, `STRICT SUMMARY: 10/10 commits equal the log`); `cargo xtask route-oracle` exit 0 (attempted 10, completed 10, failed 0); `cargo xtask comments` 0 forbidden. The import/entry_marker cleanup after the test run was compile-only; the final tree passes `cargo check --workspace --all-targets` with the same warning set.

## Pengine-13 (remaining dead items)

- Deleted the rule-editor second load path (`RuleConverter`, `generic_converter`, `via_style_converter`, `default_rule_converters`, `parse_rules`, `save_rules` in `pcb/drc/rule_editor/utils.rs`, reached only by its tests) and its 6 tests (`round_trip_via_style`, `round_trip_routing_width`, `save_rules_to_file`, `parse_rules_categories`, `factory_registration`, `factory_overwrite`); the leftover import line in `rule_editor/tests.rs` removed.
- Deleted the 22 importer items and 62 other items the package lists. Each re-checked with `git grep -nw <name> -- crates xtask` before deletion: only the definition hit (twice for `get_available_symbol_fields` and `has_differentials`, the two definitions the package lists). Audit after deletion: in all 60 touched files the set of defined `fn`/`type`/`struct`/`enum` names lost exactly the spec'd names and added none.
- Orphaned by the deletions and removed: `constraint_code_from_type` in `rule_editor/utils.rs` plus its unused imports there (`io`, `Path`, `ConstraintData`/`ConstraintKind`/`RoutingWidth`/`ViaStyle`/`ViaStyleType`, `RuleGenerationContext`, `Rule`/`parse_rules_text`, `DrcConstraintType`, `Board`, `atomic_write`); unused imports `B_CU`/`B_MASK` in `core/footprint_wizard/pads.rs`, `SimModel`/`Notation` in `sim/behavioral.rs`, `SettingsLoc` in `settings/settings_manager.rs`, `ki_round`/`V2` in `import/altium/parser_utils.rs`, `Transform` in `import/altium/sch_loader.rs`, `Box2D` in `import_gfx/dxf.rs`; the unread `layer_name_map` field of `PadsLayerMapper` (`import/pads/layer_mapper.rs`) with the map-building code in its constructor and the `BTreeMap` import.
- Two deleter slips found and fixed by hand, verified by the audit above: `spacing_table_m` (array type signature) and `extract_expressions` (`'}'` char literal in its body).
- Verify on PC: `cargo check --workspace --all-targets` exit 0; warning diff against after-Pengine-12 shows no new warning (the only change is the pre-existing dead `custom` method now reported alone after `set_pin_names`/`npth_round_pad` were deleted; engine lib warnings 37 to 36, lib-test 15 to 14); `cargo te` 3457 passed, 0 failed, 29 ignored (listed 3486, exactly 6 under 3492); `cargo xtask rule-editor`, `action-audit`, `settings`, `properties-check` all exit 0 (rule-editor summary: `as loaded: same 50, different 4; every rule edited: same 43, different 11; Kelvin, as loaded: same 54, different 0`); `cargo xtask comments` 0 forbidden. The orphan cleanup after the test run was compile-only; the final tree passes `cargo check --workspace --all-targets`.

## Pengine-03 (C-library style helpers)

- Pending.
