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

- The disk stop of 2026-12-06 is over: the lane builds on drive D since the order of 2026-12-07.
- `v02` merged (fast-forward to `5b8971ed2`). The design `neon2/ax.md` is read completely.

### Findings of the design (confirmed / refuted / changed)

Filled in per step as each is measured; nothing is marked confirmed before a replay shows it.

#### Finding 1 step 1: `zone.fill` marks all footprints modified — **changed**

- Confirmed: replay `a_fill_changes_only_the_zones` (multichannel_mixer, one `zone.fill`) reported `changed: 116` (all 114 footprints plus 2 zones), 978 B of replies (`open` 495 B, `edit` 483 B).
- Changed cause: not `old != new` in `merge_filled`. `Pad::new` stores an explicit `None` for every copper layer in `zone_layer_overrides`; the fill code emptied the map (`zone_fill/mod.rs`, `clear()`) before it extended it. KiCad's `PAD::ClearZoneLayerOverrides` (`pcbnew/pad.cpp:285`) sets every copper layer to `ZLO_NONE`, so the empty map was a deviation, not KiCad's behaviour. Fix is the port-faithful one: reset the existing entries to `None`, then extend. `merge_filled` is unchanged.
- After: `changed: 2` (the two zones), 800 B of replies. Engine fill tests: 107 passed (0 failed). t04 replay through `docs/ax/bench-replay.sh 4`: checker `task 4: pass`, 3 calls, 191 B of requests, 1,207 B of replies (before: 1,210 B). The stitching reply itself does not change; the gain is for every call that fills and then reads `changed`/`touched` (t03, t06, any `zone.fill`).
- Saved files stay byte-identical (the overrides are not written).

#### Finding 2 (step 2): handles for items without a name — **confirmed**, with a changed cost

- Design claim: `#prefix` handles in `names.rs`/`check.rs`, keeping `Found.uuids`. Built in `crates/engine/src/ax/handles.rs`: `#` plus the first 6 hex of the id after the leading zeros (the whole key when it has 8 digits or fewer); a handle resolves by a prefix scan of every board and schematic id and is refused with the longer candidates when two items share it. `named_ids`, `board_items_named`, `find::target` and `inspect` take a handle wherever they take a name; `check` rows carry `ids` (handles, only when an item has no name), `Found.uuids` is kept.
- Measured (replay t02, pic_programmer, 5 errors): 4 calls (`open`, `check`, one `execute` that moves R12, R13, U2 and the track by their handles, `save`), 1,022 B of requests, 2,560 B of replies, 895 tokens (bytes/4). Run10 t02: 23 calls, 8,633 K tokens. The handles cost about 100 B per `check` call (`ids` column, 6 characters each) and removed every `item.properties` read.
- Engine tests: `a_handle_is_the_first_digits_of_the_id_after_its_zeros`, `the_handles_of_a_check_name_the_items_that_the_violation_holds`, `a_handle_reaches_a_track_that_has_no_name`. The refusal of an ambiguous handle is written in `handles.rs` and has no test of its own.

#### Finding 3 (step 3): compact digest and no `next` hints on success — **confirmed**

- `open` now returns `pours[…]`, `classes[…]` and `refs:` (reference ranges per prefix). The reply grows from 495 B to 678 to 682 B on multichannel_mixer (limit asserted: 900 B), +47 tokens on the first turn; whether it replaces the `summary` and `find` calls of run10 is for the live run to show.
- Success replies of `summary`, `inspect`, `check`, `edit` and `undo` carry no `next` hints (`Out::hints` filtered in `crates/ax/src/ax/mod.rs`); errors keep theirs.
- Unknown command or query names now say the nearest one: ``the nearest command is `zone.fill`; search shows its arguments`` (test `an_unknown_command_names_the_nearest_one`: `zone.fill_all` → `zone.fill`, `board.stitch_via` → `board.stitch_vias`).

#### Finding 4 (step 4): top and bottom copper pictures, `export.render3d` — **confirmed, one cost remains**

