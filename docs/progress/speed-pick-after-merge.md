# Progress: pick after the merge of A35 and A38 (stream `speed-pick-after-merge`, item A45)

Branch `speed/pick-after-merge` from `dev` `f45265044`. Build directory `C:/kelvin-build/target-speed-scene`, profile `perf` only, scratch `C:/kelvin-build/tmp-speed-scene/a45` (`c.sh <cargo args>`: the disk check and the environment of every cargo command).

## The fault

On `dev`, `board_rebuild_tests::a_selected_footprint_deleted_while_a_rebuild_runs_is_described_from_the_shown_board_without_a_panic` fails at `board_rebuild_tests.rs:148` ("a click picks from the drawn board"). Reproduced at the start: 4 passed, 1 failed in `board_rebuild_tests`.

## Cause

The app is wrong; the test found a real fault.

A rotate (or another edit that `Pcb::carry` accepts) keeps the shown `Pcb` during the rebuild: `carry` repaints the changed items with the new board and sets `carried_to`, so `Pcb::board()` (A35) is the new board. The shown `Pcb` kept the footprint boxes and the pick geometry of the old board. So a click during the rebuild read the new board through the old boxes, and through hulls, text boxes and covers that the fill had computed from the old board, or computed lazily from the new board where the fill had not reached them. The pick, warm and fill jobs read `pcb.snapshot` (the old board), while the click reads `pcb.board()`.

The result depends on the state of the fill. If the fill was complete before the edit (the normal case in the app since A38: the fill starts after the first full frame, long before an edit), a click on the old place of the rotated footprint picks it, and a click on its pads at the new place picks nothing (a pad selects its footprint only when the footprint's hull holds the point). If the fill had not reached the footprint, the hull comes from the new board, but the box is still the old one.

A35's test passed on A35's branch because the fill started in `Pcb::built` and was complete when the test rotated: the click at the centre of the old box hit the old hull. On `dev` the test never draws a frame, so the fill never starts, the hull is computed from the rotated footprint, and the old box centre is outside it. The test asserted the stale result.

## Fix (`crates/app/src/shell/pcb.rs`)

The pick geometry and the footprint boxes of a `Pcb` belong to `Pcb::board()` at all times.

- `Pcb::carry`: recomputes the footprint boxes of the changed footprints, and maps the shown geometry to the new board with `PickGeometry::carried` (kept entries stay, entries of changed items are dropped) before it sets `carried_to`. The `Carry` takes that same geometry.
- `Carry::carried`: an in-place carry uses the geometry as it is (it already belongs to the board of the rebuild, which is the same `Arc<Board>`); a hand-over maps it as before. The box loop moved to `Pcb::carry`; `PickCarry.footprints` is gone.
- `Carried.geometry` is an `Arc<PickGeometry>`: the shown `Pcb` and the rebuilt `Pcb` of an in-place carry share one geometry of one board. Before, the rebuild thread always copied the whole geometry, because the shown `Pcb` still held it.
- `spawn_pick_job`, `spawn_pick_warm`, `spawn_pick_fill`: read `pcb.board()`, the board that the geometry belongs to.
- `Pcb::start_pick_fill`: does not start a fill that an edit stopped.

## Tests

- `board_rebuild_tests::a_click_picks_as_a_complete_pick_fill_does_before_the_fill_while_it_runs_after_an_edit_stops_it_and_after_the_rebuild_installs`: compares the picks at the box centres of all footprints, a 7 x 7 grid over the old and the new box of the largest footprint, and its pads, against a board in the same state whose geometry is filled to the end. States: fill not started; fill running; after a rotate that stops a fill that had not started, that ran, and that was complete; after the rebuild installs in each case.
- A35's test is unchanged: it now picks from the box of the rotated footprint.

The new test compares each state with the same state after `Pcb::complete_pick_data` (a test-only function: fresh footprint boxes and a pick geometry filled to the end, both from `Pcb::board()`). A first form compared with a second board that reached the same state through a foreground rebuild. It also differed on NPTH pads, on a pad against its footprint and on a via against a track, at footprints that did not change. Those differences come from the scene (an opened scene with the appearance applied against a scene of `Pcb::rebuilt`), not from the pick data. See "Found, not fixed".

## The join of A35 and A38

- A38 (no fill before the first full frame of an open): holds. `Pcb::opened` sets `fill_waits`; `frame_drawn` starts the fill once the opening is `Ready` and a frame is drawn. `Pcb::new` and `Pcb::rebuilt` start it at once (A38's choice). A click before the fill starts computes what it needs lazily; the results equal a complete fill (test).
- A35 (a stopped fill costs nothing; no stale result): the stop flag works for the running fill (`going()` between jobs), and `install_board` drops the old `Pcb`, which ends a fill that no other holder keeps. Two gaps, both fixed here: a stopped `Pcb` whose fill still waited could start it (now `start_pick_fill` checks the flag), and the carried board read old-board pick data (the cause above). A fill thread that runs after the stop writes only into the old geometry, which `PickGeometry::carried` maps by kept items, so no entry of a changed item reaches the new board.
- Left as it was: `PickGeometry::fill` builds the text hit boxes before its first `going()` check, so a stop during that step does not cut it short.

## Proof (end `3d88fe8b0` against start `f45265044`)

| Check | Result |
| --- | --- |
| A35's test at the start | fails at `board_rebuild_tests.rs:148` |
| New test on the start's app code (with only the test hook added) | fails: "a click after the rotate stops a fill that was not started", 11 of 203 probe points differ; P3 (the rotated footprint) is not picked at its new place |
| `board_rebuild_tests` at the end | 6 passed, 0 failed |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,540 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 26 ignored |
| `cargo check --profile perf --workspace --all-targets` | passes |
| `cargo run --profile perf -p xtask -- comments` | 0 forbidden |
| `snaps.py`, both adapters | not run: the 2-hour limit (drive C was under 21 GB from about 04:45 to 05:26, and no cargo command could start). The change reads the same board as before whenever the shown `Pcb` is not carried (`Pcb::board()` is the snapshot then), and it does not touch the scene or the renderer. |

## Found, not fixed

- **Opened scene against rebuilt scene.** On `pic_programmer`, after one rotate of P3, a click at the centre of the mounting holes P101 to P106 lists the NPTH pad in "more" on the shown board (the scene of the open, repainted by the carry) and not on a board rebuilt by a foreground rebuild; at JP1 and at a via on `/DATA-RB7` the kept item differs too. The scene differs (layer visibility, connectivity marks or level of detail); not looked into further.
- **Cost of the carry.** `PickGeometry::carried` now runs in `Pcb::carry` (in `carry_over`, joined in the edit frame), not on the rebuild thread. It no longer copies the geometry there (before, the shown `Pcb` always held it, so the rebuild thread always copied it), but it maps footprint lists and the text boxes on the carry path. Not measured on jetson.

## Remaining

- `snaps.py` on both adapters against `f45265044`.
- A frame-time measure of a rotate on jetson (the cost of the carry).
