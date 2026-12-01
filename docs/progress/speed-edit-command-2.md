# Progress: the engine time of an edit command, second stage (stream `speed-edit-command-2`, item A40)

Branch `speed/edit-command-2` (from `dev` `324fc39c6`), worktree `t3-5177ec3d-dfe352224fb1f009`. Start 2026-12-01 00:35, time limit 6 hours. Goal: each edit command on jetson under 4 ms of engine time.

Build directory `C:/kelvin-build/target-speed-worker`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-worker/a40`: `c.sh` (the cargo guard with the 21 GB floor), `blong.sh <tag> <cargo args>` (a detached run with `<tag>.log` and `<tag>.exit`), `probes.py add|strip` (the temporary timers `crate::kp`; `strip` removes every `let _kp_* = crate::kp(..);` and `drop(_kp_*);` line and the `KPROBE` block of `lib.rs`; never committed), `timing.sh <exe> <tag> [runs]`, `prof.py <logs>` (median of each timer per command, rounds 2 and 3).

## The loop

As A32: the ignored test `the_engine_time_of_each_edit_on_jetson` of `crates/engine/src/core/edit_speed_tests.rs`, run from the test program directly. A40 added seven steps to the edit sequence: move and rotate of a footprint with 8 to 16 pads, its undo, move of a track and its undo, delete of a track and its undo. A perf build of the engine test program takes 9 to 10 minutes with 6 to 12 compilers of other streams beside.

## Profile at the start (`dev` `324fc39c6` plus timers, 6 compilers beside, median of rounds 2 and 3, ms)

The names `lock` and `unlock` of the test are off by one: the first toggle unlocks U21. Timers nest (`run` holds `commands`, `hooks` and `finish`; `finish` holds `recalc_board` and `propagate`; `propagate` holds `p_clusters`).

| Command | total | top parts |
| --- | ---: | --- |
| move U21 | 29.1 | zone_damage 9.3, commands 7.7 (m_swap 3.7), propagate 7.1 (p_clusters 3.9, p_connections 2.9) |
| rotate U21 | 31.7 | commands 12.1, zone_damage 9.8, propagate 8.9 |
| flip U21 | 31.5 | commands 12.5, zone_damage 9.5, propagate 8.5 |
| undo | 13.6 | invert 8.6 (list_op 5.5), refresh_board 4.7 (p_clusters 4.0) |
| redo | 15.3 | invert 9.7, refresh_board 5.3 |
| unlock U21 | 115.0 | unlock_children 76.0, zone_damage 11.5, m_swap 7.5, propagate 6.3 |
| lock U21 | 30.7 | commands 12.7, zone_damage 11.8, propagate 5.5 |
| delete U21 | 35.9 | propagate 18.8 (p_clusters 17.6), commands 10.1, zone_damage 6.0, conn_shift 3.7 |
| undo of the delete | 19.7 | invert 11.2, refresh_board 8.3 (p_clusters 7.4), conn_shift 4.1 |
| track delete (middle) | 27.8 | propagate 16.3 (p_clusters 15.4), commands 10.6 (list_op 4.1, conn_shift 3.5, index_shift 2.2) |
| track delete (first) | 33.4 | propagate 17.0, commands 15.3 (list_op 5.8, index_shift 5.3, conn_shift 3.5) |
| undo of the track delete | 23.6 | invert 18.6 (list_op 8.2, index_shift 5.7, conn_shift 4.3), refresh_board 4.7 |
| add line | 35.9 | commands 31.4 (the duplicate-id check walks every id of the board), propagate 3.6 |
| undo of the line | 5.3 | refresh_board 3.7 (p_clusters 3.0) |
| move of a footprint with 8 to 16 pads | 6.3 | propagate 3.6 (p_clusters 3.0), commands 1.6 |
| rotate of that footprint | 7.8 | propagate 4.2, commands 2.4 |
| move of a track | 11.1 | commands 5.4 (list_op 4.7: the copy of the board and of the track list that the held snapshot shares), propagate 4.7 |
| delete of a track | 16.4 | commands 11.7 (list_op 4.8, conn_shift 3.5, index_shift 2.9), propagate 3.7 |

## Cuts

1. The undo of a track delete. `UuidIndex` keeps board slots per uuid and renumbers them lazily (`BoardSlots`: a list of shifts, compacted after 32), so an insert or a removal in the middle of a list no longer rewrites the index. The connectivity item map is a `ItemMap` of four vectors (footprints, tracks, zones, shapes) with `open` and `close` for a shift, in place of a hash map keyed by list position.
2. Two full copies of a footprint per change. Undo pickers hold `Held::Footprint(Shared<Footprint>)`; `take`, `insert` and `swap` move the shared footprint in and out of the board list without a copy. `Commit::replace` stores a new item without the `get` copy of `modify`. `touched` compares borrowed views (`Seen`) in place of copies. Rotate and flip read the item through a borrowed view (`board_view`, `pcb_transform::refusal_of`).
3. Zone damage pad shapes. The pad boxes of a footprint are cached per shared footprint and `max_error` (`Design::pad_boxes`, at most 8 footprints, keyed by a weak pointer). The connectivity update hands the boxes it builds to the cache (`keep_built_pad_boxes`). Zone damage tests each damage box only against the zones that meet the union of all damage boxes.
4. Unlock. The `Locked` property lookup is resolved once per item kind (`properties::named`, `get_named`, `set_named`); the children of an unlocked footprint are unlocked in the same changed copy before one `replace`; `is_locked` of a footprint reads it without a copy.
5. Incremental net propagation. After a propagation that may change nets (`keep_nets` false), every cluster without a changed item is settled. The next propagation floods only from the changed items (dirty items, the neighbours of removed items, the items of parents whose net the zone branch of `search_connections` changed, and the seeds kept from `keep_nets` propagations) and builds the clusters around them in the same order as the full search. Any `pcb_mut` or `board_and_connectivity_mut` makes the next propagation a full one. Tests: `the_incremental_net_propagation_equals_a_full_propagation_after_each_edit_undo_and_redo` (video, complex_hierarchy, kit-dev-coldfire) and its jetson variant compare the board render and the unconnected edges of an incremental engine and a full engine after each step.
6. Add line. The duplicate-id check of `reader_ids_among` uses the uuid index and a lazily built count of the ids of footprint children, in place of a walk of every id of the board.
7. Small batches run on the calling thread: pad shapes, nearby pairs and links of `search_connections` with fewer than 64 items. Under load, a rayon job waits for a free worker.
8. `Lset::all_cu_mask` sets the bits directly. It built a `Vec` of the copper stack on each call, and zone damage calls `copper_only` once for each of the 10,800 graphic items of U21 (all on User.9): 4 ms per footprint view, twice per change.
9. `Via::padstack` is a `Shared<Padstack>`. The copy of the 25k-item track list that a held snapshot forces now increments one reference count per via instead of copying its padstack maps: `list_op` from 4 to 9 ms to about 1.5 ms.

Not done: chunked sharing of the board lists (the track list is a single `Shared<Vec>`, and a held snapshot makes the first change copy all 25k tracks: 4 to 9 ms of `list_op`). 623 uses of `.tracks` make it too large for this stage.

## Measurements

The machine runs 4 to 13 compilers and other streams' test programs beside each measurement, and the ratsnest job of the previous step runs on the rayon pool during the next step. A step varies from 22 to 373 ms between rounds. The tables give the median and the minimum of the rounds; the minimum is the closer estimate of an unloaded run.

Start (`p0`, 6 compilers, 2 rounds) against b4 (`p4`, 4 compilers, 8 rounds), ms:

| Command | start median | start min | b4 median | b4 min |
| --- | ---: | ---: | ---: | ---: |
| move U21 | 29.1 | 28.7 | 58.1 | 29.8 |
| rotate U21 | 31.7 | 31.4 | 57.9 | 22.4 |
| flip U21 | 31.5 | 29.5 | 50.2 | 26.4 |
| undo | 13.6 | 13.5 | 18.1 | 14.3 |
| redo | 15.3 | 13.5 | 22.1 | 11.0 |
| unlock U21 | 115.0 | 109.5 | 40.5 | 30.8 |
| lock U21 | 30.7 | 30.4 | 25.9 | 21.9 |
| delete U21 | 35.9 | 19.2 | 19.1 | 9.5 |
| undo of the delete | 19.7 | 12.4 | 11.8 | 6.2 |
| track delete (middle) | 27.8 | 14.0 | 11.8 | 8.4 |
| track delete (first) | 33.4 | 18.7 | 10.0 | 8.8 |
| undo of the track delete | 23.6 | 21.7 | 11.5 | 9.8 |
| add line | 35.9 | 35.8 | 5.3 | 3.7 |
| undo of the line | 5.3 | 5.1 | 3.1 | 2.5 |
| move of a footprint with 8 to 16 pads | 6.3 | 5.9 | 5.8 | 3.8 |
| rotate of that footprint | 7.8 | 7.1 | 6.8 | 3.6 |
| move of a track | 11.1 | 10.6 | 8.1 | 7.0 |
| delete of a track | 16.4 | 15.5 | 8.4 | 7.4 |

U21 is the Molex connector with 699 pads and about 10,800 graphic items. Its move, rotate and flip are near 22 to 30 ms at best: zone damage about 10 ms (being split with timers), pad shapes of 699 pads, propagation of the clusters around 699 pads.

b7 (`p7`, 3 to 8 compilers beside, 5 rounds), ms, median (min): move U21 21.6 (20.0), rotate 18.5 (16.5), flip 16.5 (14.5), undo 8.4 (6.6), redo 8.7 (5.1), unlock U21 20.8 (19.4), lock U21 11.9 (11.4), delete U21 9.4 (6.7), undo of the delete 7.1 (4.8), track delete (middle) 5.3 (4.8), track delete (first) 5.0 (3.8), undo of the track delete 5.1 (3.5), add line 3.8 (3.7), undo of the line 2.5 (2.0), small footprint move 3.5 (3.3), rotate 4.1 (3.5), track move 4.3 (3.8), track delete 4.6 (3.8).

## Final timing (start against end)

`start-probed.exe` (`dev` `324fc39c6` plus timers) against `b7-probed.exe` (`98d914112` plus timers), alternated, 5 runs each, rounds 1 and 2 of each run (round 0 warms the caches): 10 frames per step and side. 4 to 18 compilers of other streams beside. ms.

| Step | start median | start min | end median | end min |
| --- | ---: | ---: | ---: | ---: |
| move U21 | 66.2 | 31.0 | 29.7 | 23.5 |
| rotate U21 | 58.7 | 29.9 | 45.3 | 20.1 |
| flip U21 | 72.6 | 30.1 | 30.7 | 19.2 |
| undo | 28.0 | 12.5 | 21.8 | 8.6 |
| redo | 49.9 | 13.2 | 22.1 | 8.4 |
| unlock U21 (`lock` in the test) | 181.0 | 108.8 | 35.1 | 22.1 |
| lock U21 (`unlock` in the test) | 65.8 | 27.1 | 31.9 | 12.1 |
| delete U21 | 54.1 | 16.8 | 12.6 | 10.2 |
| undo of the delete | 26.2 | 10.4 | 20.7 | 7.6 |
| track delete (middle) | 32.7 | 15.7 | 6.4 | 5.6 |
| track delete (first) | 36.4 | 18.3 | 6.2 | 4.6 |
| undo of the track delete | 37.7 | 17.9 | 5.2 | 4.9 |
| add line | 52.4 | 40.6 | 4.5 | 3.8 |
| undo of the line | 20.0 | 5.2 | 2.9 | 2.6 |
| redo of the line | 11.8 | 4.9 | 4.2 | 2.6 |
| second undo of the line | 17.5 | 5.0 | 3.1 | 2.1 |
| second undo of the track delete | 37.9 | 16.0 | 5.3 | 3.7 |
| move of a footprint with 8 to 16 pads | 21.7 | 6.6 | 6.4 | 3.7 |
| rotate of that footprint | 23.4 | 7.3 | 8.7 | 4.4 |
| undo of that rotate | 16.1 | 5.0 | 7.2 | 2.8 |
| move of a track | 20.8 | 9.3 | 5.6 | 4.1 |
| undo of the track move | 21.5 | 8.7 | 3.8 | 2.8 |
| delete of a track | 43.5 | 13.2 | 6.1 | 4.4 |
| undo of that delete | 33.4 | 15.5 | 5.8 | 4.9 |

Where the time of move U21 goes at the end (b7, median of 5 rounds, ms): the copy of the footprint for the change 1.1, the move of its 10,800 graphic items and 699 pads about 4, pad shapes of the 699 pads 1.6, net propagation 6.4 (connection search 2.0, clusters around the 699 pads 2.2, connections 1.2, jumper pads 0.5), zone damage 2.0. Unlock U21: the unlock of its 11,500 children 8.2 (one property lookup and set per child).

## Finding: complex_hierarchy opens differently twice in one process

Two engines that open copies of `demos/complex_hierarchy` in one test process differ before any edit: teardrop zones that the open creates get random uuids, `set_teardrop_priorities` (`pcb/teardrop/mod.rs`) orders teardrops of equal area by uuid, so their priorities differ (30001 against 30003), and the propagated net names differ too (`Net-(Q201-E)` against `HT` on the same line). The first propagation after an open is always a full one, so this is not from the incremental path. The equality test therefore uses `video`, `pic_programmer`, `stickhub` and `kit-dev-coldfire-xilinx_5213`, and it blanks uuids that are not on both sides (the add-line step makes a random uuid in each engine) and `priority` lines.

## State

In progress (03:40). Commit of cuts 1 to 9. The test change to the four boards is compiled but not yet run.
