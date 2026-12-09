# test-cut tc-eng2 (engine2 lane, 350 actions)

Branch `t3/tc-eng2` from v02 (`10e46f52c`). Crate: kelvin-engine. Product code untouched: only `#[cfg(test)]` modules and test files changed, plus two `xtask/checks/*.txt` entry updates. No `Cargo.toml` touched.

## Counts

- Lane actions: 350 = 39 NUKE + 301 MERGE + 10 SLOW-TIER.
- Applied: 37 NUKE, 299 MERGE members into 58 table tests, 10 SLOW-TIER.
- Tests (`cargo test -p kelvin-engine -- --list | grep -c ': test$'`, on the PC): before 3469, after 3186, fall 283.
  - Fall reconciliation from the before/after lists (comm): 340 names removed, 57 names added.
    - NUKE actions removed 42 listed tests: 37 actions, the `tests_odbc_files` macro-template action removes 7 generated tests (+6), and the kprobe test is not in the default-feature list (feature `mem-probe` off) (-1).
    - MERGE: 298 member names removed, 57 group names added; the `sheet_name_derivation` group keeps a member's name as the group name.
  - Formula check: 37 nukes + (299 members - 58 groups) - 2 rescues = 276, plus 6 macro-generated ODBC tests, plus 1 name retained by the sheet_name_derivation group, minus 1 kprobe test absent from the default-feature list = 283.
- Suite after: `cargo test -p kelvin-engine` = 3010 passed, 3 failed, 38 ignored, finished in 1603.97 s. The 3 failures are `vcs` git tests that pass alone in 2.40 s (load flake under the full parallel suite; rerun alone per the package rule). 38 ignored includes the 10 new release-run tests.
- Base workspace check before edits: `EXIT:0`. After edits: `cargo check --workspace --all-targets` clean, and `cargo check -p kelvin-engine --features mem-probe --all-targets` clean (the kprobe test removal compiles under its feature too).
- xtask checks on the PC, all 0 problems: `test-bar` (3 stale entries for deleted/merged tests removed), `file-size` (symbol_edit/tests.rs 1044 -> 1033, rule_editor/tests.rs 1240 -> 1127), `dup-fn`, `dead-pub`, `swallow`, `comments`.
- Test-only helpers removed with their tests: `kprobe` test module (`held_block`), the `a_field_mapped_description_is_the_symbol_description(driver)` helper in `tests_odbc_files.rs`, the whole `#[cfg(test)]` module in `geom/clipper/ael_blocks.rs` (`Rng`, `check`, `follow_a_vec` had no remaining test), the empty test module in `core/symbol_edit/files.rs`, and the unused imports the compiler named in the six files it flagged.

## Rescued NUKEs (2 kept, with reasons)

- `core/tests.rs::the_font_property_offers_the_stroke_font_first_and_stores_the_face_that_the_font_module_finds` — the exact Font choice order (Default Font, KiCad Font) and the stored face are asserted here and nowhere else; the wide final assert does not weaken those exact asserts.
- `import/easyeda/svg_picture_tests.rs::an_image_transform_lists_its_commands_from_the_last_to_the_first` — the verdict's duplicate is wrong: the sheet turn/mirror test calls `mirror_horizontally`/`rotate_clockwise` directly and never `parse_image_transform`; reverse command order is pinned only here with exact expected values.

## Merges kept apart (2 tests, one group)

- `libeval_numeric_stack_limits` has one member in `libeval/tests.rs` (`numeric_input_past_the_parser_stack_follows_the_lemon_parser`) and one in `libeval/tests_nesting.rs` (`the_numeric_evaluator_stops_at_the_stack_depth_of_the_generated_parser`). Different files and different setup (parser stack vs evaluator nesting); a one-case table in each file gains nothing, so both stay as they are.

## Merge shape

Each group is one test named after the group, holding a `cases` table of `(old_test_name, fn())` pairs whose bodies are the original test bodies verbatim (verified byte-for-byte against the base for all 301 members, minus the 2 kept apart). A failure re-panics with `{label}: {message}`, so the failing case is named. SLOW-TIER tests gained `#[ignore = "release: ..."]` and nothing else.

## Mutations (one-line product breaks, merged test failed with the case label, then restored)

- `geom/seg.rs` `Seg::intersect`: `Some(ip)` -> `Some(V2::new(ip.x + 1, ip.y))` — `seg_intersect_cases` failed, label `intersect_large_coordinates`.
- `geom/roundrect.rs` `transform_to_polygon`: `max_error_in / 5` -> `max_error_in * 5` — `roundrect_cases` failed (first case).
- `geom/shape_nearest_points.rs` `ShapeRef::nearest_points`: swap `pt_this`/`pt_other` in the single-shape dispatch — `nearest_points_cases` failed (circle_to_circle_separate values swapped).
- `pcb/drc/rule_editor/rule_loader.rs` `load_with`: insert `entries.clear();` after `load_rule` — `rule_editor_loader` failed, label `rule_loader_via_style_from_text`. (An earlier candidate, inverting the `(version` prepend gate, still passed and was discarded.)
- `import/geda/sch.rs` `load_schematic_file`: `file.len() == 0` -> `file.len() != 0` — `geda_minimal` failed (first case).

## Notes

- Disk: 71 GB free on C at start (over the then-25 GB brief floor); later builds ran under the relay's 11 GB floor update.
- The first full-suite run's output was lost to a held pipe (a grandchild kept stdout open); the suite was rerun with output to a log file on the PC, which is the run reported above.
- Gates that read product output (roundtrip, oracles) are unaffected: no product code changed.
