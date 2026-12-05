# Agent benchmark: Kelvin against KiCad

`cargo xtask bench-ax` gives one agent 12 multi-step PCB tasks on corpus projects, in two arms. The Kelvin arm uses Kelvin's MCP tools and the `kelvin` shell command; the KiCad arm uses `kicad-cli` and KiCad's Python (`pcbnew`). Each run gets a fresh copy of the project, one fixed prompt, and an automated pass check on the files the agent saved. Tasks 1 to 8 are dev tasks, which the tool refinements may learn from. Tasks 9 to 12 are held out, and nothing was tuned to them.

## Setup

| | |
| --- | --- |
| Model | `claude-sonnet-5-5`, both arms |
| Agent | Claude Code 2.1.336, `claude -p --output-format stream-json`, no user settings, no skills, no memory, built-in tools `Bash Read Write Edit Glob Grep`, one run at a time |
| Kelvin | release build of `lane/bench`, parent of the run snapshot `9e5bb4119` (2026-12-04); MCP v2 (12 tools, `tools/list` 9,881 B) |
| KiCad | 10.0.8 (`kicad-cli`, `kipython` with `pcbnew`) |
| Host | the Windows PC, both arms |
| Date | run1: 2026-12-04 23:20 to 2026-12-05 00:25 (GMT) |
| Checks | KiCad 10.0.8 DRC (`--severity-all --refill-zones`), ERC and netlist on the saved files, run with the seed's own project and rule files and compared per rule with the unchanged corpus project, plus each task's own assertions, plus two on every task: the project's rules kept, and every design file the task does not write byte-identical. Every check fails on the seeded copy, passes on a hand-solved copy, and fails on a plausible wrong answer where the critic found one (`docs/progress/v02-bench.md`) |

Tokens are the sum, over every model the run billed, of input, cache read, cache write and output tokens from Claude Code's own usage report. That count includes Claude Code's system prompt and tool schemas: a one-line prompt with no tool use costs 7,342 tokens without MCP and 12,408 with the Kelvin MCP (measured on the Mac; 7,672 without MCP on the PC). Most of every total is cache reads, which cost a twentieth of fresh input, so the tables also give the parts: fresh input (input plus cache write), cache read, output, and a cost-weighted total. The cost-weighted total is the billed cost in Sonnet 5.5 input tokens ($2 per million): input + 2 x cache write (Claude Code writes the 1-hour cache) + 0.05 x cache read + 5 x output, with Haiku tokens at Haiku's prices; it reproduces Claude Code's `costUSD` exactly. Tool calls count `tool_use` blocks.

**Wall times are under load.** Other lanes built on the same PC during run1, so the wall seconds are indicative only. The timed scoreboard runs (three repeats, cleaned machines) belong to the benchmark phase after the code phase. Their command is in `docs/progress/v02-bench.md`.

Caveat: KiCad's 3D model install on the PC is partial (the installer stopped while extracting models after `Transformer_THT`). Task 12 counts footprints whose model file is missing, so both arms see the same missing files.

## run1: one run per task and arm (2026-12-04)

Checked with the hardened checks of 2026-12-05, the KiCad arm passes 12 of 12 and the Kelvin arm 5 of 12. Every Kelvin failure is the same fault: Kelvin's save rewrote the older-format schematic sheets on tasks that change only the board (1, 2, 3, 4, 6, 8, 11). pcbnew never writes a sheet, and the old checks did not look. The fix (save writes only the documents that changed, commit `d38596fe9`) postdates run1. The other checks pass on the Kelvin runs: each run did its task.

On dev tasks the Kelvin arm uses 5.12 M tokens to KiCad's 1.96 M (2.6x) but 1.44 M to 0.92 M cost-weighted (1.56x), and 199 tool calls to 74. On held-out tasks it uses 1.07 M to 0.42 M (2.6x), 0.31 M to 0.23 M cost-weighted (1.35x), 56 calls to 21. Kelvin uses fewer tokens only in task 8 (plugin). Its wall time on dev tasks is half of KiCad's (1,136 s against 2,242 s, under load).

