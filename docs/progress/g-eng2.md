# g-eng2 gardening progress

Lane g-eng2, packages Pengine-05, 06, 07, 08, 09 from ~/kelvin-build/gardening/engine.md.
Branch t3/g-eng2 from 4604e330b (no base merge named in task). Builds on PC via pc-sh g-eng2.

## Decisions

- Pengine-05: `on_board_item_removed` also used by kept-listed test
  `removing_an_item_clears_the_snap_only_when_the_item_is_involved` (same birth commit
  4296b9f38, feature not fix). Package intent (item dead, no production caller) requires
  deleting that sibling test + `snapped_on` helper too. Deleted, flagged for reviewer.
  `get_tooltip` kept per package (only deleted test + deleted `get_button_tooltip` used it).
- Pengine-07: `self_intersecting_closed_last_first_not_false_positive` twin is
  `self_intersecting_closed_triangle`: different points (square vs triangle), same property
  and assert. Deleted as packaged (C4).
- Pengine-09: of date_performance/date_formatting_mixed/thread_safety/memory_management/
  real_world_performance, keep integration `memory_management` (exact asserts: 4950 sum,
  1000 exact evals). thread_safety deleted per package reason (starts no thread) though it
  asserts exact per-instance values; reviewer may flip.

## Status

- Baseline (4604e330b): engine tests 3662 (`cargo test -p kelvin-engine -- --list`).
- Pengine-05 done: 20 tests deleted (19 packaged + sibling
  `removing_an_item_clears_the_snap_only_when_the_item_is_involved`), 15 items deleted
  (grid_helper: involves_item, get_visible_grid, full_reset, clear_skip_point,
  set_mask_flag, clear_mask_flag, get_snapped_point, clear_anchors, align_for;
  pcb_grid_helper: on_board_item_removed; tool_action: is_activation, is_notification,
  check_toolbar_state, get_menu_item, get_button_tooltip), snapped_on helper,
  2 unused imports. Verify on PC: check
  workspace finished 0 errors, 0 warnings in touched files; list 3642 (3662-20);
  cargo te 3464 passed 0 failed 38 ignored; xtask comments exit 0; action-audit exit 0;
  kelvin-app tests all pass (1996+21+5+1 passed, 0 failed).
- Pengine-06 done: deleted sch/clipboard_export_tests.rs (15) and
  sch/symbol_clipboard_export_tests.rs (13) + mod lines; deleted 8 clipboard_tests
  (dual_buffer x4, bitmap_size x2, zoom_factor, page_size) + helpers alpha, recovered,
  bitmap_size, close (close served only deleted tests). 36 tests, 511 lines. Verify:
  workspace check 0 errors, warnings 174 (same as Pengine-05, none new); list 3606;
  cargo te 3428 passed 0 failed 38 ignored; comments exit 0.
- Pengine-07 done: 23 tests deleted (inline C2 x6, geom/tests C2 x7, rect-corner dup
  file+mod, queries twin, triangulation C3 x4, intercepts x2, map_angles x2); 36 items
  deleted (33 packaged unique + intercepts_positive_x/intercepts_negative_x + map_angles;
  is_last_polygon x2 counted once in 33). Twin diff: closed_triangle vs square, same
  property/assert. Orphaned imports fixed (box2 angles+rotate_point, box2_minmax
  box2i_safe_pos_size+V2L, geometry_utils V2D). `arctan` string in app simulator
  catalog is not a caller. Verify: workspace check 174 warnings (baseline), list 3583
  (3606-23), cargo te 3405 passed 0 failed, comments exit 0, kernel-diff 159 boards
  0 different, zones-compare 159 boards/6769 zones equal, drc-compare 301 equal
  0 different, roundtrip 767 identical / 351 legacy / 1 known (fakeboard).
- Pengine-08 done: gates before edits: allegro 15/15, gedaleptoneda 6/6, eagle 6/8
  (FAIL SparkFun-GPS.lbr.sym, user-layers-test.lbr.sym), fabmaster 4/4. Deleted 67 tests:
  allegro tests.rs 28 (kept 5 settings tests; helpers board_path/load/all_board_files/
  CachedBoards/cached kept for registry; cached_boards/outline_segments deleted),
  tests_alg.rs whole file (8) + mod, geda_pcb 15 (+footprint/vias helpers), geda sch 4,
  altium sheet_name_slash_sanitization, eagle 5 (+check_footprint helper; fixtures are
  gate-equal boards/fp-libs, sym FAILs untouched), fabmaster all 6 (file+mod deleted).
  Deleted production item load_board_from_data (definition-only). KEPT registry test
  every_registered_board_with_a_board_file...: its refused v13 board is not in the gate,
  so the package condition fails. Flagged nuances: cached_library_footprints asserts
  importer-internal cache length (fixture gate-equal, deleted per package);
  footprint_names_have_no_urn_suffix also asserted no stray .kicad_dru (deleted per
  package condition, fixture gate-equal). Verify: check 174 warnings, list 3516
  (3583-67), cargo te 3338 passed, comments exit 0, gates after: identical numbers.
- Pengine-09 done: 27 tests deleted (trace timing probe + whole mod, calc/units all 5 +
  whole mod, standard_lists 2, board_class 2, page_info 1, title_block 2, json_schema
  the_pcm_schemas_load, advanced_entries 89-table, paths demos, manager unix twin of
  cannot_be_read, layer_id identifiers, sim param_count, barcode_dialog_edit_flow,
  date_performance/date_formatting_mixed, thread_safety/real_world_performance,
  refdes thread_safety/caching, teardrop uuid stability). Kept integration
  memory_management (exact asserts). Fixed orphaned ModelType import. Verify: check
  174 warnings, PC list 3490 (3516-26; unix twin never listed on Windows, so PC delta
  is 26 of 27), cargo te 3317 passed, touched integration binaries 21 passed, comments 0.
- Final: roundtrip already run after Pengine-07 (767/351/1); 08/09 touch no save/load
  production code except dead load_board_from_data removal.
- Disk rule (orchestrator, mid-lane): start builds/gates only at >=25 GB free on PC C.
