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

- New `crates/engine/src/ctext.rs` (`pub(crate) mod ctext` in `lib.rs`) owns the one copy of each helper: `is_c_space` (C whitespace), `is_dsn_space` (space, LF, CR, TAB, NUL), `eq_ignore_case` (Unicode `to_lowercase` equality, as every copy did), `cmp_no_case`, `has_text_vars`, `ki_round`, `to_v2i`, `user_layer`, `mils`, `iu_to_mils`. Every listed copy deleted; call sites keep their local names through an alias `use` placed where the copy stood. Bodies byte-identical modulo parameter names (verified per group before merging).
- Delegating wrappers kept where a user sits in a file the package does not list, so no unlisted file changed: `is_space` in `import_gfx/nanosvg/scalar.rs` (used by `nanosvg/xml.rs`), `is_space` in `sch/legacy_lib/helpers.rs` (used by `import/kicad_legacy/schematic.rs`), `iu_to_mils` in `sch/legacy_lib/write.rs` (re-exported to `import/kicad_legacy/schematic_write.rs`) and in `import/eagle/sch_io_eagle.rs` (used by `import/geda/sch_post.rs`), `cmp_no_case` in `pcb/footprint_variant.rs` (used by the api crate and engine) and in `jobs/bom_strings.rs` (used by `jobs/bom_model.rs`). The `pub(super) fn mils` in `import/kicad_legacy/schematic.rs` became a `pub(super) use crate::ctext::mils;` (used by `schematic_symbol.rs`). `sch/legacy_lib/mod.rs` no longer imports `is_space` from helpers; it aliases `ctext::is_c_space` directly.
- Not merged (not in the package list, left as found): the `is_c_space` copy in `sim/spice_value.rs` and the `has_text_vars` copy in `core/sch_back_annotate.rs`.
- Dead items: `contrast_ratio` (`settings/color4d.rs`) deleted — O10 check below found no KiCad caller. `cur_source`, `need_bar`, `saturate` first deleted, then restored under O10 (see kept list); final tree keeps them.
- Orphaned imports removed after the merge: `clamp_to_i32` in `plot/pdf.rs`, `plot/ps.rs`, `plot/dxf.rs`; `IU_PER_MILS` in `sch/legacy_lib/write.rs`; `mils_to_iu` in `sch/legacy_lib/mod.rs`, `sch/legacy_lib/items.rs`, `import/pads/sch_load_items.rs`, `import/pads/sch_schematic_builder.rs`.
- Verify on PC: `cargo check --workspace --all-targets` exit 0; warning diff against after-Pengine-13 shows no new warning kind (engine lib 36 warnings, lib-test 14, same as after Pengine-13); `cargo te` 3457 passed, 0 failed, 29 ignored (listed 3486, unchanged — Pengine-03 deletes no test); `cargo xtask roundtrip` byte-identical 767, legacy format 351, failed 1 (`qa/data/pcbnew/plugins/fakeboard.kicad_pcb`: NoRootList at byte 0 — the known failure; gate exit 1 for it alone); `cargo xtask netlist-compare` exit 0 (0 different); `cargo xtask legacy-lib-compare` and `specctra-compare` exit 0; `cargo xtask comments` 0 forbidden. `import-compare`: allegro 15/15, fabmaster 4/4, pcad 1/1, pads 35/35, cadstar 6/6 equal; eagle equal 6 of 8, exit 1 — the 2 symbol libraries (`SparkFun-GPS.lbr.sym`, `user-layers-test.lbr.sym`) differ only in line endings (CRLF vs LF; content identical under `diff --strip-trailing-cr`). Proven pre-existing: with the Pengine-03 changes stashed, the Pengine-13 tree gives the identical eagle result (6 of 8, same 2 FAILs).

## O10 checks (unwired KiCad ports)

Checked each Pengine-03 dead candidate against KiCad 10.0.8 source in `D:/kelvin/ref/kicad` (qa/ excluded), by its KiCad name:

- `cur_source` (`libeval/dsn.rs`, KiCad `DSNLEXER::CurSource`, `include/dsnlexer.h:465`): KiCad callers in `common/dsnlexer.cpp` (error paths, e.g. lines 345, 353, 734) and `common/embedded_files.cpp:423`. Kept.
- `need_bar` (`pcb/lexer.rs`, KiCad `DSNLEXER::NeedBAR`, `common/dsnlexer.cpp:396`, declared `include/dsnlexer.h:400`): KiCad caller `common/embedded_files.cpp:484`. Kept.
- `saturate` (`settings/color4d.rs`, KiCad `COLOR4D::Saturate`, `common/gal/color4d.cpp:517`): KiCad callers `pcbnew/router/router_preview_item.cpp:572` (router preview) and `common/widgets/wx_aui_art_providers.cpp:189`. Kept.
- `contrast_ratio` (`settings/color4d.rs`, KiCad `COLOR4D::ContrastRatio`, `common/gal/color4d.cpp:644`): no KiCad caller outside its definition and declaration. Deleted.
- Pengine-10 retrospective: every item deleted there was test code (the timing probes, `a_profile_of_one_edit` with its `ms`/`apply`/`middle_track` helpers, `corpus_runs_keep_existing_copper_and_print_a_digest` with `corpus_boards`/`copy_project`, `route_steps_are_well_formed`, and the six `copy_dir` test copies merged into `test_ref`). No non-test KiCad port was deleted, so nothing to restore.