- `kelvin.export.fab` now writes a top and a bottom board PNG next to the preflight picture (`Shot.bottom` in `crates/render/src/export/picture.rs`); `kelvin.export.render3d({side, file, width})` writes a studio view of one side from the board model (`crates/plugins/src/export/render3d.rs`, listed in the policy like `export.fab`: file write, board read).
- **Changed by the checkers**: the fab pictures are now top and bottom copper pictures drawn from the bundle's own Gerbers (`-top.png`, `-bottom.png`; they were 3D views). `export.render3d` does not satisfy t12: its studio picture shares 0.10 of its colours with KiCad's render and the checker needs 0.4. t12 passes only with the shell command `kelvin pcb render`; the instructions say so.
- **t07**: `export.fab` writes the house formats (the JLC BOM has no value or quantity column and its placement file uses part centres; the PCBWay column "Description / Value" mixes both). The task asks for a plain BOM and placement list, and passes only with `kelvin sch export bom` and `kelvin pcb export pos --format csv` from the shell; the instructions say so.
- The time limit of 30 s per script is a real cost on a loaded machine: the replay of t07 (fab, three pictures) stopped at the limit once while four other lanes built on the PC (the files were written; the run is reported as failed). Alone, 15.5 s in the debug build. Not a design fault; a release build or the app's cached scene shortens it.

#### Finding 5 (step 5): `board.repeat_sheet` — **confirmed (3 uses), one narrower than the design**

- `board.repeat_sheet {from_sheet, to_sheet, offset}`: each footprint of `to_sheet` takes the position (plus offset), rotation, side, text and pad settings of the footprint of the same symbol on `from_sheet`; sheets of sheets come with it; footprints without a counterpart are listed and stay. Tracks and zones are not copied (that stays `board.repeat_layout`, which needs a rule area). Uses besides the benchmark: channel copy of a multi-channel board, re-placing a sheet after its schematic changed, applying a placement template to a new sheet. Reuses `apply_plan` and `placed_footprint` of the multichannel port; no rule area is needed.

#### Finding 6 (step 6): `design.audit` — **confirmed (2 checks), not 3**

- `design.audit {check}`: `rail_mismatch {net}` lists pins whose schematic net and board net differ, `missing_3d` lists footprints without a model (with the reason). It is a query (reads both documents; policy class `Both`). Two checks serve the benchmark (t05, t12). A third and fourth real job (a floating-input list, a decoupling-capacitor list) are not written: the verb stays as a family with two checks and is not claimed to serve three jobs beyond the benchmark.
- `find` additions: `rule_area` and `keepout` now name the zone kind (alias; test `a_rule_area_or_a_keepout_is_a_zone_kind`). Part rows also give `sheet_path`, `models` and `courtyard` on request, and `at` means `x`,`y` (commit `a9a53be14`).

#### Wave 2: the surface `open`, `do`, `render`, `search` — **built; gate unchanged**

- `crates/cli/src/surface.rs`. Default tool list of `kelvin mcp` and of the attached session: `open` (path; digest, with `focus` and `check`), `do`, `render`, `search`. `KELVIN_MCP_TOOLS=legacy` brings the ten tools back (tested).
- `do` takes one of `code` (an `execute` body), `plan` (engine commands in order, run as one script with `kelvin.apply`), `plugin`, `undo`/`redo`; `preview`, `verify` (`drc`, `erc`, `both`, `none`), `save`. It runs a DRC before and after the change and returns only the rules that got worse or better, with the ids of new violations, and writes the files only when the change added no error: two violations are the same one when they name the same set of items, so an error that replaces another of the same rule holds the save back (commit `7a5d07a82`). A check that ran before and not after also holds it back. Above 1,000 violations of one rule only the counts are compared. The logic is in `crates/ax/src/do_tool.rs` (9 tests). Every inner call is the existing tool (`check`, `execute`, `edit`, `plugin`, `undo`, `save`) through the same table (local) or the same `forward` to the app (attached), so `propose()`, review and the refusal while unaccepted mutations exist are the app's, unchanged.
- Tests (`surface::tests`): `do` sends the inner calls the tools would receive one by one (same `code`, `save` with `{format: json}` only); the refusal of the gate comes back unchanged and no `save` follows; a new error stops the save and names rule and handle; a preview runs no check and no save; wrong arguments say what `do` takes. Replay: `do {plan: [board.stitch_vias], save: true}` is 2 calls in all (`open`, `do`), 337 tokens, with DRC before and after (12 errors → 12) and the files saved; the same job through `edit` and `save` was 3 calls, 366 tokens, without any DRC delta.
- Sizes (`tools/list`): 2,951 B local, 2,798 B attached against 5,712 B for the ten tools. Instructions grew with the new verbs; the sum is asserted at 5,200 B or less (`the_default_surface_and_its_instructions_are_sized`).
- The security test on the app's real tool table is `crates/app/src/shell/attach/do_tests.rs` (5 tests): `do` and the legacy tools give the same review card and the same refusal, an export after an unaccepted change is refused, a write outside the project is refused, and an accepted change is saved only after the yes.
- The agent bar of the app stays on the legacy ten tools (`KELVIN_MCP_TOOLS=legacy` in its three agent configurations), because its brief names them. Which surface is the default stays the owner's decision.
- First-guess aliases (`zone.fill_all` → `zone.fill`): **refuted as aliases, kept as a hint.** An alias resolved before the gate would make the gate see a name it did not classify; the nearest-name hint costs one more call and keeps `policy.rs` as the only list. Done after the first notes: `at` → x,y; `symbol.set_fields` with a Reference now names the `field.set` call; `board.add_via` accepts the net that it would give anyway.

