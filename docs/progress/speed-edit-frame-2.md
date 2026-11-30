# Progress: the frame of an edit, part 2 (stream `speed-edit-frame-2`, item A20)

Branch `speed/edit-frame-2` (from `dev` `52aab4c44`), worktree `t3-7767a27a-587b0b997f742fc8`. Board: jetson-agx-thor-baseboard, a fresh copy for each run.

Build directory: `C:/kelvin-build/target-speed-ui` until 08:01, then `D:/kelvin/build/target-speed-ui` (rule 33: drive C was under 21 GB from 07:31 to 08:01; the folder was moved, it is the same build). Profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-ui`.

Programs (`C:/kelvin-build/tmp-speed-ui/`):

- `a20-before/kelvin-app.exe`: `perf` build of the start commit `52aab4c44`.
- `a20-after/kelvin-app.exe`, `xtask.exe`, `board_mem.exe`: `perf` builds of `661564753` (the code; `f5039d908` changes only test and xtask sites).
- `a20-start/board_mem.exe`: `board_mem` of the start commit, built from `git archive 52aab4c44` in `D:/kelvin/build/src-speed-ui-start` with its own build directory.
- `a20-probe1` … `a20-probe7` (deleted after the measurement): builds with temporary timers (never committed). `probe1` has the engine changes and the start commit's app code; `probe7` has all changes except the zone damage cut.

## Tools

- A13's `tools/actions.py`, A12's `tools/snaps.py` and `tools/kprobe.py`.
- `tools/a20-cargo.sh` (drive C) and `tools/a20-cargo-d.sh` (drive D): the cargo wrappers of this item; each prints the free space and the compiler count, and stops under the floor.
- `tools/a20-probes.py`, `a20-probes2.py`, `a20-probes3.py` (`undo` removes): the temporary timers (`kprobe <name> <ms>` on stderr).
- `tools/a20-engine-tests.sh`: runs every engine test program directly with the environment of `.cargo/config.toml`.
- `a20-conn-boards.txt`: the 27 boards of `connectivity-digest` (the six bench boards, 21 corpus boards), rebuilt from the names in `C:/kelvin-build/tmp-bench/clip/proof/con.out`.

## What changed

1. **The ratsnest after a commit runs on a thread** (`crates/engine/src/core/design.rs`, `pcb/connectivity/mod.rs`). `ConnectivityData::rebuild_ratsnest` is the part of `internal_recalculate_ratsnest` after the net propagation (cluster search for the ratsnest, the nets' node lists, triangulation and spanning tree of each dirty net). With `Design::ratsnest_later` set (`Engine::set_ratsnest_later`, set only by the app at project install), a commit, undo or redo runs the net propagation in line (its net changes go into the undo record) and hands the `ConnectivityData` and the board snapshot (`Arc<Board>`) to the thread `kelvin-ratsnest`. `Design` holds the connectivity in `LiveConnectivity` (`OnceLock` plus the thread handle): `Design::connectivity`, `live`, `board_and_connectivity_mut` and the next commit wait for the thread first. Nothing changes the board or the connectivity between the hand-off and that wait, so the result is the in-line result by construction. The CLI, MCP and the engine tests keep the in-line path. The app shows the lines of A13's rebuild thread as before; no second computation of the shown lines exists.
2. **The board lists are shared** (`crates/engine/src/pcb/board.rs`, `shared.rs`). `Board::tracks`, `zones` and `drawings` are `Shared<Vec<_>>`. `&Shared<Vec<T>>` and `&mut Shared<Vec<T>>` are `IntoIterator`, so `for x in &board.tracks` compiles unchanged.
3. **Schematic sheets are shared** (`crates/engine/src/sch/hierarchy.rs`). `LoadedScreen::screen` is `Shared<Screen>`; `LaterWrite::Screen` holds a `Shared<Screen>`, so the explicit Save hands the save thread a pointer for each sheet.
4. **The document refresh** (`crates/app/src/shell/model.rs`, `mod.rs`). The component list is kept when the edit is board-only and every footprint keeps its uuid, reference, value, footprint id and path (`model::same_components`, compared with the board of the last build, `State::doc_board`). The net list is read from the design (the `nets` query stays for the API); net classes come from `NetClassCache`, which keeps `NetClasses` and the class of each net name for one `NetSettings` value (`NetClasses::effective_name` is a function of the settings and the name).
5. **The selection description** (`crates/app/src/shell/stage.rs`, `pcb.rs`). It leaves the component's schematic symbol ids out of the board item search, and it uses the painted index of the shown `Pcb` also for the board that the `Pcb` was carried to (`Pcb::carried_to`, `indexes_board`): A13's carry keeps the lists and the footprint parts, so the indexes match. Before, every selection of a footprint with symbols scanned the whole board (326,626 footprint lines on jetson, twice).
6. **Zone damage** (`crates/engine/src/core/pcb_zone_damage.rs`): each zone's box is computed once per commit, not once per damaged pad and drawing.

## Changed public types and sites

| Type | Change | Changed sites |
| --- | --- | --- |
| `kelvin_engine::pcb::board::Board::tracks` | `Vec<BoardTrack>` to `Shared<Vec<BoardTrack>>` | 6 (with zones and drawings): `board.rs` default, `specctra/import.rs` (2), `pcb_courtyard_conflicts.rs`, `pcb_item.rs` (`into_inner` before `into_iter`), `pcb/table.rs` test |
| `Board::zones` | `Vec<Zone>` to `Shared<Vec<Zone>>` | (in the 6 above), `crates/render/src/library.rs` (1 line, `.into()`) |
| `Board::drawings` | `Vec<Drawing>` to `Shared<Vec<Drawing>>` | (in the 6 above), `clipboard.rs`, `drc/describe.rs`, `drc/geometry.rs`, `crates/render/src/library.rs` (1 line) |
| `kelvin_engine::pcb::shared::Shared<T>` | `IntoIterator` for `&Shared<Vec<T>>` and `&mut Shared<Vec<T>>` | new impls |
| `kelvin_engine::sch::hierarchy::LoadedScreen::screen` | `Screen` to `Shared<Screen>` | 23 construction sites (`.into()`), 2 in xtask, 3 in `crates/render/src/library.rs`, 6 others (`item_effects.rs`, `sch_import.rs` (2), `sch_io_eagle.rs`, eagle test, `palette/form.rs`) |
| `kelvin_engine::core::design::Design` | private `connectivity: Option<LiveConnectivity>`; new `pub ratsnest_later: bool` | 5 accessors in `design.rs` |
| `kelvin_engine::core::Engine` | new `set_ratsnest_later(bool)` | 1 caller (app install) |
| `kelvin_engine::pcb::connectivity::ConnectivityData` | new `rebuild_ratsnest` (the tail of `recalculate_ratsnest`) | 0 |

## Numbers

### The action frame (jetson, `actions.py`, `SAVE=1`, `a20-before` against `a20-after`, back to back, 2 compiler processes of other agents beside each run)

Frame CPU in ms, the worst frame of each action.

| Action | RTX before | RTX after | UHD 770 before | UHD 770 after |
| --- | ---: | ---: | ---: | ---: |
| drop of U21 (move) | 135 | 50 | 89 | 59 |
| rotate | 145 | 65 | 132 | 83 |
| flip | 175 | 84 | 173 | 106 |
| undo | 228 | 107 | 150 | 96 |
| redo (palette) | 136 | 80 | 120 | 84 |
| lock (property change) | 160 | 84 | 226 | 129 |
| unlock (property change) | 153 | 70 | 203 | 77 |
| delete of U21 | 92 | 53 | 100 | 61 |
| undo of the delete | 175 | 73 | 113 | 42 |
| delete of a track segment | 81 | 37 | 72 | 34 |
| explicit Save (Ctrl+S, 21 files) | 110 | 15 (21 in a second run) | 124 | 25 |

A second RTX run of the after program (3 compilers beside): undo of the delete 56, delete of U21 47, delete of the track 33 (the 12.75 s frame). The frame after the install (not this item: `Renderer::sync`, A19) varies with load: the undo of the delete gave 288 ms (RTX) and 300 ms (UHD 770) in the first after run, 103 ms in the second, 127 to 174 ms before.

A first before run of the morning (4 compilers beside): 68 to 150 (RTX), 58 to 142 (UHD 770); the timer runs of the after code: 33 to 118 (RTX).

### The parts of the action frame (RTX, timers)

"Start" is A16's timer run on its head (the engine side of `52aab4c44`); "start app" is `probe1` (the start commit's app code); "after" is `probe7` (all changes but the zone damage cut). Every part over 1 ms. The rotate frame, as an example: start app 96 ms = key handler 70.6 (commit 21.8, refresh 48.3) + view 6.2 + encode 16.3 (upload 9.4); after 73 ms = key handler 51.6 (commit 20.2, refresh 30.7) + view 6.3 + encode 15.0 (upload 9.0).

| Part | start | start app (`probe1`) | after (`probe7`) |
| --- | --- | --- | --- |
| engine commit (`apply_batch`), all | 35 to 59 | 16 to 27 (p50 22) | 13 to 29 (p50 20) |
| · board copy (`Arc::make_mut`) | 10 to 29 | 1.5 to 5.5 | 1.9 to 2.8 (one 11.5 under load) |
| · ratsnest rebuild | 20 to 40, on the frame | thread 16 to 35 (one 661 under load), frame wait 0.01 | thread 15 to 63, frame wait 0.007 to 0.015 |
| · net propagation (in line, KiCad's `PropagateNets`) | in the 20 to 40 | 6 to 15 (p50 9.6) | 6.5 to 11 (p50 9.5) |
| · command run (move, rotate, …, incl. the connectivity item update) | not split | not split | about 5 |
| · zone damage (`mark_dirty`) | not split | not split | 1.6 to 2.4 (cut afterwards, not measured) |
| · push hooks (wires, teardrops) | not split | not split | 0.5 to 0.9 |
| engine undo or redo | 56 to 76 | 12 to 21 | 14 (one 48 under load) |
| refresh (`refresh_parts`), all | 17 to 49 | 37 to 56 (p50 44) | 23 to 43 (p50 26) |
| · `prepare_board_rebuild` | 4 to 24 | 16 to 33 | 15 to 33 |
| ·· `Pcb::repaint` of the edited items (`BoardScene::update_item`, render crate) | | | 14 to 30 (p50 23) |
| ·· scene copies for the rebuild job (2) | | | 0.5 to 1.3 each |
| · `Document::from_engine` | 8 to 14 | 10 to 13 (p50 10.8) | 1.9 to 8.3 (p50 2.3) |
| ·· net list | | 3.5 to 6.6 (p50 5.4) | 0.9 to 1.7 (p50 1.3) |
| ·· component list | | 2.9 to 6.2, every edit | 4.4 to 6.6, only when footprint keys change (4 of 10 refreshes) |
| · `set_selection` | 10 to 12 | 10 to 13 | 1.4 to 2.1 |
| ·· selection description (board item search) | | 7.4 to 11.7 | 0.6 to 0.9 |
| view build (`shell::view`) | no timer | 6 to 10 on edit frames | 2 to 6 on edit frames |
| canvas encode (`render_layers` + upload) | no timer | 10 to 17 | 9 to 17 |
| · `Renderer::sync` upload of the repainted items | no timer | 6 to 13 | 9 to 14 |

### The board copy (`board_mem clone`, jetson, 2 compilers beside)

| Copy | before | after |
| --- | ---: | ---: |
| whole board (median of 7) | 9.34 ms | 0.90 ms |
| edit: move U21 | 9.64 ms | 1.06 ms |
| edit: delete U21 | 10.17 ms | 0.90 ms |
| edit: one track width | 9.54 ms | 4.27 ms (the track vector, 25,386 tracks, is copied) |

The "before" of this table is the `board_mem` of A16's branch (footprints already shared), not of the start commit; the copy code of the two is the same.

### Batch side (`board_mem`, jetson and vme-wren)

`a20-start/board_mem.exe` (start commit) against `a20-after/board_mem.exe`, `board_mem <board> 5`, runs 1 to 4 of each call (run 0 warms the cache).

| Board | Measure | start | after | change |
| --- | --- | ---: | ---: | ---: |
| jetson | parse, median of 12 (start first in each pair, 5 to 6 compilers beside) | 0.168 s | 0.180 s | +7 % |
| jetson | parse, median of 32 (after first in each pair, 3 to 5 compilers beside) | 0.167 s | 0.168 s | +0.6 % |
| jetson | peak during parse | 221.7 MB | 221.7 MB | 0 |
| jetson | model | 114.0 MB | 114.0 MB | 0 |
| jetson | allocations | 1,850,439 | 1,850,778 | +339 (+0.02 %) |
| vme-wren | parse, median of 12 (start first, 4 to 5 compilers beside) | 0.259 s | 0.256 s | −1 % |
| vme-wren | peak during parse | 194.8 MB | 194.8 MB | 0 |
| vme-wren | model | 125.9 MB | 125.9 MB | 0 |
| vme-wren | allocations | 2,483,880 | 2,484,072 | +192 (+0.01 %) |

The +7 % of the first jetson set follows the order of the calls: with the order reversed, the second program of each pair was again the slower one, and the medians are equal. The parse code itself did not change. The extra allocations are one `Arc` for each of the three lists of each parse piece (`piece_seed` and the `append` in `join_pieces` copy the empty shared list of the seed once). The connectivity peak over the model (`board_mem` line `connectivity`) varies from run to run in both programs (start 179 to 304 MB, after 185 to 373 MB), because the connectivity search runs on threads; its data sizes are equal (75.2 and 128.0 MB). No measure rises over 3 %.

## Proof of identical results

- Snapshots (`snaps.py`, RTX, jetson, `a20-before` against `a20-after`): 0 different pixels in each of the 8 pairs (board, selection, menu, drag, dropped, edit-click, click-menu, click-end). Files `C:/kelvin-build/tmp-speed-ui/snaps/a20-before/*.png`, `.../a20-after/*.png`.
- End state of the action run with Ctrl+S: `work-actions/end-a20-before-4070.png` against `end-a20-after-4070.png` 0 different pixels; the same for the UHD 770 pair: 0. Opened and judged `end-a20-after-4070.png`: U21 back with its ratsnest lines, the toasts "Undone", "Delete items" and "Saved" (21 files), the status "Saved".
- Saved files of that run (`work-actions/kept-a20s-before` against `kept-a20s-after`, deleted after the comparison to keep the scratch folder under 500 MB): 24 files, 23 byte-identical; `power.kicad_sch` differs in line 11329 only (the random uuid of a table without uuid in the source file). The saved board differs from the source board, so the edits are in it.
- Engine (`cargo test --profile perf -p kelvin-engine` built, every test program run directly by `tools/a20-engine-tests.sh`): library 2,810 pass, 1 fail, 16 ignored; the failure, `library::tests::migrating_a_legacy_library_writes_the_current_format_next_to_it` (`tests.rs:179`, a temporary folder of the process), passes when run again alone, and this item does not touch the library code. The 12 integration test programs: 100 pass, 0 fail. Among the library tests the new `a_ratsnest_rebuilt_on_its_thread_after_each_edit_equals_the_ratsnest_rebuilt_in_the_commit` (pic_programmer; two engines, in line and thread; the action script's edits: move, rotate, flip, undo, redo, lock, unlock, delete, undo, delete of a track; after each, the named ratsnest edges and the written board are equal): passes.
- App (`kelvin-app --bin kelvin-app`, filters `move snap select pick click drag save autosave history props group board stage inspector undo connect ratsnest kiway vcs footprint component net`): 806 pass, 1 fail, 7 ignored. The failure is the known `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in` (`C:/kelvin-build/tmp-shell` does not exist).
- `perf` xtask (`a20-after/xtask.exe`, run directly with the environment of `.cargo/config.toml`):
  - `comments`: 0 forbidden in 0 files.
  - `pcb-roundtrip`: 602 identical (4 of them up to KiCad's heap-address order), 47 identical to the `kicad-cli` re-save only, 3 rejected by both, 0 different, 0 errors.
  - `drc-compare`: boards equal 301, different 0, no oracle 6, errors 0 (the differences file is empty).
  - `zones-digest`: 26 of 26 equal to `C:/kelvin-build/tmp-speed-zones/runs/b2.txt` by digest and board name.
  - `connectivity-digest` on the 27 boards of `a20-conn-boards.txt`: 27 of 27 equal to `C:/kelvin-build/tmp-bench/clip/proof/con.out`. That file is the recorded proof of an earlier item (00:31 today), not a run of the start commit; no program of the start commit ran this gate.
- `cargo check --profile perf --workspace --all-targets`: passes (at `f5039d908`).

## Still over the bar, with the measured cause

The bar is 8.33 ms (RTX) and 16.7 ms (UHD 770). Every action frame is still over it: 33 to 107 ms (RTX), 34 to 129 ms (UHD 770). The parts that remain, from the largest:

- **`Pcb::repaint` of the edited items, 14 to 30 ms**: `BoardScene::update_item` (crates/render) rebuilds the geometry of each item of U21 in the shown scene. Out of this item's scope (render crate).
- **The canvas encode, 9 to 17 ms**, of which the upload of the repainted items 9 to 14 ms (`Renderer::sync`, crates/render, A19).
- **The net propagation in the commit, undo and redo, 6.5 to 11 ms**: `ConnectivityAlgo::propagate_nets`, the port of KiCad's `PropagateNets` (a cluster search over the whole board). Its net changes enter the undo record, so it stays in line; the algorithm is E4's area.
- **The command run, about 5 ms**: the edit itself and the connectivity item update (`pcb_commit::changing`, `changed`).
- **The view build, 2 to 6 ms** on an edit frame (`shell::view`; not split further).
- **The component list, 4.4 to 6.6 ms**, when a footprint's reference, value, footprint id or path changes or the schematic changes.
- **The board copy on a track edit, 4.3 ms**: the track vector (25,386 tracks) is one `Shared` vector. Chunks or `Vec<Shared<BoardTrack>>` would cut it; both change how hundreds of sites match on tracks, and the time did not allow it. A footprint edit copies 0.9 to 1.1 ms.
- **The install frame after an edit, 100 to 300 ms**: `Renderer::sync` of the new scene (A19).

## Clean-up

The scratch folder is 476 MB: deleted the probe builds, the kept files of the action runs, the work board copy, and the superseded programs `a16-before`, `a16-after` and `a13-save` of this stream. The start-commit source copy `D:/kelvin/build/src-speed-ui-start` and its build directory `D:/kelvin/build/target-speed-ui-start` are deleted.

## Decisions

- The net propagation stays in the commit: its net changes are part of the commit's undo record and of the board. Only the ratsnest rebuild after it moves to the thread.
- The engine thread is the engine's own (it owns the incremental `ConnectivityData`); A13's rebuild thread builds the shown lines from scratch, as before. The brief's "use that thread" holds for the shown lines; the engine's incremental state cannot move to that thread because the engine reads it in the next commit.
- `ratsnest_later` is set by the app only. Batch commands keep the in-line path.
- `tracks`, `zones` and `drawings` as `Shared<Vec<_>>` (6 changed sites) and not `Vec<Shared<_>>` (over 100 for zones alone): a footprint edit copies none of them.
- The component and net caches are keyed on the inputs of their functions (footprint keys, `NetSettings` and the net name), so a refresh gives the same `Document` as a full build.
- No new deviation from KiCad: nothing in `docs/deviations.md`.
- Drive C was under 21 GB from 07:31; at 08:01 the build folder moved to drive D (rule 33). No cargo command ran on drive C under the floor.
- Mistake found and fixed: the first "before" `board_mem` was not the start commit's (a `| tail` hid the stop of the disk guard, and an old binary was copied); the batch table uses a build of `git archive 52aab4c44`.