### unwired KiCad ports kept

- `cur_source` (`crates/engine/src/libeval/dsn.rs`): KiCad `DSNLEXER::CurSource` (`include/dsnlexer.h:465`), called from `common/dsnlexer.cpp` error paths and `common/embedded_files.cpp:423`.
- `need_bar` (`crates/engine/src/pcb/lexer.rs`): KiCad `DSNLEXER::NeedBAR` (`common/dsnlexer.cpp:396`), called from `common/embedded_files.cpp:484`.
- `saturate` (`crates/engine/src/settings/color4d.rs`): KiCad `COLOR4D::Saturate` (`common/gal/color4d.cpp:517`), called from `pcbnew/router/router_preview_item.cpp:572` and `common/widgets/wx_aui_art_providers.cpp:189`.

### Review fixes (Sonnet review, `gardening/reviews/g-eng3-o10.md`)

Restored byte-identical from each package's parent (verified: 19 files identical to parent; 4 mixed files differ only by the stay-deleted items `get_error`, `variant_mut`, `format_cvpcb_netlist`, `get_base_param`; `route_run_tests.rs` differs only by the new sweep ignore reason). One commit `garden g-eng3 review fixes` on top of `1e32659b8`.

- `route_steps_are_well_formed` (test, `core/route_tests.rs`): guards the MCP `route.*` tool names; `crates/cli/src/session.rs:294` registers `ROUTE_STEPS` as MCP tools.
- `corpus_runs_keep_existing_copper_and_print_a_digest` (ignored sweep, `core/route_run_tests.rs`, with `corpus_boards`/`copy_project`): no KiCad caller and no gate repeats its asserts; ignore reason now `sweep: ROUTE_BOARDS=<comma list of board files> cargo test -p kelvin-engine --lib corpus_runs_keep_existing_copper_and_print_a_digest -- --ignored`.
- `enable_router_dump` (`router/pns_router/mod.rs`): KiCad `ROUTER::EnableRouterDump`, caller `pns_router.cpp:68-70` (logger creation in `ROUTER::ROUTER()`).
- `get_events` (`router/pns_logger.rs`): KiCad `LOGGER::GetEvents`, caller `router_tool.cpp:697-711,757` (`saveRouterDebugLog`).
- `format_log_file_as_string` (`router/pns_logger.rs`): KiCad `LOGGER::FormatLogFileAsString`, caller `router_tool.cpp:755`.
- `meander_settings_default_settings` (test, `router/tests/meander.rs`): values from KiCad's `MEANDER_SETTINGS` constructor.
- `SchIoDatabase::get_available_symbol_fields` (`database/sch_io_database.rs`): KiCad `SCH_IO_DATABASE::GetAvailableSymbolFields`, caller `symbol_library_adapter.cpp:370`.
- `SchIoHttpLib::get_available_symbol_fields` (`http_lib/sch_io_http_lib.rs`): KiCad `SCH_IO_HTTP_LIB::GetAvailableSymbolFields`, caller `symbol_library_adapter.cpp:370`.
- `peek_u32` (`import/altium/binary_parser.rs`): KiCad `ALTIUM_BINARY_PARSER::Peek<uint32_t>`, caller `altium_parser_pcb.cpp:1535`.
- `get_number_of_steps_for_reporting` (`import/cadstar/archive.rs`): KiCad `CADSTAR_ARCHIVE_PARSER::GetNumberOfStepsForReporting`, callers `cadstar_pcb_archive_parser.cpp:48`, `cadstar_sch_archive_parser.cpp:48`.
- `set_deferred_f64`, `set_deferred_string` (`libeval/value.rs`): KiCad `VALUE::SetDeferredEval`, callers `pcbexpr_functions.cpp:106,332,408`.
- `item_exists` (`pcb/connectivity/algo.rs`): KiCad `CN_CONNECTIVITY_ALGO::ItemExists`, caller `connectivity_data.cpp:309`.
- `clear_ratsnest` (`pcb/connectivity/mod.rs`): KiCad `CONNECTIVITY_DATA::ClearRatsnest`, callers `board_commit.cpp:587`, `zone_filler.cpp:501`, `specctra_import.cpp:607`, `drc_cache_generator.cpp:312`.
- `ratsnest_for_net` (`pcb/connectivity/mod.rs`): KiCad `GetRatsnestForNet`, callers `router_tool.cpp:582,1853`, `search_handlers.cpp:567`.
- `sort_by_fpid` (`pcb/netlist_reader/mod.rs`): KiCad `NETLIST::SortByFPID`, caller `pcbnew/netlist_reader/netlist.cpp:180`.
- `Pad::is_entered` (`pcb/pad.rs`): KiCad `PAD::IsEntered`, callers `pcb_shape.cpp:624,1090`.
- `FootprintVariant::has_field_value` (`pcb/variants/mod.rs`): KiCad `HasFieldValue`, callers `footprint.cpp:1434`, `pcb_field.cpp:146`, `board_netlist_updater.cpp:1578`.
- `folder_has_files` (`project/create.rs`): KiCad `wxDir::HasFiles` in `newProjectDirectory`, caller `kicad_manager_control.cpp:132`.
- `remove_layer_pair` (`project/layer_pairs.rs`): KiCad `LAYER_PAIR_SETTINGS::RemoveLayerPair`, caller `sel_layer.cpp:436`.
- `ProjectTemplate::html_file` (`project/template.rs`): KiCad `PROJECT_TEMPLATE::GetHtmlFile`, callers `kicad_manager_control.cpp:251,370`, `dialog_template_selector.cpp:322,355`.
- `any_footprints_linked` (`sch/cvpcb/netlist.rs`): KiCad `NETLIST::AnyFootprintsLinked`, caller `cvpcb/readwrite_dlgs.cpp:101`.
- `Sheet::root_instance` (`sch/sheet.rs`): KiCad `SCH_SHEET::GetRootInstance`, caller `sch_io_kicad_sexpr.cpp:529`.
- `Sheet::has_differentials` (`sch/variants/sheet.rs`): KiCad `SCH_SHEET_VARIANT::HasDifferentials`, caller `sch_io_kicad_sexpr.cpp:966`.
- `Symbol::has_differentials` (`sch/variants/symbol.rs`): KiCad `SCH_SYMBOL_VARIANT::HasDifferentials`, caller `sch_io_kicad_sexpr.cpp:1223`.
- `Symbol::set_value_field_text` (`sch/variants/symbol.rs`): KiCad `SCH_SYMBOL::SetValueFieldText`, callers `sch_symbol.cpp:704,1461`.
- `path_for_settings_file` (`settings/settings_manager.rs`): KiCad `SETTINGS_MANAGER::GetPathForSettingsFile`, callers `settings_manager.cpp:121,136`, `pgm_base.cpp:656`, `kicad_manager_frame.cpp:1019,1159`.
- `get_migrated_color_settings` (`settings/settings_manager.rs`): KiCad `GetMigratedColorSettings`, callers `eeschema_settings.cpp:886`, `pcbnew_settings.cpp:570`, `gerbview_settings.cpp:152`.
- `SimModel::create_with_base` (`sim/model.rs`): KiCad `SIM_MODEL::Create(base, pins, reporter)`, caller `sim_lib_mgr.cpp:189`.
- `exclude_item`, the `Flashing` enum, the rule-editor second load path, `get_error`, `variant_mut`, `format_cvpcb_netlist`, `get_base_param` and every other deleted item stay deleted.

