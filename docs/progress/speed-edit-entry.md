# Progress: every edit entry on the command thread (stream `speed-edit-entry`, item A44)

Branch `speed/edit-entry` (from `dev` `c01596ea3`), worktree `t3-e9a9b1cc-3ddb61ba31fcf4fb`. Start 2026-12-01 03:38, time limit 6 hours (09:38).

Build directory `C:/kelvin-build/target-speed-undo` (from 05:18 to 05:35 a copy on drive D, `D:/kelvin/build/target-speed-edit-entry`, by rule 33, while drive C stayed under its floor), profile `perf` only. Scratch and tools `C:/kelvin-build/tmp-speed-undo/a44`: `b.sh` (cargo on drive C, 21 GB guard), `bD.sh` and `bdD.sh` (cargo on drive D, in the foreground and detached; on this disk `bd.sh` is the same file as `bD.sh`), `actions.py` (A39's action script; `SEQ=<file>` picks the action list: `seq_e.py` board edits through the new entries, `seq_sch.py` schematic edits, `seq_i.py` inspector edits; `SAVE=1` saves at the end, `KEEP=1` keeps the saved project), `rounds.sh` (rounds on both adapters), `frames.py` (the tables below), `snaps.py` (A41's 14 snapshot cases and 4 new ones), `ec.py` (the `edit-click` count). Programs and run output under `D:/kelvin/build/run-edit-entry`: `bin-start/` (`c01596ea3`), `bin-end/` (`fd54d0a39`).

## The design as built

