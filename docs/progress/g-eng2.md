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
- Pengine-08/09: recon done, not edited. 08 needs import-compare runs first.
- Disk rule (orchestrator, mid-lane): start builds/gates only at >=25 GB free on PC C.
