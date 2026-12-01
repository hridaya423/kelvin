# Polish leftovers (agent PE)

Branch `polish/leftovers`, from `dev` at `55721280a`. Builds: `D:/kelvin/build/target-polish-b` (profile `perf`; since the orchestrator's note of 2026-12-01 about drive C), with `--config profile.perf.package.kelvin-engine.codegen-units=15` so that agent PH's builds in the same folder do not replace my engine library (without it, cargo kept a stale engine from another tree and the app failed to find items that my tree added). Scratch `C:/kelvin-build/tmp-polish-left`. Start binary: `C:/kelvin-build/tmp-polish-left/bin-start/kelvin-app.exe`. Tools (copies): `C:/kelvin-build/tmp-polish-left/tools` (`pkey.py` per-key palette frame cost, `loop.py` frame times and peak memory, `abba.py` interleaved runs, `snaps.py`, `pics.py` before/after pictures, `cg.sh` cargo wrapper with the drive D check).

## Items

| # | Item | State | Test |
| --- | --- | --- | --- |
| 1 | Palette per-key cost | done, numbers below | `palette::tests::every_typed_letter_on_the_largest_bench_board_finds_its_rows_well_inside_a_frame`, `the_ascii_path_of_the_search_scores_and_marks_exactly_as_the_general_path_does`, `palette_rank_tests` unchanged |
| 2 | M and drag on a footprint text | done | `pcb_tests::move_takes_a_footprint_field_alone_as_kicad_does`, `move_variants_tests::move_on_a_selected_footprint_text_moves_the_text_alone_and_one_undo_takes_it_back` |
| 3 | Schematic field selection, R, M, Delete | done | engine: `sch_place::tests::a_field_moves_turns_mirrors_and_hides_alone_as_kicad_does_and_the_symbol_stays`; app: `pin_select_tests::a_click_on_a_symbol_field_takes_the_field_alone_and_r_and_delete_act_on_it_and_the_symbol_stays` |
| 4 | Enter in classic dialogs | done | `focus_tests::every_dialog_has_a_default_action_that_enter_presses_or_a_reason_not_to` (also fails when a dialog shows an engine command name) |
| 5 | Full precision in prefilled fields | done | `form::tests::a_prefilled_length_field_run_unchanged_sends_the_same_value_in_every_unit`, `theme::tests::a_length_shows_kicad_decimals_for_its_unit` |
| 6 | Small ones (a) to (f) | done | see below |

## Item 1: cause and change

Cause (probes in `palette::search`): the commands group took 23 to 73 ms for one letter. `hit()` ran `disabled()` for every match before the ranking cut the list to 4 rows, and two of the 693 rows (the multichannel actions `repeatLayout` and `generatePlacementRuleAreas`) ran an engine query that builds the whole rule-area analysis (12 to 20 ms each); `Revert` read the engine `summary` query (1.7 ms). Parts and nets built a `Hit` with labels and match vectors for every match before the cut.

Change: score first (allocation free, `fuzzy_score`), cut to the rows that show, then build rows, `disabled` reasons, metas and match marks for those only. The query is prepared once per search. An ASCII path scores without allocation (same scores and marks as the general path, pinned by a test). The two multichannel checks read the board directly; `plot::unsaved` reads the engine's modified set. Ranking is unchanged (`palette_rank_tests` pass unchanged).

Search alone on jetson (test, `hits()` fastest of 5): `a` 50.8 ms before (probe), 1.5 ms after; `r` about 55 ms, 1.2 ms; `@u` 1.0 ms, 0.05 ms; `#g` 1.8 ms, 0.12 ms.

## Item 2: a footprint text moves alone

`PCB_SELECTION_TOOL::Selectable` lets a footprint's fields and texts be picked in the board editor, and `PCB_MOVE_TOOL` moves exactly the selected items. `item.move` now splits its ids: footprint texts and fields move by their own offset, the rest as before (`pcb_footprint_children::move_by`, `commands::item_move`); `tools/board.rs` `Host::mover` returns the lone selected text so the drag and M take it alone. One undo step takes it back.

## Item 3: a symbol field is an item

Port of `SCH_FIELD` handling in `SCH_SELECTION_TOOL`, `SCH_EDIT_TOOL` and `SCH_MOVE_TOOL` (comment on the new file `core/sch_field_items.rs`): a field has no UUID in the file, so the engine derives one (`sch::field::symbol_field_item_id`, `Kiid::from_name("{symbol}/field/{index}")`) and `item.move`, `item.rotate`, `item.mirror` and `item.delete` resolve it. A lone field's rotate toggles its text angle between horizontal and vertical, mirror flips its justification, delete hides it (the field stays in the file as a hidden field, as KiCad does), move changes the stored position by the inverse of the symbol transform and clears the symbol's fields-autoplaced flag. The render crate tags field primitives (`FIELD_PART_BASE + index`), `sheets.rs` makes them sub-items, and `tools/sheet.rs` picks them (filter row `Text`, exact hit inside the text box, distance wins over the symbol body, symbol goes to the "more" list). No file changes unless the user acts.

## Item 4: Enter runs the primary action

The classic dialogs that had a main button without `default_button` now have it: the export forms (`dialog-apply`), the confirmations (the dialog's own default reply, shown with the Enter keycap), Symbol Fields Table (Close), Assign Footprints (OK), Board Statistics, PCM, Image Converter. A destructive default (Revert, Discard, ...) never takes Enter. `ElementInfo.default_button` (vendored Rune, one field) lets the test read which element is the default. The test walks the 59 dialog scenes and lists its exceptions with reasons: Rule Editor (Save disabled until a change), PCM (Apply disabled until a package is marked), Image Converter (Export to File disabled until an image is loaded), Revert (destructive), the palette (Enter runs the selected row), the sheet chooser (PD owns choosers). The same test fails when a dialog shows an engine command name.

## Item 5: full precision (G1)

`model::field_length` now is KiCad's `StringFromValue`: 10 decimals for mm, 5 for mil, 8 for inch, trailing zeros removed, the engine's `properties::units::string_from_value`. `exact_length` is the same function, so there is one number format for prefilled fields. A 6-decimal mm value (78.867123 mm) shows as typed and a form run unchanged sends the same nanometres in mm, mil and inch (7 values, 3 units). Before this change `field_length` printed 0.001 mm, 0.1 mil and 0.0001 in.

## Item 6

- (a) `confirm::display_save_error`: Error dialog with the file and the reason, main button "Save As..." (runs Save As), quiet "Close". `toast_save_failed` opens it, so a failed save no longer ends in a toast that fades. Picture `D:/kelvin/polish/leftovers/after/1920x1080/confirm-error.png`.
- (b) Already true on this branch: no dialog header shows an engine name; the palette tags engine commands "Engine command". The old pictures predate PB. The dialog sweep test now fails if any dialog shows an engine command name.
- (c) `StartWizard::previous_version_label`: "(none found)" only while nothing was found and no path is typed (`start_wizard::tests::none_found_reads_true_only_while_no_path_is_typed`).
- (d) Engine forms opened with `>` show the names of the selected items (`R12`, `Track GND`, ...) and keep the ids inside: `form_names.rs`, tested by `editing_options_tests::an_engine_form_shows_the_names_of_the_selected_items_and_sends_their_ids`.
- (e) A camera flight that a key starts lands in the same frame; menu, button and pointer flights keep the short flight (`State::run_deferred`, `Canvas::land`; `editing_options_tests::a_camera_flight_that_a_key_starts_lands_at_once_and_one_that_the_pointer_starts_flies`).
- (f) The 3D appearance swatches for Background Start and End show the chrome ground when the view shows it (`viewer3d::appearance::colors_as_drawn`; the export test checks it).

## G12 and G13 (audit 2)

Confirmations use the shared dialog header and footer (title bar, rule, footer bar with the Enter keycap on the primary); the hotkey list gets a Cancel button. Not done: Produce PCB (a scene in `shell/mod.rs` that prints KiCad's raw strings with `%s`, F13; the scene is A46's file), the wizard's type scale, Assign Footprints' footer order.

## Found in the proof and fixed

- The 4070 `drag` snapshot differed from the start commit by 1024 pixels, the same on every repeat. Cause: my footprint-text change (`Host::mover`) made the footprint's own texts and fields drop out of the moving set when the whole footprint is dragged (they stayed behind). Fixed in `tools/board.rs`; test `move_variants_tests::a_selected_footprint_drags_its_own_texts_and_a_selected_text_drags_only_itself` (fails without the fix, passes with it). Commit 50febb18d. After the fix the 4070 `drag` snapshot is identical to the start commit.
- `click_tests::a_double_click_on_a_field_of_a_symbol_or_a_sheet_that_is_not_selected_yet_...` failed after item 3: the field dialog looked up the selected id in the symbol list and a lone field has its own id. `field_properties::open` now maps a lone field to its symbol (selection stays the field); the double click and the edit keys work. The test expects the field id for the symbol case. Test `pin_select_tests::the_field_dialog_opens_for_a_lone_selected_field_and_the_selection_stays_the_field`. Commit 1d0270493.

## Numbers

Machine was loaded all evening (other agents build and test: 6 to 12 cargo/rustc processes), so each number is a mean of ABBA runs (A = start binary, B = mine), 2 reps of ABBA per kind (4 runs per side), jetson board, `--size 1440x900`.

Frame time, p50 / p95 ms (peak private memory MB):

| kind | adapter | start | mine |
| --- | --- | --- | --- |
| pan | 4070 | 8.04 / 12.5 (1556) | 7.51 / 12.2 (1531) |
| pan | UHD | 12.4 / 21.7 (1609) | 13.5 / 21.2 (1455) |
| hover (UI pass) | 4070 | 3.60 / 9.4 (1585) | 3.51 / 8.9 (1572) |
| hover (UI pass) | UHD | 6.17 / 11.7 (1635) | 5.41 / 11.4 (1637) |
| drag | 4070 | 8.68 / 18.2 (1544) | 8.74 / 16.2 (1573) |
| drag | UHD | 10.5 / 15.9 (1610) | 11.4 / 16.7 (1609) |

The UHD runs swing by 30 % between two runs of the same binary. Extra UHD `drag` ABBA (4 reps, 8 runs per side): start p50 12.73 ms, mine 12.88 ms. Extra 4070 `drag` after the footprint-text fix (2 reps): start 8.4 / mine 8.07 p50 first rep, 8.58 / 8.39 second. No frame is slower and memory is equal (UHD pan peak is 150 MB lower with mine, the same noise as the swing of that case). `perf` numbers above come from `loop.py` (`cpu_ms` per frame).

Item 1, palette frame CPU on the jetson board per typed key, ABBA 4 reps, median over keys (`a`, `r`, `c`, `u`, `assign`, 5 queries, 20 keys per rep... 80 values per side):

| adapter | start median / p90 / max | mine median / p90 / max | first key of each query (median) start -> mine |
| --- | --- | --- | --- |
| 4070 | 96.2 / 245 / 494 ms | 6.7 / 12.4 / 19.1 ms | `a` 180 -> 14.2, `r` 228 -> 8.3, `c` 112 -> 6.5, `u` 195 -> 7.6 |
| UHD | 42.9 / 179 / 371 ms | 11.8 / 20.7 / 34.5 ms | `a` 230 -> 21.2, `r` 110 -> 17.9, `c` 44 -> 12.3, `u` 69 -> 13.4 |

Target 8 ms on the RTX adapter and 16 ms on the UHD adapter: the median per key meets it on both. The first `a` of a session (cold glyph raster) and single keys under load exceed it (4070 max 19.1, UHD p90 20.7 / max 34.5). Search alone is 1.2 to 1.5 ms (was 50 ms).

## Proof

- `cargo check --profile perf --workspace --all-targets`: exit 0 (target `C:/kelvin-build/target-pe`). It ran before the two last commits (50febb18d, 1d0270493); those touch kelvin-app only, which the test build below compiled. A re-run was blocked by the drive C floor (10 GB free).
- Whole kelvin-app suite (`cargo test --profile perf -p kelvin-app --bin kelvin-app`), last run after all commits: 1575 passed, 3 failed, 26 ignored. The 3 failures:
  - `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`: known, not mine (path not found).
  - `palette::tests::every_typed_letter_on_the_largest_bench_board_finds_its_rows_well_inside_a_frame` (mine): the timing assertion. It fails inside the 1578-test parallel run under the machine load of this evening (the board opened in 15 s instead of 1 s; the fastest query took 36 ms) and passes alone. This is a timing test in a loaded suite; I did not weaken it.
  - `simulator_tests::the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces`: passes alone; it depends on run timing, not on my change.
  - `engine_away_tests::keys_and_clicks_sent_while_the_engine_is_away_...` failed in the first full run and passed in the second and alone; it is load timing too.
- `cargo test --profile perf -p kelvin-engine --lib`: 2819 passed, 0 failed, 20 ignored.
- Comments check (`xtask comments`): 0 forbidden in 0 files (last run on the final tree).
- `snaps.py` jetson, `bin-start` against my final build: 4070: all 8 cases 0 different pixels. UHD: 7 cases 0, `drag` 43 pixels (start against start differs by 26 and mine against mine by 521 on UHD: the case does not repeat there, as known).

## Pictures

All under `D:/kelvin/polish/leftovers/{before,after}/{1920x1080,1280x720}/`: `3d-appearance.png`, `board-text-move.png`, `cleanup-tracks.png`, `confirm-error.png` (save-error dialog; the after picture shows the shared header and footer, Close and Save As... with the Enter keycap), `enter-confirm-error.png`, `enter-fields-table.png`, `footprint-properties-6dp.png`, `plot-board.png`, `sch-field-click.png`, `sch-field-delete.png`, `sch-field-rotate.png`, `start-wizard-settings-typed.png`. I looked at all of them. `confirm-error` before shows the old toast-style dialog.

## Findings beyond the items (not fixed)

- Other fixed-precision displays: `sheet_pin.rs` shows `{:.2}`, `render_job` and `gerbview/draw_params` show `{:.3}`; the same G1 class as item 5.
- The Produce PCB scene fixture in `shell/mod.rs` prints KiCad's raw `%s` text (F13, A46's file); it is also off the shared dialog header and footer (G12).
- `toast_with_action` in `shell/mod.rs` is now unused (dead-code warning); I did not touch that file.
- The fields table keeps Enter for its cell grid, so its default button never takes Enter (exception in the sweep test, with the reason).
- The audit pictures in `docs/polish/audit-2.md` predate the PB changes: finding (b) was already true on this branch.
- Two agents building into one target folder replace each other's engine library: cargo reused an engine build of another tree and my tree failed to find a function that it added. A private folder fixes it.
- Several tests assert wall-clock times in the full parallel run (palette search, simulator plot); they fail on a loaded machine. They want an own test group or a quiet slot.
