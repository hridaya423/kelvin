# router-logs stream

Branch `t3/kicad-router-logs`. Brief: `docs/briefs/wave6.md`, section `kicad-10-router-logs`. Build directory `C:/kelvin-build/target-router-logs`. Scratch data: `D:/kelvin/oracle/router-logs/`.

Run the gate in release, because the router time limits are wall-clock time:

```
CARGO_TARGET_DIR=C:/kelvin-build/target-router-logs TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp cargo build --release -j 4 -p xtask
KELVIN_REF=D:/kelvin/ref C:/kelvin-build/target-router-logs/release/xtask.exe pns-regressions
```

## State

The log player was already ported by router-placers (`xtask/src/pns/`: `pns_log_file.rs`, `pns_log_player.rs`, `mod.rs`, command `cargo xtask pns-regressions`). This stream checked that port line by line against `qa/tools/pns/pns_log_file.cpp`, `pns_log_player.cpp` and `qa_pns_regressions_main.cpp`, and found no difference in the replay. It adds a strict check of the whole commit and the investigation of every difference.

Decision: the brief names `xtask/src/route_logs.rs`. The player already lives in `xtask/src/pns/`, so this stream extends those files and does not create a second player.

## Corpus

`qa/data/pcbnew/pns_regressions/tests.lst` lists 4 logs. No other log exists in `qa/data` or `demos` (a search for `pns.log`, `*.dump` and lines that start with `event ` finds only these 4).

## Gate (2026-11-17 21:40, slice 1, merged head `889ad92`)

Two checks per log:

- KiCad's check (`COMMIT_STATE::Compare`): the removed UUIDs. Its added-items part never fails, because `deduplicate` always returns an empty set (kept KiCad bug).
- The strict check (this stream): the removed UUID sets are equal in both directions, and the added items are equal as a multiset under `comparePnsItems` (kind, net handle, layers, segment ends and width, via position, diameter and drill).

| Log | KiCad's check | Strict check: first differing item | Cause |
| --- | --- | --- | --- |
| `simple_shove1` | PASS (13 of 13 removed) | removed equal; 0 of 18 added match. First: `segment net 18 layers 0 0 shape 1 168269501 101150499 170490000 98930000 250000` | geometry, not attributed |
| `simple_drag_shove1` | FAIL: the log removes `25bf4ef3-...`; the drag does not start | as KiCad's check. Diagnostic replay: removed equal (12), 4 of 10 added match. First: `segment net 20 layers 0 0 shape 1 129659501 27646189 129659501 39389686 250000` (router: `... 129659501 27646895 ...`) | old event format (B), then geometry |
| `backspace1` | PASS (no removed) | 0 of 4 added match. First: `segment net 0 layers 0 0 shape 1 76400000 48800000 76400000 82400000 250000` (the router adds the same geometry) | net handle (C), then geometry (the corner after the first fix) |
| `via_drag_walkaround1` | FAIL: the log removes `127d4286-...`; the drag does not start | as KiCad's check. Diagnostic replay: removed equal (9), 0 of 12 added match. First: `via net 30 layers 0 31 drill 300000 shape 3 51985500 102709500 250000` (router: via at `51986000 102712308`, layers 0 7) | old event format (B), old layer numbers (E), then geometry |

Totals: KiCad's check 2 of 4, strict check 0 of 4.

Tests on the same head (`dev-next` merged at 21:05, with pcb-edit slice 1 and drc-rule-editor slice 1): `cargo test -j 4 --no-fail-fast -p kelvin-engine -p xtask` gives 930 library tests passed, then 12, 6, 3 (engine integration binaries) and 2 (xtask) passed, 0 failed, 0 warnings. The gate numbers on this head equal those of the head before the merge.

The logs come from KiCad builds of 2022-10-31 to 2022-11-18 (GitLab commits `ab350cbf`, `33594e92`, `cab5f656`). This stream fetched the router source of `ab350cbf` and `33594e92` from GitLab into `D:/kelvin/oracle/router-logs/kicad-ab350cbf/` and `kicad-33594e92/`, and compared it with 10.0.8. Three causes are proven, because they block a match before any geometry is compared:

- B. Event format. The logs write `event x y type uuid [sizes]`. 10.0.8 `LOGGER::ParseEvent` reads `event x y type layer n_uuids uuids...`, so a drag event gets no items and `StartDragging` fails. The harness then replays once more with the events rewritten to the new format (`reinterpret_legacy_events`, a diagnostic that does not count in the gate).
- C. Net handle. 10.0.8 `LINE_PLACER::initPlacement` gives a route without a start item `GetOrphanedNetHandle()` (`NETINFO_LIST::OrphanedItem()`), and the log parser gives `net 0` `BOARD::FindNet( 0 )`, a different `NETINFO_ITEM`. `comparePnsItems` compares the handles, so no item of an unconnected route can match in 10.0.8. The port keeps this: the orphaned handle is `NetHandle(1)`, net code 0 is `NetHandle(2)`.
- E. Layer numbers. The log writes `layers 0 31` (the 32-layer numbering of KiCad 7). The board has 8 copper layers; 10.0.8 router layers run 0 to 7.

