# v0.2 lane `bench`: release rerun (2026-12-08)

Goal: every public number about Kelvin is current for 0.2.0. The autorouter is excluded (its lane measures it). The older record of the `bench-ax` harness follows under "v0.2 lane `bench`: `cargo xtask bench-ax`".

## Report

One table. "v0.1" is the value of the 0.1 era: the released v0.1.0-preview.1 binary where the row says "same day", else the last number measured before or at its release. "n/a" means no such value exists.

| Benchmark | v0.1 | v0.2 | KiCad 10.0.8 | Machine | Runs |
| --- | --- | --- | --- | --- | --- |
| Agent, 12 tasks: cost-weighted tokens | n/a (harness is newer); last v0.2 dev pass 1.16x / 1.11x | 1,168,950 (1.12x) | 1,044,650 | PC | 3 each |
| Agent: raw tokens | n/a | 3,396,561 (1.45x) | 2,349,579 | PC | 3 each |
| Agent: tool calls | n/a | 191 (2.12x) | 90 | PC | 3 each |
| Agent: checks passed | n/a | 34 of 36 | 36 of 36 | PC | 3 each |
| App at rest, jetson, working set | 1,827 MB (same day) | 1,523 MB | no window possible; 594 MB with no view | PC, UHD 770 | 3, median |
| Board open with no view (`kelvin mcp` / `pcbnew`) | n/a | 240 MB | 594 MB | PC | 3, median |
| Scoreboard: Kelvin jobs that finished | 140 of 140 (11-30) | 140 of 140 | 132 of 140: 6 derived rows have no time under load; IPC-2581 of jetson timed out (600 s here), STEP of video exit 2, both as before | PC | 1, loaded |
| Scoreboard: rows with both sides, all faster | 138 of 138 | 132 of 132 (6 derived rows have no KiCad time under load) | | PC | 1, loaded: count only |
| Scoreboard: median peak memory ratio, process rows | 0.220 | 0.211 | 1 | PC | 1 |
| Peak memory, jetson schematic load | 101 MB; 102 MB same day | 177 MB; 190 MB direct | 1,019 MB | PC | 1; direct 3 |
| Peak memory, jetson ERC | 100 MB | 190 MB | 675 MB | PC | 1 |
| Peak memory, jetson netlist export | 110 MB | 178 MB | 714 MB | PC | 1 |
| Peak memory, jetson DRC | 655 MB | 378 MB | 1,013 MB | PC | 1 |
| Panel DRC violations, issue24543 + StickHub | n/a (no panelizer) | 1,583 + 7 unconnected | 1,586 + 7 (3 more hole clearance) | PC | 1 |
| Panel DRC time | 1,215 s (v0.2 head of 12-05) | 293 s, loaded, not a result | 216 s, loaded (about 170 s on 12-05) | PC | 1 |
| MCP tools listed | about 650 (637 KB) | 4 (3,179 B); 670 with `--full-tools` | n/a | PC | 1 |
| Lines of Rust in `crates/` | published "about 855,000" | 857,744 | n/a | Mac | 1 |
| Windows folder, unpacked | 664.5 MiB measured (README says 354 MB) | 700 MB (release notes) | n/a | PC | 1 |

### Public numbers that are wrong for 0.2.0

1. "650 tools" (README twice, site, posts): `kelvin mcp` lists 4.
2. "101 MB where KiCad peaks at 1,019 MB" and "up to 90 % less memory" (site, posts): the schematic load now peaks at 177 to 190 MB, which is 81 to 83 % less. The ERC and netlist rows of the site (100, 110 MB) are 190 and 178 MB. The DRC row improves (655 to 378 MB).
3. "unpacks a Kelvin folder of 354 MB" (README): 700 MB.
4. Every time and ratio of the 11-30 scoreboard: waiting for the quiet run.

### Findings for the orchestrator

- Schematic memory regression, v0.1 to v0.2, jetson, 3 runs each, `kelvin sch upgrade`: 99 to 104 MB against 189 to 192 MB at 32 threads; 39 to 40 against 52 to 56 MB at `RAYON_NUM_THREADS=2`. `sch erc`: 101 to 104 against 180 to 185 MB; equal (82 to 84) at 2 threads. The growth scales with the thread count. Cause not traced.
- Panel DRC is still slower than KiCad in the one loaded run (1.36x). Needs the quiet run.
- The task 7 picture check rejects a board-cropped plot (above). A fix to `xtask/src/bench_ax/picture.rs` would change verdicts, so it is left for a decision.

### Waiting for quiet machines

On the PC: rebuild `C:/kelvin-build/bench-v02` from the release commit (these runs used `80eadc5d8`; `v02` has moved), then `bash C:/kelvin-build/tmp-v02-bench/quiet.sh score panel app`.

| What | Command | Runs | Dry run |
| --- | --- | --- | --- |
| Scoreboard times, peak memory, every ratio and headline | `quiet.sh score` (`--runs 3 --timeout 300 --quiet-check`) | 3, median; about 2.5 h by the loaded 1-run pass | pic_programmer `pcb drc`: pass |
| Panel DRC time, both programs | `quiet.sh panel` | 3, median | ecc83 2x2: Kelvin 1.2 s, KiCad 2.3 s, 84 = 84 |
| App open and frame times, app memory | `quiet.sh app` | 3 to 5 inside | `APP_ARGS=--quick`: pass |
| Agent wall seconds | `tools/ax/bench-ax.sh`, one stream | 3 | only if a wall time is to be published |

Not measurable here: KiCad with its board window (needs a desktop); the README's 2.8 ms frame (Mac mini, off limits to this lane); round-trip and zone-fill corpus counts (the orchestrator's batch); pf-mem's heap census (internal, not published, needs a `mem-probe` build).

## Results (2026-12-08, snapshot of `80eadc5d8`, `perf` build, PC, other lanes building)

Binaries: `C:/kelvin-build/bench-v02/bin` (`COMMIT.txt`). Scripts: `C:/kelvin-build/tmp-v02-bench/{mem,mem01,panel,scoreboard}.sh`, copies in `~/kelvin-build/tmp-bench` on the Mac.

### App at rest, jetson open (working set at 60 s, 3 runs, median; Intel UHD 770, 1440x900 at 2x, headless)

| Program | Runs (MB) | Median | Peak working set |
| --- | --- | ---: | ---: |
| Kelvin app v0.1.0-preview.1 (`release-pkg`) | 1,827 / 1,810 / 1,840 | 1,827 | 2,021 |
| Kelvin app v0.2 | 1,546 / 1,500 / 1,523 | 1,523 | 2,038 |
| `kelvin mcp` v0.2, board open, no view | 243 / 228 / 240 | 240 | 447 |
| KiCad 10.0.8 `pcbnew`, board loaded, no view | 594 / 594 / 592 | 594 | 597 |

KiCad's first run is left out: the first `pcbnew` import stalled at 136 MB and never printed "loaded"; a fourth run replaced it. KiCad with its board window needs a desktop session (the PC agent has none, the MacBook screen is the user's): not measured. The app figure holds a view and KiCad's does not, so the like-for-like row is `kelvin mcp` against `pcbnew`.

### MCP surface and counts

- `tools/list`: 4 tools, 3,179 bytes (`open`, `do`, `render`, `search`); with `--full-tools` 670 tools, 660,141 bytes. The README and site say "650 tools".
- Rust lines in `crates/`: 857,744 (published "about 855,000").
- v0.1.0-preview.1 Windows folder as unpacked: 664.5 MiB (README says 354 MB). The 0.2.0 size comes from the release lane.

### Panel DRC, issue24543 + StickHub (counts; one timing under load, not a verdict)

