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

The brief's gate is the symbol editor's: each command's saved file equals KiCad's writer (`kicad-cli fp upgrade --force` on a private copy of the saved library leaves the file unchanged), and the checker's messages equal KiCad's where a `kicad-cli fp` command exists (none checks footprints, so the checker is held to KiCad's QA tests instead).

`cargo xtask fp-edit-oracle [seed] [stride]` (`xtask/src/fp_edit.rs`): every `stride`-th footprint (default 10) of ten stock libraries, written into a private project under `KELVIN_ORACLE/fp-edit`, gets 1 to 6 random slice 1 edits (place, renumber, move, rotate, flip, mirror, duplicate, delete, push, copy and apply pad settings; a turn of several items names a random centre), is saved, and must equal `kicad-cli fp upgrade --force -o` of the saved library. A difference that the port's own reader and writer remove is listed apart as "equal after a reload", with its first line, to be checked against KiCad's command.

Lane `board`, 2026-11-18, release build in `C:/kelvin-build/target-board`:

- Seed 1: footprints 273, calls 897 (0 refused), equal 265, equal after a reload 1, unchanged 7, different 0, errors 0; 120 s.
- Seed 2: footprints 273, calls 975 (0 refused), equal 268, equal after a reload 0, unchanged 5, different 0, errors 0; 114 s.
- The reload case, `C_Disc_D4.7mm_W2.5mm_P5.00mm` line 31: the Datasheet field flipped top-bottom (`ANGLE_180 - angle`, 180) and then left-right (`-angle`, -180). KiCad's editor keeps -180 too: `PCB_TEXT::Flip` and the writer do not normalize. The parser does: it subtracts the footprint orientation and calls `PCB_TEXT::Rotate`, which calls `Normalize180`. So KiCad's re-save writes 180.
- Fixed in the oracle on the way: the copy of a stock footprint kept the installer's read-only flag, so the save's rename failed (`Access is denied`, all 253 saves of the first run); and the random turns of several items had no centre, so the commands refused them (166 of 897 calls).
- "Unchanged" counts the sequences after which `Engine::save` writes no file, because the footprint document is not modified; these cases are not compared.

## UI slice 1 (the editor view): plan, 2026-11-19

Started 06:15 after the orchestrator opened it (slice 1 of `app-tools` is on `dev-next`). App builds in release only (`cargo build -j 4 --release -p kelvin-app`, `cargo test -j 4 --release -p kelvin-app`). Snapshots under `D:/kelvin/snaps/footprint-editor/`.

Shape, decided from the code of the shell (`docs/progress/app-wire.md` "Directory map", `docs/progress/app-tools.md` "Hosting the tools in another editor"):

- A view of the shell, as gerbview is: `View::Footprint` (one variant, appended), a canvas `FOOTPRINT` (index 3, appended to `State::canvases`), and the module `crates/app/src/footprint_editor/` (owned), wired into `shell/mod.rs` with `#[path]` as `gerbview` is. No second tool loop, keymap or view registry.
- Entry: the palette rows "Footprint Editor" (`common.Control.showFootprintEditor`, no key) and "Open in Footprint Editor" (`pcbnew.EditorControl.EditFpInFpEditor`, Ctrl+E, on a selected board footprint: opens its library footprint `LIB_ID`).
- Left panel: the library tree, from the queries `library.list` and `library.items` (kind footprint): libraries in the tables' order, footprints in natural order, a filter field; virtual rows. A click opens the footprint with `footprint.edit` (`Nickname:Name`); the open document is `DocId::Footprint(index)`.
- Canvas: a board scene of a board that holds only the open footprint, as `FOOTPRINT_EDIT_FRAME` edits a footprint on its own `BOARD`; built with `Pcb::new` again after each change of the document.
- Tools: `tools::Editor` for the footprint view. The functions of `tools/board.rs` take the `Pcb` and the board as arguments (a smallest edit in lane `shell`'s file), with the footprint editor's rule of `PCB_SELECTION_TOOL` (`m_isFootprintEditor`): each child selects alone, the footprint itself is never a candidate. Move commits `footprint_item.move`, Delete `footprint_item.delete`.
- Inspector: the selected children through the inspector's existing path, if the engine's `item.properties` query reads a footprint document's children; else recorded as open.
- States: no project, no footprint library, filter with no result, no footprint open, footprint open, changed and not saved.

Order: (A) view, canvas, panel, open, scene, snapshots; (B) selection, move, delete through the tools; (C) inspector and save. Each step commits after a release build and the app tests.

### Part A (the view), 2026-11-19

- Engine: `footprint_edit::editor_board` (`137ebe48`), the board that the editor shows: `FOOTPRINT_EDIT_FRAME::AddFootprintToBoard` and `updateEnabledLayers` (technical and user layers, the footprint's stackup layers, In1_Cu named "Inner layers" in the expand-inner-layers mode, the children's user-defined layers, the first four user-defined layers of `FOOTPRINT_EDITOR_SETTINGS`).
- App: `crates/app/src/footprint_editor/mod.rs` (owned), wired with `#[path]`. Shared files took one arm or one row each: `View::Footprint`, `FOOTPRINT = 3` and a fourth canvas, `List::Footprints`, `Action::FootprintEditor` with the row `common.Control.showFootprintEditor` (scope everywhere, no key; the Tools menu of the menubar lists it already), a fifth segment "Footprint" in the view switch of `hud.rs`, `rebuild_footprint(false)` in `refresh`, and the view arms of `stage.rs`, the status readouts, `grid()` and `grid_label`.
- Decisions:
  - The tree's filter is the engine's port of the lib tree search (`library::search`, `LIB_TREE_NODE_ITEM::UpdateScore`), with the best-match sort of `UpdateSearchString`: libraries with an exact match, then by their best score, then by name; each open on its matches. The first filtered keystroke loads every library (`LibraryManager::load_all`), as KiCad reads the footprint list when the tree is built.
  - Without a filter the libraries come in the order of `chooser_rows` (the tables' order), and a library loads when it is opened.
  - The view routes keys to `Area::Board`: KiCad's footprint editor registers the same `PCB_ACTIONS`. Until part B, `tools::editing` is false in the view, so the pointer tools, Move and Delete do nothing there, and entering the view drops the board's selection.
  - Opening a footprint is quiet (no toast); it expands the footprint's library and scrolls the tree to its row (`SyncLibraryTree`), through `Tx::scroll_into_view_in` from `poll`.
- Finding for part C: `footprint.edit` marks the opened document modified. `Engine::record` adds the document of every picker, and the open is a `Picker::New`. The app's identity pill therefore shows the unsaved dot and the status bar shows "Edited" right after an open. KiCad clears the modified flag when it loads a footprint. Part C (save) settles the engine's modified set for footprint documents.
- Gate 4, judged by eye at scale 1 and 2 (`D:/kelvin/snaps/footprint-editor/<scene>-<scale>x.png`, made with `D:/kelvin/footprint-editor/snap.sh` on a copy of pic_programmer): `footprint-empty` (156 stock libraries, chevrons, the notice), `footprint-open` (`Package_SO:SOIC-8_3.9x4.9mm_P1.27mm` on its own canvas, its row centred and filled with `accent_wash`), `footprint-filter` ("soic-8 3.9x4.9": Package_SO with 21 matches), `footprint-no-match` ("qwzx": the empty state in the panel). `cargo test -j 4 --release -p kelvin-app`: 80 passed, 0 failed.
### Part B (selection, move, delete), 2026-11-19

- `tools/board.rs` reads its board through `Host` (`host(s)`): the board view's `Pcb` and board on canvas `BOARD`, or in the footprint view the editor's `Pcb` and board on canvas `FOOTPRINT` with `m_isFootprintEditor`. In the footprint editor, every child selects on its own and the footprint itself never (`Selectable`); `isOnVisibleFootprintSide` is true; `SelectMultiple` takes the children by their own boxes, pads included; a move takes the children themselves (`FilterCollectorForHierarchy` does not lift them) and nothing is locked (`BOARD_ITEM::IsLocked` is false on the footprint holder board), which the selection filter's Locked row follows too. `BoardEditor` holds its canvas index; the footprint view gets `BoardEditor(FOOTPRINT)`. `grid::board_anchors` reads the host too.
- Commands: the move commits `footprint_item.move`, Delete runs `footprint_item.delete`. The selection is emphasized on the footprint canvas (`emphasize`), and `shown_selection` reads it there. The measure tool runs in the footprint view, as `ACTIONS::measureTool` does in KiCad's footprint editor.
- Gate 4 by script (`D:/kelvin/footprint-editor/shot.sh`, scripts in `D:/kelvin/footprint-editor/scripts/`, from the scene `footprint-open`): `footprint-select` (a click on pad 1: pad 1 lit, the rest dimmed), `footprint-move-preview` (key M, the pad follows the cursor, the status bar shows the tool "Move" and coordinates from the footprint's origin), `footprint-moved` (the click commits: toast "Move footprint items, 2 items changed", the selection stays), `footprint-deleted` (pad 8 gone after Delete), `footprint-box` (a window box takes pads 1 to 4 and one courtyard segment).
- Not in part B: the palette's engine forms (rotate, flip, mirror, duplicate, properties) are not routed to the `footprint_item` commands, and nothing has run them in the footprint view yet. They come with part C or a later slice.
- Snapshots, scale 1, first batch: `footprint-empty` printed no GPU line and was killed by the 300 s timeout without a file; `footprint-open` drew its first full frame 90 s after start (engine open 80 ms, GPU init 0.2 s). Re-runs took 7 to 8 s each. Cause not found; the next batches watch for it.

## Remaining, in order

1. The edits that slice 1 does not cover: every pad stack mode, custom pad primitives, the pad array (`DIALOG_CREATE_ARRAY` in the footprint editor), zones and groups in footprints, 3D model rows. Each needs a check against the code first: some may already pass through `footprint_item.add` and `footprint_item.replace`.
2. Slice 2 (the editor view, the pad properties dialog with its preview, footprint properties) waits for slice 1 of `app-tools` (lane `shell`) on `dev-next`; the orchestrator says when.
3. Slice 3: footprint viewer and chooser queries, the microwave shapes (`pcbnew/microwave/`), the image converter (`bitmap2component`: port the potrace tracing or use a GPL-compatible crate, and record the choice), and what replaces the Python footprint wizards.
