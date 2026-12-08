# v0.2 lane rv-fix4: release review rv-neon

Source: `~/kelvin-build/review/rv-neon.md`. Branch `t3/rv-fix4-release-review-fixes`, from `v02` f3575ef05. Symlink `~/Honey/kelvin-wt/rv-fix4`.

## State (2026-12-08 17:30): done

All findings are fixed and committed, and the head is sent. Every review claim about a bug was confirmed by a test that failed without the fix (PC, `~/kelvin-build/tmp-rv-fix4/red.log`). One slop claim was wrong (below). The branch merges into `v02` at 425906061 without conflicts (`git merge-tree`).

| Finding | Commit | Test | Seen failing |
| --- | --- | --- | --- |
| B1 project-only edits | b77663672 | `a_change_of_the_project_file_alone_is_unsaved_work_and_leaving_asks_first` | yes |
| B3 page number order | b97635e91 | `page_numbers_that_read_as_the_same_integer_sort_in_virtual_page_order` | yes |
| B8 fab rings per layer | 89a385a91, c0ec30432 | `rings_and_diameters_are_taken_over_every_copper_layer_of_a_padstack` | yes |
| B2 `#` comments | 6202b959b | `a_line_whose_first_non_blank_byte_is_a_hash_is_a_comment_as_in_dsnlexer` | yes |
| trailing content (orchestrator) | 3e402a996 | `cargo xtask roundtrip` on the two files | yes (old `xtask`: `TrailingContent`, 1530 and 3273) |
| B4 layer id past 128 | 5c3566fb8 | `a_layer_number_past_the_layer_set_is_a_load_error_not_a_panic` | yes |
| B5 non-ASCII `In` name | 78376a9de | `a_non_ascii_inner_layer_name_loses_three_characters_not_three_bytes` | yes |
| B6 `from_chars` | 0f42e5a8b | `a_number_read_from_non_ascii_text_fails_without_a_panic` | yes |
| B10 class selector | 75ceee7ef | `a_class_selector_that_grows_when_uppercased_is_a_reference_pattern` | yes |
| B7 shell injection | cd5528681, 5b0064a1c | `shell/library_open/command_line.rs` tests | yes (`rustc --test` on the Mac, old `sh -c` start) |
| B9 long tar names | 9cd8e4c57 | `an_entry_path_over_100_bytes_survives_the_tgz` | yes |
| slop | 0879749d9, df9e7039e | compile | n/a |

## Gates (PC)

- `cargo check --workspace --all-targets`: exit 0. `cargo xtask comments`: 0 forbidden.
- Engine tests of the touched modules: 177 passed and the new fab test failed on a wrong expectation of mine (the 4 layer via minimum is 0.25 mm); after c0ec30432 `fab::` is 41 passed, 0 failed.
- App tests of the touched modules: 135 passed, 1 failed: `tab_state_tests::the_classes_name_what_follows_the_window_and_what_stays_in_the_tab`, a fault of `v02` (see below).
- `xtask roundtrip` on the two trailing-content files: legacy 1, failed 0 each.
- `xtask drc-compare` issue6945, issue16182, issue11814: equal 1, different 0 each.
- `xtask pcb-roundtrip` issue11814, issue10697, jetson: identical 1 each.
- `kelvin` against `kicad-cli` on copies, all byte-identical: `pcb upgrade` of the board with trailing text; `fp upgrade` of the footprint with the extra bracket; `sch upgrade` of two sheets with `#` lines inside and one with a `#` line before the root; `sym upgrade` of a library with a `#` line; the netlist of complex_hierarchy with pages "1" and "01" (5240 lines, without the date, tool, source and uri lines). `user-files-check` passes.
- B9: the tar functions, taken as they are into a scratch program, give a `.tar` that bsdtar and Python's `tarfile` read with the full names (prefix split and long-name form).

## Slop claim that is wrong

`plugins/watch.rs` `scans()` is not dead code: `crates/app/tests/plugin_watch.rs` includes the file with `#[path]` and reads it. Removing it broke the workspace check, so it stays. The `#[allow(dead_code)]` is for the binary.

## Facts checked

- B7: splitting follows wxWidgets 3.2.8 `ConvertStringToArgs` (UNIX), which `wxExecute` uses. The `unix` test does not run on the PC; it ran on the Mac with `rustc --edition 2024 --test crates/app/src/shell/library_open/command_line.rs`.
- B2: KiCad's library tables are read by a PEGTL grammar without comments (`include/libraries/library_table_grammar.h`), so they keep rejecting `#`. The other files that go through `sexpr::parse` are `DSNLEXER` files in KiCad.
- Trailing content: KiCad 10.0.8 opens both files (`pcb export svg` 0, `pcb upgrade` 0, `fp upgrade` 0 on copies; `user-files-check` passes). `Parse()` returns at the root's closing bracket. Kelvin's board and footprint readers do the same; only `xtask roundtrip` refused them.

## For the orchestrator

- `v02` has a failing app test: 948cd8fcd added the `Window` fields `adapter` and `presses_seen` (`shell/mod.rs`) and `shell/workspace/tab_state_tests.rs:10` was not updated. Not changed here.
- The two other items of this list (B4 and the BOM plugin) are closed in the section below.

## Follow-ups (2026-12-08 18:25): done

| Finding | Commit | Test | Seen failing |
| --- | --- | --- | --- |
| BOM and netlist plugins went through a shell | 3c1b1db80 | `a_plugin_gets_a_project_path_with_shell_syntax_as_plain_arguments` | yes (Mac `rustc` harness, old `sh -c`) |
| B4 layer limit pinned to KiCad's | dbcc9004c | `a_layer_number_past_the_layer_set_is_a_load_error_not_a_panic` | yes (5c3566fb8) |
| copper layer count past In30.Cu | the next commit | `copper_layers_past_the_thirty_two_of_the_menu_are_counted_as_kicad_counts_them` | yes (PC, old `board.rs`: 3, not 4) |

B4 case: KiCad neither maps nor drops the layer. `kicad-cli` 10.0.8 loads `In62.Cu` (id 126) and 64 copper layers, prints `Failed to load board` for `In63.Cu`, `In64.Cu` and `In100.Cu`, and ends with `std::bad_alloc` on 66 copper layers. Kelvin refuses at the same boundary. The line in the first list that said KiCad keeps `In100.Cu` was wrong. The deviation entry is in `docs/deviations.md`, "Lane rv-fix4".

Copper layer count: `BOARD_DESIGN_SETTINGS::SetEnabledLayers` counts with `ClearNonCopperLayers`; Kelvin counted with `copper_only`. Gerbers of a board with `In32.Cu` or higher had a wrong `B.Cu` layer number and lacked a `ViaPad` aperture.

Gates (PC): engine module tests 22 passed, 1 ignored; app 16 passed; `cargo check --workspace --all-targets` exit 0; `cargo xtask comments` 0; `pcb-roundtrip` issue11814, issue10697, jetson identical 1 each. Against `kicad-cli` on copies of boards with `In40.Cu`, `In62.Cu` and 64 layers: `pcb upgrade` byte-identical (in40, in62, many64); gerbers differ only in the version string of the `.gbrjob` (in40, in62, many64); the DRC reports are equal (in40, many64) except that the two items of `unconnected_items` change order from run to run in `kicad-cli` itself (both orders seen in 5 runs on in40 and in62; Kelvin writes one of them every time). `user-files-check` passes.

Not compared: `crates/ax/src/cli/jobset_run.rs:250` runs a jobset's special command, which the user writes, through `sh -c`.
