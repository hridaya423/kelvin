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

## Proof

(pending)
