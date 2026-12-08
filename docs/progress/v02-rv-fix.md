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
- B5: the refusal is not applied to a copper zone under `prototype_zone_fills`, because KiCad does not hatch there and so does not crash. The app's toast counts from the zones and does not know that setting. `fab` stitch, panel and bundle keep the previous fill without a message.
- B5: with a negative pitch larger than the zone, KiCad's loop does not run and KiCad ends with an unhatched fill. Kelvin refuses that zone too (the order says <= 0).

## Seen, not changed

- With local history on, `run_registered_savers_and_commit` returns true once the commit thread starts, so a commit that fails later is not reported or retried. KiCad does the same.
