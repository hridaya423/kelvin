# Stream pcb-edit

Branch `t3/pcb-edit-commands`. Build directory `D:/kelvin/target-pcb-edit`. Every cargo command: `CARGO_TARGET_DIR=D:/kelvin/target-pcb-edit TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp cargo ... -j 4 -p kelvin-engine -p kelvin-cli -p xtask`. Brief: `docs/briefs/pcb-edit.md`.

## Order of work

1. Live connectivity after a commit. In progress.
2. Item operations (`Rotate`, `Flip`, `Mirror`, hit tests, bounding boxes) and the commands move, rotate, flip, delete, duplicate, property edits.
3. Selection and connectivity queries.
4. Creation commands, footprint placement from a library first.
5. `cargo xtask pcb-edit-oracle`.
6. The rest of the brief.

## 1. Live connectivity

Design:

- `Design` owns one `ConnectivityData` for the board (`Design::connectivity()`). `Design::new` builds it as `BOARD::BuildConnectivity` after a load; net propagation at open may change track and via nets, and the board is not marked modified (KiCad does not mark it either).
- Identity: index fix-up, not stable handles. Every change of a board list goes through `Design::insert`, `Design::take`, or `Design::swap` (commits, undo, redo, revert). Each of the three updates the connectivity at once (`core/pcb_commit.rs`): `insert` shifts the `ItemRef`s of its list at and after the index up by one and adds the new item's connected items; `take` removes them and shifts the later ones down; `swap` is `CONNECTIVITY_DATA::Update` (remove the old item, which marks its net dirty, then add the new one). So an `ItemRef` always names the item at that index. Reason: the engine-core pickers already hold exact slots, and `ItemRef` indices are what every connectivity function reads; stable handles would rewrite the connectivity port.
- End of a commit (`Commit::finish`) and end of each undo, redo, and revert (`put_data_in_previous_state`): `RecalculateRatsnest` with net propagation, when a picker touched the board. Each item whose net the propagation changes (and each via that the zone pass of `searchConnections` renames) gets a `Changed` picker with its old net unless the commit already holds a `New` or `Changed` picker for it, as `propagateConnections( aCommit )` stages `aCommit->Modify`. So undo gives back the exact nets. KiCad's undo runs a full `BuildConnectivity`; the port updates incrementally and propagates.
- `ConnectivityAlgo::build` triangulates zone fills on up to 8 scoped threads (`zone_layers_in_parallel`); the results are put in the job order, so the outcome does not depend on the thread count.
- Edge queries of `ConnectivityData` take `&self`: `RnNet::edges` returns a sorted copy, where KiCad sorts in place. The order is the same.

Remaining for this milestone: build, tests, the bench numbers on `jetson-agx-thor-baseboard`.

## Decisions

- See section 1.

## Gate numbers

None yet.
