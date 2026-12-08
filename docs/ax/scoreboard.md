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

## ax-eff, one repeat per task, Kelvin arm (2026-12-08)

Not the final scoreboard: one repeat, two binaries, and the three repeats have not run. The KiCad column is the per-task median of the three repeats in `release-0.2.0.md`; that arm did not run again. Binaries on the PC under `C:/kelvin-build/tmp-v02-bench/bin/`: `axeff4` (source `ceaa10439`, pass `axeff4-full`, all 12 tasks) and `axeff5` (source `b62bcfa56`, pass `axeff5-check`, tasks 2, 7, 9 to 12). Cost-weighted tokens, thousands. `*` marks a run that started with a cold prompt cache, which adds about 17 k.

| Task | `axeff4` | `axeff5` | KiCad | `axeff4` / KiCad | `axeff5` / KiCad | Latest calls | KiCad calls |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 65.9* | | 42.0 | 1.57 | | 8 | 4 |
| 2 | 48.2 | 54.1* | 71.7 | 0.67 | 0.75 | 7 | 5 |
| 3 | 28.5 | | 42.6 | 0.67 | | 4 | 6 |
| 4 | 33.4 | | 137.7 | 0.24 | | 5 | 12 |
| 5 | 12.3 | | 20.5 | 0.60 | | 2 | 3 |
| 6 | 343.0 | | 287.8 | 1.19 | | 26 | 17 |
| 7 | 44.6 (fail) | 50.8 | 136.3 | 0.33 | 0.37 | 4 | 9 |
| 8 | 30.7 | | 78.3 | 0.39 | | 6 | 11 |
| 9 (held out) | 36.5 | 52.3* | 42.1 | 0.87 | 1.24 | 5 | 4 |
| 10 (held out) | 42.6 | 45.2 | 41.3 | 1.03 | 1.09 | 8 | 3 |
| 11 (held out) | 40.4 | 54.6* | 60.6 | 0.67 | 0.90 | 6 | 4 |
| 12 (held out) | 17.7 (fail) | 18.9 | 58.8 | 0.30 | 0.32 | 3 | 8 |

| | Dev 1 to 8 | Held out 9 to 12 | Passed |
| --- | ---: | ---: | --- |
| `axeff4-full` | 606.6 k, 0.74x | 137.2 k, 0.61x | 10/12 (7 and 12 failed) |
| latest run of each task | 618.5 k, 0.75x | 170.9 k, 0.76x (two cold starts) | 12/12, over two binaries |
| KiCad, as `release-0.2.0.md` totals it (median of repeat totals) | 823.5 k | 225.7 k | |

The ratios in the second table divide by the totals of `release-0.2.0.md`. The per-task medians add up to 816.8 k (dev) and 202.7 k (held out); against that held-out sum `axeff4` is 0.68x and the latest runs 0.84x. Tool calls of the latest runs: 84 (62 dev, 22 held out) against 86 summed per task (90 in the release totals). Held-out transcripts were not read by the lane; the orchestrator read task 12's failed run and passed on the defect in generic terms.

### Warm pass `axeff6-warm` (source `13a3b7a45`, one repeat, task 6 not run)

One short run went first, so every run read the shared prompt from the cache. 11/11 passed.

| Task | 1 | 2 | 3 | 4 | 5 | 7 | 8 | 9 | 10 | 11 | 12 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Cost-weighted, k | 35.0 | 38.2 | 31.4 | 55.9 | 12.3 | 47.8 | 29.2 | 34.1 | 27.1 | 42.1 | 20.8 |
| / KiCad | 0.83 | 0.53 | 0.74 | 0.41 | 0.60 | 0.35 | 0.37 | 0.81 | 0.66 | 0.70 | 0.35 |
| Calls (KiCad) | 5 (4) | 4 (5) | 5 (6) | 11 (12) | 2 (3) | 4 (9) | 5 (11) | 4 (4) | 4 (3) | 5 (4) | 3 (8) |

| | Kelvin | KiCad | Ratio |
| --- | ---: | ---: | ---: |
| Dev without task 6 | 249.6 k, 36 calls | 529.0 k, 50 calls | 0.47 |
| Dev with task 6 from `axeff4` | 592.6 k | 823.5 k | 0.72 |
| Held out 9 to 12 | 124.1 k, 16 calls | 225.7 k, 19 calls | 0.55 (0.61 against the 202.7 k sum of per-task medians) |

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
