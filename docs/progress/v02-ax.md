# v0.2 lane `ax`: AX facade, MCP v2, `kelvin ax`

Scope: `docs/briefs/v02-lanes.md` section "ax" (spec `docs/plans/2026-12-03-kelvin-v02-design.md` 1.1 to 1.4).
Branch `lane/ax`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/ax`. Builds since 2026-12-04 run on the PC through `~/kelvin-build/pc-sh ax '<cmd>'`, and since 21:20 on the Mac mini through `~/kelvin-build/mini-sh ax '<cmd>'` (build dir `~/kelvin-build/target-v02-ax` there; the PC only for what must be measured on Windows) (build dir `D:/kelvin/build/target-v02-ax`, scratch `D:/kelvin/build/tmp-v02-ax/ax` with the gate boards, `pc-gate.sh`, `region_cpu.py`, `trace2.py` and the r7 and r9 binaries); the Mac build dir was deleted by the orchestrator for disk space. Never run `du` on the PC's drive D.

## Round 9, 2026-12-05: the closing review's minors (`~/kelvin-build/critic/closing.md`; lane merged into v02 as `f2a4a9ce7`)

### 1. The render hit index (`c175a6491`)
`Scene::index` (`crates/render/src/scene.rs`) ran a rayon `par_iter` inside its `OnceLock` initializer. It now builds the index first, with the same parallel collect, and the cell only stores it, as `DrcCaches::copper_slivers` does since `7af51ba8d`. Every build site is a plain thread or a clone (`open.rs`, `pcb.rs`, `jobs.rs`), so a second caller that builds the index again at the same time is rare, and its result is equal. Test `a_hit_index_built_while_every_rayon_worker_waits_on_it_needs_no_worker`: 4,096 circles; the test thread builds the index while every rayon worker hit-tests the same scene after 200 ms. With the old body it hung until its 120 s limit. With the fix the render `scene::` tests pass (5).

### 2. The ratsnest cell (`9379d6418`)
`LiveConnectivity::get` waits inside its `OnceLock` for the ratsnest thread, and that thread's `update_ratsnest` ran `par_iter_mut` on the global rayon pool. Its 39 callers of `connectivity()` were not audited to stay out of rayon jobs, so I did not claim that they do. Instead the rebuild now runs in a rayon pool of its own (`ratsnest_pool`, a process-wide pool built once, as `zone_fill::inner_pool`), so no global worker that may wait in `get` is needed. Test `core::design::tests::a_ratsnest_rebuild_needs_no_global_rayon_worker_while_every_worker_waits_on_it` (pic_programmer): every global worker is held at a gate, a rebuild starts, then each worker asks for the connectivity. With the old thread body it hung until its 120 s limit. With the fix `core::` passes, 855 tests.

### 3. The barcode boards on i21
Release build i21 of `9379d6418` (items 1 and 2 on top of v02), gate `gate-v4`, seed 1, 40 edits, directory `corpus-i21-barcode` on the mini:

| board | edits | scenes from a base | differing |
| --- | --- | --- | --- |
| api_kitchen_sink (a barcode among parts, tracks and vias) | 40 | 41 (5 full, 4 reused, 32 updated) | **0** |
| issue24525 | 40 | 0 | 0 |

issue24525 holds a barcode, a dimension, a rectangle and texts, and no part, track, via or zone, so every gate edit was refused or had nothing to do (no scene to compare). A scripted probe on it (`~/kelvin-build/tmp-v02-ax/work/barcode_probe.py`, i21, scene audit on) covered the barcode itself instead. With the barcode on Edge.Cuts: move it 0.5 mm, add a via 0.6 mm from its edge, add a via 30 mm away, undo, redo, move it back. Only the 5 `text_on_edge_cuts` markers appear; KiCad's physical pass queries an Edge.Cuts barcode only on that layer. Then with the barcode set to F.Cu: a via 0.5 mm below it, a via 40 mm away (a sub-board without the barcode: the reach case of `8989ede7c`), the barcode moved 0.3 mm onto the near via, undo, redo. Markers went from 5 to 7 to 8 (clearance, then `hole_clearance` and `shorting_items`). 12 scenes from a base (3 full, 9 updated), **0** differing from a full scene.

## Round 8, 2026-12-05: the critic's ax-6 check (merge, `f240fb270`), the pad-renumber short, warnings on every path, the barcode reach, two deadlocks, the last heavy gate

Commits: `fdfc818b1` (1), `f08c154ee` (2), `933f73379` and `d94c96d39` (3), `182eb759c` (unit strings); merged into v02 as `bae0384dd`. After that merge: `8989ede7c` (the barcode reach, in item 1), `ba1ca2ca3` (4), `7af51ba8d` (5), and this note with the table of item 6.

### 1. A short after a pad renumber, missed by an updated scene
The i17 gate's only differing runs (issue25101 seeds 1, 2, 4, 5; issue5102 seeds 2, 5; issue5990 seed 1) each start at a `pad number` edit. Cause: KiCad pairs copper items for the clearance and shorting tests by an R-tree search inflated by `m_DRCMaxClearance`, a whole-board value (`DRC_CACHE_GENERATOR`: rule constraints, every zone clearance, every pad's clearance override). The updated scene's sub-board run computed it from the sub-board, which lacks the footprints outside the dirty boxes. On issue5102 that gave 1.0 mm against the board's 1.9 mm (measured: 16 of 92 footprints, the same 15 zones; the difference is a pad override outside the region). Two pads with the same number and different nets are a short at any distance once paired (`copper_clearance.rs:446`, KiCad's `testPadAgainstItem`), so D6's renumbered pad 1 and its pad 2, 1.9 mm apart at most, were never paired in the sub-board: the critic's lead, confirmed. Fix: the whole-board run of an updated scene hands its `max_clearance_value` to the sub-board run (`ScopedDrc::run`'s `board_max_clearance`, `DrcEngine::use_board_max_clearance`), and `DrcCaches::generate` uses it in place of the sub-board's. Exact: the sub-board run pairs with the reach of a whole-board run. Test `an_updated_scene_pairs_pads_as_far_as_the_whole_board_reaches` (the gate's renumbers on issue5102, issue25101 and issue5990, each in one step from the loaded board): without the fix issue5102 and issue5990 miss their `shorting_items` (/NCHRG against Net-(D6-Pad2); /UIN against /UB), and issue25101 has 2 where a full scene has 4 (a shrink of its 34 gate steps keeps only the renumber); with it the three scenes equal full ones (36, 315 and 1 markers).
- The physical-clearance reach, same kind (the orchestrator's addition, `8989ede7c`): `DrcCaches::generate` also reads `max_physical_clearance` from the board. KiCad takes the worst unconditional physical rule; when there is none, it takes the worst conditional one if the rules hold a user physical rule or the board holds a barcode (the implicit rule "barcode visual separation default": 1 mm, `A.Type == 'Barcode'`). A sub-board without the board's barcode took 0. The whole-board run now hands both reaches to the sub-board run (`MaxClearances` and `max_clearances` in `pcb/drc/cache.rs`, `ScopedDrc::run`'s `board_max_clearances`, `DrcEngine::use_board_max_clearances`). Test `a_board_part_without_the_barcode_keeps_the_physical_reach_of_the_whole_board`: pic_programmer plus a QR barcode at (220, 130) mm, and the sub-board around (90..100, 50..60) mm. The whole board's reach is 1 mm and the sub-board's own is 0. The sub-board run given the whole-board value gets 1 mm; before the change it got 0, since only the copper reach was carried. No finding can differ, so the test checks the reach and not a finding. The 1 mm applies only to pairs with a barcode. A barcode within 1 mm of a changed item lies inside the sub-board, whose margin is at least that 1 mm (the conditional rule counts in `max_clearance_value`) plus `EXACT_REACH`, and the sub-board's own scan finds it. A user physical rule takes the branch that reads no board. The anti-track keepout test (`disallow.rs`) gathers keepouts by that reach, but reports only a collision at 0.

- Gate on i18 (release build of the code of `d94c96d39`), the three boards and pic_programmer with the gate in unit strings: 20 runs, 824 scenes from a base, **0** differing (on i17 the same boards had 44 differing scenes in 7 runs). The refusals per run equal i17's, so the unit strings are taken as the bare millimetres were.

### Unit strings (cross-lane, bench's unit rule)
bench's `bbd968c64` reads a bare number in `edit`, `kelvin.apply` and `kelvin.query` as the command's unit (nm). The ax test helper `edited` sends every number as "Nmm" (`in_mm`), and `region_gate.py`, `edit_cpu.py`, `edit_memory.py` and `region_cpu.py` send lengths as "Nmm" strings, in the same lines as bench's merge converted them (`182eb759c`); the gate's `board.add_track` points too. New ax tests and gate kinds write lengths with their unit.

### 2. Net-change warnings on every path
`Edited.warnings` was filled only by `edit`. Now also by the preview (`edit` with `preview: true`, from the previewed design), by `undo` and by `redo` (the agent's `undo` tool), and `kelvin.apply` in `execute` returns the same list as `warnings` in its result (left out when empty). An undo or a redo has no calls, so each history entry now keeps the ids its calls named (`Entry.named`, filled by `Engine::apply`, by a committed plugin draft from all its applies, and joined by `merge_undo_since`; `core::call_ids` is the old `mentioned` of `ax/edit.rs`, moved to core), and `undo`/`redo` read them before they restore; a draft's mark also rewinds its named ids. `kelvin.apply` keeps only the old board (an `Arc`) and looks up the modified items, so a script pays no name index per apply. Tests: `a_preview_an_undo_and_a_redo_warn_of_the_net_changes_that_no_call_named` (the zone-rename repro: preview, edit, undo VCC to GND, redo GND to VCC; then the via's own net set and undone, which changes its net from GND to VCC without a warning, since that entry named it) and `kelvin_apply_warns_of_a_net_change_that_no_call_named` (plugins, an inline board with the repro). With the HEAD implementation both fail (`left: []`; `left: Null`).

### 3. Minor: documented renets, and crashed gate runs
- `board.swap_pad_nets` and `board.swap_gate_nets` say in their description that the tracks, arcs, vias and pads connected to a swapped pad on its old net take its new net, but the warnings listed each of those tracks. The history now keeps, with the named ids, whether the entry's calls renet connected items by design (`core::Named`, `pcb_swap_nets::RENETS_CONNECTED`), and the warnings skip tracks, arcs, vias and pads for such an entry, on the edit and on its undo and redo; zones and shapes, which those commands leave alone, still warn. Test `a_pad_net_swap_does_not_warn_of_the_renets_it_documents` (pic_programmer: R1.1 and R1.2 swapped with `connected_pads: ignore`, then undone); without the exemption it lists the renetted Net-(D2-A) tracks.
- `edit_corpus.py` counted the differing scenes of finished and timed-out runs only; a run that crashed after a differing scene hid it. A crashed run now reports its differing scenes too (`partial`), and they count in the table.

### 4. A deadlock in the item layer table (my speed step `3bf97c45e` of round 6, merged into v02)
The test run of the barcode fix hung: `an_updated_scene_pairs_pads_as_far_as_the_whole_board_reaches` sat at 0 % CPU for 32 minutes. A stack sample showed the cause. `ExprBoard::item_layers` builds its table in a `OnceLock` initializer that ran a rayon `into_par_iter` over the footprints. While the building thread waited in that `join` for a stolen half, rayon let it run another queued job, a DRC provider, which called `item_layers()` and waited on the `OnceLock` that its own thread was building: a deadlock. Six other workers waited on the same `OnceLock`. Fix: the initializer builds the footprint rows on its own thread, with no rayon call inside the `OnceLock`. The values and their order are the same. Test `parallel_callers_of_the_item_layers_do_not_wait_on_their_own_thread`: issue5102, 20 fresh expression boards, each asked for its layer table by 256 rayon jobs at once, under a 120 s limit. Before the fix it hung until the limit; after it the run took under 3 s. The `OnceMap` lead is closed in item 5.

### 5. No rayon inside any lazy initializer (the orchestrator's order)
Audit: every `get_or_init` (`OnceLock`, `OnceMap`) in the engine, checked against every rayon call it can reach. Seven initializers reached rayon. The expression board's `zone_outline`, `deflated_zone_outline` and `zone_fill`, and the zone filler's `ZoneInfo::outline`, all triangulate; `cache_triangulation` tessellates with `par_iter`. The silk test's `outline_collisions` cell calls `collide_shape`, which triangulates a copy of an untriangulated polygon. The pick code's text hit boxes reach the glyph triangulation (`add_glyph_triangles`). `copper_slivers` ran `find_slivers`, a `par_iter` over the copper layers. Out of scope: the run caches build outside their locks, the design's connectivity cell joins a plain thread, and the rest are static tables.
- Fix: `ShapePolySet::cache_triangulation_with(partition, simplify, Threads::Caller)` runs the same steps on the calling thread (`iter` in place of `par_iter`, same order, same values); `cache_triangulation` stays `Threads::Pool`. The initializer paths above use `Caller`. `zone_fill_entry` takes the mode: the expression board's fill uses `Caller`, and the connectivity build keeps `Pool`. That build triangulates copper zone fills ahead of time into the board's cache, so a copper zone fill rarely triangulates in the cell. The glyph triangulation and `collide_shape`'s copy always run on the caller thread. The sliver search keeps its parallelism: `DrcCaches::copper_slivers` runs `find_slivers` before the cell and stores the result. No second caller can wait meanwhile: the sliver provider runs after `matched_length`, so it starts after the from-to join that also asks.
- Test `a_lazily_built_non_copper_zone_fill_needs_no_rayon_worker_while_parallel_callers_wait`: a board with an F.SilkS zone whose fill has 6,000 points (the threaded tessellation path; connectivity does not triangulate non-copper zones). The test thread builds the fill, while every rayon worker calls `zone_fill` for the same key after 200 ms and waits on the cell. Before the fix it hung until its 120 s limit, since the tessellation waited for a worker. A stress form like item 4's (256 callers) did not hang on the old code: the partition step outlasts the window in which an idle worker steals, so this form is the deterministic one.

### 6. The last gate of v0.2: the heavy boards on i20
Release build i20 of `7af51ba8d` (all of round 8: the pad reach, the barcode reach, the warnings, both deadlock fixes), `~/kelvin-build/tmp-v02-ax/work/kelvin-i20` on the mini. Gate `gate-v4` (the lane head's `edit_corpus.py` and `region_gate.py`, lengths in unit strings), seed 1, 40 edits, a 60-minute limit per run, one heavy run at a time, from 10:22 on 2026-12-05. Directory `corpus-i20-heavy`, log `corpus-i20-heavy.log`.

| board | edits | scenes from a base | differing | time |
| --- | --- | --- | --- | --- |
| jetson-agx-thor-baseboard (85 MB; 22,151 tracks, 3,235 vias) | 40 | 40 (3 full, 2 reused, 35 updated) | **0** | 61 s |
| qa vme-wren (29 MB) | 40 | 34 (5 reused, 29 updated) | **0** | 64 s |
| VCU118 (48 MB, Allegro import) | 40 | 39 (1 full, 38 updated) | **0** | 791 s |
| total | 120 | 113 | **0** | |

With the light boards of i17 (300 boards, 1,500 runs, 40,909 scenes; 44 differing, all in the 7 pad-renumber runs that `fdfc818b1` fixed and i18 reran with 0 differing), every corpus board that loads has now run on the round-8 code or its fault was fixed and rerun. demos vme-wren (70 MB) is the fourth heavy board: on i17 seed 1 ran (36 scenes, 0 differing) and seeds 2 and 3 reached the 30-minute limit after 31 and 38 steps. Its rules make every scene a full one (13,789 to 42,486 markers each), so each step costs about 48 s; the logs show steady steps up to the limit, not a hang.
- unverified: the heavy boards with 5 seeds each (jetson, both vme-wren boards, VCU118: 20 runs) move to the release phase on the cleaned machines (the orchestrator's ruling of 2026-12-05). The light boards on i17 lack the barcode reach and the two deadlock fixes, which change no finding and no value (see items 4 and 5).

## Round 7, 2026-12-05: the critic's ax-5 verdict (merge into v02 as `ca4d107ac`), the gate items, the rule-37 ruling

### Gate on i17 (release build of the code of `afd49f2fc`: the scene fix and the edit warnings)
- The 16-board sample of the new kinds again: 80 runs, 2,854 scenes from a base, **0** differing (issue23550 seed 4: 38 scenes, 0 differing). Directory `corpus-i17-sample` on the mini.
- The run on i16 was stopped during its heavy runs (jetson seed 3, after seeds 1 and 2 had timed out): i16 lacks the scene fix and the new kinds, and its gate lost the steps of every timed-out run. The whole corpus ran again on i17 with the new kinds and the unbuffered gate (`63db4cbd1`), from 07:36 on 2026-12-05 (Mac mini clock), in `~/kelvin-build/tmp-v02-ax/work/corpus-i17` (logs `corpus-i17.part1.log`, before the power cut at 07:59, and `corpus-i17.log`).
- Result on i17. I stopped its heavy runs at about 09:33 on the orchestrator's order (pids 4230, 63058, 63059; demos vme-wren seed 4 was running): i17 lacks the pad-renumber fix, so its heavy results were already stale.

| | count |
| --- | --- |
| boards in the corpus (`demos`, `qa/data`) | 307: 300 light, 4 heavy (over 20 MB), 3 files that are no board |
| light boards that loaded and ran | 300, all with 5 seeds |
| light runs (5 seeds, 40 edits each) | 1,500 |
| scenes from a base, each audited against a full scene | 40,909 |
| differing | 44, all in the 7 runs that start at a pad renumber (issue25101 seeds 1, 2, 4, 5; issue5102 seeds 2, 5; issue5990 seed 1). Cause and fix in round 8, item 1 (`fdfc818b1`); the same 4 boards on i18: 20 runs, 824 scenes, **0** differing |
| light runs at the 30-minute limit | 0 |
| runs that could not run | 15, on the 3 files that are no board (2 schematic-only files: `KeyError: 'board'`; `plugins/fakeboard`: refused at open) |
| heavy runs on i17 | demos vme-wren seed 1: 36 scenes, 0 differing (1,734 s); seeds 2 and 3 at the 30-minute limit after 31 and 38 steps, 0 differing; seed 4 stopped. jetson, qa vme-wren and VCU118 did not run on i17 |

issue14559 seed 3 ended at 07:56 (40 scenes, 0 differing), but the power cut lost its log line; the resumed run skipped it, since its run file was complete. It is counted above.

### Rule-37 ruling: a net that KiCad's update gives an item no call named
The critic's note (`~/kelvin-build/critic/ax-5/mini/viaflip.py`): renaming a VCC zone commits a GND via that touches only zones as VCC, through KiCad's deferred zone-net step. The orchestrator's ruling: no deviation, the exact port stays, since the written board must equal KiCad's. The edit reply now says so: `Edited.warnings` (left out when empty) lists each track, via or other connected item whose net changed in the commit although no call named it, as "via GND (id:...) changed net from GND to VCC, though no call named it", the first 20 of them and then a count (`renetted` in `ax/edit.rs`; the app's attach path sends the same reply). Over MCP on i17 (the critic's `viaflip.py`), the rename's reply reads `"warnings":["via GND (id:cccccccc-0000-4000-8000-0000000000a3) changed net from GND to VCC, though no call named it"]`, and its 3 audited scenes equal full ones. Tests `an_edit_warns_of_a_via_that_a_zone_gave_another_net_though_no_call_named_it` (the critic's repro: pic_programmer, a VCC F.Cu zone, a GND B.Cu zone, a GND via in both, the VCC zone renamed) and `an_edit_lists_the_first_net_changes_and_counts_the_rest` (25 such vias: 20 lines and "and 5 more items changed net"); both fail without the warning step (`left: []`, `left: 0`).

### A scene fault that the new gate kinds found
An updated scene took its changed items from the source boards (`changes(&base.source, &prepared)`), but its whole-board run propagates nets on its own copy of the board (KiCad's `BuildConnectivity` before DRC), and that propagation can give a net to items that the edit did not touch: a cluster without pads whose items carry two nets takes the net of the first item of the search, and the editor's incremental update can leave another one (issue23550, the board of the round-6 carry faults). Such an item lay outside every dirty box, so the scene kept the base's findings about it: after a via move, a part move with a refill and a track set to B.Cu, the updated scene kept 5 clearance errors between items that now share a net and missed 2 `shorting_items` and 2 `hole_clearance` findings of two vias that the run moved to /Vb_P (gate: issue23550 seed 4, 11 differing scenes from step 19 on). Fix: an updated scene also treats as changed every track, via and copper shape whose propagated net differs from its source net, in the base scene or in the new one, with its box dirty (`renetted` in `ax/scene.rs`; only those kinds can change net in KiCad's propagation, pads and zones cannot). If an unchanged item's propagated net differs between the two scenes, it differs from its unchanged source net in one of them, so the set covers every such item. Test `an_updated_scene_checks_again_the_items_that_its_own_net_update_moved_to_another_net` (issue23550, the three steps above, shrunk from the gate's 20); it fails at step 2 without the fix. The connectivity carry was not at fault: the gate's steps through `carry_through` give a fresh build's nets, from the start and from the rule edit's full scene.

## Round 6, 2026-12-05: the critic's round-5 review (`~/kelvin-build/critic/ax-4.md`), the connectivity leak, the connectivity carry

Commits, one per item: `05ad912ff` (B1), `06007c902` (B2), `1fc7c199a` and `efcf206a2` (run-cache eviction, and its bounds fix), `f89b4558a` (M2), `07946d378` (M3), `e564a82dd` (I2 gate kinds, the corpus driver, M1's note), `0d1bed3e3` (the connectivity arena: `CN_LIST::RemoveInvalidItems`), `ccc7c73d2` (corpus driver scheduling), `ba08af9a9` (scoped runs skip the ratsnest), `78f6dea29` (connectivity carry), `4bbaddb0f` and `c1997a542` (two scene faults that the corpus gate found), `0f5633e1f`, `3bf97c45e`, `5aafcfb07` and `6152b7fe1` (exact speed steps), `bdc7a1b6b` (a carry fault that the corpus gate found), `51ab94cae` and `4d4c0b627` (the silk carry, and its bookkeeping per item), `56c2c391e` and `338968a66` (two connectivity carry faults that the carry test on 240 boards found), `c7d744580`, `8133e11c9` and `f4d1e2879` (exact speed steps: silk layer trees, zone edges, read-write cache locks). Builds, tests and gates on the Mac mini (`~/kelvin-build/mini-sh ax`); release binaries in `~/kelvin-build/tmp-v02-ax/work/` there: `kelvin-i6` (B1 to M3 and the eviction), `kelvin-i7` (+ arena, + no ratsnest), `kelvin-i8` (+ carry), `kelvin-i9` (+ the two corpus fixes), `kelvin-i10` to `kelvin-i12` (the exact speed steps), `kelvin-i13` (+ the carry fix and the silk carry), `kelvin-i14` (+ the silk carry's bookkeeping per item), `kelvin-i15` (+ the two carry fixes and two speed steps), `kelvin-i16` (+ the cache locks, the head). Timings come from a loaded mini (load average 20 to 36 on 10 cores) and are indicative only.

### B1: footprints that share child uuids
`changes()` counts the changed uuids over each board; when an unchanged item holds one too, the scene rebuilds in full (`crates/engine/src/ax/scene.rs`). Test `a_scene_after_a_move_keeps_the_errors_of_a_part_that_shares_its_uuids` (issue8629: a via beside U2's pin 8, then U1 moved 0.1 mm).

### B2: a footprint rule area outside the sub-board
Sub-boards keep every footprint that has a rule area (`region.rs`): KiCad marks a keepout violation at the zone's anchor, far from the keepout. Test `an_updated_scene_keeps_a_keepout_error_marked_at_the_zone_far_from_the_keepout` (U1, then J3 on royalblue54L_feather, the critic's seed 11 case).

### Minor 2 (agent safety): a shared uuid named the wrong part
- A check resolves each uuid of a marker to the item nearest the marker among the items that share it (`item_at`, `crates/engine/src/ax/check.rs`). `Box2I::squared_distance` ports KiCad's `BOX2::SquaredDistance`, which returns 0 right of and below a box, so the distance is computed locally (`squared_gap`).
- An edit by a name whose id is shared is refused with `Fault::Ambiguous`: it names every item that shares the id and hints `board.repair_board`, after which the name reaches its own item.
- Test `a_check_names_the_part_whose_pad_shares_a_uuid_where_the_error_is_and_edits_by_that_name_reach_it` (issue8629: the error at U2 names `U2.8`, not `U1.8`; `item.delete ["U2.8"]` is refused naming both; after `board.repair_board` it reaches U2's pad).

### Minor 3 and Minor 1
- M3: the worker stores its scene only when no check stored one after it took its input (`State::store_unless_stored_since`). Test `a_scene_built_in_the_background_does_not_replace_one_that_a_check_stored_meanwhile`.
- M1: `region_gate.py`'s usage text and `edit_corpus.py`'s say that the audit builds every scene twice.

### I1: memory, the real cause
- The run caches now carry the generation of the scene build that last used them and keep only those (`1fc7c199a`); zone trees stay only for zones still on the board at their id, looked up by bounds (`efcf206a2`; test `a_scene_after_the_last_zone_is_deleted_drops_the_zone_from_its_caches`, which panicked before: "len is 0 but the index is 0").
- That did not stop the critic's loop. `malloc_history` on pic showed the live connectivity's arena: `CnList` only dropped an invalid item from its order, and the item with its pad shapes or zone layer, its anchors and its R-tree entry stayed for good. A port-fidelity fault: KiCad's `searchConnections` calls `CN_LIST::RemoveInvalidItems`, which removes the garbage from `m_items` and `m_index` and deletes it (`~CN_ITEM` detaches its anchors).
- Fix (`0d1bed3e3`): `remove_invalid_items` removes the garbage from the R-tree and frees it. When deleted items or anchors pass half of their arena, `rebuild_ratsnest` renumbers the arenas in their order, with the item map, clusters, unsettled items, nets and a copy of the R-tree that keeps every node's branch order (`RTree::compacted`). That is storage only: no order and no output changes, so no `docs/deviations.md` entry.
- KiCad's undo (`PutDataInPreviousState`, `pcbnew/undo_redo.cpp:675`) ends with `BuildConnectivity()`. Kelvin's undo updates incrementally and must give the same result. Test `zones_filled_and_taken_back_leave_the_connectivity_of_a_fresh_build_and_bounded_lists` (pic, inline and with the ratsnest on its thread): a zone added and filled, then undone, twelve times; after each undo the connectivity's edges and named edges equal a fresh `ConnectivityData::build`, and both arenas stay under twice what is in use. Before the fix it fails at step 1 (1,366 items for 636 in use).
- Memory (`footprint`, pic, the critic's loop: add a zone, check the whole board, undo, check):

| Build | start | cycle 20 | 40 | 60 | 80 | 100 | 120 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| r5 (the critic's head) | 32 | 165 | 422 | 726 | 1,102 | 1,322 | 1,038 |
| i6 (eviction, before the arena fix) | 31 | 167 | 410 | 765 | 1,226 | 1,618 | 1,863 |
| i7 (arena fix) | 31 | 64 | 54 | 47 | 52 | 52 | 46 |
| i9 | 30 | 59 | 55 | 52 | 48 | 45 | 44 |

Zone fill loop (add, fill, undo; `leak3.py fill`): i6 31, 165, 409, 771, 1,226 MB at cycles 0 to 80; i7 31, 67, 71, 71, 71, 71, 73 MB at cycles 0 to 120; i9 26, 70, 72, 72, 62, 53, 56 MB. Jetson, 200 random edits (`edit_memory.py`), MB every 20: i6 493, 1,219, 878, 1,124, 1,211, 901, 1,095, 1,163, 990, 1,112, 1,090; i7 485, 1,205, 1,058, 1,035, 1,112, 1,128, 935, 1,122, 896, 1,034, 1,199. Both level off: jetson's plateau is the board, its scene and caches.

### I2: the edit gate on the corpus
- `region_gate.py` edit kinds: part, track, via, delete, undo, redo, zone refill (a move, then `zone.fill_dirty`), an `execute` preview (`item.move` then `kelvin.drc.local`, `preview: true`), a rule edit (one of `constraints.set` min clearance, `net_classes.merge` the Default clearance, `custom_rules.set` a via clearance rule), undo chains (2 to 4 undos, then some redos) and additions (`board.add_via`, `board.add_track` at random spots), plus the hole edits. issue8629 and the other boards with shared uuids are in the corpus. Since round 7 also the edit kinds of the critic's ax-5 scripts: flips (left-right and top-bottom), rotations (90, 180 and 45 degrees), pad numbers, track nets, track layers, zone priorities, zone moves (with a refill half the time), zone names, references, duplicates and part deletes. Parts are named by `id:` everywhere.
- The new kinds on a sample of 16 boards (i16, 5 seeds, 40 edits each; pic_programmer, complex_hierarchy, video, stickhub and 12 qa boards, issue832 and issue23467 among them): 80 runs, 2,855 scenes from a base, 11 differing, all in issue23550 seed 4 from a `track layer` edit on: a scene fault, below under round 7.
- `tools/ax/edit_corpus.py` runs it on every `.kicad_pcb` under `demos` and `qa/data` (307 boards), 5 seeds, 40 edits each, a copy per board, heavy boards (over 20 MB) one after another beside two light workers.
- The run on i7 (574 runs, 116 boards, 19,398 scenes from a base) found 1,719 differing scenes on 17 boards, all of them the `invalid_outline` marker of boards without an Edge.Cuts outline, two faults:
  1. Each scoped run gave the board a new random id, and the marker names the board, so a scene after a rule edit named the board by another id. KiCad's open board keeps one `m_Uuid`. Fix `4bbaddb0f`: `ScopedDrc` holds the board's id, a scene takes its base's, and the audit's full reference uses the scene's.
  2. KiCad places that marker at the centre of the board's bounding box, which any edit can move, but the scene treated `invalid_outline` as local: an updated scene kept the base's marker and added one at the sub-board's centre. Fix `c1997a542`: `invalid_outline` is a global code.
  - Test `a_board_without_an_outline_is_named_by_one_id_in_every_scene_of_a_session` (component_classes: a via added 90 mm away, then a rule edit; the marker's spot equals a full scene's and its id stays). It fails before each fix.
- The run on i9 (586 runs before it was stopped) found a third fault, in the connectivity carry: 7 runs on 5 qa boards (issue2528, issue2568, issue5830, issue8407, basic_test; all clean on i7) had clearance errors that only the updated scene reported, and a `track_dangling` that only the full one did. A fresh build's connection search gives the zone's net to every via that touches only zones (KiCad's `deferredNetCodes`), because every item is dirty; the carry searched only around the changed items, so a via far from the edit kept a net that a fresh build replaces. Fix `bdc7a1b6b`: after a carry, propagation first applies that rule to every via. Test `a_connectivity_carried_across_random_edits_gives_what_a_fresh_build_gives` (40 random part and track moves, track deletes and undos on those 5 boards and pic; after each, the carried connectivity writes the same board, finds the same dangling ends and the same clusters as a fresh build); it fails at issue2568 step 34 without the fix. A renumbering of the carried list into a fresh build's order was dropped at first, on the claim that a committed board's clusters agree on their net.
- That claim was wrong, and the same test on 240 corpus boards (`WIDE_BOARDS`, a local variant) disproved it on issue23550 at step 22. Free vias and pads cannot change net, so a committed board can hold a cluster whose items disagree: a resistor's /Vb_N pad moved onto a /Vb_P track makes the editor renet the tracks to /Vb_N while the free vias stay /Vb_P; when the resistor moves away, the cluster has no pad, and its net is the net of the first item that the search reaches (`CN_CLUSTER::Add`). A fresh build starts at the first item in board order, a /Vb_N track. The carry had put every changed item, the renetted tracks among them, at the end of its list, so it started at a /Vb_P free via and renetted 18 tracks. A cluster's net depends on the order only when it has no pad and its items carry two nets, but then it depends on the list order, the item ids and the order of each item's connections. Fix: after a carry, `ConnectivityAlgo::renumber_in_build_order` drops the removed items, puts the list in the order of a fresh build (zone layers, tracks, pads, copper shapes) and renumbers the items, their connection lists and the R-tree's payload (`CnList::renumber_in`, which the arena compaction now shares). Storage and order only, no deviation. Test `a_short_left_without_pads_takes_in_a_carried_connectivity_the_net_a_fresh_build_gives_it` (issue23550: the far resistor moved off, the near one onto the other net and away, three undos); it fails at step 2 without the fix. The same run found a second fault on issue8407 (and the i14 corpus gate found it there too, seed 2: a `track_dangling` on an arc that only the full scene reports, 8 scenes of 41). Arc-to-arc collision is not symmetric (`collide(a, b)` can differ from `collide(b, a)`). A fresh build marks every item dirty, so `CN_VISITOR` tests each pair once, from the item with the lower id; the carry searches only from the changed items, so a moved arc tested a clean arc of lower id with the roles reversed and connected them where a fresh build does not. Fix: a carried connectivity (`pairs_as_built`, set by the carry, never by the editor, whose incremental search keeps KiCad's roles) tests a pair of a dirty item and a clean one of lower id from the clean one, as a fresh build does. The renumbering above makes the ids follow the build order, so the roles match. Test `an_arc_moved_onto_the_end_of_another_connects_in_a_carried_connectivity_as_in_a_fresh_build` (issue8407: the arc f54da3ac moved -2, +1 mm, then undone; `carry_through` now also compares the dangling ends); it fails at step 0 without the fix. With both fixes, the random test on every corpus board under 1.5 MB (240 files; `plugins/fakeboard.kicad_pcb` does not load) passes on 239: 40 random edits each, the carried connectivity writes the same board, finds the same dangling ends and the same clusters as a fresh build after every edit. Command: the committed test with its board list replaced by `WIDE_BOARDS` (comma-separated paths under the corpus), a local change that is not committed.
- The run on i14 (`4d4c0b627`), stopped at 1,279 of 1,535 runs to restart on i15: 1,241 runs with a result on 249 boards, 39,689 scenes from a base, 8 differing, all in issue8407 seed 2 (`track_dangling` on an arc that only the full scene reports: the arc fault, fixed in `338968a66`).
- A run on i15 was stopped after 44 runs (0 differing) to restart on i16, which adds only the lock change.
- Result on i16 (the head, `f4d1e2879`):

| | count |
| --- | --- |
| boards in the corpus (`demos`, `qa/data`) | 307 |
| boards that loaded and ran | 296 (293 with all 5 seeds) |
| runs with a result (5 seeds, 40 edits each) | 1,468 |
| scenes from a base, each audited against a full scene | 44,502 |
| differing | **0** |
| runs at the 30-minute limit | unverified: 4 (demos vme-wren seeds 1, 2, 4 and 5; seed 3 ran: 40 scenes, 0 differing) |
| runs that the gate script could not drive | 48 on 10 boards: 15 on 3 files that are no board (2 schematic-only files, and `fakeboard`, which does not load), and 33 on 7 boards that the script itself broke on (below) |
| the 7 boards rerun after the script fix | 35 runs, 1,242 scenes from a base, **0** differing (`corpus-i16-fix`: issue18203, soldermask_bridge_all_tracks, issue24543, issue24286, issue24355, 25 runs, 870 scenes; `corpus-i16-fix2`: issue832, issue23467, 10 runs, 372 scenes) |
| heavy runs (over 20 MB) | unverified: 15 runs (jetson, qa vme-wren and VCU118, 5 seeds each). Jetson seeds 1 and 2 reached the 30-minute limit with no step in their logs (the gate's output was buffered), and the rest were stopped in round 7 for the run on i17 below |

Directory `~/kelvin-build/tmp-v02-ax/work/corpus-i16` on the mini (`runs/`, the log `corpus-i16.log`; `table.json` when the last heavy run ends).

The 33 broken runs were faults of `region_gate.py`, not of the engine. On 5 boards whose only part owns the targeted hole, "part onto a hole" chose from an empty list (`IndexError`, line 110); it now skips the edit when no other part exists. On issue832 (4 parts named `REF**`) and issue23467 (parts without a reference) the script named parts by reference, which the name check refuses as ambiguous; it now names parts by `id:` in every move and preview. The hole search took each pad's drill from `summary`, which refuses those boards even for `id:` of a pad: `summary` turns a pad's id into its label (`REF**.1`, `.#1`) and resolves the label again (`ax/summary.rs:342`), so it fails on a shared or empty reference. The script skips such a pad (no drill read, no hole). The engine's `summary` of a pad by id is a follow-up row below.