Mutation checks (each restored test, one line, restored after):

- `ki_round_negative_half_goes_away_from_zero` (new pin in `ctext.rs`): `-0.5` to `-0.4` in `ki_round` — failed (`-2` vs `-3`); restored, passes.
- `meander_settings_default_settings`: `corner_radius_percentage: 80` to `79` in `MeanderSettings::default` — failed (79 vs 80); restored, passes.
- `route_steps_are_well_formed`: first `ROUTE_STEPS` name `route.start` to `start` — failed; restored, passes.
- `corpus_runs_keep_existing_copper_and_print_a_digest` (run ignored with `ROUTE_BOARDS=.../demos/pic_programmer/pic_programmer.kicad_pcb ROUTE_NETS=6`): skipping `apply(commit, routed.changes)` in `keep()` (`core/pcb_route_auto.rs`) — failed (routed 24 claimed, open 26 -> 26); restored, passes (DIGEST printed, test ok).

Verify on PC (final tree): `cargo check --workspace --all-targets` exit 0 (169 warning lines; diff against after-Pengine-03 shows only the summary count lines, lib 36 and lib-test 14 warnings unchanged); `cargo te` 3460 passed, 0 failed, 30 ignored (listed 3490: the 3 restored/pin tests plus the restored ignored sweep over the 3486 after Pengine-13); `cargo ti` exit 0 (148 passed, 0 failed across 20 test binaries); `cargo xtask pns-regressions` exit 0 (`SUMMARY: 10/10 tests cases PASSED`, `STRICT SUMMARY: 10/10 commits equal the log`); `cargo xtask comments` 0 forbidden.
