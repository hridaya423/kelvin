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

## Methodology change (2026-12-08, lane `ax-eff`)

The Kelvin arm runs Kelvin as a user installs it, and the prompt carries no workflow. Runs from here on do not compare one to one with the runs above; the KiCad arm is unchanged.

| | Before | Now |
| --- | --- | --- |
| Kelvin tool note in the prompt | "Use it through the `kelvin` MCP tools (`open` the project first; ...)" | Names the tools only, as KiCad's note does (`88b77607f`) |
| MCP registration | written by the harness | written by `kelvin ax setup --install claude-code` into `<run>/client/.claude` (`CLAUDE_CONFIG_DIR`), then passed with `--strict-mcp-config` |
| Skill | none | Kelvin's own `SKILL.md` and `kelvin.d.ts` from the same installer, added with `--add-dir <run>/client`; `Skill` is in the built-in tools |
| Claude settings | `--setting-sources ""`, `--disable-slash-commands` | `--setting-sources project` (the run folder has none), `CLAUDE_CODE_DISABLE_BUNDLED_SKILLS=1`; the machine user's settings and skills stay out. The agent lists four skills: `kelvin`, and Claude Code's own `design`, `doctor` and `plugin-authoring` |

The login stays in the machine's default Claude folder; no credential is copied.

## ax-eff final: Kelvin arm, three repeats (2026-12-08)

Kelvin is a release build of `2b8ff1030` (`C:/kelvin-build/tmp-v02-bench/bin/axeff8r`; runs `axeff8-r1..r3`), `claude-sonnet-5-5`, Claude Code 2.1.337. The KiCad column is the baseline of `release-0.2.0.md` (same model and Claude Code version, same day), not run again; its Kelvin column is the "before". The Kelvin arm differs from the baseline's as the methodology section above says. All 36 runs read the shared prompt from a warm cache; they ran four at a time, so wall times are not given.

| | Kelvin before | Kelvin now | KiCad | Now / KiCad | Target |
| --- | ---: | ---: | ---: | ---: | ---: |
| Passed | 34 of 36 | 35 of 36 | 36 of 36 | | 36 of 36 |
| Cost-weighted, dev 1 to 8 | 986,250 | 314,150 | 823,450 | **0.38** | 0.5 |
| Cost-weighted, held out 9 to 12 | 184,800 | 143,950 | 225,700 | **0.64** | 0.5 |
| Cost-weighted, all 12 | 1,168,950 | 458,100 | 1,044,650 | **0.44** | |
| Tool calls, all 12 | 191 | 70 | 90 | 0.78 | at most 1.0 |

Totals are the median of the three per-repeat totals, as in `release-0.2.0.md`. Per repeat: dev 0.38, 0.36, 0.48; held out 0.64, 0.56, 0.71. Summing the per-task medians instead gives dev 0.37 (300,500 / 816,750) and held out 0.73 (147,700 / 202,700). Tool calls by set: dev 48 against 67 summed per task, held out 22 against 19.

| # | Kelvin, per repeat | Median | KiCad | Median / KiCad | Calls per repeat | KiCad calls | Pass |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| 1 | 54,050 / 31,550 / 38,850 | 38,850 | 42,000 | 0.93 | 9 / 4 / 6 | 4 | 3/3 |
| 2 | 37,450 / 42,050 / 37,500 | 37,500 | 71,700 | 0.52 | 6 / 6 / 6 | 5 | 3/3 |
| 3 | 28,100 / 28,300 / 29,350 | 28,300 | 42,550 | 0.67 | 4 / 3 / 4 | 6 | 3/3 |
| 4 | 50,650 / 46,500 / 42,000 | 46,500 | 137,650 | 0.34 | 10 / 9 / 6 | 12 | 3/3 |
| 5 | 12,850 / 14,600 / 12,750 | 12,850 | 20,500 | 0.63 | 2 / 2 / 2 | 3 | 3/3 |
| 6 | 38,800 / 46,350 / 142,000 | 46,350 | 287,800 | 0.16 | 5 / 7 / 19 | 17 | 3/3 |
| 7 | 59,500 / 56,150 / 54,750 | 56,150 | 136,300 | 0.41 | 6 / 5 / 4 | 9 | 3/3 |
| 8 | 32,750 / 34,000 / 37,400 | 34,000 | 78,250 | 0.43 | 6 / 6 / 8 | 11 | 3/3 |
| 9 (held out) | 44,750 / 31,300 / 50,650 | 44,750 | 42,100 | 1.06 | 5 / 4 / 8 | 4 | 2/3 |
| 10 (held out) | 38,150 / 34,050 / 40,550 | 38,150 | 41,300 | 0.92 | 8 / 6 / 8 | 3 | 3/3 |
| 11 (held out) | 36,500 / 40,300 / 44,150 | 40,300 | 60,550 | 0.67 | 5 / 5 / 5 | 4 | 3/3 |
| 12 (held out) | 24,550 / 21,400 / 24,500 | 24,500 | 58,750 | 0.42 | 4 / 3 / 4 | 8 | 3/3 |