### Speed: the connectivity build of the scene pass (round-6 order, step 2)
- `ba08af9a9`: a scoped run propagates nets and stops; no DRC provider reads the ratsnest (the unconnected list is filled only by `rebuild_connectivity`, which a scoped run skips, and the islands search runs its own cluster search).
- `78f6dea29`: a scene keeps the connectivity of its whole-board pass, and the next updated scene moves it to the new board with a commit's steps (`core/pcb_carry.rs`: changed items removed on the old board, deleted ones from the highest index, new ones inserted, changed ones added on the new board), takes every item's net from the new board and clears the settled clusters, so propagation covers every cluster with a fresh build's inputs while the connection search runs only for the changed items. Lists whose common items change order or whose uuids repeat fall back to a full build. Test `a_connectivity_carried_across_edits_gives_the_nets_and_clusters_of_a_fresh_build` (pic: move, delete, zone added and filled, two undos, rotate; the same written board and clusters as a fresh build); the corpus gate compares every updated scene with a full one.
- CPU sanity (release, jetson, `edit_cpu.py`, edit then check at once, one run of three each, same load window): signal part U1 1,200 to 1,290 ms (i7) to 970 to 1,070 ms (i8); C276 on GND 1,230 to 1,370 ms to 1,080 to 1,230 ms. Profile of i7 (`prof.py`, jetson): connectivity 17.2 %, silk 17.9 %, solder mask 7.5 %, edge clearance 6.3 %, copper clearance 5.4 %. Profile of i9: connectivity 3.0 %.

