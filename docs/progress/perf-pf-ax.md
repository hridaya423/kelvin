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

## Done

(see the commit log below; filled in after each commit)

## Not done / floor / for another lane

(filled in at the end)
