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
| Checks | KiCad 10.0.8 DRC (`--severity-all --refill-zones`), ERC and netlist on the saved files, compared per rule with the unchanged corpus project, plus each task's own geometric assertions. Every check fails on the seeded copy and passes on a hand-solved copy (`docs/progress/v02-bench.md`) |

Tokens are the sum, over every model the run billed, of input, cache read, cache write and output tokens from Claude Code's own usage report. That count includes Claude Code's system prompt and tool schemas: a one-line prompt with no tool use costs 7,342 tokens without MCP and 12,408 with the Kelvin MCP (measured on the Mac; 7,672 without MCP on the PC). Tool calls count `tool_use` blocks.

**Wall times are under load.** Other lanes built on the same PC during run1, so the wall seconds are indicative only. The timed scoreboard runs (three repeats, cleaned machines) belong to the benchmark phase after the code phase. Their command is in `docs/progress/v02-bench.md`.

Caveat: KiCad's 3D model install on the PC is partial (the installer stopped while extracting models after `Transformer_THT`). Task 12 counts footprints whose model file is missing, so both arms see the same missing files.

## run1: one run per task and arm (2026-12-04)

Both arms pass all 12 tasks. On dev tasks the Kelvin arm uses 5.12 M tokens to KiCad's 1.96 M (2.6×) and 199 tool calls to 74. On held-out tasks it uses 1.07 M to 0.42 M (2.6×) and 56 calls to 21. Kelvin wins on tokens only in task 8 (plugin). Its wall time on dev tasks is half of KiCad's (1,136 s against 2,242 s, under load).

Why Kelvin spends more tokens: the KiCad agent writes one `pcbnew` script and runs it, in 3 to 17 calls. The Kelvin agent works in many small MCP turns, and each turn re-reads the whole context (about 5 k tokens of it are MCP schema). It also loses turns to wrong units (`execute` takes nm, `edit` takes mm), wrong ids, weak search results, and a missing pair router (task 6: 1.73 M tokens, an A* router written in Python).

## run2: refined Kelvin on the held-out tasks (2026-12-05)

Commit `a19119978` changes only what the dev-task transcripts showed: search ranking and shell-command entries, `execute` error hints for units and ids, a note when save upgrades an old schematic, the default stitching via size, and part extents in `find`. Run2 repeats the Kelvin arm on held-out tasks 9 to 12; the KiCad arm did not change, so run1's KiCad numbers are its baseline.

| Held-out 9 to 12 | Pass | Tokens | Tool calls | Cost USD |
| --- | --- | --- | --- | --- |
| Kelvin, before (run1) | 4/4 | 1,065,029 | 56 | 0.62 |
| Kelvin, after (run2) | 4/4 | 849,129 | 52 | 0.64 |
| KiCad (run1) | 4/4 | 416,313 | 21 | 0.46 |

Tokens fell 20% (2.6× KiCad's count before, 2.0× after); task 11 fell from 510 k to 366 k and task 12 from 209 k to 135 k, while 9 rose 6% and 10 fell 5%. These are single runs, so the change per task is within run-to-run noise; the three-repeat runs of the benchmark phase decide it. In the transcripts the new replies fired: the `mm()` and UUID hints in task 11 and the `upgraded` save note in tasks 9, 10 and 11.

<!-- bench-ax tables -->
## run1

Model claude-sonnet-5-5, Claude Code 2.1.336.

| Arm | Pass, all | Pass, dev 1-8 | Pass, held-out 9-12 | Tokens, median | Tokens, total | Tool calls, total | Wall s, total | Cost USD |
|---|---|---|---|---|---|---|---|---|
| kelvin | 12/12 | 8/8 | 4/4 | 410787 | 6186867 | 255 | 1291 | 3.49 |
| kicad | 12/12 | 8/8 | 4/4 | 129820 | 2381013 | 95 | 2393 | 2.30 |

| # | Task | Arm | Pass | Tokens | Tool calls (MCP) | Wall s | Cost USD | Host | Failed checks |
|---|---|---|---|---|---|---|---|---|---|
| 1 | decoupling capacitor: add, place, route | kelvin | pass | 618423 | 29 (25) | 98 | 0.36 | windows-pc |  |
| 1 | decoupling capacitor: add, place, route | kicad | pass | 127248 | 8 (0) | 216 | 0.13 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kelvin | pass | 325522 | 17 (16) | 32 | 0.18 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kicad | pass | 132391 | 6 (0) | 37 | 0.12 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kelvin | pass | 496052 | 32 (30) | 44 | 0.22 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kicad | pass | 110124 | 6 (0) | 63 | 0.13 | windows-pc |  |
| 4 | perimeter GND stitching vias | kelvin | pass | 1018224 | 34 (28) | 220 | 0.54 | windows-pc |  |
| 4 | perimeter GND stitching vias | kicad | pass | 364720 | 14 (0) | 1010 | 0.32 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kelvin | pass | 127045 | 9 (7) | 29 | 0.09 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kicad | pass | 40136 | 3 (0) | 31 | 0.03 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kelvin | pass | 1734821 | 41 (22) | 589 | 0.96 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kicad | pass | 692999 | 17 (0) | 456 | 0.62 | windows-pc |  |
| 7 | export a verified fab package | kelvin | pass | 626206 | 23 (11) | 85 | 0.41 | windows-pc |  |
| 7 | export a verified fab package | kicad | pass | 298216 | 9 (0) | 125 | 0.32 | windows-pc |  |
| 8 | author, test and run a plugin | kelvin | pass | 175545 | 14 (9) | 39 | 0.12 | windows-pc |  |
| 8 | author, test and run a plugin | kicad | pass | 198866 | 11 (0) | 304 | 0.16 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kelvin | pass | 186996 | 11 (9) | 26 | 0.13 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kicad | pass | 106370 | 6 (0) | 48 | 0.11 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kelvin | pass | 158810 | 10 (9) | 20 | 0.10 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kicad | pass | 78061 | 4 (0) | 34 | 0.09 | windows-pc |  |
| 11 | replicate a channel's placement | kelvin | pass | 510064 | 22 (22) | 58 | 0.23 | windows-pc |  |
| 11 | replicate a channel's placement | kicad | pass | 97002 | 4 (0) | 31 | 0.13 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kelvin | pass | 209159 | 13 (5) | 50 | 0.15 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kicad | pass | 134880 | 7 (0) | 37 | 0.13 | windows-pc |  |

## run2-refined-kelvin-held-out

Model claude-sonnet-5-5, Claude Code 2.1.336.

| Arm | Pass, all | Pass, dev 1-8 | Pass, held-out 9-12 | Tokens, median | Tokens, total | Tool calls, total | Wall s, total | Cost USD |
|---|---|---|---|---|---|---|---|---|
| kelvin | 4/4 | 0/0 | 4/4 | 173800 | 849129 | 52 | 138 | 0.64 |

| # | Task | Arm | Pass | Tokens | Tool calls (MCP) | Wall s | Cost USD | Host | Failed checks |
|---|---|---|---|---|---|---|---|---|---|
| 9 | re-annotate a sheet, update the board | kelvin | pass | 197365 | 9 (8) | 27 | 0.18 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kelvin | pass | 150235 | 14 (12) | 28 | 0.11 | windows-pc |  |
| 11 | replicate a channel's placement | kelvin | pass | 366416 | 19 (17) | 52 | 0.23 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kelvin | pass | 135113 | 10 (4) | 31 | 0.12 | windows-pc |  |

<!-- end of bench-ax tables -->