The geometry differences are not attributed to one change. The 2022 and 10.0.8 router code differ in every path that these logs use. The differences are small: the shoved tracks of `simple_shove1` sit 499 nm (logged x = 165170499 against 165170000) to 998 nm (164720998 against 164720000) farther from the router's positions, the dragged tracks of `simple_drag_shove1` 706 nm, the dragged via of `via_drag_walkaround1` 500 nm in x and 2808 nm in y. The corners also differ: the router splits some logged diagonals into two segments. In `backspace1`, after the first fix at (75.8, 83) mm the log goes straight to (81.8, 89) mm and the router goes through (75.8, 83.4) and (81.4, 89); the router keeps 3 fix stages after the 9 unfixes and the log keeps 2.

Code changes between 2022 and 10.0.8 that this stream found in those paths, and the trial builds that tested them (each trial put the 2022 behaviour behind a switch, ran the gate, and was reverted):

| Change (2022 to 10.0.8) | Trial result |
| --- | --- |
| `SHOVE::getClearance`: `GetClearance( a, b )` with the epsilon (minus 500 nm), plus 1 in the line hull, became `GetClearance( a, b, false )` with the hole clearances | the shoved tracks move 501 nm the other way (x = 165169499), so this change does not explain the logs |
| `MOUSE_TRAIL_TRACER::GetPosture`: `lockDistanceFactor` 25 became 30, `unlockDistanceFactor` 4 became 10 | no change in any of the 4 replays |
| `LINE_PLACER::FixRoute`: the collision check used `m_world` in shove mode and failed on any obstacle; 10.0.8 checks the shove node and fails only on solids | no change in `backspace1` |
| `VIA::PushoutForce`: `GetClearance( this, other )` with the epsilon and solids only became `GetClearance( this, other, false )` and `ITEM::ANY_T` | not tried |
| `LINE_PLACER::FixRoute`: `if( realEnd && lastItem )` became `if( lastItem )` before `simplifyNewLine` | not tried |
| The shove algorithm: 10.0.8 adds the hull expansion retry (`cHullFailureExpansionFactor`) and `shoveLineToHullSet` with movable ends | too large to put behind a switch |

The port equals 10.0.8 in every function named in this table. No difference was traced to a port bug, and no difference was proven to be a KiCad change either. Only a KiCad 10 oracle can settle the geometry (Remaining 1).

## Facts about KiCad 10's own tool

- KiCad stopped running these regressions on 2024-11-03 (commit `7bd8cd97`, "Disable qa_pns_regressions for now"); `qa/tools/pns/CMakeLists.txt` still has the line commented out in 10.0.8.
- 10.0.8 cannot read the logs it writes. `ITEM::Format` writes `net <name>` (`iface->GetNetName`), and `parseCommonPnsProps` reads `wxAtoi( name )`, so a net name that does not start with digits gives net code 0. `NODE::GetUpdatedItems` returns holes (they are in the index), `ITEM::Format` writes them as `added hole ...`, and `parseItemFromString` returns null for `hole`; `Compare` would then dereference null. A golden log that 10.0.8 writes therefore never passes its own strict compare. For this reason the stream did not port `SaveLog` or `ReplayLog( ..., aUpdateExpectedResult )`: a faithful port would write logs that the faithful reader cannot use.

## Remaining

1. A KiCad 10 oracle for the added geometry. No program on this machine replays a log with the 10.0.8 router: `kicad-cli` has no router command, the IPC API (`api/proto`) has no router message, and `qa_pns_regressions` is not built. The installed pcbnew 10.0.8 can record fresh logs: put `EnableRouterDump=1` in `%APPDATA%/kicad/10.0/kicad_advanced`, route on a private copy of a board, and press `0` during the route (`ROUTER_TOOL::saveRouterDebugLog`). It writes `pns.log`, `pns.dump`, `pns.settings`, `pns.kicad_pro` and `pns.kicad_prl`. This stream could not drive the GUI: the GUI driver on this machine (`cua-driver`) sits in a folder that the shell cannot open ("untrusted mount point"). A stream with GUI access should record logs for each mode (walkaround, shove, mark obstacles, drag, via drag, diff pair) and add their directory to the harness. The strict check must then compare nets by name, because of the format fact above.
2. Router-board (`t3/route-board-track`) replaces the adapter (`BoardRules`, `KicadIface::new( &board, &rules, project, true )`). Trial on 2026-11-17 at 21:50: this stream's three harness files on top of `t3/route-board-track` at `e1fa265`, with `replay_and_compare` changed to the new constructor, give the same gate output as slice 1, line for line except the timings (same events and statuses, same item counts, same first differences, KiCad's check 2 of 4, strict check 0 of 4). The merge of this branch and router-board conflicts in `xtask/src/pns/mod.rs` `replay_and_compare`: keep this branch's body and take router-board's two constructor lines (`let rules = BoardRules::new( &log.board, Some( &log.project ), None );` and `KicadIface::new( &log.board, &rules, Some( &log.project ), true )`). Run the gate again on `dev-next` after both merges.

## Public API

- `cargo xtask pns-regressions`: prints per log the replay events, KiCad's result and the strict result with the first differing item, then `SUMMARY: n/4 tests cases PASSED` (KiCad's check) and `STRICT SUMMARY: n/4 commits equal the log`. The exit code follows KiCad's check.
- `pns_log_file::CommitState::strict_compare`, `pns_log_player::Comparison`.

## Kept KiCad bugs

See router-placers for `deduplicate` and the last-line read. New here: the net and hole round trip above.