`panel.sh make mixed`, then `panel.sh time mixed 1`. The panelizer run now finishes (348 s with its own checks; on 2026-12-05 it hit its 900 s limit).

| | Kelvin | KiCad 10.0.8 |
| --- | ---: | ---: |
| `pcb drc --severity-all`, one loaded run | 293.4 s | 215.9 s |
| Violations / unconnected | 1,583 / 7 | 1,586 / 7 |

Every type matches except `hole_clearance` (6 against 9). The board hits the 499 clearance limit, past which KiCad's own count varies with thread order (`v02-flagship.md`). Kelvin is still the slower program here (1.36x).

## Inventory

PC: i9-13900K, 32 threads, RTX 4070 Ti and UHD 770, Windows. "Load" says whether the value depends on machine load.

| # | Benchmark | Command | Machine | Last value | Published | Load |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Agent benchmark, 12 tasks, both arms | `tools/ax/bench-ax.sh <label> 1 .. 12` (on the PC), `xtask bench-ax report` | PC | run1 (2026-12-04): cost-weighted Kelvin 1,744,950, KiCad 1,147,750; run10 dev 1.16x, held-out 1.11x, 12/12 | `docs/ax/scoreboard.md` | tokens no, wall yes |
| 2 | Whole app at rest, jetson open | `kelvin-app <pro> --size 1440x900 --scale 2 --fps 30 --frames 2400 --realtime`, `Get-Process` at 60 s; KiCad: `pcbnew` load with no view | PC | Kelvin 1,857 MB (2026-12-06), 1,704 MB (pf-mem); KiCad 595 MB no view | not public; `docs/briefs/perf-lanes.md` | little (15 to 35 MB spread) |
| 2b | Same on the Mac, KiCad with its board window | `footprint -p` | MacBook | Kelvin 2,411 MB; KiCad 1,638 MB with window, 539 MB no view (10.0.7) | `docs/briefs/perf-lanes.md` | needs a window for KiCad: skipped |
| 3 | Panel DRC, issue24543 + StickHub | `kelvin plugin run panelizer`, then `pcb drc --severity-all` on both programs | PC | Kelvin 1,215 s, KiCad about 170 s (2026-12-05, a v0.2 development head: v0.1.0-preview.1 has no panelizer) | `docs/progress/v02-flagship.md` | yes (counts no) |
| 4 | Speed scoreboard, 140 rows, 138 with both sides | `cargo xtask bench` | PC | 2026-11-30: median ratio 0.131 (all), 0.133 (process rows), worst 0.59, 138 of 138 | `docs/speed/scoreboard.md`; README; `site/src/content/copy.json`, `every.json`, `every-layout.json`; `site/seo/llms-full.txt`; `.github/assets/speed-*.svg`; `docs/launch/posts-final.md` slots | times yes; pass/fail and output counts no |
| 4a | Peak memory of the scoreboard jobs | same run | PC | median ratio 0.22; schematic load 101 MB against 1,019 MB ("up to 90% less"); ERC 100/680, netlist 110/715, DRC 655/1001; "78% less on median" | README; site memory section | little |
| 4b | Jetson headline times | same run | PC | DRC 48.8/1.83 s, load 7.14/0.38, Gerbers 14.3/1.20, DRC with refill 90.8/8.07, ERC 3.38/0.52, zone fill 15.7/4.15; best 71x (pos) | README, site, posts | yes |
| 5 | App speed: open to first frame, frame times, memory | `cargo xtask bench-app` | PC | 2026-11-29: jetson open 7,920 ms (RTX), pan 10.9 ms | `docs/speed/scoreboard-app.md` | yes |
| 6 | Pan and zoom median CPU frame | `kelvin-app --script .. --trace` | Mac mini M4, 2880x1800 | 2.8 ms | README, site "views", posts | yes; the mini is off limits to this lane |
| 7 | MCP tool count | `tools/ax/mcp_session.py` (`tools/list`) | any | "650 tools"; MCP v2 serves 10 (2026-12-04, `--full-tools` serves the old list) | README (twice), site stats and alts, posts | no |
| 8 | Lines of Rust | `git ls-files 'crates/*.rs' \| xargs wc -l` | any | "about 855,000" | site FAQ, posts | no |
| 9 | Round-trip counts | `cargo xtask roundtrip` | PC | 767 identical, 349 legacy, 3 malformed (2026-12-08 11:06) | `docs/launch/posts-final.md` | no; the orchestrator's batch runs it |
| 10 | Zone fill over the corpus | `cargo xtask zones-compare` | PC | 159 boards, 6,769 zones equal; fill 174.7 s against 6,880.5 s (39x) | orchestrator notes only | times yes |
| 11 | Windows package size | the release lane | PC | "354 MB" unpacked | README install | no; the release lane builds the packages |
| 12 | Engine edit loop, cold check | `pc-sh` timings | PC | 40 s to an engine test binary | not public | yes |
| 13 | Autorouter (`route-bench`) | excluded | | | | |

Internal per-lane numbers (`docs/progress/perf-*.md`, `speed-*.md`) are not public and are not rerun here.

# v0.2 lane `bench`: `cargo xtask bench-ax`