The lane that tuned Kelvin read no held-out transcript. Earlier single passes had two held-out failures (task 12, the studio 3D picture; since fixed), which the orchestrator read and passed on in generic terms. Task 9's one failure here (repeat 1) is not yet explained. Calibration passes are in `docs/progress/v02-ax-eff.md`.

### Addendum 2026-12-08: tasks 6 and 9 again, on `v02` `e5abe24fd`

Release build (`bin/axeff9r`, runs `axeff9-r1..r3`), Kelvin arm, same harness, model and Claude Code version, warm cache, KiCad baseline unchanged. Two fixes since `2b8ff1030` bear on these tasks: autorouted vias stay out of the courtyard of a footprint with edge-connector contacts, and `find` gives symbol rows `x` and `y` by default. **Task 9 is no longer unseen:** the second fix came from reading its failed run in repeat 1 (a sort by an undefined `x` renumbered nothing).

| # | Per repeat | Median | KiCad | Median / KiCad | Calls per repeat | Pass | Before (median, pass) |
| --- | --- | ---: | ---: | ---: | --- | --- | --- |
| 6 | 69,200 / 41,950 / 33,000 | 41,950 | 287,800 | 0.15 | 10 / 8 / 4 | 3/3 | 46,350, 3/3 |
| 9 (held out) | 42,300 / 42,700 / 36,000 | 42,300 | 42,100 | 1.00 | 6 / 6 / 5 | 3/3 | 44,750, 2/3 |

No task 6 run undid the autoroute or routed by hand.

Totals with these six runs in place of the old ones. **They mix two binaries:** the other ten tasks were not run again.

| | Kelvin | KiCad | Ratio | Sum of per-task medians |
| --- | ---: | ---: | ---: | --- |
| Passed | 36 of 36 | 36 of 36 | | |
| Dev 1 to 8 | 295,100 | 823,450 | 0.36 | 296,100 / 816,750 = 0.36 |
| Held out 9 to 12 | 141,500 | 225,700 | 0.63 | 145,250 / 202,700 = 0.72 |
| All 12 | 433,550 | 1,044,650 | 0.42 | 441,350 / 1,019,450 = 0.43 |
| Tool calls, all 12 | 63 | 90 | 0.70 | 69 / 86 |

Repeat totals pair each new run with the old repeat of the same number, which is arbitrary; the per-task column does not depend on it.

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

## run3 to run9: the save fix and the token plan, Kelvin arm (2026-12-05)

Each pass is one Kelvin-arm run of all 12 tasks with one more change in the binary, checked with the hardened checks; run1's KiCad arm is the baseline. Single runs under load: a change under about 15% is inside run-to-run noise (task 11 alone gave 510 k, 366 k and 422 k tokens on three identical runs).

