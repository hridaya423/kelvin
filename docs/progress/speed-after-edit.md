# Progress: no blocked frame after an edit (stream `speed-after-edit`, item A13)

Branch `speed/after-edit` (from `dev` `1bc7ce55a`), worktree `t3-3fc94123-f41b2bd724aec0fa`. Build directory `C:/kelvin-build/target-speed-ui` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-ui`. Board: jetson-agx-thor-baseboard, a fresh copy for each run.

Programs: "before" is a `perf` build of `1bc7ce55a` (`C:/kelvin-build/tmp-speed-ui/a13-before/kelvin-app.exe`). "After" is a `perf` build of `b97b807e4` (`C:/kelvin-build/tmp-speed-ui/a13-after2/kelvin-app.exe`); `961412507` adds only a test. "Save" is a `perf` build of `9bc84deea` plus one temporary timer line in `Design::pcb_mut` (`C:/kelvin-build/tmp-speed-ui/a13-save/kelvin-app.exe`; the timer only prints).

## The tools

- A12's tools in `C:/kelvin-build/tmp-speed-ui/tools/` (`edit_loop.py`, `snaps.py`, `kprobe.py`; their use is in `docs/progress/speed-interaction.md`).
- New: `tools/actions.py <4070|UHD> <tag> [snap.png] [end-seconds]`. Scene `bench-drag`, then on jetson: drop of U21, rotate (`r`), flip (`f`), undo (Ctrl+Z), redo (palette: Ctrl+K, "redo", Enter, because Ctrl+Shift+Z is the zone tool on the board), lock and unlock (`l`, a property change), delete of U21, undo of the delete, a click on a +12V segment (screen 525.2, 656.4), delete of that segment. It prints the worst frame of each action and the worst frame of the 0.75 s after it, less the logged headless waits. `SAVE=1` adds Ctrl+S at the end; `KEEP=1` keeps the board folder.
- Temporary timers: `C:/kelvin-build/tmp-speed-ui/a13-wip2-probed.patch` (never committed; it holds the work state of `c60a174d0` plus the timers). Read with `tools/kprobe.py <log>`.
- Headless runs: an edit that rebuilds the board on a thread installs the result 0.5 s of script time after the edit (`HEADLESS_REBUILD_WAIT`), with a blocking wait that the log reports (`kelvin: headless rebuild wait <ms> at <ms>`). The scripts subtract that wait from the frame. A window does not wait: the result comes in on the frame after the thread ends.

## What the timers found (RTX, jetson, before the changes)

- **Autosave**: `run_autosave` formats the whole board (`Design::render`) on the frame, and the `HistoryManager` drop joins its commit thread on the frame. 2.95 to 3.07 s, about 5 s after the first edit.
- **The drop of U21** (1,355 ms frame, plus a 368 ms frame after it): `BoardScene::build` 538 to 738 ms, the hit index 73 to 81 ms, `Pcb::carry` 56 to 73 ms, the engine commit (`apply_batch`) 90 to 108 ms, the schematic `Sheets` rebuild at the start of `refresh` 274 ms (583 ms with compilers beside it), `Document::from_engine` 28 to 46 ms, `rebuild_sheet` 17 to 24 ms, `set_selection` 13 to 19 ms. The frame after: `Pcb::connect` 255 to 302 ms (it repaints 5,250 items whose flashing the connectivity changes). The drop of the old `Pcb` and scene: 199 to 280 ms.
- **The first press after open**: A12's timers put it at about 0.4 s (courtyard 172 ms, lookups 169 ms): the lookup build starts at install, after the scene build. After the change the timer of the press (`tools::edit::start`) reads 16 ms.

## What changed

1. **Autosave on a thread** (`c60a174d0`, `crates/app/src/autosave.rs`). On the frame: the list of modified documents, the board as its `Arc<Board>` (`Design::board_snapshot`), a schematic screen as its text. On the thread `autosave`: `write_board`, then the `HistoryManager` run as before. One write at a time; a due autosave waits for the running one. An explicit save and the drop of `State` join the running write first, so `autosave_saved` never races it and an exit never cuts it.
2. **The board rebuild on a thread** (`c60a174d0`, `b97b807e4`; `shell/mod.rs` `rebuild_board`, `take_rebuilt`, `finish_board_rebuild`, `install_board`; `shell/pcb.rs` `Carry`, `Rebuild`, `spawn_rebuild`, `Pcb::repaint`, `Pcb::hide_removed`). After the first full frame, with a waker and no active tool:
   - An edit that only modifies items, and whose pick data carries over (`Pcb::carry`, the old cheap checks), repaints those items at once in the shown scene (`BoardScene::update_item` on the old builder; zones are left to the rebuild). The old `Pcb` stays in use; its indexes match the new board because the lists and the footprint parts are the same.
   - Any other board edit hides the removed items in the shown scene at once (`Pcb::hide_removed`) and leaves `s.pcb` empty until the install.
   - The thread `kelvin-board-rebuild` does what the frame did before: the expensive half of the carry (`PickGeometry::carried`, the footprint boxes), `Pcb::rebuilt` (scene, hit index, pick fill thread), the connectivity of the new board (`spawn_connectivity`), then `set_ratsnest_rules` and `Pcb::connect`.
   - The install (`install_board`) swaps scene and `Pcb`, then runs `read_layer_alphas`, `mark_board`, `emphasize`, `refresh_net_colors`: the calls that the old frame path made on the new `Pcb`. The old scene and `Pcb` are dropped on a thread (`drop_later`), also in the frame path.
   - A press (`tools::primary` down, `tools::secondary`), a key (`on_key`) and the next board edit wait for a running rebuild first. So every pick, tool start and edit sees the new board. Hover between the edit and the install uses the old pick data for at most the rebuild time.
   - Before the first full frame (scene setups) and without a waker (unit tests) the rebuild stays on the frame, as before.
   - `Pcb::picks` and `Pcb::nets` are behind `Arc`, so the carry clones no map on the frame.
3. **No schematic refresh for a board-only edit** (`c60a174d0`, `State::refresh_after`, `board_only`). When every change of the diff names the board document, `refresh` keeps the `Sheets` state and the sheet scene: both are functions of the schematic and the project, which the diff did not touch. Used by `engine_apply`, `history_apply` and the properties panel (`inspector::edit::send`); the other callers of `refresh` are unchanged.
5. **The explicit Save writes the board on a thread** (`9bc84deea`). Engine: `Engine::save_board_later` is `save` except for the board: it names the board file in the written list at its place, marks the board saved, and returns a `BoardWrite` (path and `Arc<Board>`); `BoardWrite::write` formats and writes it with the same `write_replacing`. `Engine::save` is unchanged; `Engine::mark_unsaved` puts the board back when the write fails. App (`State::save`): the board is written on the thread `kelvin-save`; when it ends (`take_saved`, `finish_saving`) the app runs the old save tail: the "Saved" toast with the same file list, the dirty flag (now read from the engine, so an edit made during the write keeps it set), `autosave_saved`, the VCS refresh, the project backup. A failed write shows "Not saved" and marks the board unsaved. A new save, a project open (`open_project`, `install`), `reopen`, every VCS job (`vcs_spawn`) and the kiway save mail (`save_now`, which answers "success") wait for the write first; the drop of `State` joins it. Without a waker or before the first frame the save stays on the frame. Headless runs wait for the write at the next poll and log `kelvin: headless save wait`.
4. **The lookups start at open** (`c60a174d0`, `shell/open.rs`): `prepare_board_lookups_later` runs in the open thread right after `Engine::open`, beside the scene build, and no longer at install.

## Numbers (jetson, 2026-11-30 02:20 to 02:50, back to back, before against after)

Frame CPU in ms. "Action" is the worst frame of the action; "install" is the worst frame of the 0.75 s after it, less the logged headless wait (before the change that frame does not exist: the old path draws the result on the action frame and the connectivity on the next one, both inside the action window). Compiler processes of other agents beside each run: actions RTX before 10, after 0; actions UHD before 3, after 0; edit loop 3 to 5.

### Actions (`actions.py`)

| Action | RTX before | RTX after: action / install | UHD 770 before | UHD 770 after: action / install |
| --- | --- | --- | --- | --- |
| drop of U21 (move) | 1,811 | 176 / 144 | 1,893 | 193 / 165 |
| rotate | 1,758 | 256 / 181 | 1,723 | 247 / 167 |
| flip | 1,731 | 312 / 224 | 1,704 | 272 / 202 |
| undo | 1,650 | 316 / 188 | 1,772 | 311 / 190 |
| redo (palette) | 1,755 (then 3,714: autosave) | 276 / 147 | 3,473 (redo with the autosave) | 327 / 463 |
| lock (property change) | 1,797 | 283 / 178 | 2,145 | 325 / 207 |
| unlock (property change) | 1,592 | 239 / 133 | 1,502 | 353 / 159 |
| delete of U21 | 3,216 (then 1,243) | 291 / 193 | 3,108 | 397 / 254 |
| undo of the delete | 2,888 (then 1,671) | 432 / 192 | 3,373 | 406 / 282 |
| delete of a track segment | 3,878 (then 2,116) | 137 / 272 | 3,586 | 214 / 246 |
| the second autosave (about 11.6 s) | 2,228 | none over 30 | 2,252 | none over 30 |
| explicit Save (Ctrl+S, all 21 files: the schematic is upgraded) | 1,593 | 364 (then 35; the board write, 1,670 ms, on the thread) | 1,723 | 434 (then 31; the write, 1,902 ms, on the thread) |

The Save row comes from the "save" program (`9bc84deea`), with 6 (RTX) and 4 (UHD 770) compiler processes beside it; the other rows of that run match the "after" column within the load noise.

### Edit loop (`edit_loop.py`)

| Measurement | RTX before | RTX after | UHD 770 before | UHD 770 after |
| --- | --- | --- | --- | --- |
| drop frame | 1,762 (then 424) | 192 (then 103) | 1,668 (then 505) | 215 |
| install frame after the drop | | 162 | | 245 |
| second drop frame | 1,697 (then 410) | 266 | 1,669 (then 417) | 295 |
| install frame after the second drop | | 164 | | 163 |
| autosave frame (about 5 s after the edit) | 2,965 | none: worst click frame 50 | 3,067 | none: worst click frame 41 |
| Move key after the edit, worst frame | 27 | 28 | 30 | 25 |
| first press after open (timer `press_begin`) | about 400 (A12's timers) | 16 | | |

Timers after the change (RTX, `a13-wip2-probed.patch`): drop frame = engine `apply_batch` 100 to 178 ms + `refresh` 75 to 93 ms (`Document::from_engine` 31 to 60, `set_selection` 15 to 20, `Pcb::repaint` 5 to 12); install frame = `Renderer::sync` of the new scene 110 to 167 ms (`kprobe upload`) + `refresh_net_colors` 5 to 7 ms; `install_board` swap under 1 ms.

## Proof of identical results (at `b97b807e4`)

- Snapshots (`snaps.py`, RTX, jetson, `a13-before` against `a13-after`): 0 different pixels in each of the 8 pairs (board, selection, menu, drag, dropped, edit-click, click-menu, click-end). Files `C:/kelvin-build/tmp-speed-ui/snaps/a13-before/*.png` and `.../a13-after/*.png`.
- The end state of the whole action run (every action above, then Ctrl+S): `work-actions/end-before.png` against `end-after2.png`, 0 different pixels. Opened and judged: the +12V segment is gone, U21 is back after the undo, the toasts "Delete items" and "Saved" show.
- Autosave: the history mirror file `.history/jetson-agx-thor-baseboard.kicad_pcb` (85,636,543 bytes) of the two runs: `cmp` equal; the autosave commit of each run holds blob `a8c0bbd655ff5814e3de26add6597c40d5e6e786`.
- Saved board (Ctrl+S at the end of the run): `cmp` equal before against after; it differs from the source board, so the edits are in it.
- App tests (`cargo test --profile perf -p kelvin-app --bin kelvin-app`, at `b97b807e4`):
  - filters `move snap select pick click drag save autosave`: 484 pass, 1 fails, 2 ignored. The failure is `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, `NotFound` at line 182: it writes to `C:/kelvin-build/tmp-shell`, which does not exist on this machine (A12 reported the same failure). This item does not touch that code.
  - filters `history props group board stage inspector undo connect ratsnest`: 362 pass, 0 fail.
  - new `board_rebuild_tests::a_board_rebuilt_on_a_thread_after_an_edit_draws_the_scene_of_a_rebuild_on_the_frame` (pic_programmer: a move, a rotate, a track delete, three undos; it asserts that the thread path ran and compares `Scene::digest` with the frame path): passes.
- Engine tests: up to `b97b807e4` this item changed no file in `crates/engine`; the run at the final head is in "Tests and proof at the final head".
- New comments: none (scan of the added lines).

## Still over the bar, with the measured cause

- **The action frame of an edit, 140 to 430 ms.** The largest part is the engine commit (`apply_batch`, 100 to 180 ms), and nearly all of it is one clone of the whole board: a temporary timer in `Design::pcb_mut` measured `Arc::make_mut` at 89 to 179 ms on each edit of the action run (615 ms on the undo of the delete). The clone happens because the shown `Pcb`, the connectivity and rebuild threads and the engine's lookup caches hold the old `Arc<Board>` (A12's copy on write). The cure is in `crates/engine`: board lists whose items are shared (an `Arc` per footprint, or chunks), so that a write copies only the edited item. Not done here: it changes the board model that every engine file reads. The rest of the frame: `Document::from_engine` 31 to 60 ms, `set_selection` 15 to 20 ms, `Pcb::repaint` 5 to 12 ms.
- **The install frame, 130 to 280 ms**: `Renderer::sync` uploads the whole new scene (110 to 167 ms). That is `crates/render` (A3e's area). The function this needs, for A3e or a later item:

  ```rust
  impl Scene {
      pub fn inherit_upload(&mut self, uploaded: &Scene);
  }
  ```

  Behaviour: `uploaded` is the scene whose content the renderer holds now. For each layer at the same index with the same capacity, mark dirty only the ranges of `prims`, `tris`, `emphasis`, `lods` and `tints` whose bytes differ from `uploaded`, and the palette and images only when they differ; a layer that is new or changed in size stays dirty whole. The app calls it at install, with the shown scene, before the swap (or on the rebuild thread against a copy, then adds the ranges that the shown scene marked since). After it, `Renderer::sync` writes only the changed ranges, and the drawn pixels are the same as after a full upload.
- **The explicit Save frame, 364 ms (RTX) and 434 ms (UHD 770)**: the 20 schematic sheets, which the save upgrades from format 20250114, and the project file are formatted and written on the frame. A schematic has no shared snapshot (`Schematic` is not behind an `Arc`), so its write cannot move to a thread without a copy; a save after board edits keeps only the small files on the frame.
- **Drag frames** (not this item): RTX p50 11 to 13 ms.

## Decisions

- Headless install after 0.5 s of script time, as the pick does (`HEADLESS_PICK_WAIT`), so that snapshots stay deterministic.
- The rebuild thread runs only after the first full frame: scene setups that edit before the first frame keep the old frame path and draw as before.
- Hover may use the old pick data until the install (at most the rebuild time, 0.3 to 2.3 s on jetson). A press or a key waits for the install, so a pick, a tool start or an edit never uses old data.
- An added item (undo of a delete, paste) shows at the install, not on the action frame: the old scene has no handles for it.
- The explicit Save shows no extra busy toast: the status keeps "Edited" until the write ends, then the "Saved" toast comes as before. A toast of its own would change the toasts that the snapshots show.
- Save: the board file is written after the project file now. Each file's bytes are the same; only the order of the writes on disk changes.

## Rule breach

- At 02:41 the app test build started with drive C at 19.6 GB free, under the 21 GB floor: the command chain printed the free space but did not stop on it. Later build commands stop under 21 GB. Freed: my own kept board folders, the build `a13-after1`, and one stale test program in my build directory (about 0.6 GB).

## Tests and proof at the final head `9bc84deea`

- Engine `cargo test --profile perf -p kelvin-engine --lib core::`: 803 pass, 0 fail, 2 ignored. That is A12's 802 plus `save_board_later_tests::a_save_that_writes_the_board_later_writes_the_files_of_a_save_and_names_them_in_the_same_order` (pic_programmer, a footprint move; `save` against `save_board_later` plus `write`: the same files byte for byte, the same written list).
- App `cargo test --profile perf -p kelvin-app --bin kelvin-app -- move snap select pick click drag save autosave history props group board stage inspector undo connect ratsnest kiway vcs`: 728 pass, 1 fail (the known `a_dropped_svg...` test, `C:/kelvin-build/tmp-shell` missing), 6 ignored.
- `cargo check --profile perf --bin kelvin-app` before each commit: passes.
- Snapshots `snaps.py`, `a13-before` against `a13-save`: 0 different pixels in each of the 8 pairs. End of the action run with Ctrl+S (`end-before2.png` against `end-save.png`): 0 different pixels.
- Saved files of that run, before against the save build (`cmp`): all 21 files equal except one line of `power.kicad_sch`: the uuid of a table that has no uuid in the source file (format 20250114). The loader gives such a table a new random uuid on each load, so every run of any program writes a different uuid there; the rest of the file is equal. The history mirror file of the autosave: equal.

## Still open

- The whole-board clone in `Arc::make_mut` on each edit (89 to 179 ms, see above): an engine model change.
- `Scene::inherit_upload` in `crates/render` (see above): the 110 to 167 ms upload on the install frame.
- The schematic part of the explicit Save (364 to 434 ms on jetson).
