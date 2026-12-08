# Lane ar: the autorouter from first principles (2026-12-07 and 08)

Branch `t3/ar`, from pf-router's `ca96c787e`, with pf-router's final code `6e7a7e727` merged in (`10fcc7b3e`). Head of the code: `6cc11da46` (built, benched and gated on the PC: section 6). This lane is the designer: diagnosis, architecture, a working proof of the core stage, the honest floor, and the build plan for the Sonnet lane that implements the rest. The plan starts at "Build plan".

The user's order: "the autorouter, i want you to maybe even try to rethink the approach and maybe take it from first principles. like is something fundamental in the algo that can be improved?", and a designer's words: "they can't tell the difference between data lines and how long they have to be ... It kinda just messes my stuff up".

## The bar

On every `route-bench` set (small, medium, jetson, pairs) and on one set with length-matched nets (`ddr4`, added here):

1. every connection routed;
2. 0 DRC violations added, by Kelvin's DRC and by `kicad-cli pcb drc` on the routed copy;
3. every length, skew, pair gap, uncoupled length and via count rule of the board met;
4. fewer vias and less length than the designer's own routing;
5. median under 1 ms per connection, p95 under 16 ms;
6. only what the user selected is routed, locked items never move, existing tracks and vias never move unless the call allows it;
7. the same input gives the same output on every run;
8. each connection that is not routed is reported with a reason and the measurement behind it.

## 1. Diagnosis

**The old autorouter searches inside the legalizer.** KiCad's line placer was written for a hand that already knows where it wants to go. It draws a line from the start to the cursor and walks around what is in the way. The old `board.autoroute` uses it as its search: each guess is one full run of the placer (10^4 to 10^6 collision tests), the guesses are fixed in advance (each shared layer, a via at one of 3 free sites within 2 mm of an end, two vias through each middle layer), and nothing in the program knows what the free space of the board looks like. Everything the user sees follows from that.

| Symptom | Measurement | Where |
| --- | --- | --- |
| A connection fails when its path is not among the guesses | 14 failures in the census, 11 need a layer change, every one has a free exit at both pads | `perf-pf-router.md`, census |
| Failing costs more than routing | failures take 75.9 % of all collision pairs on CM5 and 98.2 % on jetson; one connection spends 3.27 M pairs in one shove variant | census; Neon's `autorouter.md` (a) |
| A failure has no reason | every failure of the baseline run below says "the route does not reach its end point" | this lane, baseline |
| It moves the user's copper | CM5 with the default `shove: true`: 21 existing tracks and vias of unselected nets changed; with `shove: false`: 0 changed, and 2 connections fail in place of 1 | this lane, baseline, `existing_changed` |
| The order is by length only; rip-up did nothing | rip-up accepted 0 connections on every board and was removed | `perf-pf-router.md` |
| The rules it reads are clearance, width and via size only | pairs are off by default, and no code reads a length, skew, uncoupled or via count rule; jetson's three routed CSI nets total 236.75 mm against the designer's 629.94 mm because they are single shortcuts, not pairs | this lane, baseline; `pcb_route_auto.rs` |

