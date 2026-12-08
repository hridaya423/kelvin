# Lane rv-fix: findings of the release review `rv-astra`

Branch `t3/rv-fix-astra-findings`. Report: `~/kelvin-build/review/rv-astra.md`. The `rv-fable` list belongs to lane rv-fix2 (orchestrator, 2026-12-08). Done: all six findings and the slop item.

## Findings

| Finding | Commit | Test | Seen failing | Result |
| --- | --- | --- | --- | --- |
| B1 window close while a command owns the engine | `670a07a37` | `shell::leaving::tests::a_window_close_during_a_command_...`, `a_window_that_closes_without_asking_takes_the_engine_back_...` | yes, both | pass |
| B2 failed IPC-2581 export destroys the old file | `cddaefa91` | `pcb::export::jobs::tests::an_ipc2581_export_that_cannot_replace_its_file_...` | yes | pass |
| B3 failed autosave never retried | `253ac194b` | `autosave::tests::a_failed_timed_autosave_is_written_one_interval_later_...` | yes | pass |
| B4 `connectivity_within` waits past its budget | `5bff3ba60` | `core::design::tests::a_reader_with_a_budget_...` | yes | pass |
| B5 hatch pitch <= 0 panics the filler | `68ca3143b` | `pcb::drc::tests_zone_filler::a_hatched_zone_without_a_positive_pitch_...` | yes (divisor of zero) | pass |
| B6 background fill leaks job and reporter | `2767dbb61` | `shell::zone_fill_tests::a_fill_that_ended_keeps_neither_...` | yes | pass |
| slop `take_if` | `415be17b4` | autosave module tests | no | pass |

## Gates (PC, 2026-12-08)

- Engine modules `atomic_file pcb::export:: core::design:: pcb::drc::tests_zone_filler:: pcb::zone_fill:: pcb::teardrop:: core::pcb_zone`: 125 passed, 0 failed.
- App modules `shell::leaving:: autosave:: shell::zone_fill_tests:: shell::engine_away_tests:: symbol_editor::leaving_tests:: shell::surprise_tests::`: 63 passed, 2 failed. One was a fault in the new B1 test (it did not wait for the command thread), fixed; rerun of `shell::leaving::` 5 passed. The other, `a_stand_in_note_asked_before_a_change_of_the_board_does_not_land_after_it`, waits a fixed 5 s for a background job, passed alone in the rerun, and none of these changes reach its code.
- `fab-export-compare ipc2581` on `pic_programmer` and `thirty-copper-layers`: 6 of 6 equal (XML, inch XML, ZIP).
- `cargo check --workspace --all-targets`: exit 0. `cargo xtask comments`: 0.

## Decisions

- B1, Rune: no change. `WindowEvent::CloseRequested` ignores `AppSpec::hold` but calls the close guard (`vendor/rune/src/window/events.rs:244`), `rt.update` runs `asked` during a hold, and the macOS quit flag is recomputed from the same guard. Read, not run: no test drives a native close without a window.
- B5 follow-up (supersedes the first B5 commit's rule): the hatch loops wrap as KiCad's `int` loops do, so a negative pitch gives KiCad's fill. Refused: pitch 0, or a negative pitch whose grid has more than 2,000,000 holes. Measured with `kicad-cli` 10.0.8 on 2026-12-08: pitch 0 and -0.7 mm not done at 90 s; -5, -3, -2 mm done in 4, 16, 63 s. The bound is a judgement; `docs/deviations.md` states it.
- B5: the refusal is decided inside `add_hatch_fill_type_on_zone`, and the zone is put back as it was before the fill. In the same run, a zone that reads the refused zone's fill sees it solid.

## Follow-ups of 2026-12-08

- "Window close while the engine is away skips the save prompt" (rv-fix2, read): this is B1, fixed in `670a07a37`. The guard answers hold while a command is away or queued, whatever `unsaved_work` says then, and asks about unsaved work when the engine is back. Its test failed before the fix.
- Local history: a commit that fails after its thread starts is not reported or retried. KiCad does the same; left.


## Bound of the hatch grid (orchestrator, 2026-12-08)

Order: strict (refuse only pitch 0) if a fill of such a zone can be cancelled in the app and in the commands, with the previous fill restored; keep the bound on a path without cancel. Checked: no path can.

- Commands and command line (`zone.fill`, `fill_selected`, `fill_dirty`, `board.stitch_vias`, jobs with a refill): no cancel and no time limit.
- App: Fill All Zones and DRC with refill have a cancel flag; `add_hatch_fill_type_on_zone` never reads it. Measured with a temporary test: cancel at 200 ms, return after 16,045 ms (-3 mm grid). The auto-refill after an edit and the zone manager's refill have no cancel at all.
- A cancelled fill is not merged, so the previous fill stays; only the stop is missing.
- Kept: `MAX_WRAPPED_HOLES` on every path. To lift it: a cancel read inside the grid loop and between the boolean operations (one boolean operation on millions of holes still cannot be stopped), and a time limit or cancel for commands.
- Panel and bundle messages: `fab::panel::tests::a_panel_names_each_zone_the_filler_refused`, `fab::bundle::tests::a_bundle_names_a_zone_the_filler_refused`; `fab::panel:: fab::bundle::` 10 passed, `xtask comments` 0.