| Pass | Binary adds | Dev pass | Dev cost-weighted | Dev calls | Held-out pass | Held-out cost-weighted | Held-out calls | Cost USD, all |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| run1 | (before) | 2/8 | 1,436,300 | 199 | 3/4 | 308,650 | 56 | 3.49 |
| run3 | save writes only changed documents; predefined stitching vias | 8/8 | 1,249,950 | 181 | 4/4 | 292,400 | 49 | 3.08 |
| run4 | compact `search` | 8/8 | 1,410,450 | 226 | 4/4 | 334,250 | 64 | 3.49 |
| run5 | `execute` results capped at 1 KB | 8/8 | 1,188,800 | 215 | 4/4 | 263,050 | 66 | 2.90 |
| run6 | `apply` takes mm and names | 8/8 | 1,153,750 | 214 | 4/4 | 289,700 | 65 | 2.89 |
| run7 | 10 tools, 2,458 schema tokens; a detailed hit per need | 8/8 | 1,330,150 | 208 | 4/4 | 270,950 | 67 | 3.20 |
| run8 | 800 px default renders | 8/8 | 1,233,100 | 191 | 4/4 | 248,600 | 54 | 2.96 |
| run9 | one-script note in `execute` | 8/8 | 1,214,950 | 183 | 4/4 | 270,700 | 70 | 2.97 |
| KiCad (run1) | | 8/8 | 918,750 | 74 | 4/4 | 229,000 | 21 | 2.30 |