Why Kelvin spends more: more round trips (125 API calls against 77 on dev tasks), each carrying a larger context (40.1 k tokens per call on average against 24.3 k). The KiCad agent writes one `pcbnew` script per step from what it already knows of the API. The Kelvin agent discovers (`search`), tries (`execute`), reads a large reply, fixes an argument, and tries again. By the critic's attribution of the dev gap (3.14 M tokens): `search` replies 0.86 M, `execute` replies and inputs 0.94 M, renders 0.37 M, the MCP schema itself 0.54 M (4.28 k tokens on every call), the turns after the save rewrote the schematic 0.39 M, and task 6's missing pair router about 1.2 M (an A* router written in Python).

## run2: refined Kelvin on the held-out tasks (2026-12-05)

Commit `a19119978` changes only what the dev-task transcripts showed: search ranking and shell-command entries, `execute` error hints for units and ids, a note when save upgrades an old schematic, the default stitching via size, and part extents in `find`. Run2 repeats the Kelvin arm on held-out tasks 9 to 12; the KiCad arm did not change, so run1's KiCad numbers are its baseline.

| Held-out 9 to 12 | Pass | Tokens | Cost-weighted | Tool calls | Cost USD |
| --- | --- | --- | --- | --- | --- |
| Kelvin, before (run1) | 3/4 | 1,065,029 | 308,650 | 56 | 0.62 |
| Kelvin, after (run2) | 3/4 | 849,129 | 321,700 | 52 | 0.64 |
| KiCad (run1) | 4/4 | 416,313 | 229,000 | 21 | 0.46 |

Tokens fell 20%, but the cost-weighted total did not fall (309 k to 322 k), so run2 is no gain. The critic's reruns show the spread: Kelvin task 11 gave 510 k, 366 k and 422 k tokens on three runs. Single runs cannot rank a refinement; the three-repeat runs of the benchmark phase decide it. Task 11 fails in both runs for the save fault above.

<!-- bench-ax tables -->
## run1

Model claude-sonnet-5-5, Claude Code 2.1.336.

| Arm | Pass, all | Pass, dev 1-8 | Pass, held-out 9-12 | Tokens, median | Tokens, total | Fresh input | Cache read | Output | Cost-weighted | Tool calls, total | Wall s, total | Cost USD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| kelvin | 5/12 | 2/8 | 3/4 | 410787 | 6186867 | 464095 | 5607704 | 115068 | 1744950 | 255 | 1291 | 3.49 |
| kicad | 12/12 | 8/8 | 4/4 | 129820 | 2381013 | 303233 | 1981767 | 96013 | 1147750 | 95 | 2393 | 2.30 |