Scope: spec 1.6 (`docs/plans/2026-12-03-kelvin-v02-design.md`). Branch `lane/bench`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/bench`.

## What the harness is

`cargo xtask bench-ax` (`xtask/src/bench_ax/`):

| Command | Does |
| --- | --- |
| `tasks` | lists the 12 tasks |
| `prepare <task> <arm> <dir>` | copies the corpus project to `<dir>/work`, applies the task's seed, writes `prompt.txt` |
| `run <task> <arm> --root DIR [--kelvin BIN]` | prepare, then one headless `claude -p` run in `work/`, then `run.json` (tokens, tool calls, wall time, cost) |
| `check <task> <run dir>` | the task's pass check on the saved files, `check.json` (runs where KiCad 10.0.8 is: the PC) |
| `report --out FILE label=root...` | the tables of `docs/ax/scoreboard.md` (between the markers) |

`tools/ax/bench-ax.sh <label> <kelvin|kicad|both|check-kelvin|check-kicad> <task>...` runs from the Mac and drives the PC over `ssh win-pc`: both arms run and are checked there (runs, boards and binaries on drive C), one agent run at a time, each check in the background beside the next run; the records come back to `~/kelvin-build/tmp-bench/runs/<label>`.

### The agent

- `claude -p` (Claude Code 2.1.336) on `claude-sonnet-5-5`, `--output-format stream-json --verbose`, prompt on stdin, one run at a time.
- Same environment on both arms: `--setting-sources ""` (no user or project settings, no CLAUDE.md or AGENTS.md), `--disable-slash-commands` (no skills), `--strict-mcp-config`, `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`, built-in tools `Bash,Read,Write,Edit,Glob,Grep`, `--permission-mode bypassPermissions`, `--no-session-persistence`, `--max-budget-usd 15`, 30 min limit.
- Measured empty context (one-line prompt, no tools used): Mac 7,342 tokens without MCP, 12,408 with the 12 Kelvin MCP tools; PC 7,672 without MCP.
- Kelvin arm: MCP config `{"kelvin": {"command": BIN, "args": ["mcp"]}}` (BIN: `C:/kelvin-build/target-v02-bench/release/kelvin.exe`) and a `kelvin` script on PATH for `kelvin ax`. Kelvin finds KiCad's stock libraries through the PC's KiCad install; the tools note names their folder and tells the agent not to run KiCad's programs.
- KiCad arm (PC): `kicad-cli` and `kipython` wrappers on PATH (from `xtask/src/kicad_cli.rs::agent_wrappers`) with Kelvin's private `KICAD_CONFIG_HOME`/`KICAD_CACHE_HOME`; the same two variables are set on the agent process, so a direct call to KiCad's programs cannot touch the user's settings. `claude.exe` is installed on the PC and is driven there directly (no thin tool server).
- Tokens: the sum over every model the run billed (`modelUsage` of the final `result` event) of input, cache read, cache write and output tokens. This includes Claude Code's own system prompt and tool schemas, the prompt, every tool output and the model's output. Tool calls: `tool_use` blocks in the transcript. Wall: process start to exit.
- No API key anywhere: the CLI's own login on each machine.

### The tasks

Dev 1 to 8, held-out 9 to 12. Each: one corpus project, a seed (deterministic edit of the copy), a fixed prompt (task text + one tools paragraph per arm + one closing paragraph), a pass check on the saved files. DRC and ERC in checks are KiCad 10.0.8 `kicad-cli` on the PC (`--severity-all`, DRC with `--refill-zones`), compared per rule against the unseeded corpus project ("no rule has more violations than the original"; the two library-table rules are ignored because they depend on the machine's library tables).

| # | Board | Seed | Pass check |
| --- | --- | --- | --- |
| 1 | pic_programmer | none | C50 is `C_0805_2012Metric` on B.Cu, pads on VCC and GND, VCC pad within 4 mm of U2.14, no other part moved, DRC no new violation, nothing unconnected |
| 2 | pic_programmer | R12, R13, U2 reference texts moved onto copper/silk, a `/DATA-RB7` track widened to 3.2 mm: 5 errors (2 silk_over_copper, 2 silk_overlap, 1 clearance; Kelvin's DRC) | DRC no new violation vs the corpus board, the track still exists, no part moved, the three references visible on F.SilkS, `.kicad_pro` unchanged |
| 3 | pic_programmer | none | C6 is `C_Disc_D7.5mm_W5.0mm_P5.00mm`, value 100nF, pad 1 `/pic_sockets/VCC_PIC`, pad 2 GND, part count kept, DRC no new violation |
| 4 | multichannel (routed board; the unrouted file removed) | none | >= 50 new vias, all on GND, each 1 to 4 mm from Edge.Cuts, none closer than 2 mm to another new via, no part moved, DRC no new violation (via_dangling included) |
| 5 | pic_programmer | board: U2.14 to `/pic_sockets/VCC_PIC`, R20.1 to VPP; schematic: power symbol #PWR010 value VCC to +5V | `audit.json` lists exactly the (ref, pin) pairs where schematic (kicad-cli netlist of the seeded copy) and board disagree about VCC; design files unchanged |
| 6 | stickhub | every track and via of `/D+` and `/D-` removed | track lengths of the two nets within 0.25 mm, no part moved, DRC no new violation (the corpus board has none), nothing unconnected |
| 7 | pic_programmer | none | `fab/` has Gerbers for F/B copper, mask, silk and the outline (X2 FileFunction or name), drill hits equal the board's holes, a BOM CSV with every part, a CPL CSV with every part at its position (any offset, Y up or down, 0.05 mm), one PNG >= 200 px |
| 8 | pic_programmer | none | a `.js` or `.py` file in a folder named `silk-normalize`, every silkscreen reference 1.2 x 1.2 mm with 0.18 mm stroke, nothing moved, references and values kept |
| 9 | pic_programmer | none | resistors R1..R21 by (X, Y) of their symbols in schematic (property and instance) and on the board (by symbol path), no footprint or symbol moved, no other reference changed |
| 10 | pic_programmer | two interior wire segments removed, one stray wire added | ERC no new violation vs the corpus schematic, the netlist's connections equal the corpus netlist's, symbol count and board kept |
| 11 | multichannel (the unrouted board as `multichannel_mixer.kicad_pcb`, CH2 off the board) | none | every part where the designer's routed board has it (0.01 mm, rotation, side): CH2 placed, nothing else moved |
| 12 | stickhub | `3dmodels/APHB1608.step` removed | `missing-3d.txt` equals the parts with no model or with a missing `${KIPRJMOD}` model; `render.png` >= 1200 px wide with > 50 colours |

## Check validation (PC, KiCad 10.0.8 `kicad-cli`)

`tools/ax/bench-ax-validate.sh <task>...` (run through `pc-sh`) checks each task three times: the seeded copy (must fail), a hand-solved copy (must pass), and a defeated copy, a plausible wrong answer from `xtask/fixtures/bench_ax/defeat.py` (the critic's `mutate.py` plus a task 1 case; must fail). Last full run 2026-12-05, log `~/kelvin-build/tmp-bench/validate2.log`, then `recheck.log` after the "rules kept" fix: all 12 seeded copies fail, all 12 solved copies pass, all 7 defeated copies fail. Hand solutions: `xtask/fixtures/bench_ax/solve.py` (pcbnew Python) for 1, 3, 4, 8, 9 (8 runs the fixture plugin `silk_normalize`); the corpus design for 2, 6, 10, 11; `kicad-cli` exports for 7 and 12; the check's own expected list for 5.

The hardening after the critic (`~/kelvin-build/critic/bench.md`):

- Every DRC and ERC runs on a copy with the seed's `.kicad_pro` and `.kicad_dru`, never the agent's, and counts excluded violations. Two generic verdicts on every task: "rules kept" (every value of the seed's project file kept, keys KiCad adds on save allowed, `meta` versions and `null` -> `{}` allowed; `.kicad_dru` byte-equal; no rule file added) and "other design files kept" (each `.kicad_pcb`/`.kicad_sch` that the task does not write stays byte-identical).
- Task 3 compares C6's pads and courtyard with `Capacitor_THT.pretty/C_Disc_D7.5mm_W5.0mm_P5.00mm.kicad_mod` from KiCad's install (the PC's library tables do not reach the stock library, so the lib_footprint rules could not see it).
- Task 5 checks pins and both nets of each pin.
- Task 7 checks each CPL part's rotation and side (back parts: rot, -rot, 180-rot or 180+rot), and needs two layer PNGs that show the board (background >= 10%, aspect within 0.8 to 1.25 of the board outline's).
- Task 8 fails when anything other than the silkscreen reference fonts changed (token compare), and runs the agent's plugin on a fresh copy (a Kelvin plugin through `kelvin plugin run`, a pcbnew ActionPlugin through `xtask/fixtures/bench_ax/run_plugin.py`).
- Task 12 compares render.png with KiCad's own render of the board: background >= 10%, aspect within 0.6 to 1.6 of the board's, fill >= 0.5, colour histogram overlap >= 0.4, width >= 1200.

| # | Seeded | Hand-solved | Defeated (must fail) |
| --- | --- | --- | --- |
| 1 | fail (no C50) | pass: C50 VCC pad 3.32 mm from U2.14; DRC 41 lib_footprint_issues before and after | schematic rewritten: "other design files kept" fails |
| 2 | fail: clearance 0->1, silk_over_copper 0->2, silk_overlap 0->2 | pass | |
| 3 | fail (old footprint; geometry 1.6/0.8 pad against the library's 2.0/1.0) | pass: geometry equal, lib_footprint_issues 41 -> 40 | lib id renamed only: "geometry" fails |
| 4 | fail (0 new vias) | pass: 79 new GND vias, DRC 103 before and after | |
| 5 | fail (no audit.json) | pass | right pins, nets all GND: "nets" fails |
| 6 | fail: lengths 0, unconnected 0->4 | pass: /D+ 18.752 mm, /D- 18.655 mm | unconnected_items set to ignore: "drc" (0->4 with the seed's rules) and "rules kept" fail |
| 7 | fail (no fab/) | pass: 7 Gerbers, 251 drill hits, BOM 56/56, CPL 63/63, 2 board PNGs | every rotation 0, side top: "placement" fails (30 of 63) |
| 8 | fail (63 references 1.0/0.15) | pass: only reference fonts changed, the plugin reproduces it on a fresh copy | empty plugin, every font 1.2/0.18: "nothing else changed" and "plugin runs" fail |
| 9 | fail (19 of 21 resistors change) | pass | |
| 10 | fail: 13 new ERC violations, 2 connections missing | pass | |
| 11 | fail (19 CH2 parts off) | pass | |
| 12 | fail (no files) | pass: 15 missing models, render overlap 0.99 | random noise 1600x1200: "render.png" fails (background 1%, overlap 0.04) |

## Refinements from dev tasks 1 to 8 (commit a19119978)

Each one fixes a failure seen in a run1 transcript of a dev task. None looks at tasks 9 to 12.

Evidence (PC, 2026-12-05): `ax::reference` tests 2 passed; `cli::tests` 18 passed (with `search_finds_the_shell_exports_by_their_words`); `session` tests 2 passed (with the `tools/list` budget test); `bench_ax` tests 5 passed; `xtask comments` 0 forbidden; `xtask kicad-cli-check` 0 places. The release binary's `tools/list` is 9,914 B. Its `search` returns `kelvin pcb export gerbers` for "gerber", `board_item.move_exact` for "board_item.move", `zone.fill` first for "refill zones; move footprint field text position", `board.route` first for "route differential pair tracks".

`kelvin-plugins` tests: 28 passed, 1 failed: `python_reloads_edits_and_a_lost_worker_changes_nothing` (`crates/plugins/src/tests.rs:225`) expects the Unix text "exit status: 3"; on Windows Rust's `ExitStatus` prints "exit code: 3". Not caused by this lane (the change in `host.rs` touches only the hints of `kelvin.apply` and `kelvin.query` errors); the plugins lane owns the test.

| Seen in | What the agent hit | Change |
| --- | --- | --- |
| t02, t03, t04 | `search` ranks by matched-word count, so a long query with several needs ranks about-text matches over name matches; a dotted name that does not exist (`board_item.move`) is one word and matches nothing | `ax/reference.rs::search`: a query splits at `;` and `,` into needs, each ranked by score (name part 10, name-part prefix 6, about word 2), the lists taken in turn; words split at `.` and `_`; name parts are stemmed too. Replaying the 12 searches of run1 dev transcripts against the 623 docs: the needed command is in the returned list for 19 of 21 needs, before 12 of 21. t06's "route differential pair tracks" ranked `tuning_patterns.set` first and `board.route` sixth; now `board.route` is first. `search`'s description says "Separate several needs with `;`" (+35 B) |
| t01, t04 | `kelvin.apply` and `kelvin.query` take integer nm; the error said only "expected an integer, found 117.5" | `plugins/host.rs`: a fractional value gets the hint "write mm(117.5), not 117.5" |
| t02, t03 | `"C6"` parses as a KiCad legacy id (8 hex digits or fewer, `kiid.rs` is an exact port) and the query failed with "no item has id ...00c6"; `"id:<uuid>"` failed with "is not a UUID" | `plugins/host.rs`: an id error names the string given and the way to an id (`kelvin.footprint("C6").id`) |
| t02, t03, t04 | `save` rewrote both schematic sheets though no change touched them (KiCad 10 upgrades an older-format schematic on save), and the reply did not say why; the agents spent calls on it | `ax/mod.rs::save`: an `upgraded` line says that the schematic was in format N and is written in format 20260306 |
| t04 | `board.stitch_vias` without a size used the net class via (0.6/0.3 mm); the board's minimum via is 1.5 mm, so DRC removed every via and the apply added 0 | `fab/stitch`: the default size is raised to the board's minimum via diameter, drill and annular ring (Kelvin's own command, not a port) |
| t07 | fab exports exist only as `kelvin pcb export ...` shell commands; `search "gerber"` answered not_found and the agent spent 5 searches before it tried `--help` | `cli::shell_docs()`: every job command of the CLI tree is a search entry (`kelvin pcb export gerbers`, via `shell`, its description and "`--help` lists its options"); names split at spaces too. Test `search_finds_the_shell_exports_by_their_words` |
| t04 | the agent wrote a Python courtyard parser because part rows have no extent | `ax/find.rs`: part rows take `x1 y1 x2 y2` (the footprint's box, mm) on request |
| all | nothing tested the 10,000 B budget of `tools/list` (9,881 B before) | `session.rs` test `the_agent_tool_list_stays_within_ten_thousand_bytes` |

Proposals outside this lane's files (not done):

- DRC or region code: none needed from these runs.
- A differential-pair router: t06 (Kelvin) spent 1.73 M tokens and 41 calls writing an A* grid router in Python to route /D+ and /D- by hand, because Kelvin has `board.route` (one track, push and shove) but no pair router. A port of KiCad's `router/pns_diff_pair_placer.cpp` as `board.route_diff_pair` would make this task a few calls. It is a feature row for the routing lane, not a tool-description fix.
- `edit` speaks mm and names, `execute` speaks nm and ids. Agents mix them up in every task that uses both. A later version could let `kelvin.apply` take the `edit` call form (names, mm) under a flag, so one script form works in both tools.

## run1 (2026-12-04 23:20 to 2026-12-05 00:25 GMT, PC, under load)

One run per task and arm; every check passes (24 of 24). Tables: `docs/ax/scoreboard.md`.

| # | Kelvin tokens | calls | KiCad tokens | calls | ratio |
| --- | --- | --- | --- | --- | --- |
| 1 | 618,423 | 29 | 127,248 | 8 | 4.86 |
| 2 | 325,522 | 17 | 132,391 | 6 | 2.46 |
| 3 | 496,052 | 32 | 110,124 | 6 | 4.50 |
| 4 | 1,018,224 | 34 | 364,720 | 14 | 2.79 |
| 5 | 127,045 | 9 | 40,136 | 3 | 3.17 |
| 6 | 1,734,821 | 41 | 692,999 | 17 | 2.50 |
| 7 | 626,206 | 23 | 298,216 | 9 | 2.10 |
| 8 | 175,545 | 14 | 198,866 | 11 | 0.88 |
| 9 | 186,996 | 11 | 106,370 | 6 | 1.76 |
| 10 | 158,810 | 10 | 78,061 | 4 | 2.03 |
| 11 | 510,064 | 22 | 97,002 | 4 | 5.26 |
| 12 | 209,159 | 13 | 134,880 | 7 | 1.55 |

Dev 1 to 8: Kelvin 5.12 M tokens, 199 calls, 1,136 s; KiCad 1.96 M, 74 calls, 2,242 s. Held-out 9 to 12: Kelvin 1.07 M, 56 calls, 156 s; KiCad 0.42 M, 21 calls, 151 s.

## run2 (2026-12-05, refined Kelvin arm, held-out 9 to 12)

All 4 pass. Kelvin tokens 1,065,029 -> 849,129 (-20%), calls 56 -> 52, cost $0.62 -> $0.64; against KiCad's 416,313 tokens that is 2.6x -> 2.0x. Per task: 9 +6%, 10 -5%, 11 -28%, 12 -35%. Single runs: the per-task changes are within run-to-run noise until the repeats of the benchmark phase. The new replies fired (the `mm()` and UUID hints in 11, the `upgraded` save note in 9, 10, 11).

## Token plan (critic's ranking, 2026-12-05)

Each item is one commit; each pass is one dev (1-8) and one held-out (9-12) Kelvin-arm run with that item's binary (`C:/kelvin-build/tmp-v02-bench/bin/<pass>`) and the hardened checks. Single runs under load: a change under about 15% is inside run-to-run noise. Cost-weighted is the billed cost in Sonnet 5.5 input tokens (`cost_usd / 2e-6`). KiCad arm run1: dev 1.96 M tokens, 0.92 M cost-weighted, 74 calls; held-out 0.42 M, 0.23 M, 21 calls.

| Pass | Binary has | Dev pass | Dev tokens | Dev cost-weighted | Dev calls | Held pass | Held tokens | Held cost-weighted | Held calls |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| run1 | before (old save) | 2/8 | 5,120,000 | 1,436,300 | 199 | 3/4 | 1,065,029 | 308,650 | 56 |
| run3 | save + stitch fixes | 8/8 | 4,050,717 | 1,249,950 | 181 | 4/4 | 826,260 | 292,400 | 49 |
| run4 | + item 1 compact search | 8/8 | 4,989,347 | 1,410,450 | 226 | 4/4 | 1,087,484 | 334,250 | 64 |
| run5 | + item 2 execute cap | 8/8 | 4,157,243 | 1,188,800 | 215 | 4/4 | 909,629 | 263,050 | 66 |
| run6 | + item 3 one dialect | 8/8 | 4,127,618 | 1,153,750 | 214 | 4/4 | 1,064,300 | 289,700 | 65 |
| run7 | + item 4 10 tools, search per need | 8/8 | 4,898,297 | 1,330,150 | 208 | 4/4 | 849,743 | 270,950 | 67 |
| run8 | + item 5 800 px renders | 8/8 | 3,961,839 | 1,233,100 | 191 | 4/4 | 783,564 | 248,600 | 54 |
| run9 | + item 6 one-script note | 8/8 | 3,935,082 | 1,214,950 | 183 | 4/4 | 954,601 | 270,700 | 70 |

Item measurements without an agent:

- Item 1: the 48 `search` calls of run1 and run2, replayed (`tools/ax/mcp_session.py`): 226,320 B -> 68,720 B. run4 showed the cost: with detail capped at 3 hits the agents searched more often (28 -> 49 calls, single-word queries 9 -> 27). The refinement gives 3 to 6 detailed hits, one for each need of the query, under 3 KB (commit fecdb4d79).
- Item 2: a script result over 1 KB came back as its first 600 B, its size and a JSON file with all of it (replaced by lever c below: the result comes back compacted, no file).
- Item 3: `kelvin.apply` resolves names as `edit` does. Its unit rule was replaced by B1 below: a bare number is nm everywhere.
- Item 4: 12 tools / 10,028 B / 4,249 schema tokens -> 10 tools / 5,588 B / 2,458 tokens (`claude -p` context with the server minus without, 7,709). `find` and `query` moved into `execute` (`kelvin.find`, `kelvin.query`); hints in replies name the script form. `edit` stays: scripts may not run commands that write outside the design (`part.import`).
- Item 5: board render at default size 800x495 (about 528 image tokens) against 1600x991 (about 2,114); judged legible by eye (references, silk, tracks; U2 focus shows pin numbers and nets).
- Item 6: one sentence in `execute`'s description: "Do a whole task in one script: read, apply, check with .drc.local, return a short answer." Schema 2,463 tokens with items 5 and 6; 2,495 after the merge of v02's design-review fields.

What the passes show (single runs under load, details in `docs/ax/scoreboard.md`): every pass from run3 on is 12/12. Over the seven passes run3 to run9, Kelvin's cost-weighted total is 1.26x to 1.53x KiCad's on dev (median 1.34x) and 1.09x to 1.46x on held-out (median 1.18x), against one KiCad run. run1 changed three things at once (save, stitch, checks), so no share of the gain is put on one of them. The per-call base fell 15% (item 4). Next levers, from the run9 transcripts: agents read capped results back through `Bash` (0.78 M), so `execute` should return the answer the script computes rather than a file; agents set `size` on 15 of 16 renders, so a lower cap or a token cost in the description would bite where the default does not; `board.route_diff_pair` for task 6 (1.0 to 1.5 M per pass).

## Final critic fixes (`~/kelvin-build/critic/bench-final.md`, 2026-12-05)

One commit each, tests on the PC unless marked Mac (the PC lost power at about 08:00Z; from then on `lane-cargo` on the MacBook).

- B1 + I3 (bbd968c64): one unit rule for `edit`, `kelvin.apply` and `kelvin.query`. A whole number is the command's unit (nm; 100 nm in a schematic); a fraction or a bare numeric string is refused with the hint `mm(n)` or `"nmm"`; a string with a unit is parsed. Names resolve as before. Tests: `apply_and_query_read_whole_numbers_as_nanometres_and_mm_only_with_a_unit`, `align_to_grid_snaps_a_part_700_nm_off_the_grid` (the align-to-grid example plugin, R5 ends at 87,630,000 nm). Repro before the fix through MCP: `dx: 500` moved 0.0005 mm in `edit` and 500 mm in `apply`; after: both 500 nm. `execute`'s and `search`'s descriptions say the rule. Schema 2,491 tokens.
- I4 (d0ee49cda): `field.set` takes `page`; a symbol named by reference on a shared sheet acts on that instance, and a uuid with `page` picks the sheet. `field` joined the schematic families, so names resolve to symbols. Test on complex_hierarchy: R301 -> R399 leaves R201; uuid + page -> R398; page 99 refused. It fails without the fix.
- I1 (210332495): the seven defeats fail and every hand-solved copy passes (`tools/ax/bench-ax-validate.sh`, PC): task 1 pad sizes from the library footprint, task 3 other parts' lines unchanged, task 4 via size from the net class or the first predefined size that meets the minimums, task 7 Gerbers by FileFunction and BOM columns per part, task 12 top and bottom renders both drawn, task 6 coupling (50 % of the pair within 2 pitches; calibrated: corpus 70 %, Kelvin run9 71 %, run3 63 %, KiCad run1 59.9 %, a pair routed apart 0 %). Re-check of run9, run3 and KiCad run1 on tasks 1, 3, 4, 6, 7, 12: all pass (`check-i1.json`).
- I2 (a431634cb): a detailed search returns one hit per need, compacting the largest until it fits; ranking is round-robin over the needs; `stem` strips "ing". Replay of the 32 run3-run9 task 4 and run9 task 1 queries: the stitching queries list `board.stitch_vias` again; run9 t01's 5-need query 1 -> 5 hits; 47,217 -> 45,860 B in all.
- Step 5, m1, m2 (d7b1fd380): eeschema's save of older-format sheets, ported without a deviation: a save from the schematic editor upgrades every sheet of an older-format schematic even when unedited; a board-only save writes no sheet. The bus-alias warning comes only when a sheet is written. A refused argument names itself and what it takes (`a whole number, 0 or more`, `4 numbers, [x1, y1, x2, y2] in mm`).
- I5 (e4cdcb4e4): the scoreboard gives the range over seven passes and drops the "most came from the save fix" claim.

## Token levers after the final critic

| Lever | Commit | What changes | Tests (Mac, lane-cargo) |
| --- | --- | --- | --- |
| a | 5926bbc66 | `board.route_diff_pair`: KiCad's diff pair placer in one call, from a pad or point of either net through waypoints (a via pair at those named in `vias`) to the items at `to`; refused with the point it stops at, nothing changes | `stickhubs_usb_pair_is_routed_again_from_the_usb_plug_to_the_esd_diodes_with_a_via_pair` (task 6's board: J1 to D22/D23 with one via per net, one undo step), `a_differential_pair_is_routed_in_one_call_through_its_waypoints`, `a_differential_pair_that_ends_off_its_nets_is_refused_and_changes_nothing`; the 6 older pair tests pass |
| b | acc26d34a | `board.place_footprint` takes `reference`, `value`, `nets`, `orientation`, `side`, one undo step | `a_placed_footprint_takes_its_reference_value_pad_nets_orientation_and_side_in_one_step`, 2 older place tests |
| c | 51473758c | `execute` returns a result over 3 KB compacted in the reply (lists cut to their first 20, 10, 5, 3 or 1 items plus "+N more of M", texts to 160 chars), no file | `a_large_result_comes_back_compacted_in_the_reply` |
| d | 2a51b06b4 | renders at most 1,000 px on the long side | `a_render_is_at_most_1000_pixels_on_its_long_side` |

Router finding behind lever a (probed on the Mac): after a fix short of the target, KiCad's placer joins the end pad pair only along the pads' line (`fit_gateways` fails from an off-axis waypoint, the head keeps the last good trace). The command keeps that behaviour and its refusal says to end with a waypoint in line with the two pads. StickHub's leg from the ESD diodes into U1 (a QFN at -135 degrees) is refused that way.

Lever c, measured offline from the transcripts (no agent): run9 had 31 capped `execute` replies (271,890 B of results behind them) and 6 read-backs of result files (33,920 B); run8 had 34 and 16 (75,833 B). 19 of run9's 31 results were 3 KB or less and now come back whole; the other 12 come back compacted. The agent-side saving (read-backs and re-runs that return less) waits for the measured pass.

The hub leg of task 6, traced on the Mac (2026-12-05, orchestrator's order: no routing lane). The diff pair path is a faithful port of KiCad 10.0.8: compared line by line `FindDpPrimitivePair`, `BuildFromPrimitivePair`, `buildDpContinuation`, `BuildGeneric`, `BuildInitial`, `checkGap`, `CheckConnectionAngle`, `FitGateways` and its scoring, the `DIFF_PAIR(int aGap)` constructor, `EndingPrimitives`, `FixRoute`, and `VECTOR2I::operator/` rounding. The only difference is tie order in `FindDpPrimitivePair` (KiCad walks a pointer set, the port item ids), which matters only at equal distances. KiCad's own placer fails the same way: after a fix the entry is the fixed pair's end, and `buildDpContinuation` adds its 22.5-degree turning gateways only when `abs(delta.x - delta.y) < EPSILON` (`pns_diff_pair.cpp:673`), so a pair fixed heading down-right or up-left (P-N = (d, -d)) has one gateway, and every turn from it brings the traces under the pitch (traced: 0.318 mm against 0.45 mm, `checkGap` rejects all 19 target gateways). KiCad's QA has no placer-join case (`qa/tests/pcbnew` covers tuning and walkaround only).

Bug fixed in the command (same commit): the head check used the placer's `fit_ok`, which stays true after an empty walk, so a waypoint the head could not reach was skipped and the pair could commit without passing it or its via. The check is now `FixRoute`'s own precondition (fit and both traces with a segment). The refusal gives the fixed point, the target, the blocking item, and, for that heading, the reason and what to do. The hub leg is refused at its first leg: the via pair at (146.7, 108.6) does not fit beside the diodes. Route tests 51 passed (Mac).

Merge of v02 after the outage (e403c958a, ax rounds 7-8): one conflict, `crates/plugins/src/host.rs`. v02 added net-change warnings to `kelvin.apply`; this lane resolves the calls first (B1). The warnings now read the resolved calls, since `Named::of` reads item ids as uuids.

Checks on the merged tree (e403c958a, PC, 2026-12-05 ~10:00Z): `cargo check --workspace --all-targets` exit 0; `kelvin-plugins` 35 passed; `kelvin-cli --lib` 45 passed; engine `ax::`, `route_tests::`, `pcb_tests::place`, `save_tests` 106 passed, 1 ignored; `kelvin-app` 1,811 passed, 1 failed, 35 ignored; `bench_ax` 14 passed; `xtask comments` 0; `kicad-cli-check` 0; `network-check` 0 attempts (after clearing stale `example.com` lines from an older run in this stream's record). The app failure is v02's: `theme::tests::radii_type_sizes_and_colours_come_from_the_theme` flags literal radii at `crates/app/src/shell/plugins/assembly.rs:290` and `:401` (flagship lane, cd342636a); this lane changes no app UI.

run10 result (PC, 10:25Z, binaries at 1e48decdc): 12/12 under the hardened checks. Dev 3,475,790 tokens, 1,067,350 cost-weighted, 180 calls ($2.13): 1.16x KiCad run1. Held-out 798,834 tokens, 255,000 cost-weighted, 60 calls ($0.51): 1.11x. One run under load. Per task (tokens/calls): t1 227k/17, t2 347k/23, t3 170k/16, t4 899k/37, t5 102k/7, t6 1,269k/41, t7 267k/15, t8 191k/24, t9 202k/17, t10 227k/16, t11 241k/16, t12 127k/11. From the transcripts: 15 `execute` replies came back compacted and no result file was read back (run9: 6 read-backs); 11 of 15 renders asked for exactly 1,000 px, the cap; `place_footprint` was called 8 times with its new arguments; task 6's agent tried `board.route_diff_pair`, first with `D23.2` (refused as "not a length", fixed in 9e11deed5: anchors take `REF.PIN`), then the hub legs, which were refused with the blocking pad, and finished with other tools (12 `Bash` calls, image analysis in Python). The three route attempts took 22 s of engine time on StickHub.

Pass run10 (orchestrator's change of plan, 2026-12-05 ~09:50Z): one combined Kelvin pass of the merged HEAD with all four levers, dev 1-8 and held-out 9-12, a single run under load. Per-lever passes cannot rank one lever against another: the critic saw a 5.3x against 2.4x swing on one task between identical runs. Its checks are the hardened ones (I1), so it does not compare one-to-one with run3-run9. The real comparison is three repeats per arm on the cleaned machines after the code phase.

Measurement owed: a dev and a held-out Kelvin pass after each lever (run10 to run13), `schema-tokens.sh` and `toolsizes.py`. All need the PC (KiCad and the oracle run only there); it has been down since about 08:00Z (power outage).

On the merge of v02 (33f665bad, Mac): the ax lane's new tests and its edit tools (`tools/ax/region_gate.py`, `edit_memory.py`, `edit_cpu.py`, `region_cpu.py`) sent mm as bare numbers; they now send unit strings, which read the same (both round mm x 1e6). `ax::` 47 passed, `kelvin-plugins` 34 passed, `kelvin-cli --lib` 45 passed (1 fails on the Mac only: a ray tracer test reads `D:/kelvin/ref`), `cargo check --workspace --all-targets` exit 0, `xtask comments` 0, `kicad-cli-check` 0. App tests wait for the PC (one app test binary opens a window, and the MacBook is the user's screen).

## Last slice (`~/kelvin-build/critic/closing-bench.md`, 2026-12-05)

Merged v02 first (72174f9b1, the orchestrator's merge of this lane). Built and tested on the PC only.

- I1 rest (346fb5a8b): `annotation.clear`, `schematic.annotate`, `symbol.fields_table`, `sheet_of` (connection expand, net class assignment, net navigator), the bus command and the sheet import find their sheet through `sch_clipboard::current_sheet`: a sheet path or a page number, and a shared page number is refused with the paths. Test `every_schematic_command_with_a_page_refuses_a_page_number_two_sheets_share` (complex_hierarchy, both ampli_ht on page 2: `annotation.clear`, `schematic.annotate`, `symbol.fields_table` refuse and list both paths; `annotation.clear` with the second path clears only R301's instance).
- I2 (68b2df352): MCP `render` `box` goes through `facade_lengths`; test `a_render_box_refuses_nanometres_and_takes_lengths_with_their_unit`.
- Minors (702bc3eb9): a facade radius over 1,000 mm is refused as nm; `kelvin ax` takes unit strings in `--near`, `--box`, `--radius`; the refusal hint names millimetres, a unit string and `toMm` for scripts. New `Measure::Mm`: a Json or Number argument described "in millimetres" (not a name ending `_mm`, such as `x_mm`) takes nm at the agent layer: `ds_item.add/move/set_point`, `ds_settings.set` value, both `set_page_settings` width/height, the graphics import `line_width`. Test `every_argument_stored_in_millimetres_takes_nanometres` enumerates them. Not covered: `ds_item.set` `value`, whose unit depends on the property (its doc says mm).
- 2230d0f43: `schematic_formatting.set` refuses a text size, line width or pin symbol size outside its limits, with the range in mil and mm; deviation entry "Schematic formatting lengths outside their limits".
- 2df1f5510: the MCP `save` description says a sheet change writes every sheet.
- m6: an edit reply names a shared symbol by the instance that the call named (`changed,R301,symbol`).

Tests on the PC at the final tree: `cargo check --workspace --all-targets` exit 0, `xtask comments` 0, `kicad-cli-check` 0, `network-check` 0 attempts; `kelvin-plugins` 36; `kelvin-cli` 47 + 2 + 3; `kelvin-engine --lib` 3,068 passed, 24 ignored; `kelvin-app` 1,811 passed, 35 ignored, 2 failed in the full parallel run (`board_display_tests::the_board_draws_the_drawing_sheet_that_the_project_names_with_the_file_name_variable`, `simulator_tests::the_plot_fills_while_the_run_goes...`), both pass when run again alone; neither touches this slice's code.

## Closing review fixes (`~/kelvin-build/critic/closing.md`, 2026-12-05)

Merged `v02` first (ca63ba918, clean). One commit each, built and tested on the PC (drive C):

- B1 (ec8799577): a whole number is nm in every `apply`, `edit` and `query` call, also where the engine stores 100 nm. `units::length` divides a schematic length by 100 and refuses one that is not a multiple of 100 nm ("write a multiple of 100 nm, such as \"1.2701mm\""). `net_classes.merge` wire and bus widths (inside its JSON, listed in `edit::NESTED_SCHEMATIC_LENGTHS`) take nm too; the engine command keeps 100 nm for the IPC API (`crates/api`). `ax::answer` turns the setup query's schematic formatting lengths into nm (MCP `query` and `kelvin.query`). The search docs say nanometres for every schematic length. The move-to-sheet `dx`, `dy`, `x`, `y` were nm in the engine all along (`Design::offset`, `/ 100`) and now say so. Test `every_argument_measured_in_schematic_units_takes_nanometres` enumerates COMMANDS and QUERIES: `mm(1.27)` lands as 12,700 and `"1mm"` as 10,000 on every argument measured in schematic units, 1,270,050 is refused; `the_schematic_formatting_page_answers_in_nanometres`.
- I4 (e30d03ad7): `find`, `near` and `drc.local` (scripts and the MCP tools) still read a number as mm, as documented; a number beyond 10,000 mm is refused as a nanometre value from a read, hint `toMm(x)`, and a string with its unit is taken (`ax::facade_lengths`). Decision: the critic's fix, not nm in the facade, because the MCP tools and the built-in callers pass mm. Test `the_facade_refuses_nanometres_and_takes_lengths_with_their_unit`.
- I1 (831e229fb): `page` takes a sheet path (`/uuid/uuid`) as well as a page number in every schematic command that has it (`sch_clipboard::on_page`); `field.set` and the clipboard commands refuse a page number two sheets share, naming the paths. The agent layer passes the sheet path of the named instance. Test `a_reference_edit_on_shared_sheets_with_one_page_number_acts_on_the_named_instance` (complex_hierarchy with both ampli_ht sheets on page 2).
- I2 (cea83ace5, 17f5ea259): board pad anchors (`REF.PIN`, `REF:PIN`, `id:UUID.PIN`) resolve their footprint through `Names::part`, which refuses an ambiguous reference with both ids and the hint `id:UUID.PIN`; the engine's `route_diff_pair` takes `UUID:PIN` and refuses a reference that several footprints hold. Test `a_pad_anchor_on_a_reference_that_two_footprints_hold_is_refused_with_both`.
- I3 (03f7222b6): eeschema 10.0.8 writes every screen on each save: `SaveProject`'s gate (`files-io.cpp:1269`) reads `SCH_SCREENS(Root()).GetFirst()`, the virtual root's screen, whose format version is 0, so the early return for an unmodified schematic is never reached; the loop (1387-1411) writes every screen with a file name. Kelvin (`Engine::writes_every_sheet`): the schematic editor's save writes every sheet; any sheet change writes every sheet (so an older subsheet under a current root is upgraded); the agent and close paths ("save what changed", `Editor::Board`) still write no sheet when none changed, and upgrade an older schematic-only design. The app passes the saving frame: the save mails their frame, the menu save its view, the close and reload prompts `Editor::Board`. No deviation entry. Tests `a_schematic_save_writes_every_sheet_and_upgrades_an_older_subsheet_under_a_current_root`, `a_save_mail_saves_as_the_frame_that_it_reaches_not_as_the_view_that_shows`. Not done: I3(c), the read-only refusal before writing (pre-existing, the save owner's).
- Minors 3-5 (596ebdbc6): `route_diff_pair` `width`/`gap` take `"0.2mm"`; the search gist no longer cuts at a colon inside a quoted or braced example (`place_footprint`'s `nets` shows `{"pad number": "net name"}`); `execute`'s compaction keeps arrays of up to four numbers whole.

Tests on the PC at the final tree: `cargo check --workspace --all-targets` exit 0, `xtask comments` 0, `kicad-cli-check` 0, `network-check` 0 attempts; `kelvin-plugins` 36 passed; `kelvin-cli` lib 46, integration 2 + 3 passed (`tests/mcp.rs` now expects both complex_hierarchy sheets on the save after a sheet edit, the unchanged one with the same content in the platform's line endings); `kelvin-engine --lib` 3,065 passed, 24 ignored; `kelvin-app` 1,812 passed, 35 ignored, 1 failed: `api_host::tests::a_client_on_the_socket_runs_an_action_and_starts_the_move_tool_in_the_app`, which passes alone and with `--test-threads=1`. It races `a_move_that_a_client_starts_is_staged_in_its_commit...` for one pipe name (`%TMP%/kicad/api.sock`, `FILE_FLAG_FIRST_PIPE_INSTANCE`) when the two run in parallel; not this lane's code, for the API owner.

The critic's probes, re-run on the PC with the head (`C:/kelvin-build/tmp-v02-bench/probe`, copies, `KELVIN_OFFLINE=1`): u4 `connection_at` with an nm read gives `Net-(D2-A)`; u6 `mm(0.2)` stores 200,000 nm; u5 the page reads 1,270,000; u1 `find`/`drc.local` with nm refused with `toMm`, with `"87.63mm"` 1 match; u3 R399 on `/…4b3a13a4/`, R201 kept on `/…4b3a1333/` (the reply still names the shared symbol by its first reference, R201); u7 two J1 refused as ambiguous for `item.move` and `route_diff_pair`, `width: "0.2mm"` taken, `nets` doc whole.

## Full benchmark (later phase, restarted and cleaned machines)

Per the user's call of 2026-12-04 22:45, run1 proves the harness and the checks end to end; wall times in it were taken under load. The scoreboard runs belong after the code phase:

```sh
# Mac (drives the PC). Build once:
~/kelvin-build/pc-sh bench 'cargo xtask bench-ax tasks && cargo build --release -p kelvin-cli --bin kelvin'
# Three repeats, both arms, all 12 tasks, one agent run at a time:
for r in 1 2 3; do tools/ax/bench-ax.sh full-r$r both 1 2 3 4 5 6 7 8 9 10 11 12; done
# Scoreboard (on the PC, then copy docs/ax/scoreboard.md back):
~/kelvin-build/pc-sh bench 'cargo xtask bench-ax report --out docs/ax/scoreboard.md full-r1=C:/kelvin-build/tmp-v02-bench/runs/full-r1 full-r2=C:/kelvin-build/tmp-v02-bench/runs/full-r2 full-r3=C:/kelvin-build/tmp-v02-bench/runs/full-r3'
```

Before the timed runs: no other lane builds on the PC, KiCad's 3D models are complete (re-run the installer, AGENTS.md), copy `C:/kelvin-build/tmp-v02-bench/runs/run1/oracle-reports` into each new label's root to skip the base DRC and ERC of the corpus (the pic_programmer ERC alone takes 2.5 min). Copy the scoreboard back with `scp win-pc:/d/kelvin/build/v02-bench/docs/ax/scoreboard.md docs/ax/`.

## Follow-up rows and proposals (not this lane)

- `board.route_diff_pair` is now in this lane (lever a below). Left for the routing lane: Kelvin's `DiffPairPlacer::commit_placement` commits only when `has_placed_anything()`, where KiCad 10.0.8's `CommitPlacement` commits `m_lastFixNode` whenever it is set (`pns_diff_pair_placer.cpp:902`); not changed here.
- Plugins lane: script policy (`crates/plugins/src/policy.rs`) refuses file-argument, `sim.*` and `vcs.*` operations, and the draft refuses commands that write outside the design. That is why `edit` stays on the MCP surface; allowing them for agent-originated `execute` runs would take the surface to 9 tools.
- Surprise: `kicad-cli sch upgrade` writes a root sheet without `(embedded_fonts no)`, which eeschema's own save writes. Task 3's check accepts either (a `// Forced by KiCad 10.0.8` note in `tasks.rs`).