Kelvin passes every task in every pass from run3 on. Over the seven passes run3 to run9, its cost-weighted total is 1.26x to 1.53x KiCad's on dev tasks (median 1.34x; run1: 1.56x) and 1.09x to 1.46x on held-out tasks (median 1.18x; run1: 1.35x). The KiCad side is one run (run1), and its task 11 alone varied 1.83x between two runs, so these ratios carry that error too. run1 differs from run3 by three changes at once (the save fix, the stitching via size, and the refinements of `a19119978`), so the run1 to run3 step is not one change's effect, and the six token items together are not separable from noise in single runs. run10 (2026-12-05, after the final critic's fixes and four more levers: `board.route_diff_pair`, `place_footprint` with reference, value, nets and side, compacted `execute` results, a 1,000 px render cap) passes 12 of 12 under the hardened checks of I1, at 1.16x KiCad on dev (1,067,350 against 918,750) and 1.11x on held-out (255,000 against 229,000). That is one run under load: below the run3-run9 range, but a single pass cannot separate the levers from run-to-run noise (one task varied 5.3x against 2.4x between identical runs). The comparison that counts is three repeats per arm on cleaned machines after the code phase.

What the items changed, measured without an agent: `search` replies on the 48 recorded searches 226 KB -> 69 KB; the schema on every call 4,249 -> 2,463 tokens. In the transcripts, the context re-read on every call (system prompt plus tools) fell 15% (2.07 M -> 1.77 M over all 12 tasks, run5 against run9), and `search` results fell from 0.86 M (run1, dev) to about 0.3 M. Three things kept the totals from falling further:

- Agents read the 1 KB-capped results back through `Bash` (`python -c "json.load(...)"` on the result file), so part of the `execute` cost moved to `Bash` (0.58 M -> 0.78 M).
- Agents set `size` on 15 of 16 renders (1,200 to 3,000 px), so the 800 px default rarely applies.
- Task 6 has no pair router: the agent still writes one in Python (1.0 M to 1.5 M tokens on that task in every pass). Task 4 swings between 0.8 M and 1.5 M on the agent's choice of strategy.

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

## run3-save-fixes

Model claude-sonnet-5-5, Claude Code 2.1.336.

| Arm | Pass, all | Pass, dev 1-8 | Pass, held-out 9-12 | Tokens, median | Tokens, total | Fresh input | Cache read | Output | Cost-weighted | Tool calls, total | Wall s, total | Cost USD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| kelvin | 12/12 | 8/8 | 4/4 | 286385 | 4876977 | 448115 | 4335304 | 93558 | 1542350 | 230 | 1398 | 3.08 |

| # | Task | Arm | Pass | Tokens | Fresh input | Cache read | Output | Cost-weighted | Tool calls (MCP) | Wall s | Cost USD | Host | Failed checks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | decoupling capacitor: add, place, route | kelvin | pass | 658013 | 54813 | 595709 | 7491 | 173650 | 22 (21) | 60 | 0.35 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kelvin | pass | 305043 | 36378 | 265307 | 3358 | 99700 | 16 (16) | 31 | 0.20 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kelvin | pass | 267727 | 28107 | 236124 | 3496 | 82250 | 21 (18) | 49 | 0.16 | windows-pc |  |
| 4 | perimeter GND stitching vias | kelvin | pass | 481906 | 36679 | 432362 | 12865 | 156100 | 31 (30) | 104 | 0.31 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kelvin | pass | 142900 | 9415 | 130473 | 3012 | 36450 | 8 (6) | 24 | 0.07 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kelvin | pass | 1318889 | 78562 | 1206516 | 33811 | 383400 | 37 (25) | 868 | 0.77 | windows-pc |  |
| 7 | export a verified fab package | kelvin | pass | 444641 | 75694 | 361287 | 7660 | 204650 | 15 (5) | 59 | 0.41 | windows-pc |  |
| 8 | author, test and run a plugin | kelvin | pass | 431598 | 29946 | 394199 | 7453 | 113750 | 31 (20) | 82 | 0.23 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kelvin | pass | 258528 | 27939 | 226404 | 4185 | 85050 | 13 (12) | 33 | 0.17 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kelvin | pass | 175832 | 21840 | 150928 | 3064 | 63450 | 14 (12) | 27 | 0.13 | windows-pc |  |
| 11 | replicate a channel's placement | kelvin | pass | 222726 | 21375 | 197387 | 3964 | 69350 | 10 (9) | 34 | 0.14 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kelvin | pass | 169174 | 27367 | 138608 | 3199 | 74550 | 12 (3) | 27 | 0.15 | windows-pc |  |

## run9-token-plan

Model claude-sonnet-5-5, Claude Code 2.1.336.

| Arm | Pass, all | Pass, dev 1-8 | Pass, held-out 9-12 | Tokens, median | Tokens, total | Fresh input | Cache read | Output | Cost-weighted | Tool calls, total | Wall s, total | Cost USD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| kelvin | 12/12 | 8/8 | 4/4 | 254887 | 4889683 | 373804 | 4404801 | 111078 | 1485650 | 253 | 1139 | 2.97 |

| # | Task | Arm | Pass | Tokens | Fresh input | Cache read | Output | Cost-weighted | Tool calls (MCP) | Wall s | Cost USD | Host | Failed checks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | decoupling capacitor: add, place, route | kelvin | pass | 480256 | 41811 | 429748 | 8697 | 145350 | 31 (28) | 68 | 0.29 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kelvin | pass | 243788 | 22727 | 217512 | 3549 | 70950 | 13 (11) | 31 | 0.14 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kelvin | pass | 183957 | 14178 | 166567 | 3212 | 49500 | 17 (13) | 32 | 0.10 | windows-pc |  |
| 4 | perimeter GND stitching vias | kelvin | pass | 1127728 | 64279 | 1035778 | 27671 | 315500 | 42 (39) | 334 | 0.63 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kelvin | pass | 130740 | 9841 | 117603 | 3296 | 39000 | 9 (7) | 26 | 0.08 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kelvin | pass | 1234611 | 78889 | 1121205 | 34517 | 383300 | 35 (21) | 309 | 0.77 | windows-pc |  |
| 7 | export a verified fab package | kelvin | pass | 314249 | 41148 | 264791 | 8310 | 133950 | 17 (7) | 61 | 0.27 | windows-pc |  |
| 8 | author, test and run a plugin | kelvin | pass | 219753 | 23071 | 191730 | 4952 | 77400 | 19 (12) | 43 | 0.15 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kelvin | pass | 265986 | 17147 | 243821 | 5018 | 68500 | 21 (19) | 42 | 0.14 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kelvin | pass | 287840 | 18193 | 266088 | 3559 | 64400 | 19 (18) | 32 | 0.13 | windows-pc |  |
| 11 | replicate a channel's placement | kelvin | pass | 219571 | 18314 | 196282 | 4975 | 68200 | 18 (16) | 43 | 0.14 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kelvin | pass | 181204 | 24206 | 153676 | 3322 | 69600 | 12 (4) | 118 | 0.14 | windows-pc |  |

<!-- end of bench-ax tables -->