#### Design Finding 6 (the bench checkers), read in `xtask/src/bench_ax`; no rule changed

| Claim | Verdict | What the code does |
| --- | --- | --- |
| t04 does not check via copper overlap on both layers | **refuted** (by reading) | `check_stitching` ends in `drc_verdicts`, KiCad's DRC on the saved board; clearance and shorting cover every layer. Its own spacing test only compares the new vias with each other |
| t06 accepts a coupled share of 0.50 | **confirmed** | `COUPLED_SHARE = 0.5`, the smaller of the two directions, within 2 pitches |
| t08 treats the arms differently | **confirmed** | a Kelvin plugin runs through `kelvin plugin run`, a KiCad one through the bench's own `fixtures/bench_ax/run_plugin.py` |
| t11 runs no DRC | **confirmed** | `check_channel` compares positions, side and rotation only |
| t07 wants two or more board pictures | **confirmed** | `fab_check.rs`: "layer pictures", `boards >= 2` |

#### Pad notation `REF.PIN` and `REF:PIN` (pf-router's request)

- In commit `a9a53be14` (it also holds handles and the digest; the notation part is `Names::dotted` in `names.rs` and its callers in `edit.rs`, `find.rs`, `mod.rs`). Tests: engine `a_pad_is_named_with_a_dot_or_a_colon_on_every_surface_that_takes_one`, MCP `a_pad_is_named_with_a_dot_or_a_colon_in_every_tool` (`summary`, `find` through `execute`, `check`, `edit`).
- Where it is ambiguous: every parser splits at the **last** dot. `R1.A.2` is pad 2 of `R1.A`, which is right. The pad anchors of board commands read `U1.2` as pad 2 of `U1` even when a footprint is named `U1.2`; `open`, `find`, `near` and the other edits try the whole name as a footprint first. `REF:PIN` has no such case, except that anchors read the colon first.

### Gates (round 2)

Superseded by the gates on `da2191a89` below. **Not finished: the batch on tree `31d787fa0`** (one `pc-sh` call, started 2026-12-08 00:04, logs in `D:/kelvin/build/tmp-v02-pf-ax/gate3/`; the file `steps` ends in `done` when it is over). State at 02:06:

| Step | State |
| --- | --- |
| `cargo xtask comments` | exit 0, 0 forbidden |
| `cargo xtask kicad-cli-check` | exit 0, 0 places |
| `cargo test -p kelvin-app -- attach:: agentbar::tests::each_agent_runs` | compiling |
| `cargo test --no-fail-fast -p kelvin-ax -p kelvin-cli` | not started |
| `sh docs/ax/bench-replay.sh 3 12` | not started |
| `cargo test -p kelvin-plugins -- --test-threads=1 a_stepped_run a_heavy_step` | not started |

**The security tests of `do` are therefore not proven on this head.** They last passed at `78432e70c` (39 app attach and agent-bar tests, 5 of them `do_tests`), before `7a5d07a82` changed when `do` saves. On the Mac at `31d787fa0`: `do_tool` 9 passed, the `a_do_` replays 2 passed, the failing-plan replay 1 passed. At `f343ba40a`: the three handle tests passed.

On the PC at tree `a6fa12e58` (2026-12-07), before the two later commits:

