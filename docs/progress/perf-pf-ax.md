# Lane pf-ax: agent surface, tokens and calls (campaign of 2026-12-06)

Scope: `crates/ax/`, `crates/cli/`, `crates/plugins/`. Not mine: `crates/engine/src/ax/` (pf-drc), the router commands (pf-router). Findings in those files are under "For another lane".

All token numbers here are estimates until a real benchmark pass is run (nobody may start one in this lane). "CW" is the cost-weighted total of `docs/ax/scoreboard.md` (input + 2 x cache write + 0.05 x cache read + 5 x output, from Claude Code's own `costUSD`). "Bytes/4" is the size of the tool replies plus the agent's call inputs, divided by four; images are not counted.

## Source of the numbers

Run records `~/kelvin-build/tmp-bench/runs/`: `run10/kelvin` (the last Kelvin pass, binary of 2026-12-05, 12 MCP tools and `tools/list` of 9,881 B) against `run1/kicad` (the KiCad arm; it never changed). The tool list has been 10 tools and 5,712 B since plan 010, after run10; the 3 KB cut of `execute` replies (plan 009) is also newer than run10. Both are in the "today" column of the code, not of the transcripts. Scripts: `~/kelvin-build/perf/ax/analyze_runs.py` (the investigator's) and the two small scripts of this lane under `~/kelvin-build/tmp-pf-ax/` (`anal.py`, `table2.py`).

## Where the cost-weighted tokens go (run10 Kelvin against run1 KiCad, all 12 tasks, computed from the 24 `run.json` files)

| Part | Kelvin | KiCad | Weight |
| --- | ---: | ---: | --- |
| input + 2 x cache write | 627,286 | 588,596 | the first turn alone writes 10.5 k (Kelvin) or 8 k (KiCad) tokens per task: 253 k against 191 k |
| 0.05 x cache read | 192,337 | 99,088 | 253 turns against 107 |
| 5 x output | 524,435 | 480,065 | the agent's own code and thinking: 105 k output tokens against 96 k |
| total | 1,344,058 | 1,167,749 | |

Reading: the KiCad arm is cheap because it takes 8 turns a task and writes one script per step. Kelvin's extra cost is turns (253 against 107: +93 k in reads, +the output and new context of each turn), not size of replies (replies are 204 KB in 240 calls). Two tasks carry 47 % of Kelvin's total: t06 (405 k, 41 calls, 40.7 k output tokens: an A* router written in Python) and t04 (233 k, 37 calls, 21.3 k output tokens: the agent computed stitching points itself). The half-of-KiCad target is 584 k in all; the fixed part of both arms (system prompt and first turn) is already 191 k to 253 k of it.

## Per task: today's transcript against the ideal one

Today: run10 Kelvin and run1 KiCad. Ideal: the shortest transcript the surface allows when a job has one call and the agent knows its name (the replay test of this lane measures it where it can run; "?" marks an ideal that I could not yet prove).

| Task | Kelvin CW | KiCad CW | Calls K / Ki | Errors | Searches | Bash+Read | Bytes/4 K / Ki | Why Kelvin loses calls | Ideal transcript |
| --- | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- |
| t01 decoupling cap | 77,400 | 65,200 | 17 / 8 | 1 | 3 | 1 | 5,244 / 3,645 | the agent searched with a list of needs ("add footprint from library; flip..."), `footprint_library.add` ranked first; hand-placed two tracks because `board.route` takes points; undo and redo of the first placement (orientation); a drag of the reference text for a silk error; two renders | open, one execute (place with nets and side, route, refill, `drc.local` of the part), save: 3 |
| t02 five DRC errors | 84,000 | 58,300 | 23 / 6 | 5 | 5 | 0 | 8,633 / 6,287 | 5 errors: `fields: rotation`, `kind: field`, `.catch` on a sync result, unknown query `board.items`, wrong arg `id`; 5 searches for how to move a field text | open, check (ids of the items in the reply), one execute (`field.set` per violation, `drc.local`), save: 4 |
| t03 swap a footprint | 52,450 | 66,300 | 16 / 6 | 1 | 5 | 1 | 4,630 / 5,299 | 5 searches for the name `board.exchange_footprints`; a Bash `ls` of the library; `zone.fill` found late; preview first then apply | open, edit (`board.exchange_footprints`, `zone.fill`; the reply says the new DRC rows), one execute for the silk text, save: 4 |
| t04 stitching ring | 232,850 | 160,950 | 37 / 14 | 9 | 2 | 6 | 14,409 / 10,935 | never found `board.stitch_vias` (the query words did not include "stitch"); three `TypeError` on `.catch`/`await`; a 30 s time-out; 8 scripts of point generation; a Bash diff of the saved file | open, one edit `board.stitch_vias {net: GND, spacing, offset}`, save: 3 |
| t05 VCC audit | 31,450 | 16,350 | 7 / 3 | 0 | 1 | 3 | 2,334 / 826 | `schematic.kicad_netlist` returns 108 KB of text that the agent parses with a regex in JS | open, one execute (`kelvin.nets`-style compare of both sides), write `audit.json` (Bash): 3 to 4 (a query that returns the pin-by-pin disagreement would make it 2: see "Not done") |
| t06 USB pair | 404,900 | 312,500 | 41 / 17 | 6 | 3 | 16 | 15,660 / 17,750 | `board.route_diff_pair` fails on this board (`the pair does not fit ... blocked by item`, a 22 s call; KiCad's own fault, plan 010); the agent wrote an A* router in Python (40.7 k output tokens) | open, edit `board.route_diff_pair`, save: 3. Needs a pair router that works above KiCad's: "Not done" |
| t07 fab package | 120,300 | 158,300 | 15 / 9 | 2 | 1 | 9 | 12,908 / 16,937 | the agent used the shell (`kelvin pcb export gerbers`, 15 KB of `--help`, a PNG script); `kelvin.export.fab` exists and writes Gerbers, drill, BOM, placement in one call | open, one execute `kelvin.export.fab({house, folder})`, two renders: 4 |
| t08 plugin | 64,000 | 80,850 | 24 / 11 | 1 | 4 | 7 | 5,744 / 5,561 | four searches for how to edit a footprint's text; undo and redo to compare the file by hand | open, scaffold, write `index.js` (Write), test, run, save: 6 |
| t09 re-annotate | 67,200 | 57,400 | 17 / 6 | 2 | 3 | 1 | 6,901 / 4,507 | `symbol.set_fields` refuses the reference; two undo and redo with 3.5 KB replies (18 warnings) | open, edit (`schematic.annotate`), edit (`board.update_from_schematic`), save: 5 |
| t10 ERC fixes | 58,150 | 43,150 | 16 / 4 | 3 | 0 | 0 | 5,008 / 4,569 | `kelvin.help("sch.wire.add")`, `.catch`, `item.delete` with `document` | open, check erc, one execute (`wire.add` and `item.delete`), save: 4 |
| t11 CH2 placement | 78,250 | 63,150 | 16 / 4 | 2 | 3 | 0 | 7,013 / 7,014 | `fields: rotation` not a column of a part row (needed 2 reads of `properties`); 54 KB first result cut | open, one execute (`kelvin.find` with an `angle` column, `board.place_footprints`), save: 3 to 4 |
| t12 3D models | 51,400 | 65,300 | 11 / 7 | 2 | 2 | 6 | 5,044 / 5,744 | `find({kind: "footprint"})`, the model listing through the shell | open, one execute, a 3D render: 3 |
| all | 1,322,350 | 1,147,750 | 240 / 95 | 34 | 32 | 50 | 93,528 / 89,074 | | about 45 calls |

## Findings, ranked by the tokens they cost (run10; the count is read from the transcripts)

| # | Finding | Evidence (run10) | Cost | Status |
| --- | --- | --- | --- | --- |
| 1 | One-call jobs exist and the agent does not find them: `board.stitch_vias` (t04), `kelvin.export.fab` (t07), `board.exchange_footprints` (t03, found after 5 searches), `board.route_diff_pair` args (t06) | t04 never typed "stitch"; t07 used the shell 9 times | t04 183 k of 233 k; t07 about 60 k; 32 searches cost 12 k tokens of replies and 32 turns, about 85 k | |
| 2 | The pair router fails where KiCad's does (plan 010 stopped on it) and the agent writes its own router | t06 | 345 k of 405 k | |
| 3 | `.then`/`.catch` on a synchronous SDK (the tool schema says "async function"), `.slice` on a find result: 9 `TypeError`, each a wasted turn that resends the script | t02, t03, t04 x2, t06 x2, t07, t10 | 9 x about 4 k = 36 k | |
| 4 | Errors that do not teach: `kind: "footprint"` (5 times: the name is `part`), `fields: rotation|at`, `kelvin.help("find")` (not a command), `kelvin.query("board.items")`, `REF.PIN` for a pair | 19 of the 34 errors | 19 x about 3 k = 57 k | |
| 5 | A reply cut by one global `keep` and a 160-character text limit; 19 of 97 `execute` replies cut | `u2: pads` lost pin 14 (t01) and the agent read the pad again | 19 x half a turn | |
| 6 | `undo`/`redo` replies carry 18 warnings and 20 items (3.5 KB), `open` carries four `next` hints no agent used | t09 x2, t04, t06, t08 | 11.9 KB of undo replies = 3 k tokens x about 3 = 9 k | |
| 7 | No `instructions` in `initialize`: the first turns are spent on discovery | all tasks start with 1 to 3 searches or a Bash `ls` | 12 x about 3 k = 36 k | |
| 8 | Renders: 15 PNGs of 80 to 430 KB in 12 tasks, three repeated for the same box | t01, t06, t07 | 15 x about 1 k tokens x 2.4 = 36 k | not changed (the agent asks for them) |
| 9 | Fixed prefix of every turn: the tool list (9,881 B in run10; 5,712 B now) | 10.5 k first turn | 12 x about 3 k = 36 k, saved already by plan 010 | in the code, not benchmarked |

## Done (commits `5278ba70c` and the two after it on this branch)

Each row: the change, the test that pins it, the measure. All tests ran on the PC (`pc-sh pf-ax`): `kelvin-plugins` 105 passed, `kelvin-ax` 49 passed, `kelvin-cli` 9 passed (8 before the size limit below was set to 6,800), `cargo xtask comments` 0 forbidden. The security gate is untouched: no new command or query, `policy_gate.txt` unchanged, `policy_tests` inside the 105.

| Finding | Change | Pinned by | Measure |
| --- | --- | --- | --- |
| 1, 7 | `initialize` carries `instructions` (`codemode::INSTRUCTIONS`, 1,252 B): the flow, "calls are synchronous", the kinds and names, and the one-call jobs with their arguments (`board.stitch_vias`, `board.exchange_footprints`, `board.route`, `board.route_diff_pair`, `board.place_footprint`, `schematic.annotate`, `board.update_from_schematic`, `board.repeat_layout`, `kelvin.export.fab`, `kelvin.drc.local`). Standalone and attached. | `mcp::tests::a_client_session_lists_and_calls_tools` (instructions in the reply), `replay::the_tool_list_and_the_instructions_are_sized` | tools/list 5,712 B before, 5,526 B after; instructions 1,252 B; together 6,778 B (+1,066 B, about +265 tokens a turn: the price of finding the jobs; the run10 binary sent 9,881 B) |
| 1 | `search` leaves out the editor groups (`footprint.`, `lib_symbol.`, `ds_item.`, `vcs.`, `sim.`, ...) unless the query names them, falls back to all when nothing matches, and 16 jobs carry job words (stitching, decoupling, gerber, annotate...) | `ax::tests::the_queries_of_the_recorded_runs_find_the_one_call_job_in_the_first_hits` | 9 recorded queries, 11 wanted hits: sum of ranks 47 before (an absent hit counts 12), 29 after; `board.place_footprint` absent before, 7th after; `board.exchange_footprints` absent or 6th before, 4th and 1st after |
| 3 | `execute` schema and `kelvin.d.ts` say "the body of a function", calls synchronous, no `.then`/`.catch`; a `TypeError` on a promise chain says so and says to use try/catch; any other "not a function" says a `find` result is `{matches, parts|pads|...}` | `tests_agent::a_promise_chain_on_a_synchronous_call_says_what_to_do` | 9 of 34 run10 errors were this class |
| 4 | `find({kind: "footprint"})` is `part`; columns `rotation`, `angle`, `orientation`, `reference` are `rot`, `ref`; `kelvin.help("find")` describes the script API (it threw "no command or query has this name"); an argument error of `apply` or `query` shows the command's signature instead of "kelvin.help lists the arguments"; `board.route` takes pad names (`C50.1`) for `from` and `to`, a wrong pad lists the pads; a pair that "does not fit" says to use waypoints on the axes or 45 degrees, or `board.route` per net | `tests_agent` (5 tests), `replay::a_pair_that_does_not_fit_says_how_to_go_on` | 19 of 34 run10 errors were these names |
| 5 | `report.rs` cuts a reply by value: it shortens the biggest list or text first until the 3,000 B budget holds, never below 2 rows or 160 characters, one "+N more of M" marker per list; a result that fits is whole | `report::tests` (2 new, 5 kept) | the 14-pad list of t01 survives next to a 300-row violation list; a 1.5 KB table is no longer cut to 160 characters |
| 6 | `undo`, `redo` and `edit` replies show 3 warnings and 8 items (`items_more` gives the rest); `open` and `search` lists carry no `next` boilerplate; an `execute` reply drops `ms` unless the run took a second | `ax` tests (crawl test of hints still passes) | t09 undo reply 3,529 B before; the 18 warnings become 3 plus a count |
| 2 | not done: see below | | |

### Replays of the ideal transcripts (real engine, corpus boards, `crates/cli/src/replay.rs`)

| Task | Calls | Request B | Reply B | Tokens (bytes/4) | What it proves |
| --- | ---: | ---: | ---: | ---: | --- |
| t04 stitching ring (multichannel_mixer) | 3 (open, `edit board.stitch_vias {net: GND, spacing: "5mm", offset: "2.5mm"}`, save) | 195 | 1,210 | 351 | 65 vias placed, 84 places tried, 19 skipped, DRC violations 115 before and 115 after. Run10 took 37 calls and 28,923 B of replies. The bench's own check (rings, 2 mm spacing, GND on both layers) was not run: that needs the KiCad oracle and the seeded board |
| t01 part, route, check (pic_programmer) | 3 (open, one `execute`: place with nets and side, `board.route C50.1 to U2.14`, `drc.local`, save) | 500 | 1,341 | 460 | the route by pad name works; `drc.local` then shows 3 errors (silk over copper twice, zone clearance because the zone is not refilled), so the full ideal is 5 calls: add `zone.fill` and one `field.set` |
| t03 footprint swap | 2 (open, one `execute`: exchange, fill, `drc.local C6`) | 379 | 666 | 261 | 0 errors after the swap on the corpus board |
| t07 fab | 2 (open, `kelvin.export.fab({house: 'jlcpcb', folder: 'fab'})`) | 162 | 1,667 | 457 | writes the zip of Gerbers and drill, BOM and placement CSV, a preflight PNG and a report in one call (15.5 s in the debug build under load). Whether the bench check accepts a zip for "Gerber files" was not tested |
| t06 pair (stickhub, unseeded) | 2 | 187 | 894 | 270 | the failure text now tells the way on. The corpus board is the routed original, so the seeded failure was not reproduced; `board.route` per leg on the seeded geometry was blocked in run10 as well |

### Estimated tokens per task, today and with the ideal transcripts (bytes of replies and requests over four; images not counted; estimates until a real pass runs)

"After" is the ideal transcript: measured by replay for t01, t03, t04, t07 (t01 and t03 padded for the steps the replay leaves out); for the other tasks it is today's necessary calls with the wasted ones taken out (searches, errors, retries, undo and redo, Bash listings), not replayed.

| Task | Today K | After K | Calls today | Calls after | Basis |
| --- | ---: | ---: | ---: | ---: | --- |
| t01 | 5,244 | 1,000 | 17 | 5 | replay |
| t02 | 8,633 | 750 | 23 | 4 | estimate |
| t03 | 4,630 | 600 | 16 | 4 | replay plus silk fix |
| t04 | 14,409 | 351 | 37 | 3 | replay |
| t05 | 2,334 | 800 | 7 | 4 | estimate |
| t06 | 15,660 | 15,660 | 41 | 41 | unchanged: no pair router that works (see below) |
| t07 | 12,908 | 700 | 15 | 4 | replay plus two renders |
| t08 | 5,744 | 1,900 | 24 | 6 | estimate |
| t09 | 6,901 | 1,100 | 17 | 5 | estimate |
| t10 | 5,008 | 1,500 | 16 | 5 | estimate |
| t11 | 7,013 | 1,800 | 16 | 4 | estimate |
| t12 | 5,044 | 900 | 11 | 3 | estimate |
| all | 93,528 | 27,061 | 240 | 88 | |

Without t06 the ideal total is 11,401 tokens in 47 calls against 77,868 tokens in 199 calls. With t06 as it is, the 12-task total is 88 calls against KiCad's 95: the half-of-KiCad calls target (under 48) is not reached because of t06 alone. Cost-weighted tokens depend on turns, output and the cache, not on reply bytes alone, so no CW figure is claimed here: the orchestrator's real pass decides. The fixed part (first turn 10.5 k tokens) is unchanged by this lane except the tool list, which went the other way by +265 tokens.

## Not done / floor / for another lane

- **t06, the pair router (finding 2, 345 k of 405 k CW of run10).** `board.route_diff_pair` fails on the seeded StickHub board for the reason plan 010 found (KiCad's `buildDpContinuation`), and `board.route` per leg is blocked too (it cannot change layers). A working answer needs a router that places vias and keeps a pair together above KiCad's PNS: that is `pf-router`'s autorouter layer or a later plan, not a script helper in `crates/ax`. What this lane did: the error names the way on. Floor: until then t06 stays at about 40 calls and the lane's total call target is missed.
- **A region DRC and the unrouted count in every `execute` reply** (so that the agent never re-reads): not done. The engine's `touched` area is private to `crates/engine/src/ax/edit.rs` (pf-drc), and a zone fill reports "modified: footprint 63", which would make the region the whole board. For another lane (pf-drc): publish the touched box of a `Diff`, and stop `zone.fill` from reporting every footprint as modified.
- **`find` rows lack `angle`, `side` by name and the sheet path; `check` rows carry names, not ids** (t02 and t11 spent 8 calls reading `properties`). Engine files (`crates/engine/src/ax/find.rs`, `check.rs`): for pf-drc.
- **t05**: `schematic.kicad_netlist` returns 108 KB of text. A query that lists pins whose schematic net and board net differ (or `kelvin.drc().parity` carrying pin nets) would make it 2 calls. Not verified on the seeded board.
- **Lead refuted**: duplicate `render` calls with large PNGs. In run10, run9, run8 and run5, 0 of 59 renders repeated the same request at the same revision; the 420 KB is 15 different renders of 80 to 430 KB.
- **Lead too small**: 10,566 first-turn cache tokens: Claude Code's own system prompt is 7.3 k to 8 k of it; the Kelvin share was the 9,881 B tool list, already cut to 5,712 B by plan 010.
- **Not done**: the `execute` code of agents is the largest output cost (5 x); no verb here shortens it further than the one-call jobs. `render` size defaults are unchanged (800 px default, 1,000 px cap).
- Python plugins (`worker.py`) do not get the `find` aliases (JS prelude only).

## What a reviewer should attack first

1. `report.rs` `cut_to`: loop termination (strings keep at least 160 characters plus a 32-character marker room; arrays keep 2 rows plus a marker) and the folded "+N more of M" marker.
2. `anchors.rs`: only `board.route` is rewritten, from `from`/`to` text that looks like `REF.PIN` or `REF:PIN` and not `id:`; a net called `A.1`, passed as a length string, would be read as a pad name.
3. `search` demotion: the editor word list (`EDITOR_WORDS`) decides whether `footprint.*` and `lib_*` commands are visible; a query such as "insert footprint into board" no longer finds `footprint.save_to_board` unless it says "editor".
4. The instructions cost +265 tokens every turn; they only pay off if they save one search or one error in about five turns. A real pass must show it.

## Round 2 (from 2026-12-06 14:55)

### For the orchestrator

- 2026-12-06 round 2 start: `pc-sh` exit 75 (C 18.3 GB of 20, D 19.2 GB). C reached 21.2 GB at 20:17, then the cold build of `kelvin-engine` stopped at its own build guard (C 19.0 GB under 20). A cold build of the lane's target dir on C needs more than the margin. No build ran. Needs: C at 25 GB or more, or the ruling that pf-ax builds on D (D is under the 25 GB floor of rule 33 at 19 GB).
- `v02` merged (fast-forward to `5b8971ed2`). The design `neon2/ax.md` is read completely.

### Findings of the design (confirmed / refuted / changed)

Filled in per step as each is measured; nothing is marked confirmed before a replay shows it.

#### Finding 1 step 1: `zone.fill` marks all footprints modified — **changed**

- Confirmed: replay `a_fill_changes_only_the_zones` (multichannel_mixer, one `zone.fill`) reported `changed: 116` (all 114 footprints plus 2 zones), 978 B of replies (`open` 495 B, `edit` 483 B).
- Changed cause: not `old != new` in `merge_filled`. `Pad::new` stores an explicit `None` for every copper layer in `zone_layer_overrides`; the fill code emptied the map (`zone_fill/mod.rs`, `clear()`) before it extended it. KiCad's `PAD::ClearZoneLayerOverrides` (`pcbnew/pad.cpp:285`) sets every copper layer to `ZLO_NONE`, so the empty map was a deviation, not KiCad's behaviour. Fix is the port-faithful one: reset the existing entries to `None`, then extend. `merge_filled` is unchanged.
- After: `changed: 2` (the two zones), 800 B of replies. Engine fill tests: 107 passed (0 failed). t04 replay through `docs/ax/bench-replay.sh 4`: checker `task 4: pass`, 3 calls, 191 B of requests, 1,207 B of replies (before: 1,210 B). The stitching reply itself does not change; the gain is for every call that fills and then reads `changed`/`touched` (t03, t06, any `zone.fill`).
- Saved files stay byte-identical (the overrides are not written).
