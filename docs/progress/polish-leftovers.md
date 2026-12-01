# Polish leftovers (agent PE)

Branch `polish/leftovers`, from `dev` at `55721280a`. Build directory `C:/kelvin-build/target-speed-undo` (profile `perf`), scratch `C:/kelvin-build/tmp-polish-left`. Start binary: `C:/kelvin-build/tmp-polish-left/bin-start/kelvin-app.exe`. Tools (copies): `C:/kelvin-build/tmp-polish-left/tools` (`pkey.py` per-key palette frame cost, `loop.py`, `snaps.py`, `shots.py`, `cg.sh` cargo wrapper with the disk check).

## Items

| # | Item | State | Test |
| --- | --- | --- | --- |
| 1 | Palette per-key cost | done, numbers below | `palette::tests::every_typed_letter_on_the_largest_bench_board_finds_its_rows_well_inside_a_frame`, `the_ascii_path_of_the_search_scores_and_marks_exactly_as_the_general_path_does`, `palette_rank_tests` unchanged |
| 2 | M and drag on a footprint text | done | `pcb_tests::move_takes_a_footprint_field_alone_as_kicad_does`, `move_variants_tests::move_on_a_selected_footprint_text_moves_the_text_alone_and_one_undo_takes_it_back` |
| 3 | Schematic field selection | open | |
| 4 | Enter in classic dialogs | open | |
| 5 | Full precision in prefilled fields | open | |
| 6 | Small ones (a) to (f) | open | |

## Item 1: cause and change

Cause (probes in `palette::search`): the commands group took 23 to 73 ms for one letter. `hit()` ran `disabled()` for every match before the ranking cut the list to 4 rows, and two of the 693 rows (the multichannel actions `repeatLayout` and `generatePlacementRuleAreas`) ran an engine query that builds the whole rule-area analysis (12 to 20 ms each); `Revert` read the engine `summary` query (1.7 ms). Parts and nets built a `Hit` with labels and match vectors for every match before the cut.

Change: score first (allocation free, `fuzzy_score`), cut to the rows that show, then build rows, `disabled` reasons, metas and match marks for those only. The query is prepared once per search. An ASCII path scores without allocation (same scores and marks as the general path, pinned by a test). The two multichannel checks read the board directly; `plot::unsaved` reads the engine's modified set. Ranking is unchanged (`palette_rank_tests` pass unchanged).

Search alone on jetson (test, `hits()` fastest of 5): `a` 50.8 ms before (probe), 1.5 ms after; `r` about 55 ms, 1.2 ms; `@u` 1.0 ms, 0.05 ms; `#g` 1.8 ms, 0.12 ms.
