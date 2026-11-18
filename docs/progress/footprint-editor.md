# Scope footprint-editor

Lane `board` (`docs/briefs/lane-board.md`, scope 5). Brief: `docs/briefs/ui.md`, section `footprint-editor`. Branch `t3/board-lane-port`; build directory `C:/kelvin-build/target-board`. The old stream branch `t3/footprint-editor-commands` (head `b8f30e2`) is merged into the lane branch (step 0 of the lane); it kept no progress file, so the lane wrote this one on 2026-11-18 from the code.

## Done (slice 1, engine commands, from the old branch)

- The document: `core/footprint_edit.rs` (`footprint_edit_frame.cpp`, `footprint_editor_utils.cpp`, `footprint_libraries_utils.cpp`). A library footprint open in the editor is `DocId::Footprint(index)`, held on its own board and staged as a whole for every change of a child, as `BOARD_COMMIT` does in the footprint editor. `Picker::Target` and `Picker::PadMaster` carry the library target and the pad master; `footprint_edit::child_changes` gives the diff of the children.
- Library operations, `core/footprint_edit/library.rs` (`footprint_editor_control.cpp`): `footprint.new`, `footprint.edit`, `footprint.close`, `footprint.save_as`, `footprint.rename`, `footprint.duplicate`, `footprint.delete`, `footprint.paste`, `footprint.import`, `footprint.revert`. Files change only on save (`Commit::stage_files`, `FileOp`).
- Child edits, `core/footprint_edit/items.rs` (`edit_tool.cpp` in the footprint editor, `FOOTPRINT::DuplicateItem`, `mirrorPad`, `PAD::FlipPrimitives`): `footprint_item.add`, `footprint_item.replace`, `footprint_item.delete`, `footprint_item.move`, `footprint_item.rotate`, `footprint_item.flip`, `footprint_item.mirror`, `footprint_item.duplicate`. The transforms of each kind are pcb-edit's.
- Pad tools, `core/footprint_edit/pads.rs` (`pad_tool.cpp`): `footprint.place_pad`, `footprint.renumber_pads`, `footprint.copy_pad_settings`, `footprint.apply_pad_settings`, `footprint.push_pad_settings`.
- Properties, `core/footprint_edit/properties.rs` (`dialog_footprint_properties_fp_editor.cpp` `Validate` and `TransferDataFromWindow`, `LAYER_UTILS::GetUsedFootprintLayers`, `GetOrphanedFootprintLayers`): `footprint.set_properties`.
- Checker, `core/footprint_edit/check.rs` (`dialog_footprint_checker.cpp` `runChecks`): `footprint.check`.
- Tests, `core/footprint_edit/tests.rs` (8): `edit_place_pads_save_and_undo`, `library_operations_write_only_on_save`, `delete_hides_a_field_and_removes_a_pad`, `items_query_lists_children`, `pad_tools`, `rotate_flip_and_mirror_pads`, `properties_check_jumper_pads`, `checker_reports_shorting_pads_and_type_mismatch`.

## Gate

Not run yet. The brief's gate is the symbol editor's: each command's saved file equals KiCad's writer on scripted cases (`kicad-cli fp upgrade --force` on a private copy of the saved library leaves the file unchanged), and the checker's messages equal KiCad's where a `kicad-cli fp` command exists (none checks footprints, so the checker is held to KiCad's QA tests instead).

## Remaining, in order

1. The gate: `cargo xtask fp-edit-oracle [seed] [stride]` (`xtask/src/fp_edit.rs`, written 2026-11-18, not yet run): every `stride`-th footprint (default 10) of ten stock libraries, copied into a private project under `KELVIN_ORACLE/fp-edit`, gets 1 to 6 random slice 1 edits (place, renumber, move, rotate, flip, mirror, duplicate, delete, push, copy and apply pad settings), is saved, and must equal `kicad-cli fp upgrade --force -o` of the saved library.
2. The edits that slice 1 does not cover: every pad stack mode, custom pad primitives, the pad array (`DIALOG_CREATE_ARRAY` in the footprint editor), zones and groups in footprints, 3D model rows. Each needs a check against the code first: some may already pass through `footprint_item.add` and `footprint_item.replace`.
3. Slice 2 (the editor view, the pad properties dialog with its preview, footprint properties) waits for slice 1 of `app-tools` (lane `shell`) on `dev-next`; the orchestrator says when.
4. Slice 3: footprint viewer and chooser queries, the microwave shapes (`pcbnew/microwave/`), the image converter (`bitmap2component`: port the potrace tracing or use a GPL-compatible crate, and record the choice), and what replaces the Python footprint wizards.
