# g-checks progress

Lane g-checks: five xtask checks (test-bar, dead-pub, file-size, dup-fn, swallow), the font_oracle move, the theme source-scan move, generator ignore labels, seeded allow lists last after merging v02 (a7bb56e12, the g-scaf-rest merge; the six file-size lengths it moved were refreshed after that merge).

## Commits

- 993dcd87b garden test-bar: xtask/src/test_bar.rs + xtask/checks/test-bar.txt + main arm
- 0e465d2c8 garden file-size: xtask/src/file_size.rs + list + arm
- 381ad0dd7 garden swallow: xtask/src/swallow.rs + list + arm
- 1632dd829 garden dead-pub: xtask/src/dead_pub.rs + list + arm
- ce4f13594 garden dup-fn: xtask/src/dup_fn.rs + list + arm
- f2c90e721 garden font-oracle: move crates/engine/tests/font_oracle.rs to xtask/src/font_oracle.rs as the font-oracle gate through crate::kicad_cli::command(); entry removed from SOURCES_THAT_NAME_THE_PROGRAM
- 10ef19055 garden theme-check: theme source scans move to xtask theme-check; app generator and measurement ignores labelled "generator: cargo test -p kelvin-app --bin kelvin-app <name> -- --ignored"
- c000ffb26 merge v02 (fa7ebcfb5), acdb5c9ff merge v02 (a7bb56e12, g-scaf-rest); after the second merge the five checks re-ran clean except file-size (6 lengths moved), refreshed in the seed commit
- dead-pub inner allow(dead_code) fix commit, then the seeded lists and doc lines commit

## Mutation lines (one per check; each broke its unit tests, restored after)

- test-bar: `body.contains("assert")` to `body.contains("assert_never_matches")` in has_proof_token (xtask/src/test_bar.rs) — 7 test_bar tests failed.
- dead-pub: `if uses == 0` to `if uses == 0 || uses > 0` in evaluate (xtask/src/dead_pub.rs) — a_used_pub_item_passes failed.
- file-size: `*lines > limit && *lines > allowed` to `*lines > limit && *lines < allowed` (xtask/src/file_size.rs) — a_listed_file_that_grew_fails and a_listed_file_that_shrank_fails failed.
- dup-fn: `function.body_lines < MIN_BODY_LINES` to `function.body_lines <= MIN_BODY_LINES` (xtask/src/dup_fn.rs) — copied_bodies_with_other_parameter_names_fail failed.
- swallow: `if is_silencer(cleaned, at)` to `if is_silencer(cleaned, at) && total > 1000` in silencer_count (xtask/src/swallow.rs) — a_silencer_fails and a_listed_silencer_at_its_count_passes_and_growth_fails failed.

Run together on the PC with all five mutations applied: 70 passed, 13 failed (every failure in the five new test modules); restored from backups and green again after.

## Allow lists (seeded from the merged tree, first run)

- test-bar: 225 entries. By kind: prints 145 keys share merged reasons (5 tests carry two kinds), drive-letter literals 48, sleeps 18, no-assert 12 (2 of them ignored measurement programs), early returns 7, bare ignores 0 after the generator labels.
- dead-pub: 344 entries (339 pub items + 5 allow attributes). 40 unwired KiCad ports with the mandated `unwired KiCad port: <KiCad caller>` reason (from docs/progress/g-eng2.md, g-eng3.md unwired lists, ~/kelvin-build/gardening/reviews/g-eng3-o10.md and decisions.md O10, callers verified against ~/kelvin-ref/kicad), 279 generic kept reasons, 7 send_input desktop test-driver helpers, 9 named keeps (rulings O2/O3, confirm.rs ports, CLI schema surface), 5 allow attributes, 2 renderer scaffolding.
- file-size: 33 entries (path + present length).
- dup-fn: 213 pairs.
- swallow: 58 entries (per-file silencer counts and dropped-call counts).

Each list may only shrink: a stale entry fails its check ("remove the stale entry"), a ratchet number that no longer matches fails with "lower the entry to N".

## Moves: before and after output

font_oracle (engine test to xtask gate):

- Before (`cargo test -p kelvin-engine --test font_oracle -- --nocapture` on the PC): `stroke font, board gerber: 7441 segments compared, maximum coordinate difference 0 nm`; `stroke font, schematic svg: 4841 segments compared, maximum coordinate difference 0 x100 nm`; `outline fonts: worst boundary distance 0 nm`; 3 passed.
- After (`cargo xtask font-oracle`): identical three lines, exit 0. `cargo xtask kicad-cli-check` exit 0 with 0 places.

Theme source scans (crates/app/src/theme/tests.rs to `cargo xtask theme-check`):

