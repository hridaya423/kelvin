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

<!-- bench-ax tables -->
<!-- end of bench-ax tables -->