| Gate | Result |
| --- | --- |
| `cargo xtask comments`, `cargo xtask kicad-cli-check` | both pass |
| `cargo xtask roundtrip` | 767 byte-identical, 349 legacy, 3 failed (the 3 known ones: a royalblue54L `.kicad_mod`, `fakeboard`, `teardrop_offcenter`). The run of 10:10 had 768 identical; I do not know why one fewer, and no corpus file changed that day |
| zones compare | 159 boards equal, 0 different (6,769 zones) |
| replay tests | 16 passed |
| `cargo test -p` engine, ax, plugins, cli | 3,396 passed, 2 failed (`a_heavy_step_returns_while_the_script_keeps_calling`, `a_stepped_run_blocks_nothing_and_can_be_cancelled`, both timing), 25 ignored. An earlier loaded run also failed 10 python tests and 1 model fetch; alone with one thread, python, `a_heavy_step` and the model fetch gave 14 passed, 0 failed |
| `cargo check --workspace --all-targets` | passed (run before the order that lanes no longer run it) |

### Replays: calls and bytes per task

Measured on the **legacy** ten tools, except the last row. Tokens are bytes of requests and replies over four; images are not counted. No live agent ran, so these are floors of the surface, not what an agent does.

| Task | Calls | Request B | Reply B | Tokens | Checker |
| --- | ---: | ---: | ---: | ---: | --- |
| t01 part, route | 3 | 498 | 1,611 | 527 | fail: the replay leaves out the zone fill and the silk fix |
| t02 DRC cluster | 4 | 1,024 | 2,559 | 895 | pass |
| t03 swap footprint | 2 | 377 | 895 | 318 | fail in that run: it did not save. The replay saves since `31d787fa0`; not re-checked, and the sizes are without the save |
| t04 stitching | 3 | 193 | 1,267 | 365 | pass |
| t05 rail audit | 2 | 196 | 898 | 273 | pass |
| t06 pair | 2 | 189 | 1,124 | 328 | not checked (pf-router's) |
| t07 fab | 2 + 1 shell | 160 | 1,584 | 436 | pass, with the shell CSVs |
| t11 channel | 3 | 230 | 3,094 | 831 | pass |
| t12 3D models | 3 + 1 shell | 280 | 1,771 | 512 | fail in that run: the studio picture. The check renders from the shell since `31d787fa0`; not re-checked |
| `do {plan, save}` on t04's job, **default** tools | 2 | 210 | 1,138 | 337 | covered by `a_do_` tests |

t08, t09 and t10 have no replay.

### For the orchestrator: the live benchmark run

The prompt of the Kelvin arm now names the save call of the surface that it serves, and `run.json` records `mcp_tools`. Set `KELVIN_MCP_TOOLS=legacy` for a legacy pass; without it the pass measures the four default tools. Say with each number which one it was.

Command, from this head on the PC, one task at a time:

```
cargo build --release -p kelvin-cli
for t in 1 2 3 4 5 6 7 8 9 10 11 12; do
  cargo xtask bench-ax run $t kelvin --root D:/kelvin/bench/round2 --kelvin <target>/release/kelvin.exe
  cargo xtask bench-ax check $t D:/kelvin/bench/round2/kelvin/t$(printf %02d $t)
  cargo xtask bench-ax run $t kicad --root D:/kelvin/bench/round2
  cargo xtask bench-ax check $t D:/kelvin/bench/round2/kicad/t$(printf %02d $t)
done
cargo xtask bench-ax report --out D:/kelvin/bench/round2/report.md round2=D:/kelvin/bench/round2
```

Model: `claude-sonnet-5-5` (fixed in the harness), budget cap 15 USD per run. Expected cost from the last numbers: Kelvin about 2.6 USD (run10), KiCad about 2.3 USD (run1: 1.15 M cost-weighted tokens at 2 USD per million), about 5 USD for both.

Predictions (guesses to be tested, not measurements; tokens are the bench's total including cache reads):

| Task | run10 calls | run10 tokens | Predicted calls | Predicted tokens |
| --- | ---: | ---: | ---: | ---: |
| t01 | 17 | 227 k | 6 | 90 k |
| t02 | 23 | 347 k | 5 | 80 k |
| t03 | 16 | 170 k | 5 | 80 k |
| t04 | 37 | 899 k | 3 | 55 k |
| t05 | 7 | 102 k | 4 | 65 k |
| t06 without pf-router's fix | 41 | 1,269 k | 35 | 1,000 k |
| t06 with it | | | 6 | 100 k |
| t07 | 15 | 267 k | 5 | 90 k |
| t08 | 24 | 191 k | 14 | 140 k |
| t09 | 17 | 202 k | 9 | 130 k |
| t10 | 16 | 227 k | 9 | 140 k |
| t11 | 16 | 241 k | 5 | 80 k |
| t12 | 11 | 127 k | 4 | 65 k |
| all, without the fix | 240 | 4,269 k | 104 | 2,015 k |
| all, with it | | | 75 | 1,115 k |

**The target of 24 calls is not predicted.** 24 is two calls per task (`open`, one `do`), which needs every script to be right the first time. Replays reach 2 to 4 calls for the tasks that have one; no replay exists for t08, t09, t10, and t06 depends on pf-router. The target of 5,000 tokens counts tool traffic only (bytes/4): the replays measure 265 to 895 per task, so the traffic is near that range, while the bench's own total is dominated by turns and cache reads.

### Where the calls go, and what takes each task to its floor (default surface; t06 aside)

The floor is two tool calls (`open`, one `do`), plus one for a file the agent must write itself (scripts have no file system) or a picture it must look at. "Expected" is the prediction above, a guess. Nothing here was run with a model.

| Task | Expected | Where the calls go | Floor now | What takes it to the floor |
| --- | ---: | --- | ---: | --- |
| t01 part, route | 6 | `open`; read U2 pin 14 to choose a spot; `do` place, route, fill; a silk error comes back; a second `do` moves the text; a look | 2, if the first spot is good | `board.place_footprint {near: "U2.14", within: 4mm, side}` that picks a free spot, and `board.reflow_silk {parts}` as the last step of the same plan |
| t02 DRC cluster | 5 | `open {check}`; `do` sets the track width and moves texts to computed places; a second try for a text that still collides; a look | 2, if the computed places are clean | `board.reflow_silk {parts: [R12, R13, U2]}`: the agent stops computing text positions |
| t03 swap footprint | 5 | `open`; `do` exchange and fill; courtyard and silk collisions come back; one or two `do` to nudge | 2 only by luck | `board.resolve_collisions {around: "C6"}` (nudges the neighbours the larger courtyard hits, keeps locked parts), then `reflow_silk` |
| t04 stitching | 3 | `open`, `do` stitch with `save`, a look | **2** (replayed: `do {plan, save}`) | nothing |
| t05 rail audit | 4 | `open`, `do` `design.audit`, `Write audit.json`, a look at the schematic | 3 | `open {audit}` returning the rows saves nothing; 2 needs a query that writes its report, which is a new file effect for the policy |
| t07 fab | 5 | `open`, `do` `export.fab`, two `Read` of the PNGs, one extra check | 3 | `do` attaching the preflight picture the export wrote (pictures from a script are not passed through today): 2 |
| t08 plugin | 14 | scaffold, `Write`, test, fix, test, run, compare, save | 5 | `do {plugin: {action: "create_test_run", id, source}}`, one call for the source and its test: 2 |
| t09 re-annotate | 9 | `open`, look up `schematic.annotate` arguments, annotate, update the board, verify both, a retry | 2 | if `schematic.annotate` takes a reference filter and the x-then-y order: to be read, not yet checked |
| t10 ERC wires | 9 | `open {check, erc}`, find the pins at the dangling ends, add and delete wires, re-check twice | 2 | nothing new; the handles name the stray wire. A "dangling ends with the nearest open pin" row in `check` would remove the reads |
| t11 channel | 5 | `open`, `do` `board.repeat_sheet` with `save`, a look | **2** | nothing |
| t12 3D models | 4 | `open`, `do` audit and `render3d`, `Write` the list, a look at the picture | 3 | as t05 |

Floors add to 31 today (2+2+2+2+3+3+5+2+2+2+3 = 28 without t06, plus 3 for t06 with a working pair command). With `reflow_silk`, `resolve_collisions`, placement by "near", `create_test_run` and the picture passed through, the sum without t06 is 24, plus 2 for t06: **26**. The target of 24 for all twelve is below the floor of this surface as long as t05 and t12 must write a file with a second tool: 24 exactly needs those two to be written by the query itself.

### Later (the gain is small or the change is large; gains are estimates from the table above, not measured)

| Item | Estimated gain | Size of the change |
| --- | --- | --- |
| A query that writes its own report file (t05, t12) | 1 call each | a new file effect for a query: policy class, gate and tests |
| `do` passes on the pictures that a script wrote (t07) | 1 to 2 calls | pictures through the script host |
| `plugin {action: "create_test_run"}` (t08) | up to 3 calls | one verb over three existing ones, plus its policy class |
| Placement "near this pad" (t01) | 1 to 3 calls | a placement search in the engine |
| `board.reflow_silk`, `board.resolve_collisions` (t01, t02, t03) | 1 to 3 calls each | two new engine commands with no KiCad file to port |

### Open correctness notes (not "Later")

- In a pad anchor of a board command (the `from`/`to` of a route), `U1.2` is pad 2 of `U1` even when a footprint is named `U1.2`. The other surfaces try the whole name first.
- `do` does not flag an error that moves while the same items and the same count stay.
- Above 1,000 violations of one rule, `do` compares counts only.

### Commits of round 2

`3a36824e1`, `2e3821a10`, `a9a53be14`, `2ea4fef12`, `a77d838a5`, `cedda2c9d`, `a6fa12e58`, `7a5d07a82`, `31d787fa0`, `f343ba40a`, then these notes. Not pushed, not merged.

### For another lane

- pf-router: merge `a9a53be14` for the pad notation (see above). Older hashes in earlier messages no longer exist.
- Whoever owns the two script-limit tests: `a_heavy_step_returns_while_the_script_keeps_calling` and `a_stepped_run_blocks_nothing_and_can_be_cancelled` fail on a loaded PC.

### What a reviewer should attack first (round 2)

1. `do_tool.rs` `delta`: what counts as a new violation, since `save` depends on it.
2. `do_tests.rs`: whether the five cases cover every way a `do` can reach a write.
3. `do` runs DRC before and after every change; on a large board that is seconds twice per call, and no time was measured on one.
4. `export.render3d` and the fab pictures against the 30 s script limit.
5. `anchors.rs` and `Names::dotted`: a name with a dot in it.

## Critic c-ax on `844198d47`: DO NOT MERGE, and what changed (2026-12-08)

Report `~/kelvin-build/critic/pf-ax.md`. Fixes in `da2191a89`, after the merge of `v02` (`230245486`; the zone.fill line now stands in `zone_fill/flashing.rs`). The 18 attack tests and the 2 gate tests of the critic are in the tree and pass.

| Finding | Fix |
| --- | --- |
| B1 a preview wrote files | `do` arguments are typed; a string flag is refused; `undo` has no `preview`; `preview` of a plugin action that writes files is refused |
| B2 a refused change was written by the next call | the baseline is taken only while the design has no unsaved change, and is kept by the session until a save |
| B3 a schematic change was saved with no ERC | a save runs DRC and ERC of every document that the project has; a check that did not run holds the save |
| B4 new errors passed as old ones | violations match one to one: same item ids, else same names within 1 mm, else (no ids) same place and text. These checks report all track errors. A rule with more errors than are listed, or that KiCad stopped counting, holds the save |
| I1, I2 | `undo` takes only "undo" or "redo"; `plugin` must be an object; a panic in any tool is an error reply, and the server closes its design without a save |
| I3 a rule switched off opened the save | the check carries a fingerprint of severities, exclusions, constraints, net classes, custom rules and ERC settings; a change holds the save |
| I4 renames were refused | covered by the match on item ids |
| I5 `open` dropped unsaved work | `open` answers from the open design; another project is refused; `discard: true` reads the files again |
| M1 a part named `U2:14` | the whole name wins |
| M2, M5 | a save checks whenever the design is unsaved; a truncated list holds the save |

Also found while completing the t01 replay (`948901f6e`): a scoped DRC did not tell the agent that it leaves out unconnected items. Scripts never got that note, and this branch had removed it from the `check` tool. The report now says it in `not_checked`.

Behaviour that is now stricter, and that a reviewer or the owner may want otherwise: a board with 199 or more errors of one rule (an unfinished board with many unconnected items) cannot be saved by `do` without `verify: "none"`; so cannot a change that edits net classes or severities.

The default surface grew from 5,173 B to 5,331 B (tool list and instructions); its limit is now 5,400 B.

Open after the critic: M3 (schematic parity is not part of the check), M4 (`missing_3d` follows `..`), M6 (`ax/tests.rs` is over 1,000 lines); a library file that a save writes has no check; in an attached session, a baseline kept across the user's own save and edit in the app can be older than the disk.

### Gates on `da2191a89`

Mac: `kelvin-ax` 68, `kelvin-cli` 33, `mcp` 4, `kelvin-plugins` 109, engine `ax::tests` and `zone_fill` 139 (2 ignored), 0 failed; `cargo xtask comments` 0; `kicad-cli-check` 0.

PC (`D:/kelvin/build/tmp-v02-pf-ax/gate4/`): `cargo test -p kelvin-app -- attach:: agentbar::tests::each_agent_runs` 41 passed, 0 failed, among them the 7 `do_tests`. The later steps of that batch (comments, kicad-cli-check, ax and cli on Windows) had not run when these notes were written; the batch of `31d787fa0` (gate3) was stopped as superseded.

### Replays with checkers on `da2191a89` (Mac, KiCad 10.0.7; the PC has 10.0.8)

Legacy ten tools. Tokens are bytes over four.

| Task | Calls | Tokens | Checker |
| --- | ---: | ---: | --- |
| t01 | 4 | 641 | pass |
| t02 | 4 | 928 | pass |
| t03 | 3 | 351 | pass |
| t04 | 3 | 367 | pass |
| t05 | 2 | 276 | pass |
| t06 | 2 | 330 | fail (the replay only shows the error of the pair router) |
| t07 | 2 + 1 shell | 593 | pass, with the shell CSVs |
| t11 | 3 | 833 | pass |
| t12 | 3 + 1 shell | 521 | pass, with the shell render |
| `do {plan, save}` (default tools) | 2 | 351 | replay test |


## Follow-ups on `t3/pf-ax-followup`, from the review head `70dbf0578` (2026-12-08)

| Item | What changed |
| --- | --- |
| M4 | `missing_3d` lists a model path that leaves the project (`..`, an absolute rest, a link) and does not follow it. Library roots are not read at all |
| M3 | the checks of `do` run schematic parity against the open, unsaved schematic. Parity rules are warnings by default, so a new parity fault is reported and holds the save only where the project makes the rule an error. A netlist that cannot be made after the change holds the save |
| Libraries | a save that would write a file that is not a board or a sheet is held and the files are named (`no_check_covers`); `verify: "none"` writes them |
| M6 | `ax/tests.rs` is 885 lines; new `tests/agent.rs` and `tests/scoped.rs` |
| Windows | the critic's path gate test made its link only on Unix, so on Windows it wrote into a plain folder of the project and failed; the link cases now run only where the link exists |

Mac at `0dece9bec`: `kelvin-ax` 69, `kelvin-cli` 34 (1 ignored), `mcp` 4, `kelvin-plugins` 109, 0 failed; engine `ax::`, `audit`, `zone_fill` 155 (2 ignored) at `2b77617bc`'s tree; `comments` 0; `kicad-cli-check` 0. The app security tests have not run on this branch.

Time of one `do` on the jetson demo (`time_a_do_on_the_jetson_board`, Mac, workspace crates at opt-level 2, load average about 20, so indicative): plain DRC 6.9 s (the first call), DRC as `do` asks it 4.6 s, ERC 0.6 s, the first `do` with a change 7.5 s, the next one 3.6 s. The board has 360 DRC errors, all listed, so `do` can save on it.

Gate on `70dbf0578` (PC, gate5), test step: 3,397 passed, 3 failed, 28 ignored. The three: the path gate test (fixed here); `a_new_place_that_writes_starts_or_downloads_in_core_is_noticed` (`v02`'s `save.rs` has 7 write sites and the list says 6); `a_pick_cache_carried_over_...` (fails the same way on `f3c513367`, `v02` without this branch).

## Critic c-ax2 on `70dbf0578`: DO NOT MERGE, and what changed (2026-12-08)

The head for the third critic is the follow-up branch with `v02` (`cc4ac5bd9`, then the gate tiers) merged. Report of the second critic: `~/kelvin-build/critic/pf-ax-2.md`; its tests are in `crates/cli/src/replay.rs` and `crates/ax/src/do_tool.rs`.

The baseline of `do` is no longer a thing a session holds. It is a check of the saved files: `check {identities: true, saved: true}` opens the project afresh and checks it (`ax/saved.rs`), and the engine keeps the result only while the contents of the files it read stay the same.

| Finding | What changed |
| --- | --- |
| B1 | `summary.unsaved` names a changed project file and rules file; `open` keeps a design with such a change. The save of a held rules change stays held |
| B2 | The baseline is the files on disk, so a save by the user moves it and another project has its own. `Session` and `Remote` hold no baseline |
| I1 | The rules fingerprint takes the loaded board design settings, net classes, component classes, the rules file, mask openings and enabled layers, and per item: footprint, pad and rule area settings that change a verdict; for ERC the `erc` section and the connection grid |
| I2 | Parity runs against the open schematic. A save is held on a new `net_conflict` while the board is changed, and whenever parity could not be checked |
| I3 | A `do` that changes nothing runs no check |
| I4 | `missing_3d` follows only plain components inside the project (already so since M4; the test of the critic passes) |
| m4 | `board.repeat_sheet` refuses an offset that leaves the coordinates a board can hold |
| m1 | gone: a board that is changed at open has a baseline now, from its file |

Behaviour that is new: `verify` compares with the saved files, not with the state before the call. Errors from the user's own unsaved work therefore hold an agent's save, and so do the user's unsaved rule changes.

The incremental DRC (`ax/scene.rs`) was put behind the checks of `do` and then taken out again. It leaves out 18 rules (unconnected items and parity among them), which a second full pass had to add. With that pass it agreed with a full DRC on 6 boards in 24 states (jetson among them, commit `aa732541c`), but no gain in time was shown, and the wind-down ends speed work. The checks of `do` are the full DRC of `v02`.

Not changed: m2 (attached, a user edit between the check and the save is written), m3 (the same item ids are the same error wherever the item went), m5, m6. A board that has no file yet is compared with nothing, so a rules change in a project file that exists beside it is not compared.

Head sent for the third critic: `7a53548af` (with `v02` `8afc74b09` merged; the pad override reset uses `ZoneLayerOverrides::reset_values`). Mac on that head: engine `ax::`, `core::sync`, `core::checks` and fill tests 133 passed (3 ignored); `kelvin-ax` 74, `kelvin-cli` 45 (1 ignored), `mcp` 4, `kelvin-plugins` 110, 0 failed; `comments` 0. `kicad-cli-check` fails with one place that is `v02`'s own (`tools/mem/rest_surfaces.py:6`, from `0543422c4`). The app security tests on this head: PC, `$TMP/gate8`.

## Critic c-ax3 on `7a53548af`: MERGE AFTER FIXES, and what changed (2026-12-08)

Report: `~/kelvin-build/critic/pf-ax-3.md`. Its tests are in `crates/cli/src/replay.rs` and `crates/app/src/shell/attach/do_tests.rs`. The orchestrator reviews the diff and merges without a fourth critic; the lane then closes.

| Finding | What changed |
| --- | --- |
| B1 | Both checks compare the DRC and the ERC sections of the project (`core/rule_state.rs`) |
| I1, m6 | The comparison goes item by item. A pour on both sides keeps its clearance; the stackup is compared; where the project has a custom rules file, pour names and layer names are compared too (a rule can match them by wildcard) |
| I2 | A footprint on both sides keeps its settings. A new or swapped one passes when it has no setting of its own or has those of its library footprint; keepouts are measured from the footprint. Net colours are not rules. The refusal does not suggest `verify: "none"`; the tool description still says what it does |
| I3 | A checked save carries the revision and project that were checked (`checked`, parsed by `save` and by the attached app); the engine refuses on a mismatch, on a changed design after a "nothing unsaved" finding, and on a changed library document. `checked` can only refuse more |
| I4 | An error with no item matches only one with the same detail |
| m1 | Size and write time of each design file are noted at open and at each save; a checked save refuses to write over a file that differs. Entry in `docs/deviations.md` |
| m2 | A project file with no checked file beside it gives no baseline, so the save is held |
| m4 | A failed save returns `applied` and `verify` with `saved.failed`; the hint says that files written before the error stay written |

Later: m3 (`do {save: true}` with no change on a schematic-only project in an older format writes every sheet, as `save` does), m5 (the cache key of the baseline holds no library). Also: an existing footprint whose settings change to those of its library (an update from the library) is held.

Gates on the c-ax3 fixes (Mac, debug): engine `ax::`, `core::sync`, `core::checks` 124 passed (3 ignored); `kelvin-ax` 74, `kelvin-cli` 56 (1 ignored), `mcp` 4, `kelvin-plugins` 110; app `attach::`, `agentbar::`, `plugins` 90 (3 ignored); `comments` 0. One run of four had `a_stepped_run_blocks_nothing_and_can_be_cancelled` fail (2 heavy steps where it expects 1, under load); the next three passed. `kicad-cli-check` fails with `tools/mem/rest_surfaces.py:6`, `v02`'s own, fixed on `v02` in `3caf09c25`. The open design and a fresh read of it compare as the same rules on 10 demo projects (pic_programmer, video, ecc83, interf_u, complex_hierarchy, stickhub, royalblue54L_feather, cm5_minima, jetson, vme-wren): at open, after a change and after its save.