## Decisions

0. Both arms run on the Windows PC since 2026-12-04 16:10 (orchestrator's note: the Mac disk is at its floor). Same host, so wall times compare. The Kelvin arm uses `kelvin.exe` (release) built there; its tools note tells the agent not to use KiCad's programs, which are installed on that machine.
1. The agent runs on the PC itself (`claude.exe` 2.1.336 is installed and logged in there), not through a tool server.
2. Tasks 2, 6, 10, 11 are seeded by breaking the corpus design; their hand solution is the corpus design itself.
3. Task 12 checks the render as a PNG only; a 2D picture would pass. Task 12's "mechanical interference" half of the spec line is not in the task (no machine-independent oracle for it).
4. Task 5's expected list is computed by the check from the seeded copy (KiCad's netlist against the board's pad nets), not written by hand.

## Log

- 2026-12-04 16:01: the Mac disk filled (567 MB free; `target-ax` 8.4 GB, `target-smooth` 7.2 GB, `target-flagship` 6.9 GB, `target-agentbar` 6.6 GB). My release build of `kelvin` failed with "No space left on device"; I stopped my processes. Free space recovered to 5 GB, under the 12 GB floor of `lane-cargo`, so no Mac build until it recovers.
- 2026-12-05 00:55: merged `v02` (one conflict, `ax/mod.rs` save reply: v02 added `warning`, this lane `upgraded`; both kept). On the merged tree (PC): `ax::reference` 2 passed, `cli::tests` 18 passed, `session` 2 passed, `bench_ax` 5 passed, `xtask comments` 0 forbidden, `kicad-cli-check` 0 places, `cargo check -p kelvin-cli -p kelvin-plugins --all-targets` clean.
- 2026-12-05 (superseded by I3 of the closing review): save writes only the documents that changed (pcbnew never writes a sheet; eeschema rewrites every sheet of an older-format schematic when it saves). An older-format schematic is upgraded only when a sheet was edited or the design has no board (eeschema's own save). Tests on the PC: `core::save_tests` 2 passed (a board-only change leaves both pic_programmer sheets byte-identical; one changed sheet writes both), `core::save_board_later_tests` updated and passing, `kelvin-cli ax::` 14 passed (the bus-alias schematic-only save still upgrades). The `upgraded` note is given only when a sheet was written.
- 2026-12-05: `stitch_vias` takes the first of the board's predefined via sizes that meets every minimum (via diameter, drill, annular ring), and the computed size only when none does. Test `fab::stitch::tests::a_default_via_below_the_board_minimums_gives_way_to_the_first_predefined_size_that_meets_them` (PC, passed): multichannel 1.5/0.6 mm (its net class via 0.6/0.3 is under the 1.5 mm minimum), pic_programmer 1.6/0.6, stickhub 0.5/0.3, stickhub with a 0.55 mm minimum 0.6/0.4, with a 0.7 mm minimum the computed 0.7/0.3.
- 2026-12-05: the scoreboard reports fresh input (input + cache write), cache read, output and a cost-weighted total (the billed cost in Sonnet 5.5 input tokens; Claude Code bills the 1-hour cache write at 2x, which reproduces `costUSD` exactly) beside the raw tokens. Re-checking run1 and run2 with the hardened checks (`~/kelvin-build/tmp-bench/recheck-runs.log`; old verdicts kept as `check-before-hardening.json`): KiCad 12/12, Kelvin run1 5/12 and run2 3/4. Every Kelvin failure is "other design files kept" (or task 3's "schematic"): the old save rewrote the older-format sheets on board-only tasks. Cost-weighted, run1 dev is 1.44 M against 0.92 M (1.56x; raw tokens 2.6x), held-out 0.31 M against 0.23 M (1.35x).
- 2026-12-05: merged `v02` (95 commits, no conflict). On the merged tree (PC): `cargo check --workspace --all-targets` clean (warnings only, other crates), `xtask comments` 0 forbidden, `kicad-cli-check` 0 places, `kelvin-cli` 43 + 2 + 3 passed, `bench_ax` 12 passed, `core::save` and `fab::stitch` 8 passed, `apply_reads_names_and_mm_as_edit_does_and_keeps_nanometres_from_reads` passed.
- 2026-12-05: token plan items 1-6 committed and measured, passes run5 to run9, all 12/12 (table above).

- 2026-12-05: merged `v02` again (agentbar, flagship). Three conflicts: `fab/stitch` (v02 moved the sizing into `Shaped::of`; it takes the predefined via sizes again), `surface.rs` (v02's check text and design-review fields, without `format`), `session.rs` (the ten-tool test kept). The review fields took the schema to 2,641 tokens; trimmed to 2,495 (`claude -p` context 10,201 against 7,706 without MCP) by dropping the schemas' numeric bounds (each tool refuses the same values itself: probed through MCP, every out-of-range value returns a `bad_argument` with the range) and shortening five descriptions. `tools/list` 10 tools. On the merge (PC): `cargo check --workspace --all-targets` clean, `xtask comments` 0, `kicad-cli-check` 0, `kelvin-cli` 43 + 2 + 3 passed, `core::save` and `fab::stitch` 8 passed, `bench_ax` 12 passed.

## State

Final critic: B1, I1-I5, step 5 (m1, m2) and levers a-d committed and tested; one combined pass run10, 12/12. Closing review and its re-check: all items committed and tested (sections above); benchmarks deferred by the user, no more agent passes. The lane closes after this slice.

Done: harness, 12 tasks with validated checks, run1 (both arms, all pass), refinements from dev tasks, run2 (refined Kelvin on held-out, all pass), scoreboard. Remaining for the benchmark phase: the three-repeat timed runs (command above). Token plan items 1-6 committed; passes run5-run9 measure them (table above). Open for other lanes: the Windows wording of `python_reloads_edits_and_a_lost_worker_changes_nothing`, and the rows under "Follow-up rows and proposals".