1. **One dispatch: `State::engine_send(call, preview, then)`** (`shell/engine_away.rs`). When the engine may leave (`may_go_away`: a waker, after the first frame, board or schematic view, engine present, nothing away), the call runs on A39's command thread. `preview` is a change of the shown scene that is already in place and that the return undoes before the refresh: `Preview::Hidden` (A39's delete hide, board view only), `Preview::Moved` (the dragged items, translated by the drag). `then` is the rest of the caller's code after the old `engine_call`; it runs on the return after the toast, in the old order. Without a waker (tests) or in another view, `engine_send` undoes the preview, runs `engine_call` and then `then` at once: the old path.
2. **`engine_send_after_undo(call, then)`**: the drop of a carried placement (footprint from the chooser, palette placement, paste, duplicate, pin wire). The thread runs the undo of the carried item and then the call; the return replays the old `put_back` (history refresh, empty selection) and then the call's tail, in the old order. When the engine may not leave, it runs the old path inline.
3. **The next frame for choices that close a panel: `run_soon(action)`, `send_soon(call, then)`, `State.next_step`.** A palette or menu pick and a form's Apply close their panel in the handler. Rune runs no view during a hold, so a command sent away in that handler would leave the palette drawn until the engine returns. The pick is kept as `next_step`; the frame commits with the panel closed; the next `poll` runs the step first and returns at once when the engine went away. Rune's new `AppSpec::hold_input` (`vendor/rune`: `tooling.rs`, `runtime.rs`, `hot.rs`, `runtime/frame.rs`) holds queued input in order while a step waits, but lets `poll`, views and commits run; Kelvin's `holds_input` is `next_step.is_some()`.
4. **The return** (`take_engine_back`, A39's hand-back): `undo_preview(preview)` replaces the delete-only unhide, a `Returned::PutBack` arm replays the put-back, and `then` runs after the toast. `tools::inline_drag::sync_block` does nothing while the engine is away (the drop's `then` runs it on the return, as the old code ran it after the command).
5. **Display options in a background job** (`pcb::spawn_display`, `State::display_later`, called from `apply_board_display`): sketch pads, sketch tracks and vias, zone display modes and the other board display options rebuild the shown board on the thread `kelvin-board-display` through A41's `rebuilding` channel and `install_board`. A41's preconditions (`view_in_background`) apply. One exception keeps both background jobs (A41's restyle and this one) on the frame: after an opacity step (`OpacityUp`/`OpacityDown`), the frame path leaves the stepped opacity in the layers panel while `BoardScene::set_view` resets the drawn alpha, and `install_board` would read the reset alpha into the panel. `State.layer_alphas_stepped` marks that state from the step to the next `read_layer_alphas`. The start commit had this difference in A41's restyle job too (high contrast after an opacity step and a display change); the extended test found it.

## Entry points

| Entry point | Group | Path |
| --- | --- | --- |
| Edit keys on the board: undo, redo, delete, rotate, flip, lock | (a) | A39 |
| Edit keys on the schematic: undo, redo, delete, rotate (`r`), mirror (`x`, `y`) | (a) | A39's path, `may_go_away` now includes the schematic view; `edit_tail::defers` includes the schematic rotate and mirror actions |
| Drop of a move (board view; plain move, snapped or axis-constrained; drag and move tool) | (a) | `tools::edit::commit` → `engine_send(item.move, Moved)` |
| Command palette pick of a deferred edit | (a) | `palette::activate` → `run_soon` |
| Menu bar and context menu pick of the same | (a) | `palette::menu::pick` → `run_soon` |
| Palette forms and the dialogs that apply through them (align, array, text, text box, barcode, outset, delete items, convert to zone, rotate items ... every command form that is not modeless) | (a) | `palette::form::apply` → `send_soon` |
| Draw tools' commit: line, arc, rectangle, circle, polygon, zone, rule area, cutout, similar zone, table, dimension, point, bezier | (a) | `tools::draw::commit_then` → `engine_send` |
| Via placement (click, and the net card) | (a) | `engine_send(board.add_via)` |
| Paste (start of the carry) | (a) | `clipboard` → `engine_send`, the carry starts on the return |
| Duplicate (start of the carry) | (a) | `tools::edit::duplicate` → `engine_send` |
| Drop of a carried placement: footprint, palette placement, paste, duplicate, pin wire | (a) | `engine_send_after_undo` |
| Board display options: sketch modes, zone display modes | (a) on the display thread | `display_later` |
| Drop of a move that the API staged, a drop with pattern or keep-connections or individual moves | (c) | the old path; each needs the command result in the same handler (the API reply, the pattern pick, the per-item loop). Not done in the time limit |
| Inspector property edits | (c) | measured 6.2 to 10.8 ms on the frame on jetson (UHD), 7.7 to 18.8 ms on the RTX: over the 2 ms bar of group (b). Not moved: the commit result drives the panel in the same handler (a refusal is shown in the row; Tab travels to the next row of the changed item). A `then` that carries the row state would move it |
| Modeless forms | (c) | the form reads the result at once to stay open with the new values |
| Design block commands | (c) | `engine_call` handles their summary itself |
| Route tool end (`route.finish`, `route.drag_fix`, via placement in the router) | (c) | `tools::route::step` uses the router session in the engine; the step result (layer, routing state, preview, the next anchor) drives the tool in the same handler |
| Agent proposal accept (`settle_proposal`), API staged calls (`stage_api_call`) | (c) | `Engine::apply(Transaction)` with the agent author and a reply channel to the client. Not done in the time limit: a `Returned` arm that carries the reply sender would move it |
| Flip view | (c) | positions change; a click during the job would pick on the unflipped board. A fix needs every pointer input to wait |
| Footprint editor, symbol editor | (c) | not measured in the time limit; `may_go_away` is false there |
| A35's waits (a drag that starts an edit, double click, right click, an edit key with several items selected) | (c) | the drag start reads scene handles that `install_board` replaces; the rotation centre of several items comes from the shown bounds; the context menu and the properties dialog read the engine's board. Each needs a wait for the engine, which is what A35 does |
| Rotate and flip preview by a prim transform | (c) | not exact: `footprint_rotate.rs` (keep upright) changes text orientation, and a flip changes layers |

## Measurements

Program `bin-start` (`c01596ea3`) against `bin-end` (`fd54d0a39`), jetson board, 1440x900, 120 fps, headless. f0 = the frame of the action, f1 = the next frame, rest = the worst frame in the 400 ms after; median over rounds; [worst frame of all rounds]. Compilers of other streams during the rounds (rustc processes): start `seq_e` rounds 0 to 4; end `seq_e` rounds 8, 5, 3, 2, 0, 0; end `seq_sch` and `seq_i` rounds 0 to 3. Round 1 of the end program ran beside 8 compilers; the worst frames of the drop and the palette undo on the RTX (92.1 and 98.8 ms) are from that round.

### Board edits (`seq_e`, 3 rounds)

| Action | RTX 4070 Ti start | RTX 4070 Ti end | UHD 770 start | UHD 770 end |
| --- | --- | --- | --- | --- |
| drop (move U21) | 5.8 / 2.1 / 63.6 [66.7] | 6.4 / 2.0 / 51.2 [92.1] | 7.0 / 3.5 / 95.8 [102.6] | 6.7 / 3.1 / 31.4 [34.5] |
| sketch pads (palette) | 745.5 / 2.1 / 4.9 [1085.6] | 13.5 / 4.0 / 6.4 [53.1] | 618.7 / 4.6 / 12.6 [1276.9] | 15.0 / 5.0 / 21.0 [31.1] |
| sketch pads back | 625.6 / 2.5 / 2.8 [843.0] | 11.3 / 5.3 / 8.4 [30.3] | 582.9 / 5.0 / 12.0 [719.2] | 14.1 / 4.1 / 12.0 [16.8] |
| undo (palette) | 36.3 / 2.5 / 10.0 [43.7] | 7.8 / 2.0 / 34.2 [98.8] | 37.0 / 3.4 / 15.8 [41.2] | 12.1 / 4.1 / 59.2 [70.0] |
| redo (palette) | 57.9 / 3.3 / 13.7 [60.5] | 9.3 / 2.4 / 35.5 [37.8] | 53.6 / 4.5 / 29.1 [58.5] | 11.0 / 4.8 / 36.9 [52.6] |
| rotate form open | 85.7 / 3.9 / 122.4 [146.4] | 67.4 / 3.2 / 44.0 [72.8] | 74.0 / 5.8 / 122.3 [131.1] | 84.9 / 5.1 / 67.0 [126.1] |
| rotate form apply | 122.4 / 3.0 / 13.5 [146.4] | 44.0 / 2.4 / 31.8 [59.3] | 122.3 / 5.5 / 27.7 [131.1] | 67.0 / 4.3 / 36.0 [71.7] |
| delete U21 (key, A39) | 7.9 / 39.4 / 6.3 [42.0] | 7.2 / 31.0 / 7.0 [42.6] | 10.3 / 33.9 / 16.6 [35.3] | 7.9 / 32.6 / 20.6 [42.0] |
| undo delete (key, A39) | 2.6 / 32.3 / 6.5 [43.9] | 2.9 / 42.6 / 8.8 [43.8] | 4.1 / 43.9 / 13.2 [49.6] | 3.4 / 28.6 / 11.9 [46.7] |

Commands on the thread: start 2 per round (A39's delete and undo), end 6 per round (the drop, the palette undo and redo, the form apply, delete, undo). Commands on the frame in the end program: 0 in `seq_e`. Command time and the time to its return (ms), end program: drop 20.2 to 134.9 (return 20.9 to 273.7; the 134.9/273.7 run is round 1 beside 8 compilers), palette undo 5.3 to 14.2, palette redo 9.2 to 13.4, form apply 12.9 to 27.3. The drop shows its result at once (the items stay where the drag left them); a palette pick closes the palette on the next frame and shows its result on the return frame.

The rotate form's open frame (67 to 85 ms) is the form's preview check (`palette::form::check` → `preview_batch_output`), not an edit: not moved.

### Schematic edits (`seq_sch`, 2 rounds)

| Action | RTX start | RTX end | UHD start | UHD end |
| --- | --- | --- | --- | --- |
| select all | 72.5 / 4.4 / 6.1 [111.7] | 30.7 / 5.0 / 5.1 [30.9] | 44.8 / 6.0 / 13.7 [47.4] | 36.9 / 4.9 / 7.7 [39.4] |
| rotate (whole sheet) | 1045.0 / 1.6 / 2.2 [1147.0] | 1.4 / 279.1 / 2.0 [288.9] | 976.4 / 3.0 / 4.8 [1239.4] | 1.9 / 239.4 / 3.6 [258.2] |
| undo | 324.8 / 1.8 / 2.3 [373.5] | 1.8 / 283.4 / 2.2 [289.0] | 287.9 / 3.4 / 5.2 [311.6] | 2.9 / 246.1 / 3.8 [248.1] |
| delete | 65.4 / 1.7 / 2.3 [76.8] | 1.6 / 38.1 / 1.6 [42.7] | 43.4 / 2.8 / 31.2 [54.1] | 2.9 / 35.5 / 8.2 [38.3] |
| undo delete | 327.4 / 1.6 / 3.3 [346.6] | 1.0 / 289.9 / 1.8 [313.1] | 332.1 / 2.9 / 10.0 [332.1] | 2.8 / 293.6 / 7.3 [294.6] |

The worst frame of a schematic edit falls from 1,147 to 289 ms (RTX) and from 1,239 to 258 ms (UHD). The rest is the return frame: the sheet refresh of the hand-back (A43's `refresh_documents`). Command on the thread: rotate 471.0 to 515.2 ms (RTX), 337.7 to 376.0 ms (UHD).

### Inspector edits (`seq_i`, 2 rounds)

| Action | RTX start | RTX end | UHD start | UHD end |
| --- | --- | --- | --- | --- |
| orientation 90 | 203.5 / 2.1 / 7.8 [313.4] | 82.7 / 2.4 / 7.3 [94.2] | 100.7 / 4.4 / 12.5 [134.0] | 56.4 / 3.2 / 7.5 [66.1] |
| position X 150 | 122.6 / 3.0 / 9.4 [153.7] | 63.1 / 1.7 / 6.4 [74.4] | 83.3 / 4.3 / 12.6 [84.2] | 72.9 / 4.1 / 18.5 [79.3] |

No inspector code changed; the difference is A41's and A43's work after the start commit plus run-to-run noise. The inspector command on the frame: 6.2 to 10.8 ms (UHD), 7.7 to 18.8 ms (RTX).

### Not met

The bar (every frame under 8.33 ms on the RTX and 16.7 ms on the UHD) is not met. The frames over it: the return frame of every command (30 to 60 ms on the board, 240 to 290 ms on the schematic: the refresh in A43's hand-back), the drop's return (21 to 51 ms), the form preview check (44 to 85 ms), the inspector (56 to 83 ms), the delete's return (31 to 43 ms, A39).

## Proof

| Check | Result |
| --- | --- |
| `engine_away_tests`, `shown_board_tests`, `edit_tail_tests` | 11 of 11 pass. New: the move drop, palette picks, keys and a click sent while the engine is away end as inputs sent one at a time (board, selection, components, undo depth, toasts); the same on the schematic; A41's view test extended with sketch pads, zone outline, sketch pads with high contrast, zone filled. A41's two edit-tail tests (`a_third_edit_key_on_one_selected_item_...`, `a_view_key_sent_while_a_rebuild_runs_...`) fail at the start commit (run on the start sources at 06:54: both fail at the same lines): their keys go to A39's thread since A39's merge. They now take the engine back before they look at the rebuild |
| Snapshots: A41's 14 cases and 4 new (`e-drop-undo`, `e-sketch`, `e-form-rotate`, `e-drop-delete`), start against end | RTX 0 different pixels in all 18; UHD 0 different pixels in all 18 |
| Saved files (`SAVE=1 KEEP=1`), start against end | `seq_e` (both adapters), `seq_sch`, `seq_i`: every board and schematic file equal, except one table `uuid` in `power.kicad_sch`, which the loader makes at random for a table without one (two start runs differ in the same way: `8886431f` and `d26c7eff`). `.history` differs by commit time |
| UHD `edit-click`, 40 runs of the end program against the start program's picture | 0 wrong pictures of 40 |
| `cargo check --profile perf --workspace --all-targets` | passes |
| `cargo run --profile perf -p xtask -- comments` | 0 forbidden |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,540 passed, 2 failed, 26 ignored (188 s). The known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, and `board_rebuild_tests::a_selected_footprint_deleted_while_a_rebuild_runs_is_described_from_the_shown_board_without_a_panic` ("a click picks from the drawn board", line 148). That test fails at the start commit too (run on the start sources at 06:54, same line, 3 of 3 runs alone): it is not this branch's. It uses `engine_apply` with no key and no new entry point; my diff does not touch its path |
| `cargo test --profile perf -p kelvin-render --lib` | 84 passed, 0 failed |
| `px.sh` | not run: it compares the render crate's `pcb_snap` program, and this branch changes 0 lines in `crates/render` and `crates/engine` |

## Waiting on the disk

Drive C under the 21 GB floor from 04:30 to about 05:18 (19.1 to 20.6 GB, other agents' builds). I pruned my build folder's stale artifacts (470 MB). From 05:18 builds ran on drive D (rule 33; drive D 63.8 GB free, floor 60 GB), on a copy of the build folder. From 05:40 drive C had 22 to 29 GB free and builds ran on drive C again.