- Before: 19 tests in theme/tests.rs (18 run + 1 ignored cold-theme test).
- After: theme-check exits 0 with 0 problems on the same sources and the same two budget files (crates/app/src/theme/grid_budget.txt, frame_touch_budget.txt, read by include_str from xtask). The app keeps 6 theme tests (5 run + 1 ignored): a_length_shows_kicad_decimals_for_its_unit, every_motion_token_settles_inside_200_ms_without_overshoot, the_default_fade_of_every_mounted_element_and_dialog_runs_on_the_motion_tokens, pull_request_strips_draw_sheets_in_the_app_colours, guides_and_their_labels_read_against_their_ground_in_both_themes, the_cold_theme_tells_a_pressed_control_from_an_active_one (ignored). Those need app internals (shell::model lengths, theme motion tokens, rune defaults, app sheet colours, Appearance colours), so they stay as ordinary tests in the app. code_after_a_test_module_is_still_checked moved with its helper into xtask/src/theme_scan.rs as a unit test.
- App bin test count: 1561 before (1548 + 13 moved), 1548 after (`cargo test -p kelvin-app --bin kelvin-app -- --list | grep -c ": test$"` = 1548); theme::tests run: 5 passed, 1 ignored.

Generators that stay (need kelvin-app internals; xtask may not import kelvin-app): the four menu_reach_tests writers, interactive_bench, the six edit_counts_tests measurements, the four export_frame_tests, the two snap_drag_tests and the two chooser_search_tests timings (19 ignores total). Each now reads `#[ignore = "generator: cargo test -p kelvin-app --bin kelvin-app <name> -- --ignored..."]` keeping its old reason after the command. Docs that run them by name (`git grep` in docs/) still name the same cargo test commands, so no doc command changed; no doc instructs running the moved theme scans by name.

## Verify (final tree, PC, C:/kelvin-build/target-v02-g-checks)

- cargo xtask test-bar: 0 problems, exit 0. dead-pub: 0, file-size: 0, dup-fn: 0, swallow: 0.
- cargo xtask comments: 0 forbidden. kicad-cli-check: 0 places. network-check: 0 attempts, guard active (after cargo test -p kelvin-engine --lib a_request_under_tests_is_refused_and_recorded).
- cargo xtask theme-check: 0 problems. cargo xtask font-oracle: exit 0, numbers identical to before.
- cargo check --workspace --all-targets: exit 0 (one earlier run failed compiling arboard and rune-motion; the rerun passed, a transient).
- cargo test -p xtask: 84 passed, 0 failed (before: 52 passed). New tests: test_bar 8, file_size 5, swallow 7, dead_pub 5, dup_fn 6, theme_scan 1.
- cargo test -p kelvin-app --bin kelvin-app theme::tests: 5 passed, 1 ignored.

Oracle test note: in two full xtask runs under heavy PC load, 7 pre-existing oracle_run tests failed (harness tests that spawn dying oracle children); each passes alone (a_stored_oracle_is_published_only re-run: 1 passed) and the final full run passed all 84. Not caused by this lane's changes; recorded here as observed.

dup-fn bug found and fixed on the way: normalised_body used to step by zero on a non-ASCII alphabetic character in a function body (the real tree wedged it); the step now advances by the whole character, with a regression unit test (a_body_with_a_non_ascii_letter_is_scanned).

## Review fixes (Sonnet review, commit 6694eb6e6, reseed on merged v02 fbc72a129)

- Docs: theme-check and font-oracle named in lanes rule 42 (with the blank line before it) and in AGENTS.md Code rules; perf-lanes frame-touch census names `cargo xtask theme-check`; rule 29b no longer exempts tests/font_oracle.rs.
- test-bar: attribute lines above #[test] are read (a bare #[ignore] or #[should_panic] there counts) and #[should_panic(expected = ...)] counts as should_panic. Mutation lines: `let above = attribute_lines_above(source, at);` replaced with `let above = String::new();` and the `#[should_panic(` alternative removed — a_bare_ignore_above_the_test_attribute_fails and a_should_panic_above_or_with_an_expected_message_passes failed; restored. The first full run after restoring caught a real bug in the scan (an attribute at the very start of a file returned an empty span); fixed to return source[start..at] regardless of position, both tests then pass unmutated and fail under the mutation again (8 passed, 2 failed mutated; 10 passed restored).
- dead-pub: an allow entry now ratchets the exact count of allow attributes per file ("an entry covers exactly the number listed for its file"); the five allow entries carry count 1. Mutation: `listed != Some(*present)` to `listed.is_none()` — an_allow_attribute_fails_without_an_entry failed; restored.
- swallow: call names match as whole words followed by ( (saved( and create_dir_all( no longer count). Mutation: `after.starts_with('(')` to `true` — a_call_name_inside_a_longer_word_does_not_count failed; restored. Whole-word matching dropped 15 files' counts to zero (entries removed) and lowered 7; the swallow list is now 43 entries.
- dead-pub.txt: 43 further entries carry unwired KiCad port reasons with verified KiCad callers (construction_manager, paths design blocks, all 14 symbol_import_manager entries, validators.rs both entries, all 12 rule-editor validators, clipboard get_utf8/get_tabular_data/save_tabular_data, start_wizard finish_privacy, jobs resolve_layers, print plan/board/sch/printer list, legacy hotkey import).
- Reseed on merged v02 (both scaffold lanes in): test-bar, dead-pub, dup-fn, theme-check, comments and kicad-cli-check clean unchanged; file-size three lengths refreshed (pcb_tests 2323, symbol_edit/tests 1044, tests_zone_filler 1362); swallow refreshed as above.
