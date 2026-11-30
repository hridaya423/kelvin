# Progress: shared board snapshot, indexes over edits, click and drag frames (stream `speed-interaction`, item A12)

Branch `speed/interaction` (from `dev` `b2f7c4f31`), worktree `t3-9c551615-a4e1edc0daa4600d`. Build directory `C:/kelvin-build/target-speed-ui` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-ui`.

## `dev` did not compile

`dev` `b2f7c4f31` failed in `crates/engine/src/pcb/expr/mod.rs`: `ExprBoard::footprint_changed` (from `speed/drag`) used `OnceCell`, `RefCell` and `get_mut` on caches that `speed/drc-2` had changed to `OnceLock` and `ShardedMap`. Commit `59a85759f` repairs it (`ShardedMap::retain`). The "before" program of this file is a `perf` build of `59a85759f` (`dev` plus that repair only): `C:/kelvin-build/tmp-speed-ui/before/kelvin-app.exe`. The "after" program: `C:/kelvin-build/tmp-speed-ui/after/kelvin-app.exe`, built from `925673b79`.

## The tools

- `C:/kelvin-build/tmp-speed-ui/tools/click.sh <4070|UHD> <tag>`: the click cut of `speed-click` (15 clicks, jetson, headless waits taken out), on a board copy of its own. `APP=<exe>` picks the program.
- `C:/kelvin-build/tmp-speed-ui/tools/edit_loop.py <4070|UHD> <tag>`: `--scene bench-drag` (U21 in the move tool), 40 pointer moves, a click that drops U21 (an edit of one footprint), the Move key on U21 (a press after an edit), a second drop, 6 clicks, and a left-button drag. Prints the frame CPU of each part and the `kelvin: pick geometry` lines (CPU time of each pick cache fill).
- `C:/kelvin-build/tmp-speed-ui/tools/mem.py <rest|drag> <4070|UHD> <tag>`: working set of the app on jetson in a realtime run (`psutil`), 1.5 s, 10 s and 19 s after the first full frame; `drag` also moves U21 for 8 s.
- `C:/kelvin-build/tmp-speed-ui/tools/loop.py` (of `speed-ui-pass`): drag and pan frames.
- `C:/kelvin-build/tmp-speed-ui/tools/snaps.py run <tag> <exe>` and `snaps.py diff <a> <b>`: 8 snapshots of jetson at 1440x900 on the RTX card: the board, a selection, a menu, a drag in progress, U21 after the drop, a click after the edit, the click menu and the end of the 15 clicks.
- Temporary timers: `C:/kelvin-build/tmp-speed-ui/tools/a12-probes-2.patch` (never committed), read with `tools/kprobe.py <log>`.

## What changed

1. **One board per revision, shared** (`4345dc33f`). `Design.board` holds `Arc<Board>`; `pcb_mut` and the other writers use `Arc::make_mut`, so a write copies the board only while another holder keeps the old revision. `Design::board_snapshot` hands out the `Arc`. The app's `Pcb` (pick cache fill, pick and warm-up threads), the connectivity thread and the 3D build read it in place of a copy.
   - The drag does not write to the shared board: `Engine::dynamic_ratsnest` builds its local connectivity on the shared board read-only (`connectivity::algo::NetTarget`, `ReadOnly`). KiCad's local build can write nets (`propagateConnections`); when the read-only run would write, the engine runs the old writing build, so the result is KiCad's in every case. `clear_route_ratsnest` reads only. The app's connectivity thread uses the same read-only build with the same fall-back.
   - The courtyard session copies the board without tracks, zone fills and markers, and drops the drawings of every footprint after their courtyards and boxes are built (`3decbba32`); a moved footprint is copied whole from the shared board on each call, as before.
2. **Indexes that survive an edit** (`4345dc33f`). `State::refresh` takes `BoardChange` (`None`, `Items(uuids)`, `Whole`) in place of `board_changed: bool`, built from the engine's diff (`State::board_change`). For an edit that only modifies items, `Pcb::carry` keeps the pick cache (`PickGeometry::carried`: every hull, zone area, text hit box, rendered text, text cover, text area and own cover of the untouched items), the footprint boxes (recomputed for the edited footprints), the pick map, the net map and the owner map. It falls back to a full rebuild when an edited footprint changes its fields' text, its pads (uuid, net), its drawings (uuid, kind) or its child counts, when a list changes length, when a track or zone changes its net, and for added or removed items. The fill thread then computes only the missing entries. The engine's uuid map, snap index and courtyard session are not updated per item: they are built again for the new revision on a thread (point 3), about 0.3 s of CPU off the frame.
3. **The press that starts a move** (`4345dc33f`, `925673b79`). The engine's per-revision caches (uuid map, snap index, courtyard session) sit behind `Arc`; `Engine::prepare_board_lookups_later` builds them on a thread after board open and after each board edit (`RevisionCache::prepare`, `pcb_courtyard_conflicts::prepare`). The move tool's list of moving items (`moving`) read every painted item of the board (about 400,000 on jetson); it now reads the `Pcb`'s map from uuid to painted items and sorts the result into the old order (`moving_of_painted`, `board_order`).
4. **Click frames** (`3decbba32`, `925673b79`). One scene hit test serves the warm-up check and the pick (`board::under`, `warm_later`, `gather_under`). `describe_selection` (the properties panel text) found the selected items by a walk over every footprint drawing (10 to 50 ms on jetson); it now reads the same uuid map (`props::painted_board_items`), with the walk as the fall-back for an id without a painted item (table cells) or a `Pcb` of another board. `Surroundings::of_board` skips footprints without groups in its locked-group closure (the same set).
5. **Drag frames: not changed.** The scene's hit index and the re-encode of the moved shapes are in `crates/render` (`Scene::translate`, `HitIndex`, `Renderer::sync`), which this item may not edit (`speed/uhd-gpu-4` works there). Rune's `memo` for the static panels was not started: the timers put the layers panel at 0.13 to 0.23 ms and each other panel under 0.1 ms per build (`speed-ui-pass`), so it cannot bring a 10.8 ms drag frame under 8.33 ms.

## Numbers (jetson, back to back, `before` against `after`, 2026-11-30 01:00 to 01:40)

Load: 2 to 6 `cargo`/`rustc` processes of other agents during the click and edit runs, 0 during the drag, pan and memory runs.

| Measurement | RTX before | RTX after | UHD 770 before | UHD 770 after |
| --- | --- | --- | --- | --- |
| click cut, frames of the click windows p50 / p95 / max | 1.85 / 7.18 / 27.7 ms | 1.67 / 6.60 / 13.4 ms | 2.12 / 7.45 / 33.8 ms | 2.00 / 7.10 / 15.7 ms |
| press after an edit (Move key on U21 after its drop), max frame | 725 ms | 23 ms | 701 ms | 24 ms |
| pick cache fill after the drop of U21 (CPU of the fill thread) | 5,279 ms | 95 ms | 5,242 ms | 100 ms |
| pick cache fill after the second drop | 8,565 ms | 110 ms | 7,990 ms | 104 ms |
| drop frame (the edit of one footprint) | 4,019 ms | 1,498 ms | 3,981 ms | 1,994 ms |
| second drop frame | 5,477 ms | 1,555 ms | 5,923 ms | 1,618 ms |
| drag of U21 (`loop.py drag 120`), frame CPU p50 / p95 / max | 10.34 / 15.89 / 19.15 ms | 10.84 / 17.89 / 18.87 ms | 12.14 / 19.27 / 22.67 ms | 12.44 / 18.76 / 21.39 ms |
| pan (load reference, untouched), p50 / p95 / max | 5.86 / 7.60 / 17.81 ms | 6.31 / 7.59 / 10.37 ms | 8.62 / 9.68 / 46.93 ms | 8.42 / 9.58 / 54.61 ms |
| working set at rest (10 s after the first full frame) | 1,589 MB | 1,525 MB | 2,220 MB | 2,162 MB |
| working set while U21 moves | 1,889 to 1,944 MB | 1,500 to 1,549 MB | | |

The first move after the board opens (the `bench-drag` scene starts it at once) still takes about 0.4 s when the background build has not ended (timers: courtyard 172 ms, lookups 169 ms).

Timers of the click (after, RTX): release frame `under` 1.4 ms, `warm_later` 0.6 ms, `gather` 2.5 to 3.0 ms; apply frame `emphasize` 2.4 to 4.3 ms; `describe_selection` before the last change 14 to 50 ms, of which the walk 10 to 18 ms.

## Proof of identical results

- Snapshots (`snaps.py`, RTX card, jetson, `before` against `after`): 0 different pixels in each of the 8 pairs (board, selection, menu, drag in progress, U21 dropped, a click after the edit, the click menu, the end of the 15 clicks). Files: `C:/kelvin-build/tmp-speed-ui/snaps/a12-before/*.png`, `.../a12-after/*.png`. Opened and judged: `drag.png` shows U21 in its conflict shade with its properties; `edit-click.png` shows R351 selected after the edit, with its properties and the ratsnest of the moved U21.
- Tests: see the next section.

## Tests

Profile `perf`, at `1c6c9f7e5`, with the variables of `.cargo/config.toml` set:

- Engine (`kelvin-engine --lib`): all 802 tests of `core::` pass (2 ignored). Among them:
  - `pcb_select_point_tests::a_pick_cache_carried_over_an_edit_of_one_footprint_equals_a_fresh_one` (new): on pic_programmer it moves the footprint with the most pads and shifts one board text. Then it compares the carried cache, after its fill and warm-up, with a fresh cache, field by field.
  - `pcb_courtyard_conflicts_tests::a_drag_of_three_footprints_gives_the_conflicts_and_snaps_of_a_fresh_board_on_each_frame` (the 192-frame drag test).
- Engine filters `pcb_select_point` 8, `pcb_courtyard_conflicts` 6, `snap` 48, `connectivity` 32, `move` 124, `pick` 3, `properties` 59, `drag` 38, `ratsnest` 6: all pass.
- App (`kelvin-app --bin kelvin-app`): `board_pick_tests::clicks_on_fixed_points_choose_the_recorded_candidates_in_the_recorded_order` (the 106 recorded clicks) passes. These filters pass: `tools::board` 8, `tools::select` 10, `board_pick` 4, `click` 84, `move` 106, `snap` 29, `courtyard` 2, `group` 40, `pick` 42, `drag` 45, `board_display` 20, `props` 1, `stage` 5, `history` 5.
- In `select`, 227 tests pass and 1 fails: `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`. The test writes its file to the fixed folder `C:/kelvin-build/tmp-shell`, which does not exist on this machine (`NotFound` at line 182). This item does not touch that code.
- Compile check `cargo check --profile perf --workspace --all-targets`: passes. Its warnings are all older than this branch; `Pcb::path_shown` in `shell/pcb.rs` is unused since `b997767fe`.
- New comments: none (a scan of the added lines of `git diff dev..HEAD`). The `xtask comments` check did not run, because it needs a separate `perf` build of xtask.
- The whole `bench-app` run did not run in this item's time. The numbers above come from the scripts of this file.

## Still over the bar, and why

- **Drag frames, 10.8 ms (RTX) and 12.4 ms (UHD 770) at p50.** The remaining cost is the scene translate with its growing hit index, the re-encode of the board scene and the view commit and paint (`speed-drag`), all in `crates/render` or Rune. Not this item's files.
- **The drop of a moved footprint: 1.5 to 2.0 s on one frame.** The engine commit (with the refill of the dirty zones) and a full `BoardScene::build` (about 0.6 s on jetson) with a new hit index. An incremental scene update for the edited items is the cure; `BoardScene::update_item` exists, but its pixel identity against a full build is not proven, and the scene is `speed/uhd-gpu-4`'s area.
- **A frame of 2.7 to 3.6 s about 5 s after an edit**, in `poll` (timers): `autosave_tick` runs `run_autosave` on the frame when the local-history debounce ends. The `before` program has it too (3.0 to 3.6 s). It writes the design; it needs the engine, so it cannot move to a thread without a snapshot of what it saves.
- **Memory at rest: 1,525 MB against a target of 1,273 MB.** The board copy of the pick cache is gone, but the courtyard session, the snap index and the uuid map are now built at open (point 3) and stay. The rest is the pick cache itself (5,659 text shapes, text covers, 1,125 hulls). Building the courtyard session at the first press would save its memory and cost about 0.17 s on that press.
- **Click frames over 8.33 ms:** one apply frame of 13.4 ms (RTX) or 15.7 ms (UHD 770) and one release frame of 12.4 ms in the 15 clicks; the timers put the pick work under 5 ms of it, the rest is the frame around it (view build, commit, paint).