| # | Task | Arm | Pass | Tokens | Fresh input | Cache read | Output | Cost-weighted | Tool calls (MCP) | Wall s | Cost USD | Host | Failed checks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | decoupling capacitor: add, place, route | kelvin | fail | 618423 | 56963 | 553628 | 7832 | 177550 | 29 (25) | 98 | 0.36 | windows-pc | other design files kept |
| 1 | decoupling capacitor: add, place, route | kicad | pass | 127248 | 15984 | 105046 | 6218 | 65200 | 8 (0) | 216 | 0.13 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kelvin | fail | 325522 | 31227 | 290721 | 3574 | 91750 | 17 (16) | 32 | 0.18 | windows-pc | other design files kept |
| 2 | fix a cluster of 5 DRC violations | kicad | pass | 132391 | 17924 | 110306 | 4161 | 58300 | 6 (0) | 37 | 0.12 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kelvin | fail | 496052 | 33530 | 457543 | 4979 | 111550 | 32 (30) | 44 | 0.22 | windows-pc | schematic |
| 3 | swap a footprint, clean up collisions | kicad | pass | 110124 | 16686 | 87098 | 6340 | 66300 | 6 (0) | 63 | 0.13 | windows-pc |  |
| 4 | perimeter GND stitching vias | kelvin | fail | 1018224 | 54243 | 940279 | 23702 | 270800 | 34 (28) | 220 | 0.54 | windows-pc | other design files kept |
| 4 | perimeter GND stitching vias | kicad | pass | 364720 | 34013 | 314652 | 16055 | 160950 | 14 (0) | 1010 | 0.32 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kelvin | pass | 127045 | 12061 | 111393 | 3591 | 43200 | 9 (7) | 29 | 0.09 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kicad | pass | 40136 | 5397 | 33370 | 1369 | 16350 | 3 (0) | 31 | 0.03 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kelvin | fail | 1734821 | 97304 | 1596173 | 41344 | 478000 | 41 (22) | 589 | 0.96 | windows-pc | other design files kept |
| 6 | route a USB differential pair, length matched | kicad | pass | 692999 | 69041 | 594426 | 29532 | 312500 | 17 (0) | 456 | 0.62 | windows-pc |  |
| 7 | export a verified fab package | kelvin | pass | 626206 | 64769 | 551555 | 9882 | 203400 | 23 (11) | 85 | 0.41 | windows-pc |  |
| 7 | export a verified fab package | kicad | pass | 298216 | 50281 | 238167 | 9768 | 158300 | 9 (0) | 125 | 0.32 | windows-pc |  |
| 8 | author, test and run a plugin | kelvin | fail | 175545 | 18394 | 153417 | 3734 | 60050 | 14 (9) | 39 | 0.12 | windows-pc | other design files kept |
| 8 | author, test and run a plugin | kicad | pass | 198866 | 16978 | 173642 | 8246 | 80850 | 11 (0) | 304 | 0.16 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kelvin | pass | 186996 | 21900 | 161921 | 3175 | 64700 | 11 (9) | 26 | 0.13 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kicad | pass | 106370 | 14963 | 86188 | 5219 | 57400 | 6 (0) | 48 | 0.11 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kelvin | pass | 158810 | 17788 | 138881 | 2141 | 50150 | 10 (9) | 20 | 0.10 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kicad | pass | 78061 | 13406 | 61405 | 3250 | 43150 | 4 (0) | 34 | 0.09 | windows-pc |  |
| 11 | replicate a channel's placement | kelvin | fail | 510064 | 30138 | 472737 | 7189 | 116750 | 22 (22) | 58 | 0.23 | windows-pc | other design files kept |
| 11 | replicate a channel's placement | kicad | pass | 97002 | 21992 | 71295 | 3715 | 63150 | 4 (0) | 31 | 0.13 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kelvin | pass | 209159 | 25778 | 179456 | 3925 | 77050 | 13 (5) | 50 | 0.15 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kicad | pass | 134880 | 26568 | 106172 | 2140 | 65300 | 7 (0) | 37 | 0.13 | windows-pc |  |

## run2-refined-kelvin-held-out

Model claude-sonnet-5-5, Claude Code 2.1.336.

| Arm | Pass, all | Pass, dev 1-8 | Pass, held-out 9-12 | Tokens, median | Tokens, total | Fresh input | Cache read | Output | Cost-weighted | Tool calls, total | Wall s, total | Cost USD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| kelvin | 3/4 | 0/0 | 3/4 | 173800 | 849129 | 110684 | 723012 | 15433 | 321700 | 52 | 138 | 0.64 |

| # | Task | Arm | Pass | Tokens | Fresh input | Cache read | Output | Cost-weighted | Tool calls (MCP) | Wall s | Cost USD | Host | Failed checks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 9 | re-annotate a sheet, update the board | kelvin | pass | 197365 | 35244 | 159020 | 3101 | 90900 | 9 (8) | 27 | 0.18 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kelvin | pass | 150235 | 18786 | 128246 | 3203 | 56900 | 14 (12) | 28 | 0.11 | windows-pc |  |
| 11 | replicate a channel's placement | kelvin | fail | 366416 | 35059 | 324943 | 6414 | 115300 | 19 (17) | 52 | 0.23 | windows-pc | other design files kept |
| 12 | find missing 3D models, export a 3D render | kelvin | pass | 135113 | 21595 | 110803 | 2715 | 58600 | 10 (4) | 31 | 0.12 | windows-pc |  |

<!-- end of bench-ax tables -->
