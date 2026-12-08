# v0.2 rv-fix2: fixes for the rv-fable review

Report: `~/kelvin-build/review/rv-fable.md`. Branch `t3/rv-fable-review-fixes`. PC builds: `~/kelvin-build/pc-sh rv-fix2` (`~/Honey/kelvin-wt/rv-fix2` links to the checkout).

## Findings

| Finding | Commit | Test | Seen failing | Result |
| --- | --- | --- | --- | --- |
| B1 Save Board As and import drop unsaved work | 9dfaf2f63 | `board_save_tests::save_as_asks_about_unsaved_schematic_edits_...`, `import_board_tests::an_import_into_the_open_project_asks_...` | yes | passes |
| B2 Revert reopens the folder | 58ee8a2eb | `select_actions_tests::revert_reopens_...` (2) | yes | passes |
| B4 rewound draft stays modified | 9953b93ff | `core::draft::tests::a_draft_rewound_to_nothing_...` | yes | passes |
| Slop: second zip reader without a size cap | 14033a821 | `archive::deflate_tests::an_entry_that_inflates_past_...` | yes | passes |
| Slop: MCP `open` copy | b7defa5d5 | `session::tests::the_full_surface_open_forgets_...` | yes | passes |
| B3 attached `edit` reads files | 1b4748eee | `attach::outside::tests::an_attached_edit_reads_no_file_it_is_given` (existing and missing path) | yes | passes |
| Slop: `tool_name`, attach port, `kicad-embed://` | 4937784d2 | none new; module tests and the workspace check | no | passes |

## Gates

- First head (B1, B2, B4, item 5), tree `b7defa5d5`: module tests 41 app, 4 cli, 24 engine, all pass; `cargo check --workspace --all-targets` 0; `cargo xtask comments` 0 forbidden.
- Not run: `kelvin-render` export tests, which read archives through `unzip`.
- Second head (B3, item 6), tree `4937784d2`: tests of `shell::attach`, `outside`, cli `session`, `datasheet`, `footprint_field`, `collect_models`, `lib_mgr`, `sim_model_editor`, `theme::tests` (frame-touch budget among them): one older attach test expected the words `bad output path`; its expectation now names the earlier refusal and the 7 `attach::outside` tests pass; the rest passed. `cargo check --workspace --all-targets` 0 and `cargo xtask comments` 0 forbidden (run before that one-line test change).

## Decisions

- B1: Save Board As asks before it writes, only about work other than the board. "Save" writes that work and leaves the old board file, as KiCad's Save As does. The import asks before its job runs: a "Save" after the job would write the old in-memory board over the imported one.

- B3: `admit` refuses every `FileArg::Path` and `FileArg::Reads` argument that is not a plain path inside the project folder (`..`, `$` other than a leading `${KIPRJMOD}/`, and `%` count as outside). Known over-refusal: a sheet file named with `..` from a sheet in a subfolder is refused even when it stays in the project. Scripts already refuse these arguments.

## Item 7: an edit while the engine is away

No edit is lost, so no change. While `AppSpec::hold` is true Rune runs no handler (`vendor/rune/src/runtime/frame.rs`: `hold_step` is checked before each queued action), `AppHandle` updates and dialog answers wait (`window/lifecycle.rs` `drain`), press repeat only queues, `poll` returns early while the command runs and takes the engine back before anything else, and every `engine_send` / deferred-action caller returns right after it sends.

## For another lane

- Closing the window while an engine command runs seems to skip the save prompt (READ, not run): `WindowEvent::CloseRequested` does not respect the hold (`vendor/rune/src/window/events.rs:244`), and `leaving::holds` finds no unsaved work because `State::engine` is `None` while the command is away. Place: `crates/app/src/shell/leaving.rs` (rv-fix's file).