Baseline of this lane (PC, `perf` profile, head `27d610427`, which is pf-router's code plus the `existing_changed` count; `route-bench --router auto`, medium `--nets 12`, jetson `--nets 8`):

| board | shove | routed | vias (designer) | length mm (designer) | collision pairs | seconds | existing changed | DRC added |
| --- | --- | --- | --- | --- | ---: | ---: | ---: | --- |
| ecc83 | on or off | 14 / 14 | 0 (0) | 161.02 (211.00) | 10,603 | 0.009 | 0 | 0 |
| pic_programmer | on or off | 22 / 22 | 0 (3) | 567.88 (613.74) | 257,829 | 0.10 | 0 | 0 |
| multichannel | on or off | 21 / 21 | 0 (0) | 219.16 (213.63) | 44,894 | 0.04 | 0 | 0 |
| CM5_MINIMA_3 | on | 24 / 25 | 18 (16) | 459.47 (399.65) | 7,436,520 | 2.06 | **21** | 0 |
| CM5_MINIMA_3 | off | 23 / 25 | 16 (16) | 416.82 (399.65) | 6,921,214 | 1.69 | 0 | 0 |
| jetson | on | 6 / 8 | 6 (10) | 236.75 (629.94) | 7,360,014 | 5.65 | 0 | 0 |
| jetson | off | 6 / 8 | 6 (10) | 236.75 (629.94) | 3,986,551 | 2.73 | 0 | 0 |
| StickHub (`/D+`, `/D-`) | on or off | 3 / 4 | 4 (4) | 25.89 (37.41) | 156,278 | 0.26 | 0 | 0 |

So the fault is not a weak heuristic that tuning can fix. Three things are missing at the root: a map of the free space, a search over it, and a reading of the rules as the specification.

## 2. Architecture: one clearance field, and the router only lays what is known to fit

The fundamental change: **separate knowing the free space from laying copper.**

- The free space of a board, for a given net, is a function: at each point of each layer, how far the nearest foreign copper is beyond what the rules require. Call it the slack. A track centre line is legal at a point exactly when the slack there is at least 0. This function comes from the same collision code and the same rule resolver that the router uses, so it has the board's net classes, custom rules, keepouts, holes and edge clearance in it.
- Searching is then a walk over that function: 10^3 to 10^6 array reads, not 10^5 collision tests per guess.
- KiCad's router (the exact port) is the legalizer. It lays a path that is already known to fit, corner by corner, in walkaround mode. Walkaround never moves an item of another net. (It can still replace an existing track of the same net that the new track continues: section 7, item 8.)
- A failure is a measurement: the widest way that exists, how many micrometres it is short, where, and which net stands there.

The same field answers every question that the bar asks:

| Question | Read from the field |
| --- | --- |
| Can a single track of width w pass here? | slack of the track probe at least 0 |
| Can a differential pair pass here? | the same, for one track of width 2w + gap with both nets of the pair as its own |
| Can a via go here? | slack of the via probe (pad on every layer, hole against holes and copper) |
| Is the connection possible at all? | the widest path: the largest slack over all ways from start to end |
| Where is room to add length? | slack along the laid path: the amplitude a meander can have there |

### Stages

| # | Stage | Data | Algorithm | Cost | Rules it reads | State |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | Specification | per net: class, width and gap per layer, via size, pair partner, length and skew window, uncoupled limit, via count limit; objects (pair, length group, single) in order of criticality | one pass over the rule engine (`DrcEngine`), KiCad's `match_dp_suffix` for partners | O(nets x rules) | all | plan step 3 |
| 1 | Field | tiles of 32 x 32 cells, 50 um, per layer, built on first touch: slack in nm per cell, capped at +60 um | one query of the routing world per tile with a probe that covers the tile; each obstacle is stamped with its exact shape distance and its own clearance | O(obstacles near touched tiles x cells in reach) | every clearance the router knows, by construction | **built** (per connection) |
| 2 | Search | A* over (layer, cell); cost and arrival direction per cell in the tile | 8 directions, bend penalties, no turn over 90 degrees, a via wherever the via field allows (price: 12 mm of track, argument `via_cost`), heuristic octile distance plus a via when the layer cannot end. Exact up to 3 M cells; past that a second effort weights the distance to the goal 3 times, up to 30 M cells | O(E log E), E cells expanded | via size, signal layers | **built** |
| 2b | Tight band | cells with slack between -0.71 pitch and +0.1 pitch | passable at a price; the router decides the exact contact. A cell under -0.71 pitch is blocked with proof (the field is 1-Lipschitz) | none extra | | **built** |
| 3 | Lay | the corners and vias of the found path | KiCad's line placer in walkaround mode, snapping off between the ends; three trims of the ends are tried | a few hundred to a few thousand collision pairs per corner | exact, the port | **built** |
| 4 | Negotiate | the neck of a failed search and the routes of this call that touch it | rip the routes at the neck, route the failed one first, then the ripped ones; keep only if all route | one world rebuild per trial | | **built**, minimal; negotiated congestion on the field is plan step 8 |
| 5 | Pairs | the pair as one centre line of width 2w + gap; a via pair as one via of the pair's span | the same search; KiCad's differential pair placer lays the centre line | as 2 and 3 | pair width, gap, via gap | **built** as an experiment (opt-in `pairs`), see results; via pair by two offset reads of the single via field is plan step 5 |
| 6 | Length and skew | slack along the laid path | KiCad's tuning patterns (`board.place_tuning_pattern`, the ported meander placers) on the straight stretch with the most room; reserve that room in the field before the next object | O(stretches) per net | length, skew, uncoupled | plan step 6 |
| 7 | Report | neck: slack, place, layer or via, blocking net, gap measured, gap needed, proven or not | the widest path search (minimax on slack), then one obstacle query at the neck | as 2 | | **built** |

### Why each choice

**Why a field and not the router as oracle.** pf-router's lattice search asked the routing world one collision question per cell and spent 105 M collision pairs on one StickHub pair. A tile here asks the world once and stamps each obstacle: CM5's 25 connections cost 0.93 M collision pairs including the laying, where the old loop spent 6.92 M and routed two fewer.

**Why the field is exact enough to trust, and where it is not.** Each obstacle is stamped with `shape.collide_seg` on the exact router shape (segments, arcs, circles, rotated pads as polygons, holes) and with the clearance the router's own `collide_simple` computed for that pair of items. The first version read the distance from `collide_point`, which reports 0 anywhere within the clearance of a closed polygon; every rotated pad then blocked its neighbours (CM5 `/IO/SCL`, `/IO/SDA`, StickHub `U1`). `collide_seg` on a zero-length segment is exact. Known gaps, each measured in section 3: (a) the track width is read once, on the start layer; a class with another width on inner layers is laid by the router with the right width but searched with the wrong one (vme-wren: 2 of 9); (b) a rule that depends on position (`A.intersectsArea`) is evaluated once per tile, at the tile centre; (c) zone fills are not obstacles, as in KiCad's router, and a route can cut a zone's connection (CM5, jetson). For clearance the router and the DRC gate catch what the field gets wrong: the field never makes a clearance violation, it can only cost a retry. Gap (c) is not caught by anything yet: plan step 1a.

**Why 50 um cells and a tight band, not a finer grid.** Distance to a convex shape is 1-Lipschitz, so a cell centre with slack s bounds every point of its cell to s +- 0.71 pitch. Slack at least +5 um at both centres makes the whole step legal (the sagitta of a 35 um half step against a reach of 125 um or more is under 5 um). Slack under -35 um proves that no legal point exists in the cell. The band between is undecided at this pitch. Designers route with zero spare room (track plus two clearances equals the gap), so a finer grid does not end the question; the exact legalizer does. The search may cross undecided cells at a price and the router lays the exact contact. Measured: multichannel's 21 connections cross 22 tight cells and all 21 are laid.

**Why the router lays the path.** It gives KiCad's geometry (45 degree corners, joints, via stacks, the class width per layer), it applies every rule exactly, and the autorouter's result is then something the interactive router could have drawn. Measured cost of laying: section 3, `lay_ms`.

**Why no coarse corridor graph (disagreement with Neon).** Neon's design puts a PathFinder over 0.5 to 1.2 mm tiles with edge capacities in front of the router. Its own probe ends with tiles over capacity on every board (CM5 46, jetson 10, StickHub 66) and the router then lays 19 of 23 and 3 of 4 of those corridors, fewer than the old loop routes without any corridor. A capacity is a count, not a path: free width on a tile edge says nothing about whether the free pieces connect inside the tile. The field keeps the geometry, so a found path is a path. This lane's field search lays 25 of 25 on CM5 with no escape stage, no neck stage and no capacity model.

**Why no separate escape stage (disagreement with Neon).** Leaving a BGA or a fine pitch connector is the same search at the same pitch. `J1:H61` on jetson needs 8 mm on F.Cu before the first via site; the old guesses looked 2 mm far. The field search has no radius. Result on jetson: 8 of 8 with the field alone, where the old loop routes 6 (section 3).

**Why no relaxation stage for necks (disagreement with Neon).** Neon threads StickHub's 18 um band with 250 iterations of a spring model in floating point. The tight band and the exact router do the same job with integers and a proof when it fails. It is not enough at a round pad: section 3 has the one case (ecc83) and plan step 2 the fix, which is still integer and exact (move the corner to the point of largest exact slack), not a relaxation.

**Where Neon is right.** The contract (existing copper protected by default, measured there: 21 items), pairs as one centre line, length and skew through the ported meander placers, typed failures with measurements, the constraint compiler, a persistent structure beside the routing world. Those are in this design. Negotiated congestion is right in principle; this lane measured how much of it the bench needs before building more than the minimum: on the six boards the neck rip-up ran once (StickHub) and was not kept. The bench routes a few nets into a finished board, so it cannot show congestion; plan step 8 adds the set that can.

**Where Neon's tile graph belongs.** As the heuristic of the search, not as a capacity model: the exact search floods on a long connection (jetson `CAN3.DOUT`: 73 mm, over 3 M cells) because the octile distance knows nothing of the obstacles. A Dijkstra over tiles from the target gives a lower bound that does. Plan step 4a.

### How one connection runs (as built)

1. `Plan::read` lists the open ratsnest edges of the selection, shortest first (criticality order is plan step 3).
2. `field_route` (`core/pcb_route_auto.rs`) asks the router for the sizes of the net, then `field::search` (`core/pcb_route_field.rs`) runs A* from the start anchor. Tiles are stamped on first touch by `RouterTool::visit_obstacles` (`router/router_tool/field.rs`): one `World::query_colliding` with a probe that covers the tile returns each obstacle with the clearance that `collide_simple` computed, holes included.
3. The found path is a list of corners and vias. `follow` starts the line placer at the pad, moves to each corner, fixes it, places a via where the layer changes, and ends with `route_to`. Corners inside the start pad and near the end pad are dropped so that the router makes the entry and the exit itself.
4. If the router cannot lay it: the same search without the tight band, then at 25 um and 12.5 um. Each attempt's reason goes into the failure text, with the item that stands in the way.
5. If the search finds nothing: the widest path gives the neck; the routes of this call within 1 mm of it are ripped, the failed connection goes first, then the ripped ones. The trial is kept only if all of them route.
6. If all of that fails and `variants` is on (default): the old fixed variants. `shove` is off by default now; it is the only path that can move existing copper.

Determinism: the search uses integer costs, and a heap ordered by (cost, heuristic, layer, x, y); tiles are stamped from an ordered set of obstacles; the grid origin is the start anchor of the connection. No thread is used. The measured times (`stamp_ms`, `search_ms`, `lay_ms`, the times per connection) are in the output only with `timing: true`; without it the output is equal on every run.

## 3. The proof

Built and committed on `t3/ar` (no push, no merge): `27d610427` (the bench counts existing copper that a run changed), `f8e1711dd` (the field, the search, the laying, the neck report, the neck rip-up), `fea0d8988` and `46b4834d4` (via price as an argument, the second search effort, the floor in the output, each attempt's reason and the item in the way in a failure text, the pair centre line as an experiment), `96cf883aa` (times only with `timing: true`, via price 30 mm, a test of the stamped distance), `10fcc7b3e` (the merge of pf-router's head `6e7a7e727`), `6cc11da46` (the field's reason survives a failure of the old variants). About 1,200 lines in 7 files:

| File | What |
| --- | --- |
| `crates/engine/src/router/router_tool/field.rs` | `RouterTool::visit_obstacles`: one query of the routing world with a probe that covers a tile; each obstacle with its shape, its clearance against this net and its net. `FieldProbe::Track` and `FieldProbe::Via`. The only new code inside `router/`; it reads, it changes nothing |
| `crates/engine/src/core/pcb_route_field.rs` | tiles, `stamp`, `search` (A*), `widest` and `witness` (the neck) |
| `crates/engine/src/core/pcb_route_auto.rs` | `field_route`, `follow` (the router lays the path), `reroute_around` (rip-up at the neck), `field_leg` and `follow_pair` (the pair experiment), the arguments `field`, `variants`, `via_cost`; `shove` is off by default |
| `crates/engine/src/core/route_field_tests.rs` | the bench boards through `board.autoroute` in a test, for the Mac: `FIELD_BOARD=ecc83,pic,multichannel,cm5,stickhub,jetson`, options `FIELD_VARIANTS`, `FIELD_PAIRS`, `FIELD_VIA`, `FIELD_OFF` |
| `xtask/src/route_bench.rs` | `existing_changed`, `--shove`, `--no-field`, `--no-variants`, `--via-cost`, `--keep DIR`, the set `ddr4`, and the router's `field`, `floor` and `timing` in each record |

### Before and after

PC, `perf` profile, `route-bench --router auto`, small `--nets 8`, medium `--nets 12`, jetson `--nets 8`, pairs. Before: pf-router's router at `27d610427`, `shove` off. After: this lane's router at the default (field, then the old variants; `shove` off; via price 30 mm). The "after" rows are equal, number for number and `result_hash` for `result_hash`, in two builds: the exe of commit `46b4834d4` run with `--via-cost 30000000`, and the exe of the head `6cc11da46` at its defaults (the head adds the default of that price, the `timing` argument, the failure text and the merge of pf-router's `6e7a7e727`). The seconds are the range over those runs; the PC was building for other lanes at the same time.

| board | routed | vias (designer) | length mm (designer) | collision pairs | seconds | existing changed | DRC markers added | other nets cut |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| ecc83, before | 14 / 14 | 0 (0) | 161.02 (211.00) | 10,603 | 0.01 | 0 | 0 | 0 |
| ecc83, after | 14 / 14 | 0 (0) | 160.73 (211.00) | 31,758 | 0.8 to 1.5 | 0 | 0 | 0 |
| pic_programmer, before | 22 / 22 | 0 (3) | 567.88 (613.74) | 257,829 | 0.10 | 0 | 0 | 0 |
| pic_programmer, after | 22 / 22 | 1 (3) | **501.80** (613.74) | 57,467 | 1.2 to 1.9 | 0 | 0 | 0 |
| multichannel, before | 21 / 21 | 0 (0) | 219.16 (213.63) | 44,894 | 0.03 | 0 | 0 | 0 |
| multichannel, after | 21 / 21 | 0 (0) | **204.01** (213.63) | 14,275 | 0.09 to 0.15 | 0 | 0 | 0 |
| CM5_MINIMA_3, before | 23 / 25 | 16 (16) | 416.82 (399.65) | 6,921,214 | 1.69 | 0 (21 with the old default `shove`) | 0 | 3 |
| CM5_MINIMA_3, after | **25 / 25** | **15** (16) | **381.40** (399.65) | 951,546 | 1.4 to 2.8 | 0 | 0 | **0** |
| jetson, before | 6 / 8 | 6 (10) | 236.75 (629.94) | 3,986,551 | 2.73 | 0 | 0 | 1 |
| jetson, after | **8 / 8** | 10 (10) | 420.38 (629.94) | 5,335,455 | 17 to 24 | 0 | 0 | 1 |
| StickHub, before | 3 / 4 | 4 (4) | 25.89 (37.41) | 116,986 | 0.14 | 0 | 0 | 0 |
| StickHub, after | 3 / 4 | 4 (4) | 25.90 (37.41) | 127,922 | 0.3 to 0.5 | 0 | 0 | 0 |

"Other nets cut" is the count of missing connections after the run in nets that were not selected: the DRC's unconnected items minus the connections that the router itself reports as open. The bench never showed it, because `drc.added` counts markers only. KiCad's DRC names them: see "Zones" below.

**Where it wins:** every connection of CM5 and of jetson, with no existing copper moved; shorter than the designer on every board, with vias at or under the designer's, and shorter than the old router on the three boards that both route in full (ecc83, pic_programmer, multichannel); 7 times fewer collision pairs on CM5; a measured reason for each failure. **Where it loses:** wall time. CM5 is about equal (1.4 to 2.8 s against 1.69 s); every other board is slower: StickHub 2 to 3 times, multichannel 3 to 5 times, jetson 6 to 9 times, pic_programmer 12 to 19 times, ecc83 about 100 times. The old loop's first guess is right on the easy connections and costs 10^4 pairs; the field search expands 10^4 to 10^6 cells per connection whatever the difficulty. The speed bar (median under 1 ms, p95 under 16 ms) is not met; "Speed" below has the breakdown and plan step 4 the fix.

### The field alone (`--no-variants`)

The same exe, the same via price. These rows show what the new stages do without the old guesses. The Mac test (`route_field_tests`, debug build) gives the same collision pair counts as the PC on all six boards.

| board | routed | vias (designer) | length mm (designer) | collision pairs | cells expanded | tiles | crossed tight cells |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: |
| ecc83 | 13 / 14 | 0 (0) | 137.61 | 22,111 | 1,063,278 | 2,972 | 0 |
| pic_programmer | 22 / 22 | 1 (3) | 501.80 (613.74) | 57,467 | 1,815,371 | 5,454 | 0 |
| multichannel | 21 / 21 | 0 (0) | 204.01 (213.63) | 14,275 | 89,259 | 859 | 22 |
| CM5_MINIMA_3 | 25 / 25 | 15 (16) | 381.40 (399.65) | 951,546 | 1,307,284 | 6,706 | 0 |
| jetson | 8 / 8 | 10 (10) | 420.38 (629.94) | 5,335,455 | 21,265,306 | 29,757 | 0 |
| StickHub | 3 / 4 | 4 (4) | 25.90 (37.41) | 44,682 | 12,247 | 352 | 0 |

At a via price of 12 mm (the exe's own default): CM5 25 / 25 with 17 vias and 355.32 mm, 840,711 pairs, 1.14 s; jetson 8 / 8 with 10 vias and 420.62 mm, 4,884,352 pairs, 21.1 s; pic_programmer 1 via, 501.80 mm, 37,845 pairs, 0.78 s. The same run twice gives the same `result_hash` (medium: `d4b626faf023bec5` and `9bba0857dbc38b50` both times).

### KiCad's DRC on the routed copies

`kicad-cli pcb drc --format json --severity-all --refill-zones` through `C:/kelvin-build/kcli`, on the copy that `--keep` saves with its `.kicad_pro` and `.kicad_dru`, once for the designer's board and once for the routed one; `user-files-check` passed after each run. The table is the exe of the head `6cc11da46` at its defaults (via price 30 mm). The exe of `46b4834d4` at 12 mm gives the same rows except CM5, where it adds one missing connection (below).

| board | all items, designer | all items, routed | added by type |
| --- | ---: | ---: | --- |
| ecc83 | 17 | 17 | none |
| pic_programmer | 63 | 63 | none |
| multichannel | 136 | 132 | none |
| CM5_MINIMA_3 | 288 | 287 | none (at 12 mm: 1 missing connection in `M2_3V3`, a track on In3.Cu to a track on F.Cu) |
| jetson | 222 | 223 | 1 missing connection: zone `+1V8` on F.Cu to zone `+1V8` on In4.Cu |
| StickHub | 94 | 95 | 1 missing connection: `/D+`, pad 30 of U1, the connection that the router reports as open |
| vme-wren (`ddr4`) | 446 | 454 | 7 missing connections (the 7 that the router reports as open), 1 `length_out_of_range` |

No clearance, hole, edge, width or short violation is added on any board, by Kelvin's DRC or by KiCad's. Two things are added, and both are holes in the contract that the old router has too:

**Zones.** A track may cross the fill of a zone of another net; the fill is cut back around it at the next refill, as in KiCad. On CM5 at 12 mm one route cuts the fill that joins two tracks of `M2_3V3` (a net with five zones, not selected), and on jetson one route cuts `+1V8` at 12 mm and at 30 mm. The old router cut 3 such connections on CM5 and 1 on jetson, unseen. "It kinda just messes my stuff up" includes this. Plan step 1a.

**Length rules.** On vme-wren the router lays `/DDR4-PS.DQ6` and `/DDR4-PS.DM0` without reading `length_DDR_Byte0` (29.5 to 30.5 mm), and one of them ends outside it. Plan step 1b stops that; plan steps 3 and 6 make it right.


### What the proof shows

1. **Copper of other nets is not moved.** `existing_changed` is 0 on every board in every run of the new router: no track or via of a net outside the selection changed, was removed or was added (the count is by item id). The old default (`shove: true`) changed 21 of them on CM5. `shove` is now an explicit permission. The count does not cover copper of the routed nets themselves, and the bench strips those nets bare first, so it cannot see the fault that the critic found in pf-router's code (section 7, item 8): the placer merges a new track with an existing track of the same net that it continues, and replaces that item.
2. **It routes what the guesses could not.** CM5 25 of 25 (old: 23, and 24 only by moving 21 existing items). Jetson 8 of 8 (old: 6): `/CSI/CAM0.CSI2_D1-` and `/Expansion connector/CAN3.DOUT` need a way that no fixed variant contains.
3. **The collision work drops by the factor that the diagnosis predicts.** Collision pairs on CM5: 6.92 M for 23 connections before, 0.95 M for 25 now (0.84 M at a 12 mm via price). The field asks the routing world once per tile; laying a known path costs a few hundred to a few thousand pairs per corner. The time does not drop with it: see "Speed".
4. **The routes are near the floor.** Total length is 0.2 to 15 % over the straight-line floor of section 4 and under the designer on every board; vias are at or under the designer on every board.
5. **A failure is a measurement.** StickHub `/D+`: "no path: the widest way to the end is 48 um too narrow for a via of 500 um with a 300 um hole at (147.383, 102.470) mm: +3.3V is 351 um away and the rules need 399 um", `proven: true`. The old text was "the route does not reach its end point".
6. **The search needs no escape stage, no corridor stage and no capacity model** to reach these numbers (section 2, the three disagreements with Neon's design, each with its count).

### What it does not show: the open items, each with its measurement

**ecc83 `Net-(P4-PM)`: a zero-margin channel at a round pad.** The field alone lays 13 of 14 on ecc83; the old variants lay the fourteenth (23.1 mm, almost straight), so the default configuration is 14 of 14. The failure text of the field: "at 50 um: the route does not reach its end point at (154.127, 117.350) mm, on the way to (153.792, 116.991) mm; in the way: a pad of Net-(P1-PM); at 50 um with margin: no path: the widest way is 12 um short at (153.842, 117.091) mm; at 25 um ...; at 12 um: ... at (153.855, 117.079) mm, on the way to (153.817, 117.041) mm". The pad is pin 2 of the valve socket U1 (round, 2.03 mm, centre (154.825, 115.535)); an 800 um track with 400 um clearance needs 1.815 mm to its centre. The grid corner at 12.5 um is 1.8122 mm away: 2.8 um inside. The channel past the pin is legal with zero margin (the old router's track passes DRC), the grid centres are a few micrometres on the wrong side, and the placer's walk around the pin's octagonal hull cannot reach a corner that is inside the hull. Multichannel has the same kind of channel between straight tracks, and there the placer does it (22 tight cells crossed, 21 of 21 laid). So the tight band works along straight copper and fails at round pads. The fix is exact, not a relaxation: plan step 2.

**StickHub `/D+` at U1: two vias that must be placed together.** In either order the second net of the pair is short of one site: D- first leaves D+ 48 um short of a via site (above); D+ first leaves D- 70 um short of a track on B.Cu at (145.137, 103.774) ("/U5D- is 154 um away and the rules need 224 um"). Measured with the project's rules on the designer's own board: the designer's D+ via at (146.948, 102.651) has 14.4 um of slack, the D- via at (146.651, 103.251) has 9.0 um, and the two vias are 669.5 um apart against 650 needed. Two sites with 14 and 9 um of room cannot be found one after the other on a 50 um raster. This is the pair stage's job.

**The pair as one centre line (experiment, `pairs: true`).** Searching works: the J1 leg of the StickHub pair gets a centre line for one track of 450 um. Two things fail. (1) The via pair modelled as one disc (2 x via + gap = 1,150 um) is 167 um too narrow at (146.560, 103.097) where two real vias fit: the model is too conservative. (2) KiCad's pair placer does not follow a centre line: "the route does not reach its end point at (146.525, 111.400) mm, on the way to (149.875, 114.600) mm". The placer wants to choose its own gateways and coupling. Plan step 5 replaces both: two reads of the single via field, and laying by offset with exact tests.

**Speed.** The stage times of the PC runs (30 mm via price, both exes, the PC under load from other lanes' builds, so within a factor of 2):

| board | per connection: median, p95 | stamping | search | laying | laying per connection |
| --- | --- | ---: | ---: | ---: | ---: |
| ecc83 | 0.5 to 1.2 ms, 0.8 to 1.5 s | 13 to 31 ms | 0.8 to 1.5 s | 6 to 14 ms | 0.5 to 1 ms |
| pic_programmer | 2.8 to 5.4 ms, 117 to 198 ms | 0.08 to 0.14 s | 1.1 to 1.7 s | 8 to 15 ms | 0.4 to 0.7 ms |
| multichannel | 0.5 to 1.6 ms, 26 to 48 ms | 36 to 73 ms | 36 to 70 ms | 5 to 12 ms | 0.2 to 0.5 ms |
| CM5_MINIMA_3 | 6 to 12 ms, 179 to 275 ms | 0.9 to 1.3 s | 0.5 to 0.6 s | 0.08 to 0.11 s | 3 to 4 ms |
| jetson | 1.1 to 1.7 s, 10.6 to 12.3 s | 8.3 to 9.7 s | 7.2 to 8.3 s | 0.56 to 0.62 s | 70 to 78 ms |
| StickHub | 29 to 47 ms, 0.16 to 0.26 s | 0.15 to 0.28 s | 10 to 20 ms | 5 to 10 ms | 1.5 to 3 ms |

("search" is the search without the stamping that it triggers.) Three causes, in order of size:

1. **The search floods.** A connection whose way is 10 % longer than the straight line makes A* expand every cell of the ellipse between its ends: 10^5 cells for 30 mm. pic_programmer: 82,000 cells per connection. The octile distance knows nothing of the copper. A stronger estimate is plan step 4a. Two cheap ideas were tried on the Mac and are refuted: a goal weight of 1.25 (pic_programmer 2.57 M cells against 0.90 M: without a closed set a weighted search reopens cells), and a turn-aware estimate (CM5 1.81 M against 1.31 M).
2. **The field is built per connection.** Each connection stamps its own tiles, because a tile holds the slack against one net. Jetson stamps 29,757 tiles for 8 connections. One field per board, read by every net, is plan step 4b.
3. **A failing connection searches four times** (the pitch ladder) and then once more for the neck: ecc83's one open connection costs 0.8 s of the board's 1.0 s. Plan step 2 replaces the ladder.

0.4 to 0.8 microseconds per expanded cell in the `perf` build. One hot spot was found by these timers and removed during the lane: the test "may a via stand on this pad" built the pad's polygon for every expanded cell (13 microseconds per cell).

**Rules beyond clearance.** The router still reads width, clearance and via size only. `--set ddr4` (vme-wren, 9 nets of `DDR4_BYTE0`, rule: 29.5 to 30.5 mm from IC14 to IC13): 2 of 9 routed, 1 `length_out_of_range` added, 45 to 52 s. The cause is sizes by area and by layer, and the failure texts of the head name it: "no path: the widest way to the end is 67 um too narrow for a via of 600 um with a 300 um hole at (159.128, 213.474) mm: /DDR4-PS.CASN is 332 um away and the rules need 399 um" (four nets), and "67 um too narrow for a 100 um track at (168.878, 201.624) mm on Top Layer: P1V2 is 82 um away and the rules need 149 um" (two nets). The designer leaves each ball with a via of 0.4 mm and a 0.2 mm hole, which the area rule `clearance_under_fpga` allows under the FPGA and the memory (`via_diameter` min 0.4 mm, `hole_size` min 0.2 mm, clearance 0.1 mm), then runs on In4.Cu at 0.11 mm. The proof knows one via size per net, the class's 0.6 / 0.3 mm, and one track width, read on the start layer.

**Congestion.** The bench routes 8 to 25 nets into a finished board. It cannot show what happens when 200 nets compete. Plan step 8 adds the set and the negotiation.

## 4. The honest floor per board

The floor of a set of connections: for length, the sum of the octile distances between the two anchors of each connection (no route with 45 degree corners is shorter); for vias, the number of connections whose two pads share no copper layer. Both are in the output of `board.autoroute` (`floor`). A designer can be under the length floor only by joining a net in another order than the ratsnest; none is.

| board | connections | length floor mm | proof mm (over the floor) | designer mm | via floor | proof vias | designer vias | open, and what it needs |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: | --- |
| ecc83 | 14 | 160.36 | 160.73 (0.2 %) | 211.00 | 0 | 0 | 0 | none in the default; the field alone leaves `Net-(P4-PM)`: exact corners (plan step 2) |
| pic_programmer | 22 | 483.06 | 501.80 (3.9 %) | 613.74 | 0 | 1 | 3 | none |
| multichannel | 21 | 195.38 | 204.01 (4.4 %) | 213.63 | 0 | 0 | 0 | none |
| CM5_MINIMA_3 | 25 | 330.60 | 381.40 (15.4 %); 355.32 (7.5 %) at a 12 mm via price | 399.65 | 10 | 15; 17 at 12 mm | 16 | none |
| jetson | 8 | 375.43 | 420.38 (12.0 %) | 629.94 | 5 | 10 | 10 | none as singles; the CSI nets are pairs and the designer's 629.94 mm is their matched length, so the floor of this row is not the designer's problem (plan steps 5 and 6) |
| StickHub | 4 | 29.44 | 25.90 for 3 of 4 | 37.41 | 2 | 4 | 4 | `/D+` at U1: two via sites with 14 and 9 um of room, placed together (plan step 5) |
| vme-wren (`ddr4`) | 9 | 176.71 | 42.59 for 2 of 9 | 260.37 | 0 | 0 | 18 | 7 of 9: via size and clearance per area, width per layer (plan step 3); the via floor of this row is wrong for a BGA, where each ball needs its own via down; the designer's 260 mm are the length rule at work (plan step 6) |

What stands between the proof and each floor:

- **Length.** The gap to the floor is the detours around copper plus the bend rules. Plan step 7 (ends are copper, not pads) is the only step that can go under this floor, because it changes the connections themselves.
- **Vias.** CM5 needs 10 at least; the search uses 15 at a via price of 30 mm and 17 at 12 mm. The price trades length for vias and one number cannot be right for every net: plan step 10 makes it a limit from the rules plus a removal pass.
- **Completion.** The floor is 100 % on every board: each of the designers' boards is routed, so a way exists. The two open connections (ecc83 and StickHub) are named above with what each needs.
- **Time.** With the placer as the legalizer, the floor per connection is the laying alone: 0.2 to 1 ms on ecc83, pic_programmer and multichannel, 3 to 4 ms on CM5, 70 to 78 ms on jetson. So the bar's median of 1 ms is reachable on the small boards only if stamping and search fall to near nothing (plan step 4), and on CM5 and jetson only if certified stretches are committed without the placer (plan step 9). Today the median is 0.5 to 5.4 ms on the small boards, 6 to 12 ms on CM5 and 1.1 to 1.7 s on jetson.

## 5. Build plan for the Sonnet lane

Rules for every step. One step is one or a few commits. A step is done when its test passes, its bench line reaches the number, and on every board of the bench `existing_changed` is 0, `drc.added_types` is empty and no other net is cut (after step 1 the bench reports that as one number). The gates of section 6 stay unchanged. Run the bench on the PC in the `perf` profile with the exe copied aside; the Mac runs the focused test only (`FIELD_BOARD=<boards> lane-cargo <lane> test -p kelvin-engine --lib -- --ignored the_field_search --nocapture`; counts are exact there, times are not). Do not tune a constant to move one board: each constant of `pcb_route_field.rs` has its reason in section 2, and a change to one needs the whole bench before and after. Section 7 lists what was tried and refuted; do not repeat those.

The order: first the two holes in the contract that this lane found, then what the user asked for (the rules as the specification, pairs, lengths), with speed placed where the later steps start to multiply the searches.

| # | Step | Files | Test that proves it | Bench number to reach |
| --- | --- | --- | --- | --- |
| 1 | **The contract holds.** (a) A route may not cut a zone. After the last route, refill each zone whose fill the new copper crosses and compare the connections of its net with those before the call. For a net that lost one: take out the newest route that crosses that zone, search it again with that zone's fill on that layer stamped into the field as an obstacle, and repeat until nothing is cut or the route is reported open with the zone as its reason. (b) No kept route breaks a `length` or `skew` rule: after a net with such a rule is laid, measure it (`LengthDelayCalculation`); outside the window, take it out and report "routed length X mm, rule `name` allows Y to Z mm". Step 6 replaces the report by tuning. (c) The bench shows both: `drc.added` gains `other_nets_cut` (unconnected items after, minus those before, minus the connections reported open) and the `length`, `skew`, `diff_pair_gap`, `diff_pair_uncoupled`, `via_count` counts on the routed nets; `route-bench --kicad-drc` runs KiCad's DRC on the kept copies through `crate::kicad_cli::command()` and reports added by type; `ddr4` joins `--set all`; a new set `partial` removes every seventh track of the selected nets instead of all of them, and `existing_changed` then counts every item that was there before the run, of any net, with its group and its mask opening (the critic's B2, section 7 item 8). | `core/pcb_route_auto.rs`, `router/router_tool/field.rs` (a zone's fill as shapes for the stamp), `xtask/src/route_bench.rs`, `xtask/src/kicad_cli.rs` | `route_field_tests` with `FIELD_BOARD=cm5,jetson FIELD_VIA=12000000`: no net outside the selection has a new unconnected edge (`M2_3V3` on CM5, `+1V8` on jetson); a unit test: a track across the only neck of a two-lobed zone is refused, across a wide part is kept | `other_nets_cut` 0 on every board at 12 mm and at 30 mm (today: CM5 1 at 12 mm, jetson 1 at both; the old router 3 and 1); `--set partial`: `existing_changed` 0 on every board once pf-router's fix of B2 is merged; `--set ddr4`: `length_out_of_range` added 0 by Kelvin's DRC and by KiCad's (today 1) |
| 2 | **Exact corners, then delete the guesses.** ecc83 `Net-(P4-PM)`: the only way passes U1's round pin 2 where the grid centres are 12 um short; a legal way exists (the old router lays one, 23.1 mm, DRC clean). The placer is handed a grid corner up to 30 um inside the pad's clearance and its octagonal hull refuses it. Replace the ladder of pitches (`ATTEMPTS`) by this: for each corner of the found path that lies in the band, and for the middle of each straight stretch through the band, sample the exact slack (the same `visit_obstacles` and `collide_seg`) on a 6 um raster of one cell around it and move the point to the largest slack; at least 0 there is a legal corner, under 0 is a neck with its exact number, proven. Then, when `--no-variants` routes what the default routes on every set, delete `direct_variants`, `free_sites`, `hop_variants`, `start_variant`, `finish_variant`, the `variants` argument and the escape probe of `explain`. First test of this step: stamp a tile, ask the router's own collision test at every cell centre with the real width, and require agreement (section 7, item 1), on a board with a rule on track width too (item 8, B1). Also in this step: every drilled hole, of any net, is stamped into the via field with the hole to hole distance (item 8, I3). | `core/pcb_route_field.rs` (new `refine`), `core/pcb_route_auto.rs` | `route_field_tests` with `FIELD_BOARD=ecc83`: `left == 0`; a unit test: an 800 um track between two round pads at 1.6 mm plus 0, plus 10 and minus 10 um routes, routes, and reports a proven neck of 10 um | `route-bench --no-variants`: small 14 / 14 and 22 / 22, medium 21 / 21 and 25 / 25, jetson `--nets 8` 8 / 8; ecc83 under 0.2 s (today 1.0 s, of which 0.8 s is this one connection) |
| 3 | **The specification.** New `core/pcb_route_spec.rs`: `Spec::read(board, project, selection)` returns per net: class; track width per layer and, where a rule names an area, per area (the rule resolver asked per tile centre and layer, not once at the start pad); clearance and via size the same way (vme-wren allows a 0.4 / 0.2 mm via under its BGAs, the class has 0.6 / 0.3 mm); partner net (`pcb/drc/dp_suffix.rs::match_dp_suffix`); length window and skew window with their rule names (the `length` and `skew` constraints, through `DrcEngine`, with `fromTo`); `diff_pair_uncoupled` maximum; `via_count` maximum; `disallow` per layer and area (item 8, I4). And the objects in routing order: pairs with a length rule, pairs, length groups (the longest shortest-way first), singles shortest first. `Plan::read` takes its order from it; the field takes width and clearance per tile from it (`Field::tile` already passes the layer to the probe); `follow` lays each stretch with the width of its layer and area (a new start where the width changes). The output of `board.autoroute` gains `spec`: what the router understood, before it routes. | new `core/pcb_route_spec.rs`, `core/pcb_route_auto.rs`, `core/pcb_route_field.rs`, `router/router_tool/field.rs` | unit tests on corpus boards: vme-wren gives `/DDR4-PS.DQ0` the window 29.5 to 30.5 mm of `length_DDR_Byte0`, its width on outer and on inner layers, and inside `underFPGA` 0.1 mm clearance and a 0.4 / 0.2 mm via; jetson gives a CSI pair its width and gap per layer and `hs_zone_clearance`; StickHub gives `/D+` the partner `/D-` | `--set ddr4`: 9 / 9 connected as singles, 0 clearance markers added (today 2 / 9); the length rule may still report (step 6); no other board moves |
| 4 | **Search speed.** (a) A lower bound that knows the copper: before the fine search, one Dijkstra from the target over the tiles of the same field (a tile side is passable when any cell on it has room), and A* uses the tile's distance to the target in place of the octile distance. This is where Neon's tile graph belongs: a guide, never a capacity. It replaces the second, goal-weighted effort and its 30 M cell budget. (b) One field per board: a tile holds, per clearance class, the two smallest slacks with their nets, so that every net reads the same tile; it lives in the routing session beside the cached `RouterTool`; a commit, an undo or a rip clears the tiles within reach of the changed items. (c) The search checks `Job::cancelled` every 4,096 cells. | `core/pcb_route_field.rs`, `core/pcb_route_auto.rs`, `core/route_loans.rs` or the session that holds the tool | property test: the kept field equals a fresh field after 100 random commits and undos; unit test: the tile bound never exceeds the true cost on 1,000 random pairs of cells of CM5 | cells expanded: pic_programmer under 200,000 (today 1,815,371), jetson under 2 M (today 21 M); tiles stamped on jetson under 8,000 (today 29,757); seconds at or under the old router's on ecc83, pic_programmer and multichannel (0.01, 0.10, 0.03 s) |
| 5 | **Pairs on the field.** (a) Search the centre line as today (`field_leg`: one track of 2w + gap, the partner net excluded). (b) A via pair is two vias: read the single via field at the centre plus and minus half the via pitch, for the 4 axes and the two staggered placements, with the partner's via excluded and hole to hole checked; drop the one-disc model (167 um too conservative on StickHub). (c) Refine to 6 um around a neck with step 2's `refine`: StickHub's two sites have 14 and 9 um of slack. (d) Lay by offset, not with KiCad's pair placer between the gateways: offset the centre polyline by half of w + gap to each side with mitred corners, test each segment with the router's exact collision test, commit through the router's commit path; the two ends from the pads to the first coupled point are two single field searches bounded by the `diff_pair_uncoupled` maximum. (e) `pairs` becomes the default when the specification has a partner. | `core/pcb_route_auto.rs` (`field_leg`, `follow_pair`), `core/pcb_route_field.rs` (via pair read), `core/pcb_route_pairs.rs` (delete `gate_candidates`, `chains`, `run_attempts` when (d) works) | `route_field_tests` with `FIELD_BOARD=stickhub`: 4 of 4, both legs coupled; a unit test of the via pair read on a fixture with two free sites 650 um apart | `--set pairs`: 4 / 4, at most 4 vias, uncoupled length under the rule, 0 added; jetson `--nets 8`: the CSI nets laid as coupled pairs; CM5: `PCIE_PI.TX_P/N` coupled; `diff_pair_gap` and `diff_pair_uncoupled` added 0 by both DRCs |
| 6 | **Length and skew closure.** After an object with a window is laid: measure. Short of the minimum: place a tuning pattern (`core/pcb_generators.rs`, `board.place_tuning_pattern`, the ported meander placers) on the straight stretch where the field gives the largest amplitude (read the slack on both sides of the stretch out to the pattern's maximum amplitude); repeat on the next stretch until the window holds. Longer than the maximum at the shortest way: report "the shortest way is X mm, rule `name` allows Y mm" with the neck that forces the detour. A length group goes longest shortest-way first, so that the others tune up to it. Skew of a pair: the `diff_pair_skew` mode on the shorter net. | new `core/pcb_route_tune.rs`, `core/pcb_route_auto.rs`, `core/pcb_generators.rs` (call only) | unit test: a two-pad net with a 30 mm window and a 12 mm direct way ends inside the window with one pattern; `route_field_tests` on vme-wren's nine nets | `--set ddr4`: 9 / 9 and every net inside 29.5 to 30.5 mm, by both DRCs; `--set pairs`: skew inside the rule; jetson CSI pairs within their skew rule |
| 7 | **Ends are copper, not pads.** The search starts on every cell of the source's connected copper and ends on any cell of the target's connected copper, and the ratsnest is read again after each kept route. A three-pad net then joins with a T where that is shorter. A T may land on a track of this call, on a pad, on a via or on the end of an existing track; landing inside an existing track splits that item, which the contract forbids unless `shove` is set. The ratsnest order must be canonical (item 8, I5). | `core/pcb_route_field.rs` (`Request.from` and `to` become sets), `core/pcb_route_auto.rs` (`connections`, `follow` starts on a track point) | unit test: three pads in an L join with one T, total length under the two-edge sum | total length at or under today's on every board (section 4), and under the length floor of the fixed ratsnest on at least pic_programmer |
| 8 | **Negotiation for a whole board.** New bench set `full`: all tracks of pic_programmer and of multichannel_mixer removed, every net routed. Replace `reroute_around` by negotiated congestion on the field: route all objects letting them share cells at a price (present use times history), raise the price each round, at most 8 rounds, lay only when no cell is shared; an object that still shares keeps its neck report. | `core/pcb_route_auto.rs`, `core/pcb_route_field.rs` (a use count per cell beside the slack) | unit test: two nets that must cross swap layers in one round; two runs give the same `result_hash` | `--set full`: 100 % on both boards, 0 added, 0 other nets cut; vias and length against the designer recorded |
| 9 | **Certified stretches skip the placer.** A stretch whose cells all hold at least the margin is committed as tracks after one exact segment test each; only stretches through the band and the two ends at the pads go through the line placer. This also removes the end trims of `follow` from the middle of the path. | `core/pcb_route_auto.rs`, `router/router_tool.rs` (a commit of ready segments, no change to the placer) | `route_field_tests`: the same routed counts; `pns-regressions`, `kicad7` and `route-oracle` unchanged | laying per connection: jetson under 5 ms (today 70 ms), CM5 under 1 ms (today 4 ms); with step 4, the bar: median under 1 ms and p95 under 16 ms on small and medium |
| 10 | **Via count.** `via_count` from the specification is a hard limit in the search (a via counter in the state when a limit exists). After all objects are laid, a via removal pass: search each net that has vias again with a via price of 200 mm and keep the result when it is legal, has fewer vias and stays inside its length window. The price argument then goes. | `core/pcb_route_field.rs`, `core/pcb_route_auto.rs` | unit test: a net with `via_count max 0` and a blocked layer reports the rule, not a route | CM5: at most 15 vias at no more than 355.32 mm (today 15 vias at 381.40 mm, or 17 at 355.32 mm; the designer: 16 at 399.65 mm); jetson: under the designer's 10 |
| 11 | **The app.** pf-router's `6e7a7e727` already makes the Autoroute button call `board.autoroute` off the frame. What remains: show `spec` before the run (what the router understood: pairs, windows, order), draw each neck as a marker (place, short by, blocking net), and a tick "may move existing tracks" that sets `shove`. | `crates/app/src/shell/tools/route/autoroute.rs`, `worker.rs` | `cargo test -p kelvin-app` route tests; a `--snap` of the failed state judged against `docs/design-bar.md` | none |

## 6. Gates

Head `6cc11da46` (the merge of pf-router's `6e7a7e727` included), PC, `perf` profile, `cargo build --profile perf -p xtask` finished in 59 m 48 s:

- `xtask pns-regressions`: "STRICT SUMMARY: 10/10 commits equal the log"; the output equals pf-router's baseline file `gate-base-pns.txt` after its first line, which holds the path of the checkout.
- `xtask pns-regressions kicad7`: equal to `gate-base-kicad7.txt` after the first line ("STRICT SUMMARY: 0/4 commits equal the log" in both).
- `xtask route-oracle 1 1`: "attempted 10, completed 10, failed 0, broken 0, oracle failed 0"; equal to pf-router's baseline file `h1-base-route-oracle_1_1.txt` line for line once the times are removed.
- `route-bench` at the defaults: the six "after" rows of section 3, each with `drc.added_types` empty and `existing_changed` 0; `--no-variants`: the six rows of "The field alone"; medium a second time: the same two hashes; small and medium with `--shove`: the same numbers and hashes, `existing_changed` 0 (nothing is left for the shove pass on those four boards). `--set ddr4`: 2 / 9, 1 `LengthOutOfRange` added.
- KiCad's DRC through `kcli` on the 7 kept pairs of copies: the table of section 3. `user-files-check`: "user KiCad settings files unchanged".
- `xtask comments`: "comments: 0 forbidden in 0 files", exit 0 (the count is of files that hold a forbidden comment). In the earlier run of the `46b4834d4` exe the same check did not end in 12 minutes while three other lanes built on the same disk, and this lane stopped its own process by its id.
- `xtask kicad-cli-check`: exit 1 on one place, `tools/mem/first_drag.py:6`, which comes from v02 and is in pf-router's report too; nothing of this lane.

The exe of `46b4834d4` (before the merge, via price 12 mm unless given) passed the same two `pns` gates, and its 31 board runs of the six boards (default, `--no-variants`, repeat, the pair experiment, 12 mm and 30 mm) each had `drc.added_types` empty and `existing_changed` 0.

Head `6cc11da46`, Mac, debug build: `lane-cargo ar test -p kelvin-engine --lib -- core::route core::pcb_route core::pcb_autoroute core::pcb_unroute router::`: 206 passed, 0 failed, 1 ignored (the board test). The run includes pf-router's `a_default_autoroute_of_cm5_moves_no_track_or_via_that_was_there` and `an_autoroute_beside_the_engine_ends_like_the_command_and_is_one_undo_step`; the second one failed once in this lane, because the output held timers, and that is why the times are behind `timing: true` now. The board test (`FIELD_BOARD=ecc83,pic,multichannel,cm5,stickhub,jetson`, before the merge, same router code): the six rows of "The field alone", `existing_changed` 0 on each.

Not run by this lane: `cargo check -p kelvin-app --all-targets` and the app's route tests at the head. The app code is pf-router's `6e7a7e727` unchanged, and the engine functions that it calls (`autoroute_input`, `AutorouteInput::run`, `hand_over_autorouted`, `board.merge_autorouted`) are unchanged here; the engine and xtask compile at the head on the PC. pf-router should run both as its first act on this branch: `board.autoroute` now routes by another method, so an app scene that expects a certain failure may see a route. Also not run: `roundtrip` and the `oracle` kinds (no file format code is touched).

## 7. What a reviewer should attack first

1. **The field against the router.** The whole design rests on one claim: a cell with slack of at least +5 um can hold the track. `visit_obstacles` takes the clearance from the same `collide_simple` as the router, but with a probe that is one fat zero-length segment (or one fat through via) at the tile centre. A rule whose result depends on the probe's place, width or layer (`A.intersectsArea`, a width condition, a layer condition on a via) is read once per tile. Jetson has `hs_zone_clearance`. No violation can come out (the router lays and the DRC gates), but a wrong "free" costs retries and a wrong "blocked" costs a route. Test: stamp a tile, then ask the router's own collision test at every cell centre with the real width, and compare. This test does not exist yet; it is the first test of plan step 2.
2. **The end trims.** `follow` drops corners inside the start pad and within 400 um of the end, turns snapping off between the ends, and tries three trims. These are tuned on six boards. A pad shape that the bench does not have (a long oval, a custom pad, a pad inside a zone cut-out) may need a fourth. Plan step 9 (commit certified stretches directly) removes the placer from the middle of the path and leaves it the two ends only.
3. **The second search effort is not optimal.** Past 3 M cells the search weights the goal distance 3 times: jetson `CAN3.DOUT` is found that way and its route is longer than it must be. An exact search with the tile bound (plan step 4a) replaces it.
4. **Refuted, do not repeat.** (a) A goal weight of 1.25 on the first effort: pic_programmer 2.57 M cells against 0.90 M, CM5 2.48 M against 1.25 M, and longer routes (507.17 against 501.80 mm, at a 12 mm via price). The search keeps no closed set, so a weighted estimate reopens cells. (b) A turn-aware estimate (one bend more when the goal is not straight ahead): ecc83 1.05 M against 1.06 M, pic_programmer 1.78 M against 1.82 M, CM5 1.81 M against 1.31 M with 384.23 against 381.40 mm. The flood comes from detours around copper, not from bends. (c) A small exact budget (300,000 cells) before a goal weight of 3: jetson 3 of 8. (d) A lay variant that drops the corners in the band: ecc83 still 13 of 14, another pad in the way.
5. **Determinism across machines.** The search is integer. `span` and the cell index of the goal use `f64` (one division and one rounding each); the Mac and the PC must give the same routes. Measured: the collision pair counts of the Mac test and of the PC bench are equal on all six boards (22,111; 57,467; 14,275; 951,546; 5,335,455; 44,682), and a repeat on the PC gives the same `result_hash`. The two harnesses strip the boards a little differently (designer length 398.56 against 399.65 mm on CM5), so a hash across machines was not compared.
6. **`existing_changed` is narrow.** It counts tracks and vias of nets outside the selection, by item id and geometry. It does not see the zone connections that a route cuts (section 3), nor existing copper of the routed nets (item 8). "Nothing of the user's is worse after the run" needs the wider check of plan step 1.
7. **The tight band at round pads** (section 3, ecc83). Until plan step 2 is in, a zero-margin channel past a round pad is found by the search and refused by the placer, and only the old variants save it.

8. **The critic's findings on pf-router** (c-router on `6d730f4b5`, report `~/kelvin-build/critic/pf-router.md`, passed on by the orchestrator on 2026-12-08). pf-router is fixing them on its branch. This lane's code is merged with the unfixed `6e7a7e727`, so each was checked against the field route and the bench by reading the code; none was run here.

| Finding | Field route | `route-bench` of this lane |
| --- | --- | --- |
| B1: a kept routing world judges a just-committed track as a default 0.2 mm track, so a custom rule that reads track properties is missed | **Exposed, the same way.** `visit_obstacles` takes each clearance from the same resolver and the same kept world; a track laid earlier in the call is stamped with the clearance of the default track. pf-router's fix in the resolver or the world covers the field with no change here. The field's own probe is also an item without a board parent: a rule on the new track's own width is judged for the resolver's default track, not for the net's width. Step 2's first test (field against the router's collision test, cell by cell) must include a board with such a rule | Not seen: no bench board has a rule on track properties. `drc.added` would show the violations |
| B2: the default run deletes and replaces existing tracks of the routed nets (the placer's `simplify_new_line` merges the new segment with the track it continues); the item's id, group and mask opening are lost | **Exposed, the same way.** `follow` lays with the same placer and `fix`. A connection whose end is an existing track of its net can get that track replaced. pf-router's fix (every existing track and via locked in the run's own world when `shove` is off) is in `route()`, above both the field route and the old variants | **Blind to it.** `existing_changed` leaves out the routed nets, and the bench removes all their copper first. It compares by item id, so a replacement in a net outside the selection would count; none occurred. Plan step 1c adds the case: a set that removes every seventh track of the selected nets, and a count over all items that were there, with group and mask opening |
| I3: new vias closer than `min_hole_to_hole` to a hole of the same net | **Exposed.** The via field leaves out items of the route's own net, as the router's collision test does, so a via site can stand next to a via or a pad hole of the same net, or next to another via of the same route. Plan step 2 stamps every drilled hole, of any net, into the via field with the hole to hole distance | Not seen: 0 hole to hole markers added on the seven boards, by either DRC |
| I3: hole clearance to an unplated slot, edge clearance, solder mask bridge with a new track (StickHub, 40 nets) | Exposed where the routing world does not hold the item; the field sees what the router sees | Not seen on the bench's nets |
| I4: a `disallow` rule on a layer is ignored when the layer is chosen | **Exposed.** The field searches every signal layer. Plan step 3 reads `disallow` per layer and area into the specification, and the field blocks those tiles for tracks or for vias | Not seen: no bench board has one |
| I5: undo, then the same autoroute, gives other copper (the ratsnest picks another edge after undo) | **Exposed, the same way.** The connections come from the same `Plan::read`, and the grid of a search starts at its connection's first anchor, so another edge gives another path. The fix belongs in the plan's ratsnest, as the critic says; plan step 7 reads the ratsnest again after each route and needs the same canonical order | Not seen: the bench starts each run from a fresh copy. Its repeat (same hash twice) does not cover undo |
| Minor: cancel is checked between connections only | Exposed: one search can run for seconds (jetson: 12 s). Plan step 4c | |

## 8. Decisions of this lane

- `shove` is off by default: the old default moved 21 existing items on CM5. The user's complaint is "it kinda just messes my stuff up".
- The old variants stay as the fallback until plan step 2 lands, because one connection (ecc83) still needs them. `--no-variants` shows the field alone.
- The via price is an argument (`via_cost`, default 30 mm of track). At 12 mm CM5 has 17 vias and 355.32 mm, at 30 mm 15 vias and 381.40 mm; the designer has 16 and 399.65 mm. The bar asks for fewer vias and less length than the designer; 30 mm gives less length on every board and fewer or equal vias on every board (fewer on CM5 and pic_programmer, equal on the others).
- The pair centre line stays in the code as an opt-in experiment (`pairs: true` tries it before the old pair plans). It routes no leg today. It is the starting point of plan step 5, not a feature.
- No corridor graph, no escape stage, no relaxation stage (section 2, each with its measurement).
- The cap of the stored slack is 60 um, not 250 um: the search needs the sign and the band only, and the smaller cap stamps fewer cells (CM5 at a 12 mm via price: 11.7 M cells stamped against 19.7 M, the same routes).
- One hot spot was found by the PC's timers and removed: the test "may a via stand on this pad" built the pad's polygon for every expanded cell (13 microseconds per cell in the `perf` build). It now runs only within the pad's bounding radius.
- The times of the stages are in the output only with `timing: true`: the output of a command must be equal on every run (an existing test compares two runs).
- When the field and the old variants both fail, the failure keeps the field's reason: it has the measurement.
- pf-router's `6e7a7e727` is merged (the orchestrator's note of 2026-12-08): two conflicts, both resolved to this lane's side, which already had `shove` off; `--no-shove` is gone from the bench as in pf-router.
- The Mac has the test (`route_field_tests`), the PC has the bench. Counts are equal on both; times come from the PC only.

## 9. Where the evidence is, and how to run it again

- PC, `D:/kelvin/build/tmp-v02-ar`: `xtask-f4.exe` (the head `6cc11da46`, `perf`), `xtask-base.exe` (`27d610427`, the "before" rows), `base-*.jsonl` (before), `f2-*.jsonl` and `f3-*.jsonl` (exe of `46b4834d4` at 12 mm and at 30 mm), `f4-*.jsonl` (the head), `keep-f4/<board>/{designer,routed}/` (the copies with KiCad's `kicad-drc.json`), `f4-pns.txt`, `f4-kicad7.txt`, `f4-oracle.txt`, `kdrc.py` (runs KiCad's DRC on a kept folder through `kcli` and compares), `summ.py` (one line per bench record).
- Mac, `~/kelvin-build/tmp-ar`: `f3-cmd.sh` and `f5-cmd.sh` (the two scripts of the head's run, given to `pc-sh ar`), `mac-field.sh` (the board test under a 6 GB watchdog), `logs/` (every run of this lane; `f2.log`, `f3.log` and `f5.log` are the PC runs).
- One bench line: `xtask-f4.exe route-bench --set medium --nets 12 --router auto [--no-variants] [--via-cost NM] [--shove] [--pairs] [--keep DIR] --out FILE`, with `KELVIN_REF`, `KELVIN_ORACLE`, `KELVIN_KICAD_CONFIG` exported. Each record has `field` (cells, tiles, laid), `floor`, `timing` (stages and per connection) and each failure's `reason` and `neck`.
- A PC build of xtask took 41 to 60 minutes tonight, after 26 to 45 minutes in the build queue. A `pc-sh` call that runs in the background ends after two hours on the Mac side: put the build in one call and the long gates in the next.
