# v0.2 rv-fix3: findings of release reviewer rv-fable2

Branch `t3/rv-fix3-release-review-fixes`. Report: `~/kelvin-build/review/rv-fable2.md`. Orchestrator thread `51be4910-d1a1-4111-ac00-0935b89705cd`. All six findings are done. The orchestrator merged `44d250bc7` (`852813ced`); the two test commits after it sit on `ea9fe63bd`.

## Commits and results

| Finding | Commit | Test | Seen failing | Result |
| --- | --- | --- | --- | --- |
| B1 edit during a carry | `7580362b8`, `55f084d44` | `shell::tools::carry_tests` (10) | yes, 9 of 10 | pass |
| B2 Python and pip under offline | `a76e2efec` | `no_environment_job_starts_while_the_network_is_forbidden`, `the_python_of_an_offline_run_is_told_that_the_network_is_off` | yes | pass |
| B3 omitted optional argument | `83260dd4f` | `a_query_with_an_optional_argument_left_out...`, `a_move_or_a_delete_without_indexes...` | yes | pass |
| B4 ring of groups | `b244de1dc` | `pcb::group::tests` (2) | yes | pass |
| B5 relative library URI | `c8b06ff85`, `e3d45fc1d` | `a_relative_uri_of_a_global_or_nested_table...` | yes | pass |
| B6 slop | `44d250bc7` | module tests | no (no behaviour change but the refusal text) | pass |

The tenth carry test, `a_turned_copy_lands_where...`, compares two orders of the same edit and passes before the fix too.

## Evidence (PC)

- At `44d250bc7`: engine lib 3411 passed, 1 failed (the chained-table ERC test, fixed in `e3d45fc1d`; its 45 library tests then pass); api 25 passed; plugins 109 passed; app `shell:: preferences symbol_editor` 1715 passed, 2 failed (below).
- No line other than the self test in the refusal log after those suites.
- Scene `--scene plugins-menu` with `KELVIN_OFFLINE` unset and a stand-in interpreter: the log holds `pip org.example.net`, no `venv` or `pip` process starts, the SWIG runner gets `KELVIN_OFFLINE=1`.
- At `55f084d44`: app `carry_tests plugin` 59 passed; api 25 passed, 1 ignored; `cargo check --workspace --all-targets` passes; `cargo xtask comments` 0 forbidden.
- PC build directory cleaned after the run (it was 12 GB).

## Open on v02, not from this lane

- `shell::stack_tests`: `State` is 29392 bytes, the limit is 28864. `Move` is 992 bytes and `Active` 1144, so B1's fields do not set the size.
- `shell::workspace::tab_state_tests`: the expected list lacks `follow_system`, `system_dark`, `support` (added by `2d7081eb6`).

## Choices

- B1: rotate, flip and mirror join the carry's undo entry; Delete ends the move first; redo, cut, paste and paste special ring the bell; the history scrubber waits; a sheet change cancels the move; Wire Pins and a tuning pattern refuse a turn. After an edit from elsewhere, the click moves the carried items as a new step and Esc deletes them. `item.rotate` takes an optional `center`.
- B1 elsewhere: `point_edit` had the same pattern and is fixed. `draw.rs` Line "delete last point" does what KiCad does (`drawing_tool.cpp:2663`). `route.rs` and `sheet_draw.rs` hold no applied edit.
- B4: groups are removed in file order (KiCad's order follows a pointer hash). Footprint groups are not checked, as in KiCad.
- B5: ported KiCad's GUI rule (working directory = project folder). A relative URI in a global or chained table now starts there. `docs/deviations.md` has the entry for `kicad-cli` and for no open project.
- B6: `Design::parent_group` is not the same walk and lives in rv-fix's `core/design.rs`; left.