### Speed: exact steps from the i9 profile, and silk (round-6 order, step 3)
Each step keeps every output and order; one CPU sanity run each (`edit_cpu.py`, jetson, three edits of U1 and of C276, server CPU per edit and check), and busy samples from `prof.py` (`sample`, edit-and-check cycles on jetson; split with `byprov.py` and `within.py`, which sums the busy samples of stacks that hold a frame).
- `0f5633e1f`: a rule value (`libeval::Value`) resolves its string and number once into a `OnceLock`; rule constants are shared `Arc<Value>`s, and every comparison or string argument locked two mutexes and cloned the string from every rayon worker (1,413 of 41,045 busy samples). i9 to i10: U1 930 to 970 ms to 910 to 930 ms; C276 1,040 to 1,050 ms to 990 to 1,010 ms (with the next step).
- `3bf97c45e`: `ExprBoard` builds a table of item layer sets once per run for every provider's `for_each_geometry_item` walk (1,962 samples).
- `5aafcfb07`: silk clearance reads whether a target meets the outline box once per R-tree entry before the per-item map (2,204 samples in the map's hash, lock and refcount). i10 to i11: U1 890 to 920 ms to 840 to 890 ms; C276 930 to 1,010 ms to 960 to 970 ms.
- `6152b7fe1`: `squared_distance_to_polygon_seg` on a polygon of 64 or more edges skips chunks of 32 edges whose box is farther than the best so far, then takes the nearest point of the first edge in KiCad's order at that minimum; edge clearance measured each plane fill against every outline segment edge by edge. Edge clearance 8.3 % to 3.3 % of busy samples (2,768 to 633 samples in that function). Test: 600 random polygons against KiCad's scan; it fails when a chunk box misses the segments' end points. The CPU run of i12 fell in a load spike (load 50) and is not comparable.
- `51ab94cae`: the silk pass keeps the candidate pairs that hit, keyed by item uuid, layer and sub-shape. The next updated scene builds both R-trees in board order as before, tests the base's hits whose two entries are unchanged and every pair that touches a changed entry (searched from changed silk entries, and from changed targets back into the silk tree), and orders the hits by the trees' leaf order, which is the order of KiCad's pair search. Changed: the item is in the scene's changed set, or it is a text whose cached shape is not the base's, or it is not a track, via, pad, shape or zone; a shared key or another worst clearance falls back to the whole search. On the updated path `same_frame` and `forces_full` already rule out design, text-variable, outline and place-reading rule changes. Test `an_updated_scene_carries_the_silk_pairs_of_unchanged_items_and_equals_a_full_one` (complex_hierarchy: the parts of its silk finding and three others moved, a mask line drawn on a silk finding, undo; each updated scene uses the carry and equals a full one); it fails without the search from changed targets and with the order reversed. i12 to i13: U1 880 to 910 ms to 760 to 870 ms; C276 950 to 1,100 ms to 890 to 900 ms.
- `4d4c0b627`: the silk carry looked up each entry's keys and freshness per R-tree entry, and a text's cached shape by a scan per entry (2,387 busy samples in 30 cycles); it now does both once per item (533 samples).
- `c7d744580`: the silk R-trees were 18.7 % of busy samples on i14 (6,236 of 33,286, all in `insert_shapes`). KiCad's R-tree is a function of the sequence of boxes inserted, so the silk pass keeps each layer's boxes and tree with its hits, and an updated scene whose boxes on a layer equal the base's, in order, copies that tree with the new entry numbers (`RTree::compacted`); layers that the edit touched are built as before. The silk test asserts the reuse and fails when a tree is reused on the count of boxes alone.
- `8133e11c9`: zone-to-zone clearance built an R-tree over every fill's edges for each run (1,022 samples on i14). The tree only narrows candidates that the test sorts by edge index, so the run caches keep each fill's sorted edges and tree per zone, layer and fill (`ZoneSegments`), as they keep zone trees.
- i14 to i15 (`prof.py`, jetson, 23 s): 31 to 35 cycles, 809 to 720 ms wall per cycle, R-tree inserts 6,990 to 3,435 samples, zone-to-zone 1,022 to 123 samples. `edit_cpu.py`, same window, load 24: server CPU per edit and check, U1 730 to 810 ms to 610 to 770 ms, C276 810 to 930 ms to 690 to 840 ms.
- `f4d1e2879`: in the i15 profile the rayon workers spent 889 samples waiting on the run cache's text-shape mutex (one lookup per silk entry) and 425 on the connectivity's zone-triangulation mutex, which compared every outline point of a fill while it held the lock. Both are read-write locks now. i15 to i16 (`prof.py`, jetson, load 40): 35 to 41 cycles, 720 to 618 ms wall per cycle; the two waits are gone.
- Busy samples per edit-and-check cycle on jetson: i9 1,579; i11 1,340; i12 1,429; i13 1,109; i14 1,074; i15 910; i16 813. Profile of i15 (31,856 busy samples, 35 cycles): providers' rayon jobs 41.4 % (the silk inserts of the layers an edit touches, 3,245 samples), solder mask 10.7 %, scene 7.4 %, silk 7.3 %, connection width 6.1 %, connectivity 5.0 %, edge clearance 4.7 %, disallow 4.6 %, copper clearance 3.9 %. The whole-board silk pair search went from 153 samples per cycle to 0. Profile of i13 (33,294 busy samples, 30 cycles): providers' rayon jobs 40.1 % (R-tree inserts 206 samples per cycle, disallow, copper clearance), silk 14.4 %, solder mask 10.0 %, copper clearance 7.3 %, scene 5.7 %, connection width 4.9 %, connectivity 4.3 %, edge clearance 4.0 %.

### Solder mask (round-6 order, step 3): not carried, and why
The orchestrator's decision of 2026-12-05: no mask carry; the pass re-runs in full on every scene. No further speed steps until the clean-machine benchmark phase.

The mask pass is 10.7 % of busy samples on i15 (3,438), spread: item lookups (`ItemId::view`, memory latency on the board's item vectors) about 26 %, shape collisions about 25 %, R-tree queries 8 %, the zone test 5 %, inserts 4 %. Its order-dependent state (`aperture_net_map`, the first item seen in each aperture, and `checked_pairs`) depends on the whole walk, so a carry like silk's could skip only the collision tests of unchanged pairs and must replay every visit in order: at most about a quarter of the pass, 2.7 % of busy samples, for a second copy of the visit logic. Not done; the larger shares left are the silk inserts of the layers an edit touches (3,245 samples on i15) and the item lookups that every provider pays.

### Follow-up rows for the benchmark phase (from the i16 profile, jetson, 41 edit-and-check cycles, 33,336 busy samples)
Each is a lead, not a measurement on a clean machine. Every one must keep each output and order.

| Lead | Busy samples (i16) | Note |
| --- | --- | --- |
| Solder mask carry | 3,869 for the whole pass (11.6 %) | About a quarter of the pass is shape collisions, which a carry could skip for unchanged pairs. The aperture maps and the checked pairs depend on the whole walk order, so every visit must replay in order; about 2.7 % of busy samples, for a second copy of the visit logic. Declined for now. |
| Silk R-tree inserts on the layers an edit touches | 3,570 | A layer whose boxes changed is built in full; zone fill triangles are inserted last, so no prefix of KiCad's insert order can be kept. Only a faster insert that builds the same tree would help. |
| Item lookups (`ItemId::view`) | 3,119 over all providers | Memory latency on the board's item vectors (footprint, then pad); the solder mask pass and `for_each_geometry_item` (track kinds) pay most of it. A per-run table of item kinds, like the layer table, would remove part of it. |
| Rule area functions (`insideArea`: `zone_fill_collides`, `search_areas`) | 1,617 | Evaluated per item and rule on every scene. |
| Lock waits in the provider runner | 608 of 890 left | Inside the provider `run` closures; not identified yet. |
| Item layer table (`item_layers`) | 801 | Built per run for every item; could carry unchanged footprints from the base scene. |
| Text shown-text lookups (`shown_text` in the text shape cache) | 426 | The cache key computes the shown text of every text on every run. |
| Board outline (`build_board_outlines_reporting`) | 412 | Built on every scene; the outline changes only with Edge.Cuts items. |
| Zone-to-zone clearance path (`test_zones_to_zones` → `item_path` → `nearest_points` of two zone fills) | not in the profile's edits; seen in a heavy gate run | One `sample` of a jetson gate run at 15 minutes (i16, round 7; seeds 1 and 2 had reached the 30-minute limit) found the only busy DRC thread here, with the main thread waiting for its scene: KiCad's `reportTwoItemGeometry` takes the nearest points of the two whole zone shapes for the marker's path, segment against segment, so a zone-to-zone clearance error between two large fills is slow, and every audited scene pays it twice. Not measured further. The chunk-box pruning of `squared_distance_to_polygon_seg` (`6152b7fe1`) could keep KiCad's answer. |

### Follow-up row: `summary` of a pad by id (found by the gate, not fixed: the order was gate only)
`summary` with `of: "id:<pad uuid>"` turns the id into the pad's label and resolves the label again (`ax/summary.rs:342`). On a board whose parts share `REF**` (issue832) it answers `ambiguous`, and on parts without a reference (issue23467) `bad_argument`, although the id names one pad. The id should resolve to the pad itself.

### Benchmark commands (round 6)
- Memory, the critic's loop: `python leak2.py KELVIN pic_programmer.kicad_pro zone 120`; the fill loop and its splits: `python leak3.py KELVIN pic_programmer.kicad_pro fill|check|zone 120` (both in `~/kelvin-build/tmp-ax/`, with `mcp.py`); long session: `python tools/ax/edit_memory.py KELVIN JETSON.kicad_pro 200`.
- CPU: `python tools/ax/edit_cpu.py KELVIN JETSON.kicad_pro U1 3` (and `C276`).
- Gate: `python tools/ax/edit_corpus.py KELVIN ~/kelvin-ref/kicad OUT '{"seeds": [1, 2, 3, 4, 5], "edits": 40, "workers": 3, "timeout": 1800, "heavy_mb": 20}'`.
- Profile: the critic's `prof.py`, then `python ~/kelvin-build/tmp-ax/byprov.py SAMPLE [DEPTH]` (busy samples by provider) and `python ~/kelvin-build/tmp-ax/within.py SAMPLE PATTERN DEPTH` (busy samples of the stacks that hold a frame matching PATTERN, by their innermost DEPTH engine frames).

## Round 5, 2026-12-04: the update path, audited (critic report `~/kelvin-build/critic/ax-3.md`)

Commits: `12075dcdb` (B1 and the M1 test), `1751c92a7` (scene audit, gate edit mode), `649f88d57` (I1), `7310cd2f9` (edit mode aims its hole edits), `d9858c09a` (run caches, the gate fix, `tools/ax/edit_cpu.py`). Builds, tests and gates on the Mac mini (`~/kelvin-build/mini-sh ax`); binaries in `~/kelvin-build/tmp-v02-ax/work/` there: `kelvin-critic` (the critic's head), `kelvin-nob1` (B1 reverted), `kelvin-i1` (`649f88d57`), `kelvin-i4` (`d9858c09a`, the committed state); i2 and i3, the I2 steps below, were deleted after their gates. Timing numbers come from loaded machines and are indicative only (the user's call of 22:45); the benchmark commands for the later phase are at the end of this section.

Merged `v02` after the commits (`f19d5151c`, 59 commits, no conflicts). On the mini, debug: `cargo check --workspace --all-targets` passes; `cargo xtask comments` 0 forbidden; `cargo test -p kelvin-engine --lib -- ax:: pcb::drc::tests` 146 passed, 1 ignored (the large-board test; the edit gate covers jetson, cm5 and openair). Before the merge: `cargo test -p kelvin-plugins --lib -- a_preview_that_checks` 1 passed; `cargo test -p kelvin-cli --lib --bins -- ax:: mcp:: session::` 15 and 1 passed.

### B1: a violation that names a changed item
- Reproduced with `kelvin-critic` on pic_programmer, the critic's three cases: a via 2.5 mm from P102 (box check 0 E, whole board 1 E `hole_to_hole`); the via deleted again (the stale 1 E stayed); P101's courtyard moved onto P102's hole (updated 0 E/0 W, full 0 E/1 W). `hole_to_hole` and `npth_inside_courtyard` put the marker on the hole that did not move, outside every changed box.
- Fix (`Scene::updated`, `crates/engine/src/ax/scene.rs`): a local violation from the base stays only when its marker lies outside every changed box and it names no changed item. The changed items are the old and new ids of every changed footprint (with its pads, fields and drawings), track, zone and drawing (`ids(BoardRef::..)`). The sub-board holds the changed items, so the fresh run finds again each violation that names one.
- Tests (`crates/engine/src/ax/tests.rs`, each step asserts the update path and equality with a full scene): `an_updated_scene_follows_a_hole_error_marked_on_the_hole_that_did_not_move` (the via, then its deletion from a full base) and `an_updated_scene_follows_a_courtyard_error_marked_on_the_hole_it_covers` (P101 onto P102's hole, then undo).
- The edit gate catches it: with B1 reverted (`kelvin-nob1`), pic seed 7 gives 19 of 36 updated scenes that differ from the full scene, every difference a `hole_to_hole` marker that only the full scene has (`gate-edits-nob1/pic.txt` on the mini).

### I3: the gate's edit mode
- `KELVIN_SCENE_AUDIT=<file>` (`Scene::of`): each scene built from a base is also built in full in the same process, with fresh caches (`Scene::build(input, None)`), and one JSON line per scene is appended: revision, path (`updated`, `reused`, `full`), marker count, and the markers only in the updated scene and only in the full one (multiset difference on code, position, uuids, detail).
- `python tools/ax/region_gate.py KELVIN PROJECT '{"edits": 40, "seed": 7}'`: random edits (part moves of up to 2 mm, track moves, via moves, track deletes, undo, redo) and, on boards with holes of 1.5 mm or more, targeted ones: a via placed just inside a hole's hole clearance, a part dropped onto a hole. After each edit a whole-board `box` check, then the audit line of that revision. Kinds with nothing to pick are skipped.
- Result, release build i4 (the committed state), 15 boards: **0 scenes differ from a full scene**. The two boards before pic report `connection_width` markers (3 and 13), which no other gate board does, so the narrow-spot cache below is gated on boards where it reports.

| Board | Scenes from a base (path) | Differing, i1 | i2 | i3 | i4 |
| --- | --- | --- | --- | --- | --- |
| connection_width_rules (qa, 3 `connection_width`) | updated 16 | not run | not run | 0 | 0 |
| issue9870 (qa, 13 `connection_width`) | updated 37 | not run | not run | 0 | 0 |
| pic_programmer | updated 36 | 0 | 0 | 0 | 0 |
| severities (qa) | updated 24 | 0 | 0 | 0 | 0 |
| groups_tight | updated 24 | 0 | 0 | 0 | 0 |
| issue16182 (qa) | full 19, updated 12 | 0 | 0 | 0 | 0 |
| issue11814 (qa) | full 26, updated 12 | 0 | 0 | 0 | 0 |
| keep_pic | full 13, updated 23 | 0 | 0 | 0 | 0 |
| rules_silk | updated 36 | 0 | 0 | 0 | 0 |
| rules_court | updated 36 | 0 | 0 | 0 | 0 |
| video | updated 40 | 0 | 0 | 0 | 0 |
| openair-max | updated 38 | 0 | 0 | 0 | 0 |
| cm5_minima | full 1, updated 33 | 0 | 0 | 0 | 0 |
| vme-wren (`fromTo`) | full 33 | 0 | 0 | 0 | 0 |
| jetson | updated 37 | 0 | 0 | 0 | 0 |

Each board: 40 edits, seed 7; the path counts are the same for every build. Summaries `~/kelvin-build/tmp-ax/edit-gate-i{1,2,3,4}.txt`; per-board logs `~/kelvin-build/tmp-v02-ax/work/gate-edits-i{1,2,3,4}/` on the mini.

vme-wren has `fromTo` rules, so every edit takes the full path (the audit still compares it, with the shared caches against fresh ones).

### I1: the scene a preview returns to
- Reproduced: after an `execute` preview that runs `kelvin.drc.local`, a check on pic took 227 ms until the next edit (jetson: 4.6 to 5.1 s, the critic's numbers), because `State::store` refused to step back to an older revision.
- Fix: revisions are never reused (`next_revision` counts from `newest_revision`), so a stored scene is valid for its revision whatever came before; `store` replaces the built scene unconditionally, and any built scene is a base.
- Test `a_preview_that_checks_leaves_the_check_of_the_board_it_returns_to_warm` (`crates/plugins/src/tests.rs`): a preview that moves U1 and calls `kelvin.drc.local`, then two checks; the second reports `took_ms < 5`.

### M1: net propagation along a netless chain
`an_updated_scene_follows_a_net_that_reaches_along_a_netless_chain` (pic): a netless B.Cu chain of two tracks, then C1 moved so its GND pad lands on the chain's start. Before the move the far track is named in a violation; after it, no violation names it, and the model's far track has net GND. It passed without a code change: every commit propagates nets on the model (`recalculate_ratsnest`), so the far tracks that take the net are changed items with their own boxes. The test stays as the pin.

### I2: caches that keep the whole-board pass exact
The correction first: round 4 said a per-net `connection_width` would save only that provider's share and that the 50 ms target could not be reached without giving up exact agreement. The critic's profile showed otherwise. The target is still not met, but the dominant costs were cacheable exactly, and these are now cached. All live in `RunCaches` (`crates/engine/src/pcb/drc/cache.rs`, the round-4 zone-tree store renamed), one per scene chain, shared by `ScopedDrc::share_run_caches`; KiCad's own runs, jobs and fab checks have no store and compute as before.

1. **`connection_width` narrow spots per (net, layer) unit.** The geometric part (the unit's polygon, `fracture`, `PolygonTest::find_pairs` for each minimum width) is cached as the vertex pairs it finds. It is keyed by the unit's items in order and reused only when all of these match: pads (by footprint `Arc` address and index, else by pad value), tracks and vias by value, zone fills by the `Arc` from the board's triangulation cache (which returns one `Arc` only for equal outlines), plus `max_error`, the widths and epsilon. A unit with any changed item is rebuilt, including a plane net touched by an edit. The reporting part (the items at each spot from the whole board's copper tree and zone trees, the rule, the marker) runs on every pass, so a cached spot still names the items that are there now.
2. **Silk text shapes** per text uuid, kept while the text's value, its resolved shown text, whether it sits in a footprint and `max_error` are equal. The R-tree build and the candidate search stay whole-board, in the full run's order.
3. **Silk narrow phase:** `bounding_box(test_item)` against the outline box was computed for every candidate pair and laid out the text each time (`text_bbox`, 20 % of the busy CPU after step 2); it is memoized per item within a run.

CPU sanity, one run each on the mini (release, jetson, `tools/ax/edit_cpu.py`, three edits per part, then `check near` at once; load average 8 to 25):

| Build | Signal part U1: server CPU (wall) | Capacitor C276, GND pad: server CPU (wall) |
| --- | --- | --- |
| i1 (`649f88d57`, no caches) | 2,080 to 2,130 ms (458 to 485 ms) | 2,190 to 2,210 ms (457 to 483 ms) |
| i2 (spots keyed by the raw polygon, text shapes) | 1,330 to 1,350 ms (358 to 364 ms) | 1,380 to 1,430 ms (369 to 383 ms) |
| i4 (spots keyed by items, outline-box memo) | 1,010 to 1,040 ms (321 to 331 ms) | 1,100 to 1,120 ms (341 to 348 ms) |

Profile of i3 (`sample`, the critic's `prof.py`, 45 edit-and-check cycles, busy CPU over all threads): connectivity 20.6 % (the scene pass's whole-board build and the edit commit's own net propagation), silk 16.6 % (R-tree build in board order, candidate search, narrow phase), the whole-board silk and mask R-tree insert and search in rayon jobs about 12 %, `solder_mask` 7.2 %, `edge_clearance` 5.5 %, `copper_clearance` (sub-board) 5.4 %, `connection_width` 3.7 % (49.4 % in the critic's profile). **The 50 ms target is not met**: a check sent at once after an edit on jetson waits about 260 to 280 ms (`took_ms`) on the mini. What is left: the order-exact whole-board R-trees of silk and mask, which must stay whole-board; the whole-board connectivity build of the scene pass, which could take the model's live connectivity or update the scene's own (`change_seeds` and `clusters_around` in `pcb/connectivity/algo.rs`), the next row; `solder_mask`'s item walk.

### M2 (out of scope, numbers only)
The critic: 521 MB board only, 703 MB after the scene, 1,259 to 1,262 MB after edits, peak 1,354 MB; the zone-tree store keeps entries of deleted zones. On the mini (`rss2.py`, jetson, RSS every 6 edits over 30): i1 687, 1,251, 1,251, 1,265, 1,270, 1,265 MB; i4 628, 1,073, 1,415, 1,408, 1,415, 1,229 MB. Both plateau; the caches add up to about 150 MB at the plateau. The text-shape and narrow-spot stores, like the zone-tree store, keep entries of deleted items and are never evicted.

### Benchmark commands (for the benchmark phase, on restarted, cleaned machines)
- Edit then check at once, signal part and plane net: `python tools/ax/edit_cpu.py KELVIN JETSON.kicad_pro U1 15`.
- Warm, at once after an edit, and cycle CPU for three scopes: `python tools/ax/region_cpu.py JETSON.kicad_pro 15 KELVIN_OLD KELVIN_NEW KELVIN_OLD KELVIN_NEW`.
- Region speed and exactness on the 13 boards: `python tools/ax/region_gate.py KELVIN PROJECT '{"windows": 40}'` and `'{"around": 300}'`; the update path: `'{"edits": 40, "seed": 7}'` (with the two `connection_width` boards, `qa/data/pcbnew/connection_width_rules` and `issue9870`, copied out of the reference first).
- Profile (macOS): the critic's `prof.py` in `~/kelvin-build/tmp-ax/critic3/` runs `sample` over 23 s of edit-and-check cycles; `~/kelvin-build/tmp-ax/byprov.py SAMPLE` splits it by DRC provider.

## Round 4, 2026-12-04: speed without giving the gate back

Commits `d20861c43` (scene), `d71136073` (Cargo.lock), `44da2517e` (zone trees), merge of `v02` `605a73e2c`. Release builds since `e92fce274` run on the PC (`~/kelvin-build/pc-sh ax`): r7 is the round-3 head `4e3bfa495` (`D:/kelvin/build/tmp-v02-ax/ax/kelvin-r7.exe`), r9 is `605a73e2c` (`kelvin-r9.exe`). r8 (`d20861c43`, the scene without the zone trees) was built and gated on the Mac before the rule changed.

### Design

**One scene per revision, all scoped codes.** `crates/engine/src/ax/scene.rs`. A scene holds every code a scoped check reports (all but the 18 board-wide skips) from one DRC run: the 9 board-wide codes (`GLOBAL_CODES`) as `global`, the rest as `local`. A `box`, `near` or `parts` check filters `global` and `local` by `Region::keeps`, so a warm check is a filter (region `took_ms` median 0 on all 13 boards).

**Built in the background, at once after each change.** `Scenes` keeps the built scene, the revision in work and the newest waiting input; one worker thread (`kelvin-drc-scene`) builds. `Ax::prepare_check` requests the scene of the current revision at `open`, at `kelvin mcp PROJECT` start (not with `--full-tools`), after each edit, `apply_resolved` and undo, and at a check. A newer request replaces a waiting one. A check waits for its revision's scene; when a newer revision superseded its input, it builds its own. A panic in a build is caught and the waiting checks build their own.

**Updated, not rebuilt, after an edit.** `Scene::of` diffs the new board against the scene's board: footprints by pointer or value, tracks, zones and drawings by the shared vector's pointer, then by uuid. Each changed item gives its old and new boxes (footprint box with fields, track box, zone box, drawing box). `Scene::updated`:

- reruns the 9 board-wide codes on the whole board (below: why);
- reruns the local codes on a sub-board of the changed boxes, grown by the margin and `EXACT_REACH` (the same sub-board rules as a scoped check: whole footprints, whole zones, every zone kept in board order, cut pads and vias join the reach);
- keeps the old local violations outside the changed boxes and takes the fresh ones inside.

A full rebuild instead when: the rules are not local (`fromTo`, mask expansion); the project, rules or rules file differ (`ScopedDrc::same_source`); anything outside footprints, tracks, zones and drawings differs (`same_frame` destructures `Board` field by field, so a new field fails to compile until it is listed); the uuid order of kept items differs or a uuid repeats; a change touches Edge.Cuts or Margin, or a rule area, or a footprint with outline drawings or rule areas; or the rules read areas or courtyards (`insideArea`, `insideCourtyard`, ...) and a part or zone changed. An edit that changes nothing reuses the scene.

**Why the 9 board-wide codes rerun on the whole board.** `silk_overlap`, `silk_over_copper` and `solder_mask_bridge` keep the first shape pair in the order the R-tree returns candidates; any change to the tree can move the marker of a pair far from the edit, so only a whole-board run equals a whole-board run. The whole-board pass stays for them, with the board's connectivity and caches; the other six share it. Net scoping was checked for `connection_width`, the largest of the six: its marker names every copper item and zone of any net at the narrow point (`copper_item_tree().objects_at` and every copper zone tree), so a per-net rerun does not equal the full run without also rerunning markers near the edit, and it would save only that provider's share of a pass that runs anyway. (Corrected in round 5: the geometric part is per (net, layer) and is now cached exactly; see I2 there.) The dangling, via-centring and post-machined codes read whole-net connectivity.

**Zone R-trees reused across runs (task 1).** `ZoneTrees` (`crates/engine/src/pcb/drc/cache.rs`) is a store of each copper zone's DRC R-tree, keyed by zone id and uuid and holding the fill polygons (`Arc`s from the board's zone triangulations) it was built from; a lookup reuses the tree when every layer's fill is the same `Arc`. The scene owns one store per engine and passes it to each `ScopedDrc` run (`DrcEngine::share_zone_trees`, facade-only like `skip_ignored_providers`; KiCad's own runs, the jobs and the fab checks build their trees as before). Fills stay the same `Arc` across revisions because a board clone shares the triangulation cache and an edit that does not refill keeps the fills. Sub-boards now keep every zone in board order (they kept the zones meeting the reach before), so zone ids match the whole-board run and the store serves both; on jetson every plane met every reach already. `ZoneTriangulations::kept` (round 3) has no user left and is gone.

### Incremental equals full

`an_updated_scene_equals_a_full_one` (pic_programmer, debug) and `an_updated_scene_equals_a_full_one_on_large_boards` (`#[ignore]`, release: jetson U1/U2, cm5 U405/R704, openair C13/NTC1). Each runs the steps: move part A by (0.3, 0.2) mm, move part B by (-0.5, 0), move a track near A by (0.1, 0.1), delete another track near A, undo, move a via. After each step it asserts that the update path was taken (`dirty() > 0`) and that the updated scene's markers (code, position, uuids, detail) equal a full build's. Results with the zone-tree store: pic 1 passed on the Mac (10 s); large boards 1 passed on the PC in release (339 s, `D:/kelvin/build/tmp-v02-ax/ax/large.log`), every step on the update path.

### Gate (13 boards x 2 modes)

r8 on the Mac and r9 on the PC give boxes, missing and extras identical to r7 on all 26 runs (`~/kelvin-build/tmp-ax/gate3-summary-r8.txt`, `gate-summary-r9-pc.txt`; PC details `D:/kelvin/build/tmp-v02-ax/ax/gate-r9/`). **Missing is 0 on every board in both modes; no extra is unexplained.** Region `took_ms` (r9, PC): median 0 or 1 on every board; the max is the check that waited for a scene (jetson 373 ms windows, vme 210 ms around, rules_silk 20 ms).

| Board | Whole board | Mode | Boxes | Missing | Extras by class | Region `took_ms` median, max |
| --- | --- | --- | --- | --- | --- | --- |
| pic_programmer | 0 E, 41 W | windows | 40 | 0 | 0 | 0, 0 |
|  |  | around | 0 | 0 | 0 |  |
| severities (qa) | 8 E, 1 W | windows | 40 | 0 | 8 band found | 0, 0 |
|  |  | around | 4 | 0 | 8 band drawing | 0, 0 |
| groups_tight | 231 E, 1 W | windows | 40 | 0 | 119 band found | 0, 0 |
|  |  | around | 89 | 0 | 116 band drawing, 416 band found | 0, 0 |
| issue16182 (qa) | 18 E, 49 W | windows | 40 | 0 | 3 band found | 0, 1 |
|  |  | around | 18 | 0 | 1 band found | 0, 0 |
| issue11814 (qa) | 2 E, 0 W | windows | 40 | 0 | 1 band found | 0, 0 |
|  |  | around | 2 | 0 | 0 | 0, 0 |
| keep_pic | 2 E, 63 W | windows | 40 | 0 | 0 | 0, 0 |
|  |  | around | 2 | 0 | 0 | 1, 1 |
| rules_silk | 398 E, 63 W | windows | 40 | 0 | 644 capped | 0, 0 |
|  |  | around | 300 | 0 | 2028 capped | 0, 20 |
| rules_court | 72 E, 63 W | windows | 40 | 0 | 3 band found | 0, 0 |
|  |  | around | 67 | 0 | 25 band found | 0, 8 |
| video | 0 E, 0 W | windows | 40 | 0 | 0 | 0, 0 |
|  |  | around | 0 | 0 | 0 |  |
| openair-max | 228 E, 249 W | windows | 40 | 0 | 195 capped, 5 band drawing, 5 band found | 0, 0 |
|  |  | around | 266 | 0 | 1 capped, 41 band drawing, 28 band found, 4 inside elsewhere | 0, 0 |
| cm5_minima | 2 E, 281 W | windows | 40 | 0 | 10 band drawing, 19 band found, 2 inside elsewhere | 0, 0 |
|  |  | around | 126 | 0 | 11 band drawing, 102 band found, 2 inside elsewhere | 0, 0 |
| vme-wren (`fromTo`) | 41 E, 569 W | windows | 40 | 0 | 39 capped, 1 band drawing, 21 band found, 4 inside elsewhere | 1, 2 |
|  |  | around | 300 | 0 | 1211 capped, 2 band drawing, 6 band found | 1, 210 |
| jetson | 360 E, 218 W | windows | 40 | 0 | 25 band found, 11 inside elsewhere | 0, 373 |
|  |  | around | 299 | 0 | 1800 band found, 472 inside elsewhere | 0, 7 |

### CPU per call (jetson, PC)

`tools/ax/region_cpu.py jetson 15 r7 r9 r7 r9` on the PC (`D:/kelvin/build/tmp-v02-ax/ax/cpu-r7-r9.txt`, copy `~/kelvin-build/tmp-ax/cpu-r7-r9-pc.txt`): two alternating passes per binary; other lanes built on the PC during both passes, so read the ranges, not single values. "At once after an edit" is the server's CPU from the end of the edit call to the end of the check, so for r9 it includes the background update the check waits for; "cycle" adds the edit and an 8 s pause.

| Scope | Warm CPU per call, r7 | Warm, r9 | At once after an edit, CPU (wall median), r7 | At once after an edit, r9 | Cycle CPU, r7 | Cycle, r9 |
| --- | --- | --- | --- | --- | --- | --- |
| `near U1 radius 3` | 608 to 654 ms | 2.1 to 3.1 ms | 5,688 to 5,906 ms (1,361 to 2,833) | 4,953 to 5,000 ms (1,085 to 2,037) | 5,859 to 6,016 ms | 5,016 to 5,219 ms |
| `parts U1` | 622 to 629 ms | 1.0 ms | 5,297 to 5,484 ms (1,475 to 1,482) | 4,688 to 5,078 ms (1,033 to 1,824) | 5,531 to 5,563 ms | 4,750 to 5,219 ms |
| 10 mm box | 591 to 662 ms | 1.0 to 2.1 ms | 5,484 to 6,313 ms (1,372 to 1,957) | 4,422 to 5,188 ms (1,043 to 1,323) | 5,547 to 6,406 ms | 4,469 to 5,391 ms |

A `near U1` check 8 s after an edit: r7 1,374 to 1,409 ms wall, r9 2.4 ms.

**The honest numbers.** Warm: 1 to 3 ms CPU per call, under the 50 ms target by a factor of 15 or more. A check made once the background update is done (a few seconds after the edit at this load) costs the same 2 ms. The update itself is still 4.4 to 5.2 s CPU and 1.0 to 2.0 s wall on jetson (r7: 5.3 to 6.3 s CPU), so a check sent at once after an edit waits about 1 to 2 s; the target is not met for that case.

Where the update goes (`KELVIN_DRC_TRACE`, `trace2.py`, r9 on the PC beside a build, three edits of U1; provider wall times overlap, the providers run in parallel): the whole-board pass runs `silk_clearance` 0.64 to 2.01 s, `connection_width` 0.45 to 1.24 s and `solder_mask` 0.28 to 0.37 s, plus the board's connectivity, copper item tree and propagated nets; the sub-board rerun is mostly `copper_clearance` 0.17 to 0.29 s (`test_zones_to_zones` 0.13 to 0.24 s with the zone trees reused) and `edge_clearance` 0.2 to 0.3 s (one outlier of 8 s under the build). The whole-board scene of jetson at open spent 11.75 s in `copper_clearance` beside the build. What is left is the whole-board pass: silk and mask cannot be scoped and stay exact; `connection_width` could be split by net only with a rerun of every marker near the edit (see Design), and would save at most its share of a pass that runs anyway.

### Other items

- Ray tracer test (`crates/cli/src/cli/pcb_render.rs`): reads `KELVIN_REF` instead of `D:/kelvin/ref`. Both `cli::pcb_render` tests passed on the Mac mini at `2a9a316df` (debug, `~/kelvin-build/mini-sh ax`), with the 14 CLI `ax::` tests: 16 passed.
- Release on the PC (Windows, snapshot of `264d75bda` with the large-board line): `cargo test --release -p kelvin-engine --lib -- ax:: item_bbox footprint_bbox dimension pcb::drc::tests` 160 passed, 1 ignored (the large-board proof, run on its own), so the per-test scratch paths hold on Windows too; `cargo test --release -p kelvin-cli --lib --bins --test mcp -- ax:: mcp:: install an_agent the_ray_tracer` 14, 1 and 2 passed, the ray tracer test with `KELVIN_REF=D:/kelvin/ref`. Logs `D:/kelvin/build/tmp-v02-ax/ax/{eng,cli,large}.log`. The PC prunes the lane's build dir after each `pc-sh` run, so each run rebuilt its dependencies (about an hour per release test binary while other lanes built there).
- Merged `v02` (`d54360fa0`, 43 commits, no conflicts; `cli/ax/mod.rs`, `session.rs` and `core/checks.rs` merged automatically, the parity lane's save warning). On the mini, debug: `cargo check --workspace --all-targets` 0 errors; `cargo test -p kelvin-engine --lib ax::` 24 passed, 1 ignored (the large-board test, passed on the PC above); `cargo test -p kelvin-cli --lib --bins -- ax:: mcp:: session:: cli::pcb_render` 17 and 1 passed; `cargo xtask comments` 0 forbidden. The v2 tool list did not change in the merge.
- `Cargo.lock` on `v02` after the diff lane's merge lacked `skrifa` in `kelvin-render`'s dependencies; every build rewrote it. Committed the one-line sync (`d71136073`).
- `tools/ax/region_cpu.py` reads process times with `GetProcessTimes` on Windows (`ps` elsewhere).

## Critic round 2, 2026-12-04 (report `~/kelvin-build/critic/ax-2.md`)

### Region DRC by construction

A scoped check (`box`, `near`, `parts`) now has two classes of rules. Each class has a stated reason why the scoped answer equals the whole-board answer in the area.

**Board-wide classes run on the whole board, once per revision, and are filtered.** `Scene::build` (`crates/engine/src/ax/check.rs`) runs the DRC on the whole board with KiCad's 199 cap lifted and `report_all_track_errors`, with every code ignored except these nine, and caches the result per revision (`Slots.scenes`). A scoped check filters it by `Region::keeps`. The nine and why each needs the whole board:

| Codes | Why a sub-board cannot answer |
| --- | --- |
| `track_dangling`, `via_dangling`, `track_not_centered_on_via`, `track_on_post_machined_layer` | They read connectivity: an end dangles when nothing on the whole net meets it. A sub-board cuts the far end of a track (B3) or invents a dangling end where the cut falls. |
| `starved_thermal`, `connection_width` | They walk zone fills and the connection graph across the board. |
| `silk_overlap`, `silk_over_copper` | KiCad keeps one marker per item pair: the first shape pair in the order its R-tree returns candidates. A smaller tree changes that order, so the scoped marker moved out of the box (`rules_silk`: 14 missing before this rule). |
| `solder_mask_bridge` | The first aperture net met decides the marker and the pair; it depends on the query order in the same way. |

**Every other code runs on a sub-board, when the rules allow it.** `RuleReach::of` (`crates/engine/src/ax/region.rs`) reads the custom rules (comment lines skipped). A rule that calls a function whose answer needs more than the items near the area (`fromTo`, any function not in the list of 17 local ones), or a `solder_mask_expansion` constraint, makes the rules not local: then every code except the 18 board-wide skips runs on the whole board in the scene, and the scoped check is only a filter (vme-wren uses `fromTo`). Area functions (`insideArea`, `intersectsArea`, ...) and courtyard functions are local, provided the sub-board keeps what they name.

The sub-board is built from the scene's board, whose nets are already propagated, so connectivity is built once with the nets kept (`ConnectivityData::build_keeping_nets`), and the project, board settings and drawing sheet come from the scene (`ScopedDrc`), not from disk. It holds:

- every footprint whose whole box (fields and dimensions included) or position meets the reach, every footprint that draws on Edge.Cuts or Margin or has an NPTH slot (the outline polygon and the edge tree equal the whole board's), and every footprint a rule names by a literal (`memberOf('...')`, a reference, a footprint id, `${CLASS:...}`);
- the boxes of the pads and vias that the reach cuts, grown by `max_error`, join the reach, so a large pad keeps its thermal spokes and partners;
- every track by its box, every board drawing on an outline layer or meeting the reach;
- every zone whose box meets the reach or that a rule names (rule areas, B2), **whole and unclipped**, with the whole board's fill triangulation (`ZoneTriangulations::kept`). The clip of the first round changed the triangulation and so which of several equal-distance points became the marker (jetson [62,92,68,96] lost three clearance errors when zones were clipped);
- the board's groups and generators (B1: `memberOf` and `memberOfGroup` rules match as on the whole board).

The reach is the area grown by the margin: the largest clearance the rules can ask (`board_reach`: zone clearances, pad clearance overrides, mask bound; `reach_needed`: the rules' largest clearance, silk and courtyard clearance) plus `EXACT_REACH` (1 mm). If the run finds a larger clearance than the margin assumed, it runs again with it; the margin is cached per revision. Each pairwise test of an item in the area meets every partner within the largest clearance, and each partner is in the sub-board whole. The run lifts the 199 cap and reports every track error (B4), so the order of the tests does not change the set.

**Keeping.** A violation is kept when its marker lies in the area, or when one of its items crosses the area exactly (body, pad, visible field, drawing, track at distance 0, via box, zone outline point-in-polygon) and its marker lies within 1 mm outside it (`Region::keeps`). A `parts` check keeps every violation that names one of the parts' items. Nothing is invented from a clip, since nothing is clipped (issue11814).

### Gate

`tools/ax/region_gate.py KELVIN PROJECT MODE`: one MCP session runs the whole-board check (`per_rule: 100000`), then each box. `{"windows": 40, "seed": 7}` draws 40 random 4 to 20 mm windows; `{"around": 0.3, "max": 300}` puts a 0.6 mm box on each full-DRC marker (one per 0.1 mm spot, the 18 skipped rules left out, at most 300). A whole-board violation is wanted in a box when its marker is inside; violations compare by rule and items. **Missing** is a wanted violation the box did not report. Every extra is classified:

- `capped`: the rule hit the 199 cap on the whole board, so the box counts violations the whole board never listed;
- `band, found`: the marker lies within 1 mm outside the box and one of its items crosses the box (checked with `find` over parts, pads, tracks, vias and zones in the box);
- `band, drawing`: the same, but the item is a drawing or field that `find` cannot list;
- `inside, elsewhere`: the whole board marks the same items at another point;
- `inside, further`: a further error of a track the whole board lists (the whole board names a track's first error);
- anything else is UNEXPLAINED and printed.

Boards: copies under `~/kelvin-build/tmp-ax/boards` and `boards3`: demos pic_programmer, jetson, cm5_minima, openair-max, video, vme-wren; qa severities, issue16182, issue11814; and four changed copies: `groups_tight` (severities with a 3 mm `memberOf('board_edge')` rule), `keep_pic` (pic with a rule area KEEP and a `disallow track` rule), `rules_silk` and `rules_court` (pic with silk and courtyard clearance rules). Runner: `~/kelvin-build/tmp-ax/gates3.sh BIN name=PROJECT...`.

Result on the release build r6 of 995d44701 (`~/kelvin-build/tmp-ax/kelvin-r6`, summary `gate3-summary-r6.txt`, details `gate3-r6/`) and on r7, which adds the provider skip of "Speed" (`kelvin-r7`, `gate3-summary-r7.txt`, `gate3/`): r7 has the same boxes, missing and extras as r6 in all 26 runs. The region times are r7's, at load average 24 to 38 on 14 cores, with a debug build of this lane running beside the gate. **Missing is 0 on every board in both modes, and no extra is unexplained.**

| Board | Whole board | Mode | Boxes | Missing | Extras by class | Region `took_ms` median, max |
| --- | --- | --- | --- | --- | --- | --- |
| pic_programmer | 0 E, 41 W | windows | 40 | 0 | 0 | 4, 20 |
|  |  | around | 0 (every warning is a skipped rule) | 0 | 0 |  |
| severities (qa) | 8 E, 1 W | windows | 40 | 0 | 8 band found | 2, 8 |
|  |  | around | 4 | 0 | 8 band drawing | 2, 10 |
| groups_tight (severities, 3 mm `memberOf` rule) | 231 E, 1 W | windows | 40 | 0 | 119 band found | 7, 124 |
|  |  | around | 89 | 0 | 416 band found, 116 band drawing | 28, 134 |
| issue16182 (qa) | 18 E, 49 W | windows | 40 | 0 | 3 band found | 9, 82 |
|  |  | around | 18 | 0 | 1 band found | 9, 76 |
| issue11814 (qa) | 2 E | windows | 40 | 0 | 1 band found | 68, 219 |
|  |  | around | 2 | 0 | 0 | 141, 141 |
| keep_pic (rule area + `disallow track`) | 2 E, 63 W | windows | 40 | 0 | 0 | 36, 159 |
|  |  | around | 2 | 0 | 0 | 197, 197 |
| rules_silk (silk clearance rule) | 398 E, 63 W, silk capped | windows | 40 | 0 | 644 capped | 25, 167 |
|  |  | around | 300 | 0 | 2028 capped | 16, 203 |
| rules_court (courtyard rule) | 72 E, 63 W | windows | 40 | 0 | 3 band found | 9, 118 |
|  |  | around | 67 | 0 | 25 band found | 6, 43 |
| video | 0 | windows | 40 | 0 | 0 | 48, 170 |
|  |  | around | 0 | 0 | 0 |  |
| openair-max | 228 E, 249 W, drill capped | windows | 40 | 0 | 195 capped, 5 band found, 5 band drawing | 27, 251 |
|  |  | around | 266 | 0 | 1 capped, 28 band found, 41 band drawing, 4 inside elsewhere | 39, 456 |
| cm5_minima | 2 E, 281 W | windows | 40 | 0 | 19 band found, 10 band drawing, 2 inside elsewhere | 140, 850 |
|  |  | around | 126 | 0 | 102 band found, 11 band drawing, 2 inside elsewhere | 99, 730 |
| vme-wren (rules use `fromTo`: every code on the whole board) | 41 E, 569 W, silk capped | windows | 40 | 0 | 39 capped, 21 band found, 1 band drawing, 4 inside elsewhere | 0, 3226 |
|  |  | around | 300 | 0 | 1211 capped, 6 band found, 2 band drawing | 0, 5023 |
| jetson | 360 E, 218 W | windows | 40 | 0 | 25 band found, 11 inside elsewhere | 279, 835 |
|  |  | around | 299 | 0 | 1800 band found, 472 inside elsewhere | 303, 2162 |

"Inside elsewhere" extras are further markers of a pair that the whole board marks once: the whole-board check runs with KiCad's `report_all_track_errors` off, a scoped run with it on, and items are named by net and layer, so two segments of one net against one zone read as the same pair. The region medians include each board's first box, which builds the scene (one whole-board run of the board-wide codes; the max column); vme-wren's boxes are filters of that run (0 ms). The r5 build (before the comment fix in `RuleReach::of`) gave the same missing and extras on all 26 runs; issue16182 then ran every code on the whole board because a `#` comment in its rules said "rule area(s)".

### Speed (jetson, release builds, load average 24 to 38 on 14 cores)

`tools/ax/region_cpu.py PROJECT 15 BIN...` reads the server's CPU time around 15 calls of each scope after a warm-up, two alternating passes per binary (the passes agree within 2 %), and since this round also the CPU of the first check after each of 15 edits (`item.move U1` by 0.01 mm, alternating). Outputs `~/kelvin-build/tmp-ax/cpu-r6.txt`, `cpu-r7.txt`. f28 is the head of the first critic round (`kelvin-f28`), r6 is 995d44701, r7 adds the provider skip below.

| Scope | f28 warm | r7 warm | f28 first after an edit | r6 first after an edit | r7 first after an edit |
| --- | --- | --- | --- | --- | --- |
| `near U1 radius 3` | 201 to 203 ms CPU | 457 to 467 ms CPU (wall median 186 to 273) | 210 to 220 ms | 5,140 to 5,150 ms | 4,220 to 4,240 ms CPU (wall median 1,198 to 1,910) |
| `parts U1` | 212 to 216 ms | 479 to 486 ms (189 to 267) | 220 to 230 ms | 5,110 to 5,190 ms | 4,190 to 4,210 ms (1,055 to 2,126) |
| 10 mm box | 200 to 201 ms | 519 to 527 ms (287 to 295) | 200 to 210 ms | 5,190 to 5,220 ms | 4,250 to 4,300 ms (1,171 to 1,734) |

**The honest number: a sound region check on jetson costs about 460 to 530 ms CPU per warm call, 2.3 to 2.6 times the unsound f28, and about 4.2 s CPU (1.1 to 2.1 s wall at this load) for the first scoped check after an edit, against 0.2 s. The 50 ms target is not met.** The whole-board check on jetson costs 3.5 to 4.6 s wall at the same load.

The five removals and what each became:

1. Second connectivity build: gone. The sub-board builds its connectivity once, with the scene's propagated nets kept (`build_keeping_nets`); the scene builds it once per revision.
2. Project re-read: gone. `ScopedDrc` holds the project, board settings and drawing sheet, read once per revision.
3. Skipped rules still running: setting a code's severity to Ignore stops only the providers that test their error limit before their work. `diff_pair_coupling` and `matched_length` do not, and they ran on the whole board in every scene build (1.02 and 0.67 s by `KELVIN_DRC_TRACE`). The facade's runs now leave out a provider whose codes are all ignored (`DrcEngine::skip_ignored_providers`, set only by `ScopedDrc`; KiCad's own runs, the jobs and the fab checks are unchanged). Each provider's `codes` list in `registry.rs` was checked against the codes its file reports. This took 0.9 s CPU off the first check after an edit.
4. Sub-board build: when the rules are not local the scoped check builds no sub-board and only filters the scene (vme-wren: 0 ms per box).
5. Region scan over every track: track boxes are cached per revision (`Names::track_boxes`).

Where the time goes now (`sample` profiles of r6, `~/kelvin-build/tmp-ax/prof/`):

- **Warm calls** (scene cached): building the DRC R-trees over the whole zone fills (`DrcRtree::insert` of the zones' shapes, about 2,100 of 6,350 busy samples) and the zone-to-zone test over whole outlines (`copper_clearance::test_zones_to_zones`, about 370), then copper and edge clearance proper. On jetson every plane's box meets every reach, so each sub-board holds all planes. They are whole because a clipped fill changed the triangulation and so which of several equal-distance points became the marker (three missing clearance errors in jetson [62,92,68,96]).
- **First call after an edit:** the scene, one whole-board run of the nine board-wide codes: `silk_clearance` 1.14 s, `connection_width` 0.98 s, `solder_mask` 0.45 s, plus the whole board's connectivity and zone caches.

Ways down, not taken in this round: keep the zone R-trees and zone-to-zone results per revision and reuse them in each sub-board (they do not depend on the box); split the scene so that an edit reruns only the board-wide codes of the nets and silk it touched. Both need the gate again.

### setup --install (I2)

`crates/cli/src/ax/install.rs`: a config or SKILL.md that is a symlink is written through the link to its target (`target_of`: canonical path, or the link's own target when it dangles). The new text goes to a temporary file beside the target, created `0600`, written and synced, given the original's owner (when it differs) and mode, then renamed over the target. The original is first copied to a free backup name (`mcp.json.bak`, `.bak2`, ...); the reply names it. A read-only file is refused before the backup is written. Test `a_linked_private_config_keeps_its_link_its_mode_and_a_backup`: a symlinked `0600` Cursor config and a symlinked SKILL.md stay links, their targets keep `0600`, the backups hold the old text, and a `0400` config is refused and left as it was (with the refusal disabled the test fails at the `unwrap_err`: the file was replaced).

Merge note: `lane/ship` moved `replace` to `kelvin_engine::atomic_file::write` in `v02` while this round rewrote it. `atomic_file` ports KiCad's `AtomicWriteFile`, which keeps the mode only (`DuplicatePermissions` is a `chmod`) and replaces a dangling link with a file; the brief asks for the owner too. The merge (141f1d091) keeps this lane's writer and adds the ship lane's read-only refusal to it. A file owned by another user is refused before the rename (the `chown` of the temporary file fails), so nothing changes owner.

### Test scratch paths

The engine tests copied each demo to one folder per project (`kelvin-ax-jetson-agx-thor-baseboard`), so tests that ran at once wrote the same files; Windows refuses that with os error 32 (reported by the parts lane). Each test now copies into `kelvin-ax-{test}-{project}` (the test's name comes from its libtest thread, which libtest names after the test also with `--test-threads=1`), and a thread-local guard deletes the folder when the test's thread ends, also after a panic. macOS allows the concurrent writes, so the Windows failure could not be reproduced here; after a run no `kelvin-ax-*` folder is left (174 MB of old shared copies removed).

### Attach

- Two agents that connect with the same name get distinct names (`Agent`, `Agent 2`), so one cannot undo the other's change: `two_agents_with_one_name_cannot_undo_each_others_changes`.
- A project switch bumps a generation counter. Queued calls are answered "the user opened another project; the call did not finish on it, so run it again", and a running check's worker sends its result only when the generation is the one it started on, under the same lock; otherwise it sends the same error. `a_project_switch_answers_the_running_check_and_the_queued_calls`.

### item_bbox

`crates/engine/src/pcb/item_bbox.rs`: `drawing_bbox` gives a dimension its box through `dimension_geom::dimension_bbox`, so `footprint_bbox` of a footprint with a dimension (cm5's J701) is no longer `None` for the app's selection, autoplace, the render library and the API queries. The ax facade's own `drawing_box` and `hull` are gone; it uses `drawing_bbox`.

### check description and tools/list

The `check` description now says exactly what the gate shows (`crates/cli/src/ax/surface.rs`):

> Runs DRC on the whole board, a box, the area around a target, or named parts, or ERC with `erc: true`. Groups violations by rule, numbered, with position, items and a fix hint. A box or `near` check reports all the whole-board check finds in the area, plus violations of items crossing it up to 1 mm outside; `parts`, all of the parts' violations. Scoped checks skip 18 board-wide rules and do not stop at KiCad's 199 per rule (`capped`).

It is 438 bytes, 53 fewer than before, so no other description had to give bytes back. `tools/list` after `git merge v02` (with `lane/plugins` and `lane/parts`), measured on the debug build of the merged tree and on r6 (the same bytes): 12 tools, **9,915 bytes** on the wire (the JSON-RPC line; 9,871 bytes for the tools array), ~2,479 tokens, under the 10,000-byte limit. Per tool, bytes of the whole entry: summary 578, find 1,446, check 1,241, render 1,089, edit 825, query 469, search 517, open 275, save 157, undo 251, execute 1,432, plugin 1,578.

## Critic round, 2026-12-04 (report `~/kelvin-build/critic/ax.md`, fixes in cbb96c8ca and later)

| Finding | Outcome | Test (fails on the old code's behaviour, passes now) |
| --- | --- | --- |
| B1 region DRC false clean | Fixed. The sub-board holds every item within a margin of the area: whole footprint boxes with fields and dimensions, pads (a seed pad's whole box joins the reach, so a large pad keeps its thermal spokes), fields, footprint drawings, tracks measured along arcs, vias, board drawings, the board outline and every footprint that draws part of it (KiCad's silk test skips items off the outline; tiny_tapeout's USB connector J15 draws a notch of the board edge); zones are clipped to the hull of the reach. The margin covers board-wide zone and pad clearance overrides, the rules' largest clearance and the silk clearance, and the run repeats with a larger margin when the rules need one. The DRC also tests the items within one margin of the area, because a clipped zone fill can move a pair's marker. A violation is kept when the whole-board check would mark it in the area, or when one of its items crosses the area and its marker lies within two margins of it; a dangling end, a starved thermal and a narrow connection are kept only inside the area, where the sub-board holds every partner. A scoped reply hints the whole-board check for the 18 rules that need the whole design. | `a_track_that_crosses_the_box_keeps_its_violation` (jetson [62,92,68,96], the critic's three clearance errors), `a_track_beside_the_box_keeps_the_violation_its_marker_puts_inside` (jetson [60,100,70,110]), `a_box_reports_no_dangling_end_that_its_cut_makes` (jetson, 28 false dangling ends before), `a_part_with_a_dimension_has_its_whole_box` and `a_box_by_a_part_with_a_dimension_keeps_its_violations` (cm5: J701 carries a dimension; its box was the point at its origin, so a box away from the origin lost J701: its mask bridge and a logo silk overlap went missing and a track into its pad dangled), `a_sub_board_keeps_the_whole_board_outline` (tiny_tapeout, a box far from J15), `a_reference_away_from_its_part_is_checked_with_its_box_and_its_part` (openair [124,82,127,85] and `parts [C67]`), `a_scoped_check_points_to_the_whole_board_for_the_rules_it_leaves_out`, gate below |
| I1 bare numbers in `edit` | Fixed. Every length argument of every engine command is classified from its description (`ax/units.rs`, nm, schematic units or a count); a bare number is mm, a string takes a unit (`"10mil"`, `"1e-3mm"`), more than 10 m is refused with a hint, counts stay integers. `search` and the schema say "length" and mm. | `units::a_bare_number_is_millimetres`, `units::lengths_are_told_from_counts` |
| I2 find ignores filters | Fixed. Each kind applies or refuses each filter: parts and pads take ref, value, net, layer, near, box; nets, tracks and vias take ref (on the part's pads), net, layer, near, box; zones net, layer, near, box; symbols ref and value. | `every_hint_runs_as_written` seeds `find {kind: zone, ref: U1}`, `{kind: symbol, layer: F.Cu}` |
| I3 `near` and nets, point hints | Fixed. `near` takes a part, pad, net, `id:UUID` or a point; points stay arrays in hints; a dotted net name resolves as a net. | hint test (`find {near: GND}`, `find {near: [x, y]}`) |
| I4 printed names not accepted | Fixed. Unnumbered pads are `REF.#k`; every tool takes `id:UUID`; a duplicate reference is an ambiguous error with each candidate's id, and the reply carries the same call once per candidate as `next`; `query` resolves names and lengths as `edit` does. | hint test, duplicate-R1 board |
| I5 render rebuilds the scene after each edit | Fixed. The held board scene is patched from the changed items (`BoardScene::patched`, items paired by uuid, pads and vias whose connection state changed are repainted). Numbers below. | `tools/ax/render_cycles.py` |
| I6 attached calls on the UI thread | Fixed for `check` and board `render`: they return a `Send` job (`ax::Started::Away`), which the app runs on a worker thread with the agent's `Views`; later agent calls wait in a queue. Summary, find, search, query and edits stay on the UI thread (milliseconds). | `a_check_runs_beside_the_frame_and_later_calls_wait_their_turn` |
| I7 capped counts | Fixed. A rule that hit KiCad's limit has `capped: true` in its group and in the summary totals; the check names a box around the first capped violation, where a box check counts past the limit. The full run keeps KiCad's limit (a port). | hint test runs the capped hint where it appears |
| I8 `setup --install` | Fixed. Cursor: the file is patched in place, so every key, its order and the entry's `env` stay; the result is verified by parsing before it is written; writes go through a temporary file and a rename. Claude Code and Codex: a different SKILL.md is refused unless `--force`, which keeps the old one as `SKILL.md.bak` (`.bak2` and on); registration runs first, the skill is written second, and the client's own message is in the error. | `install::tests` (3) |
| I9 hints that do not run | Fixed. Every hint is a structured call; errors carry calls in `next` like replies, rendered per surface. `every_hint_runs_as_written` crawls 36 MCP seeds on pic_programmer, 5 on a copy whose R2 is renamed R1, and 7 shell seeds, two levels deep, prints each hint as the surface prints it, reads the text back (a flow-syntax parser for MCP, the shell's own flag parser for `kelvin ax`), checks it equals the call, and runs it. No error hint holds a call in prose. | `ax::tests::every_hint_runs_as_written`, `printed_calls_read_back_as_the_same_call` |
| I10 post-edit check | Fixed. The edit reply hints `check {box}` over where the changed items were and are, gives `unrouted {before, after}`, and hints the nets that lost a connection when it grew. Undo and redo replies carry the same hints. | hint test (an edit and its undo) |
| I11a agent undo, stale proposal | Fixed. An attached agent's `undo` takes back only an entry with its own author on top; otherwise it is refused and names the author. A proposal accepted after the design moved is previewed again on the current design and waits for a second accept. | `an_agent_takes_back_only_its_own_change_and_a_stale_proposal_is_shown_again` |
| I11b project switch | Fixed. `State::install` and the drawing-sheet editor's install drop the agent's views, queued calls, running job and proposal (the proposal is refused with "the user opened another project"); numbering lives in the engine's cache, so a new engine starts with none. | `a_project_switch_forgets_the_agents_check_and_its_proposal` |
| I11c disconnect | Fixed. The proposal card is cleared and a toast says the agent left. | `a_disconnect_drops_the_proposal_card` |
| M1 pad layers | Fixed: enabled copper layers only. | |
| M2 arcs | Fixed: distances run along the arc (`ShapeArc` polyline at 1 um); track rows carry `xm, ym` when an arc is shown. | `geometry::an_arc_is_measured_along_its_curve` |
| M3 search size | Fixed: names and one line by default, the arguments with `detail: true` or an exact name; duplicate argument names dropped. | |
| M4 `ids: [U1]` with a board and a schematic | Fixed: a part that is also a symbol means the footprint unless written `sch:U1`. | |
| M5 escaped net names | Fixed: `/VPP/MCLR` and `/VPP{slash}MCLR` both resolve. | |
| M6 counts as lengths | Fixed with I1. | `units` tests |
| M7 facade shape | Fixed: scope and numbering in the facade (API below); `rules`, `items` and the plural row key are always present; `Inspected` is tagged `kind`. | |
| M8 `annotate: [drc]` after an ERC | Fixed: the ERC's numbers stay; the frame gets an unnumbered DRC and the reply says so. | |
| M9 base64 | Fixed: uses `kelvin_engine::sch::items::base64_encode`. | |
| M10 focus crop | Fixed: `render {violation}` frames every item of the violation; `focus` with `annotate: [drc]` grows the frame by the items of the violations whose rings fall in it. | |

### Facade API for the plugins lane

`kelvin_engine::ax` (one API; `lane/plugins` binds `kelvin.drc.local` and should move from its own `Ax::scope(area, near, radius, parts)` to these):

```
let ax = engine.ax();
ax.scope(&CheckArgs) -> Result<Scope, AxError>              // validates box | near (+radius) | parts | erc
ax.check(&CheckArgs) -> Result<CheckJob, AxError>           // cheap, on the engine thread; CheckJob: Send
CheckJob::run(self) -> Report                               // numbers the violations (last check of this engine)
CheckJob::run_aside(self) -> Report                         // same report, numbering untouched
ax.last_check() -> Option<Arc<Report>>                      // the numbered report at the current revision
ax.violation(n) -> Result<Violation, AxError>               // {check, n, sheet, at, frame}
ax.drc(&Scope, per_rule) / ax.erc(per_rule) -> Result<Report, AxError>   // run() in one call
kelvin_engine::ax::edit(engine, &[Call], preview, Author) -> Result<Edited, AxError>
kelvin_engine::ax::apply_resolved(engine, Vec<Call>, Author) -> Result<(Edited, Applied), AxError>
kelvin_engine::ax::undo(engine, redo, only: Option<&Author>) -> Result<(Edited, Applied), AxError>
```

`CheckArgs {erc, box, near: Place, radius, parts, per_rule}` deserializes from the tool's JSON (unknown keys refused). `Report {check, scope, revision, errors, warnings, took_ms, rules: [RuleGroup {rule, severity, count, capped, hint, violations: [Spot {n, x, y, sheet?, items, detail}]}]}` plus `spots` (every violation, by number) and `next` (hints) that do not serialize. Errors are `AxError {error, target, cause, hint}` with `next` hints and `choices` that do not serialize; the CLI renders `next` per surface.

## Measuring

- Script: `tools/ax/mcp_session.py --kelvin BIN --calls FILE.json [--flag ARG]... [--show]` speaks JSON-RPC to `kelvin mcp` over stdio, lists the tools, then runs each call of the file.
  It prints per reply: `wire` (the whole JSON-RPC line), `text` (the bytes of the `content` text blocks), `structured` (the bytes of `structuredContent`), image sizes, and the time.
- Tokens: bytes / 4 for text. An image costs width x height / 750 tokens (Anthropic's vision formula).
- Boards: copies of `~/kelvin-ref/kicad/demos/pic_programmer` and `.../jetson-agx-thor-baseboard` in `~/kelvin-build/tmp-ax/boards`.
- The baseline times are from a debug build; the after times are from a release build (`lane-cargo ax build --release -p kelvin-cli --bin kelvin`), both on this MacBook. Bytes and tokens do not depend on the profile.

## Baseline (before any change, commit aa75078, binary copied to `~/kelvin-build/tmp-ax/kelvin-baseline`)

`tools/list`: 650 tools, 637,111 bytes, ~159,277 tokens.

The five reads with the old surface (the calls files are `~/kelvin-build/tmp-ax/base-{pic,jetson}.json`; "parts near U1" takes two calls today: `components` to find U1, then `items` with a box of +-10 mm in nanometres):

pic_programmer:

```
1 summary                    summary          wire      2139 B  text       951 B ~    237 tok  structured       951 B        0.5 ms
2a parts near U1: locate     components       wire    108821 B  text     51239 B ~  12809 tok  structured     51247 B        9.2 ms
2b parts near U1: box        items            wire       501 B  text       182 B ~     45 tok  structured       182 B        2.2 ms
3 one net                    board_net_items  wire      5465 B  text      2514 B ~    628 tok  structured      2514 B       29.9 ms
4 drc                        drc_markers      wire     40045 B  text     19294 B ~   4823 tok  structured     19306 B      729.0 ms
5 render near U1             render           wire    172211 B  text        66 B ~     16 tok  structured        66 B  1600x1600 png ~3413 tok    845.3 ms
total (with open)                             wire    331321 B  text     75197 B ~  18799 tok  images ~3413 tok
```

jetson-agx-thor-baseboard (open: 7.6 s):

```
1 summary                    summary          wire     13247 B  text      6167 B ~   1541 tok  structured      6167 B       12.9 ms
2a parts near U1: locate     components       wire   2058473 B  text    980039 B ~ 245009 tok  structured    980039 B      212.9 ms
2b parts near U1: box        items            wire      8465 B  text      3916 B ~    979 tok  structured      3916 B      219.5 ms
3 one net                    board_net_items  wire      5359 B  text      2465 B ~    616 tok  structured      2465 B        9.2 ms
4 drc                        drc_markers      wire    482007 B  text    233035 B ~  58258 tok  structured    233050 B    59418.7 ms
5 render near U1             render           wire    896737 B  text        67 B ~     16 tok  structured        67 B  1600x1600 png ~3413 tok  21477.9 ms
total (with open)                             wire   3477535 B  text   1231856 B ~ 307964 tok  images ~3413 tok
```

Observations:
- Every JSON result goes out twice (`content` text and `structuredContent`): the wire is about twice the data.
- `components` on jetson is 980 KB (~245k tokens), ten times Claude Code's 25,000-token default limit for one MCP result; an agent cannot find U1 by its name without it.
- DRC on jetson returns 233 KB and takes 59 s; render takes 21.5 s cold (a new GPU device, a board clone, a connectivity rebuild and a scene build on each call).

## Sources and what I took from each

- MCP specification 2025-06-18, server/tools: `structuredContent` is optional; "For backwards compatibility, a tool that returns structured content SHOULD also return the serialized JSON in a TextContent block." `outputSchema` is optional; when present the server MUST conform. Tool execution errors are results with `isError: true`; unknown tools and malformed requests are JSON-RPC errors. Image content is `{type: image, data: base64, mimeType}`.
- Claude Code's MCP client (docs `code.claude.com/docs/en/mcp`, issues anthropics/claude-code #79944, #111999, #86032): when a result has both, the model receives `JSON.stringify(structuredContent)` and the text blocks are dropped; image blocks survive. Default `MAX_MCP_OUTPUT_TOKENS` 25,000; text over 50,000 characters goes to a file. `outputSchema` is not shown to the model (#90150).
- TOON v4.4 (github.com/toon-format/spec SPEC.md): objects as `key: value` with 2-space nesting; primitive arrays inline `key[N]: a,b`; uniform object arrays as `key[N]{a,b}:` with one row per item; list form `- ` otherwise; `key: []` for empty; quoting rules of 7.2 (empty, leading or trailing space, true/false/null, numeric-like, `:` `"` `\` brackets braces, control characters, the delimiter, a leading `-` or `#`); keys bare only when they match `^[A-Za-z_][A-Za-z0-9_.]*$`; numbers without exponent between 1e-6 and 1e21, `-0` is `0`, NaN and infinities are `null`.
- axi.md (AXI): 3-4 fields per row by default with a `fields` option; totals with every list (`showing 20 of 412`); explicit empty states (`0 matches`); `next` hints as complete commands with placeholders; truncation names its size and the way to get more; errors in the same format with a `help` line that names the fixing command; exit 0 success, 1 error, 2 usage; unknown flags rejected; a SKILL.md generated from the home view, description written as a trigger.
- Anthropic, "Writing effective tools for agents": few tools that target workflows; semantic names instead of UUIDs (a concise mode cut a Slack result from 206 to 72 tokens); pagination, filtering and truncation with steering text; Claude Code's 25,000-token limit; errors that say what to change; descriptions written for a new hire.
- Anthropic, "Code execution with MCP": a `search_tools` step with detail levels (name, description, full schema) instead of loading every schema; keep intermediate data out of the context (150,000 to 2,000 tokens in their workflow).
- Cloudflare, "Code Mode": two tools, `search` (runs over the API spec, returns only the matching pieces) and `execute`; the surface stays about 1,000 tokens however large the API.

## Decisions

1. **One channel for the data: `content` text.** The 2025-06-18 specification makes `structuredContent` optional and asks for a text copy when it is sent. Claude Code gives the model `JSON.stringify(structuredContent)` when both are present and drops the text (issues #79944, #111999). Sending both doubled every reply and would have hidden TOON from Claude Code's model. Kelvin now sends the result once, in `content` text: TOON by default, JSON with `format: "json"`. No `outputSchema`: Claude Code does not show it to the model (#90150), and TOON text is not JSON. Images stay `image` blocks.
2. **Ten default tools:** `summary`, `find`, `check`, `render`, `edit`, `query`, `search`, `open`, `save`, `undo`. `query` is extra to the brief's list: without it a query that `search` finds is callable only through the plugins lane's `execute`. `redo` is `undo {redo: true}`; the inspect view is `summary {of}` (the shell keeps `kelvin ax inspect NAME`). VCS commands, project operations and route steps stay on `kelvin mcp --full-tools`; `edit` takes every engine command.
3. **Names everywhere.** Parts `U1`, pads `U1.3`, nets by name (escaped or as KiCad shows them), layers `F.Cu`, sheets by path, any item `id:UUID`. A reference that is both a footprint and a symbol means the footprint in `edit` unless written `sch:U1`. Lengths are mm as bare numbers, or strings with a unit. A pad without a number is `REF.#k`. Tracks, vias and zones have no other name and carry their id; other kinds show it only when `fields` asks for `id`.
4. **Hints per surface.** The facade returns `Hint {tool, why, args}`; the CLI renders it as `find {near: U1, radius: 3}` over MCP (TOON quotes it when needed), as `kelvin ax find --near U1 --radius 3` in the shell, and as `{tool, args, why}` in JSON. A check's follow-up hints keep the scope of the check. In the shell a `render {violation: n}` hint becomes `render --box ... --annotate drc`, since violation numbers live in one process.
5. **Region DRC** (`check {box}`, `{near, radius}`, `{parts}`): since critic round 2, nine connectivity and order-dependent codes run once per revision on the whole board and are filtered; every other code runs on a sub-board that holds whole zones, groups, named rule areas and every item within the margin, or on the whole board when the rules name items far away. Design, completeness arguments and gate: "Critic round 2" above. 18 board-wide codes are skipped (unconnected items, isolated copper, parity, library checks, lengths, skew, via counts, diff pairs, slivers, creepage), and the reply hints the whole-board check for them. The zone clip of the first rounds (Sutherland-Hodgman, then a union and `fracture`) is gone: it changed the fill triangulation and so the marker of a tie.
6. **`Box2I::distance` is not used by the facade.** It ports KiCad's `BOX2::SquaredDistance`, which returns 0 for every point right of or below the box (KiCad's own bug, kept by the porting rule). `find {near}` put every via and track of the board at distance 0 through it. The facade has its own `point_box_distance`, pinned by a test.
7. **Render cache.** One wgpu device per session (`kelvin_render::Headless`), one renderer per scene (two kept, so a board and a sheet do not evict each other), the board scene built once per revision from the engine's live connectivity (no board clone, no connectivity rebuild). Overlays (refs, nets, DRC rings with their numbers, ratsnest) and highlights are added for one frame and removed. Default 1024 px on the long side (was 1600): 1,398 image tokens instead of 3,413.
8. **`--attach`:** the app answers the v2 tools itself (`crates/app/src/shell/attach.rs`): reads run on the app's engine; `check` and board renders run on a worker thread with the agent's `Views`; `edit` resolves names, becomes the usual proposal, and on acceptance replies with the named change; `undo` takes back only the agent's own changes and refreshes the app. The attached list is the v2 list without `open`. `kelvin mcp --attach --full-tools` exits 2: the app answers `save`, `undo` and `summary` with the v2 handlers, so the old attached list could not stay unchanged without a per-session flag in the app protocol.
9. **`kelvin ax setup --install`** runs the clients' own commands (`claude mcp add --scope user kelvin -- KELVIN mcp`, `codex mcp add kelvin -- KELVIN mcp`) instead of editing their config files, and writes the skill to `~/.claude/skills/kelvin/SKILL.md` or `~/.agents/skills/kelvin/SKILL.md` (Codex's user skill folder per developers.openai.com/codex/skills). Cursor has no such command: it patches `~/.cursor/mcp.json` in place (key order, formatting and the entry's other keys stay). A different SKILL.md needs `--force` and is backed up. `--install` was not run against this MacBook's real configs; the tests use scratch folders.
10. **Extension hook for the plugins lane:** `session::EXTENSIONS: &[Extension { tools, docs }]` in `crates/cli/src/session.rs`. Each entry adds `Tool<Session>` entries (with `session.engine` and `session.views`) and the `Doc`s that `search` indexes. Committed in 69819b87b.
11. **Shell output never panics on a closed pipe.** `kelvin ax ... | head` printed "failed printing to stdout: Broken pipe" and exited 101; the shell now writes through `say!`, which drops a write error.

## After (commits 333855f5f..fddcb54be)

`tools/list`: 10 tools, 5,933 bytes, ~1,483 tokens (was 650 tools, 637,111 bytes, ~159,277 tokens). Measured 5,900 bytes with the release binary built before 26651d0bf; that commit lengthens the `find` description by 33 bytes.

The five tasks, release build, one stdio session each (`tools/ax/mcp_session.py --calls ~/kelvin-build/tmp-ax/v2-{pic,jetson}.json`; output in `~/kelvin-build/tmp-ax/v2-{pic,jetson}.out`). "Parts near U1" is one call now (`find {kind: part, near: U1, radius: 10}`), the net is `summary {of: NET}`, DRC is `check {}`, the render is a 20 mm box at the default 1024 px:

pic_programmer:

```
open                         open             wire       749 B  text       622 B ~    155 tok        21.4 ms
1 summary                    summary          wire       749 B  text       622 B ~    155 tok         0.1 ms
2 parts near U1              find             wire       251 B  text       157 B ~     39 tok         0.6 ms
3 one net                    summary          wire       520 B  text       411 B ~    102 tok         0.1 ms
4 drc                        check            wire       812 B  text       699 B ~    174 tok        20.4 ms
5 render near U1             render           wire    211675 B  text        80 B ~     20 tok  1024x1024 png ~1398 tok     64.1 ms
total (with open)                             wire    214756 B  text      2591 B ~    647 tok  images ~1398 tok
```

jetson-agx-thor-baseboard:

```
open                         open             wire      1176 B  text      1008 B ~    252 tok       294.5 ms
1 summary                    summary          wire      1176 B  text      1008 B ~    252 tok         4.0 ms
2 parts near U1              find             wire      2033 B  text      1901 B ~    475 tok        10.9 ms
3 one net                    summary          wire       703 B  text       572 B ~    143 tok         0.7 ms
4 drc                        check            wire      3526 B  text      3333 B ~    833 tok      1979.2 ms
5 render near U1             render           wire    836164 B  text        81 B ~     20 tok  1024x1024 png ~1398 tok   1945.6 ms
total (with open)                             wire    844778 B  text      7903 B ~   1975 tok  images ~1398 tok
```

| | before | after |
| --- | --- | --- |
| tools/list | 637,111 B, ~159,277 tok | 5,933 B, ~1,483 tok |
| pic, five tasks, text | 75,197 B, ~18,799 tok, 6 calls | 2,591 B, ~647 tok, 5 calls |
| jetson, five tasks, text | 1,231,856 B, ~307,964 tok, 6 calls | 7,903 B, ~1,975 tok, 5 calls |
| render image | 1600 px, ~3,413 tok | 1024 px, ~1,398 tok |
| structuredContent copy | every JSON reply | none |

The jetson `components` call alone (245k tokens) was over Claude Code's 25,000-token limit; no v2 reply in these sessions is over 1,000 tokens of text.

### Render, jetson, release build (`v2-jetson-perf.json`, `v2-render-loop.json`)

Fast PNG deflate (commit 83c151592); before it, deflate took most of a warm render (`miniz_oxide::deflate::core::compress_inner` led the profile) and warm cropped renders were 67 to 290 ms.

```
render box cold        3916.6 ms   (first render: GPU device, board scene from the live connectivity)
render box warm          20.0 ms
render focus U1          48.6 ms
render focus U1 again    10.6 ms
render U1 refs           24.5 ms
render net focus         41.1 ms
render whole board       54.5 ms
render violation 1       20.2 ms
render box drc           23.3 ms
40 renders in a loop: min 11.6 ms, median 16.1 ms
```

Warm cropped renders are under the 25 ms target. A rerun at HEAD with the machine at load average 30 (other lanes building): box warm 15.9 ms, focus U1 again 19.0 ms, U1 refs 29.9 ms, violation 23.5 ms, box drc 25.0 ms.

Pictures judged by eye in `~/kelvin-build/tmp-ax/png/`: the focus highlight dims the rest of the board; refs and DRC labels are 16 px with a dark halo and stay lit under a focus. On the 10 mm jetson box with 55 violations, labels of close rings overprinted each other ("26 43", "35 10"). Now every violation keeps its own ring and the labels of rings within 80 by 40 px share one label, at most three numbers and a count ("24,25,26 +3"); test `close_markers_share_one_label`.

### Region DRC

Quiet machine, release build before 03820cc16: jetson `parts U1` 19 ms inside the report (`took_ms`) and 64 ms for the whole MCP call, `near U1 radius 3` 44 to 52 ms per call, a 10 mm box 152 ms per call, `parts J1` (a large connector) 536 ms; pic_programmer windows 5 to 18 ms; whole-board DRC on jetson 1,690 ms against 59,419 ms in the debug baseline. The brief's target (under 50 ms on a small jetson region) holds for `near U1 radius 3` and `parts U1` inside the DRC; a whole MCP call for `parts U1` is 64 ms.

Region against full DRC (`~/kelvin-build/tmp-ax/compare.py`: a full check, then each window; a full-board violation counts for a window when its marker is inside the box, or when it names the part or one of its pads, and its code is not one of the 18 skipped):

Before 03820cc16 (release binary `~/kelvin-build/tmp-ax/kelvin-release`):

```
pic_programmer (full: 0 errors)
box 1 [175, 105, 191, 121]  full 0, region 15, extra 15
box 2 [176, 106, 190, 120]  full 0, region 15, extra 15
box 3 [177, 107, 189, 119]  full 0, region 9, extra 9
box 4 [100, 60, 140, 100]   full 0, region 0
parts U1                    full 0, region 8, extra 8
parts U3                    full 0, region 0
jetson (full: 360 errors, 218 warnings)
box A [60, 100, 70, 110]    full 54, region 55, missing 2, extra 3
box B [140, 105, 165, 130]  full 0, region 0
box C [220, 60, 240, 80]    full 3, region 3
box D [100, 80, 130, 100]   full 10, region 10, missing 2, extra 2 (same items, other marker positions)
parts U1                    full 0, region 0
parts J1                    full 3, region 3
```

Every pic extra is "pad or track against zone GND, actual 0.0000 mm" on a window that cuts the bottom plane through a clearance hole.

After 03820cc16 (release binary at HEAD, `~/kelvin-build/tmp-ax/compare-{pic,jetson}-after.txt`):

```
pic_programmer: all six windows equal the full DRC (0 errors each)
jetson: unchanged from the run before the fix
box A  full 54, region 55, missing 2, extra 3
box D  full 10, region 10, missing 2, extra 2
B, C, parts U1, parts J1 equal
```

The jetson differences are therefore not the hole fault. Four of the five extras name the same track, zone and clearance as a full-DRC violation at another point of the same track, 0 to 3.2 mm away, with the same count per pair (KiCad reports a marker at the first closest point it finds, and the cut fill changes which of several equal-distance points that is). The fifth, in box A (`track /CSI/CAM1.CSI1_D1- In2.Cu, zone +3V3 In2.Cu` at 61.4755, 104.7455, actual 0.3255 mm), is a 19.57 mm segment from (61.0875, 85.4534) to (61.0875, 105.025) that crosses the box edge: the full DRC reports that segment once, at its worst point (60.9369, 85.391, actual 0.1005 mm) outside the box, and the region check reports its worst point inside the window. Found with `kelvin ax find --kind track --near 61.4755,104.7455 --radius 1.5 --net '/CSI/CAM1.CSI1_D1-'`. The engine test `a_window_through_a_zone_fill_adds_no_violation` pins the pic windows.

Cost of the union: the pre-fix and HEAD binaries alternated twice on jetson (`v2-ab.json`: five each of `parts U1`, `near U1 radius 3`, a 10 mm box), on a machine at load average 25 to 35 from other lanes' builds. Medians, HEAD against pre-fix: 10 mm box about 236 against 253 ms, near U1 about 165 against 200 ms, parts U1 about 115 against 125 ms. No measurable cost; the absolute times are three to four times the quiet-machine times above because of the load.

### Gates after the critic round (release build of f28ac5042, `~/kelvin-build/tmp-ax/kelvin-f28`)

`tools/ax/region_gate.py BIN PROJECT 40 7 [FIXED_BOXES]`: one MCP session runs the whole-board check, then 40 random 4 to 20 mm windows (seed 7) plus fixed boxes, each with `per_rule: 100000`. A whole-board violation is wanted in a window when its marker is inside it and its rule is not one of the 18 that a scoped check leaves out; violations are compared by rule and items. Every extra is classified: the rule is capped on the whole board (KiCad stopped counting, the window counts past it); an item crosses the window and the whole-board marker for those items lies outside it (the scope promises those); or unexplained.

| Board | Windows | Missing | Extra | Extra classes | Region `took_ms` median, max |
| --- | --- | --- | --- | --- | --- |
| jetson | 44 (40 + the critic's [62,92,68,96], [60,100,70,110], [100,80,130,100] and the dangling box [152.711,65.518,157.081,84.734]) | 0 | 80 | 80 item crosses the window | 178, 388 ms |
| cm5_minima | 40 | 0 | 181 | 181 item crosses the window | 83, 245 ms |
| openair-max | 42 (40 + [124,82,127,85], [120,75,128,90]) | 0 | 366 | 346 capped (`drill_out_of_range`), 20 item crosses the window | 33, 82 ms |

Load average 25 to 27 during the gates (14 cores, other lanes building). Outputs: `~/kelvin-build/tmp-ax/gate-{jetson,cm5,openair}.txt`. Before this round's last two fixes the same gate found, on the release build of the window change: jetson 989 unexplained extras (false dangling ends in the outer band), and after the band fix cm5 14 missing and 9 unexplained (J701's dimension). A tiny_tapeout run (22 windows) gave 0 missing, 29 extras, all explained.

### Speed after the critic round (jetson, release builds, load average 23 to 31 on 14 cores)

Wall times are not usable at this load: the old head's `parts U1` ran 74 to 289 ms within one series. `tools/ax/region_cpu.py PROJECT 15 BIN...` reads the server's CPU time around 15 calls of each scope after a warm-up, two alternating passes per binary; the passes agree within 5 %.

| Scope | head before the critic round (`kelvin-head`, unsound) | f28ac5042 | wall median at load 25, f28ac5042 |
| --- | --- | --- | --- |
| `near U1 radius 3` | 146 ms CPU | 198 ms CPU | 143 to 192 ms (min 97) |
| `parts U1` | 66 ms CPU | 214 ms CPU | 172 to 186 ms (min 107) |
| 10 mm box [140,105,150,115] | 140 ms CPU | 198 ms CPU | 195 to 202 ms (min 87) |

The quiet-machine wall times before the round were 44 to 52 ms for `near U1 radius 3` and 19 ms for `parts U1`; scaled by CPU the new code would take about 60 to 70 ms on a quiet machine, so the 50 ms target is **not met, and not measured on a quiet machine**. The cost is the soundness work: a sub-board now holds every footprint whose whole box (with fields) reaches the area, so `parts U1` grew from the body box plus 1 mm to 44 footprints, 290 tracks and 6 zone fills with 8,135 outline points, the same size as `near U1 radius 3` (37, 232, 5, 8,210). A profile of one `near` run (`sample`, 924 main-thread samples): DRC providers 47 %, `DrcBoard::new` 22 % (it builds connectivity), `rebuild_connectivity` 16 % (it builds connectivity again on the unchanged board), `text_vars::set_project` 6 % (reads the project file on every run), courtyards 3 %, rule compile 3 %. The providers of the 18 skipped rules still run (copper sliver and library parity alone are about 12 % of the provider samples). See Remaining.

### Render after an edit (I5), jetson, release build of f28ac5042, load 25

`tools/ax/render_cycles.py BIN PROJECT 20`: each cycle moves U1 by 0.1 mm, then renders `focus: U1`.

| | before (`kelvin-head`, load 27) | after |
| --- | --- | --- |
| render after an edit, median | 3,158 ms | 150 ms |
| render after an edit, max | 5,677 ms | 198 ms |
| warm render, median | 29 ms | 11 ms |
| RSS after cycle 1, after cycle 20 | 1,283, 1,604 MB (+321) | 1,041, 1,225 MB (+184) |

Memory: edits alone add 0.2 MB a cycle (19 edits, no render); edit and render add about 9.5 MB a cycle at first. 80 cycles: 1,050 MB after cycle 1, 1,223 after 20, 1,225 after 30, 1,401 after 50, 1,318 after 60, 1,407 after 80; GPU regions (`IOAccelerator`, `IOSurface` in `vmmap`) stay flat, and the physical footprint fell from 1.6 GB to 1.3 GB after ten edits without a render. The heap is freed late, not lost per cycle; I did not prove an upper bound.

### Five tasks and tools/list after the critic round (release build of f28ac5042)

`tools/list`: 10 tools, 6,957 bytes, ~1,739 tokens (5,933 bytes before the round: the descriptions now say mm, `id:`, the filters of each kind, what each check scope lists, capped counts and own-change undo).

```
pic_programmer
open                         open             text       607 B ~    151 tok       31.3 ms
1 summary                    summary          text       607 B ~    151 tok        0.1 ms
2 parts near U1              find             text       168 B ~     42 tok        0.1 ms
3 one net                    summary          text       421 B ~    105 tok        0.2 ms
4 drc                        check            text       699 B ~    174 tok       33.4 ms
5 render near U1             render           text        80 B ~     20 tok  1024x1024 png ~1398 tok     72.6 ms
total                                         text      2582 B ~    645 tok  images ~1398 tok

jetson-agx-thor-baseboard (load 25)
open                         open             text       993 B ~    248 tok      576.2 ms
1 summary                    summary          text       993 B ~    248 tok        5.7 ms
2 parts near U1              find             text      1912 B ~    478 tok        0.3 ms
3 one net                    summary          text       582 B ~    145 tok        0.8 ms
4 drc                        check            text      3539 B ~    884 tok     3360.8 ms
5 render near U1             render           text        81 B ~     20 tok  1024x1024 png ~1398 tok   3168.2 ms
total                                         text      8100 B ~   2025 tok  images ~1398 tok
```

The jetson check is larger than before (3,333 to 3,539 bytes): it now carries `capped` and the box hint for the capped rule. Its time and the cold render's are at load 25; at the earlier measurement (lower load) they were 1,979 and 1,946 ms.

## Done (brief items)

1. Baseline: above, with the commands and files.
2. Facade (`crates/engine/src/ax`, commits 333855f5f, d1850200b, 3b623c372, 03820cc16): names, summary, inspect, find, near, region DRC, ERC, typed errors with a hint, TOON encoder (test against the forms of the spec), named edits and undo. Tests: `cargo test -p kelvin-engine --lib -- ax:: item_bbox footprint_bbox dimension pcb::drc::tests` 159 passed (debug, the provider skip on 82c48bd0a, after the merge of `v02` with `lane/parts`). The seven new region tests fail on the engine of b963f1322 (the head before this round, with the new tests apart from the two that call new functions): `a_box_keeps_a_dangling_end_whose_other_end_lies_outside`, `a_box_keeps_a_disallow_whose_rule_area_lies_far_away` (0 violations, 1 wanted), `a_box_keeps_the_rules_that_name_a_group` (the box held none of the whole board's edge clearances), `a_clipped_zone_fill_adds_no_clearance_error`, `a_box_reports_only_items_that_cross_it`, `a_box_counts_past_the_limit_of_its_neighbourhood` and `a_box_reports_no_via_centring_its_cut_makes`; the eight older tests pass there (`~/kelvin-build/tmp-ax/oldproof.log`).
3. MCP v2 (`crates/cli/src/ax`, `session.rs`): 10 tools, ~1,739 tokens; `--full-tools` serves the old 650-tool list; the extension hook for the plugins lane.
4. One channel: text only, TOON by default, JSON on `format: "json"`; images as image blocks (decision 1).
5. Session cache: board scene and margin per `Engine::revision()`, one GPU device, two renderers; warm cropped render 10.6 to 24.5 ms.
6. `--attach`: the app serves the v2 list (render included) on its live engine; tests `cargo test -p kelvin-app --bin kelvin-app -- shell::attach` 10 passed (debug, 82c48bd0a), including `an_attached_agent_reads_renders_and_proposes_with_names` (summary, render with a PNG, a named edit accepted, undo) and the two older proposal tests, which now open a copy of pic_programmer instead of a Windows path.
7. `kelvin ax`: home view, summary, inspect, find, check, render `--out`, TOON or `--json`, next hints in shell syntax, exit 2 on a bad flag or verb, `setup --print` (SKILL.md and the three registrations), `setup --install claude-code|codex|cursor` run with HOME in a scratch folder and fake `claude` and `codex` on PATH (the real configs were not touched). Tests `cargo test -p kelvin-cli --lib --bins --test mcp -- ax:: mcp:: install an_agent` 12, 1 and 2 passed (82c48bd0a), `cargo xtask comments` 0 forbidden in 0 files. Callers of `item_bbox` before the second `v02` merge (995d44701): `kelvin-render` library, `kelvin-api` geometry queries, CLI `strip` and three of the four `pcb_render` tests pass; `the_ray_tracer_draws_a_demo_board_with_copper_and_models` reads `D:/kelvin/ref/kicad/demos/pic_programmer`, a Windows path, and fails on this Mac on any branch.
8. Real stdio sessions on pic_programmer and jetson: the tables above.

## Remaining, with reasons

- **The region speed target (under 50 ms on a small jetson region)**: met warm (1 to 3 ms CPU per call) and for a check after the background update; not met for a check sent at once after an edit (1.0 to 2.0 s wall, 4.4 to 5.2 s CPU on jetson). See "CPU per call" under round 4.

- The disk fell under the floor once (7.7 GB free at 02:50 on 2026-12-04, `lane-cargo` refused to build) and recovered by 03:01; the release measurements after 03820cc16 were taken after that.
- `lane-cargo` now keeps cargo's exit code and prunes (fixed by the orchestrator). New: the prune that ends one run of a lane deletes artifacts that a second, concurrent run of the same lane still needs (`extern location for thiserror does not exist: .../libthiserror-1a17bb1678e9c2a8.rmeta` when a CLI test run ended during an engine test build). Run one `lane-cargo` per lane at a time.
- Each `kelvin ax` process opens the design again (jetson ~0.3 to 1 s release, ~5 s debug). A resident process would remove it; not in this scope.
- The shell has no `--violation` flag: violation numbers live in one process, so its render hints use `--box` with `--annotate drc`.
- `--attach` against a running app window was not run end to end: no window on this MacBook. The in-process test drives the app's `State` with a real engine; the TCP framing has its own test.
- The plugins lane's extension tools are served by `kelvin mcp`; the attached app does not list them (it would have to run the plugin host).
- A region check reports an error of an item that crosses the box at its marker within 1 mm outside it, and can report further errors of a track that the whole board lists once (the gate's `band` and `inside, further` classes). Both are promised by the `check` description; neither is a missing violation.
- `summary`, `find`, `search`, `query` and edits of an attached agent still run on the app's UI thread; they take milliseconds (jetson summary 5.7 ms and find 0.3 ms in release at load 25).

