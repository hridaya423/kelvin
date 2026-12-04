# v0.2 lane `agentbar`: the agent bar, canvas ghost diffs, design review

Scope: the `agentbar` brief of the v0.2 orchestrator (spec `docs/plans/2026-12-03-kelvin-v02-design.md` 1.1 to 1.5 and Phase 4).
Branch `lane/agentbar`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/agentbar`, build dir `~/kelvin-build/target-agentbar`,
scratch `~/kelvin-build/tmp-agentbar` (board copies in `boards/`, snapshots in `snaps/`, the scripted run in `e2e/`, renders in `renders/`).

## The user's task

A hardware engineer with a project open wants a second pair of hands without leaving the canvas. Shortest path: `⌘J`, type
"move U2 by 2 mm" or "review the power", `Enter`; the agent's steps tick off in the bar; its edit appears on the canvas as a ghost
with the DRC change near it; `⌘↩` accepts or `⌘⌫` rejects; `⌘Z` takes the whole change back in one step. `⌘.` stops the agent.

## What is built

| Part | Where |
| --- | --- |
| Agent detection and launch: `claude`, `codex`, `droid` on `PATH` and the usual install folders; agents the user lists in `agents.json` (bring your own key: a `like` CLI pointed at the user's endpoint through `env`, `$VAR` copies a variable from Kelvin's environment, no key is stored) | `crates/app/src/shell/agentbar/agents.rs` |
| The agent process: stdout read as Claude stream-json, Codex `exec --json` or plain lines; stderr tail kept for the error; stop kills and waits | `agentbar/run.rs` |
| Conversation per project, beside Kelvin's settings (`<settings>/agent/conversations/<stem>-<hash>.json`), 50 turns kept, the agent's session id kept per agent and passed back (`--resume`, `exec resume`, `-s`) | `agentbar/store.rs` |
| The bar: transcript of the last 3 requests, live step rows, the waiting row with Accept/Reject keys, elapsed time and Stop, the agent chip (cycles agents), the empty state naming the config file | `agentbar/view.rs`, `agentbar/mod.rs` |
| Canvas ghost diff: added copper tinted, removed items struck, moved parts as was/now with an arrow and a "U2 2.00 mm" pill, changed items as was/now; a region DRC before and after on a worker thread (1 mm around the change) gives "DRC near the change: N new, M cleared"; a stale proposal is shown again on the current design and waits for a second accept, never applied over the user's edit | `crates/app/src/shell/ghost_diff.rs`, `attach.rs` (`propose`, `ghost_tick`), `plugins/ghost.rs` |
| Keys: `kelvin.Agent.bar` ⌘J, `kelvin.Agent.stop` ⌘.; palette entries disabled without a project or a run | `keymap.rs`, `palette/enable.rs` |
| Attach protocol: the hello carries `run` (from `KELVIN_AGENT_RUN`), so the bar knows which attached session is its own agent | `crates/cli/src/session.rs`, `attach.rs` |
| Design review in the engine facade: power, decoupling, crystal, pairs, thermal, silk, with the thresholds in `CHECKS` and the constants at the top of `review/mod.rs` | `crates/engine/src/ax/review/` |
| Review on every surface: MCP `check {review: true}` (no new tool), `kelvin ax review [--checks A,B] [--per-rule N] [--pin]`, the bar (an agent calls `check {review: true}`) | `crates/cli/src/ax/{mod,shell,surface,reply}.rs` |
| Review pins: `pin: true` drops one pin per shown finding on the board and one on the first part's symbol, through `vcs.pin_add`; open pins by "Kelvin review" with the same note are not repeated | `review/pins.rs` |
| Stand-in agent for tests and scripted runs (speaks Claude's stream-json; reaches Kelvin through the configured `kelvin mcp --attach`, or the attach port directly) | `tools/agentbar/stand-in-agent.py` |
| Scenes `agent-bar`, `agent-bar-dark`, `agent-bar-empty`, `agent-ghost`, `agent-ghost-dark` | `agentbar/scenes.rs`, `shell/mod.rs` |

## Review thresholds

| Check | Rule (as the reply states it) | Severity |
| --- | --- | --- |
| power | rails named by voltage; a rail that reaches one pad (warning), two names for one voltage (info), power tracks under 0.2 mm (info) | |
| decoupling | each IC (U, IC) power pin has a two-pad capacitor from that rail to ground within 5 mm | warning |
| crystal | crystal (Y, or "crystal" in the footprint, not an oscillator), load capacitors and driver pins span under 50 mm²; driver pin within 10 mm; no load capacitors is an info | warning |
| pairs | `_P/_N`, `+/-` pairs (KiCad's `match_dp_suffix`) routed side by side for half their length or more (4 track widths or 0.6 mm apart) differ by 0.5 mm or less; via counts differ (info) | warning |
| thermal | THT leads of parts with two or more pads join pours with thermal reliefs (warning); two-pad SMD parts with pads up to 1 mm join on both pads or neither (info) | |
| silk | strokes of visible silkscreen references 0.3 mm or taller touch no exposed pad and no other reference | warning |

## Evidence

All runs on this Mac, debug build, `KELVIN_OFFLINE=1`.

- App tests, `lane-cargo agentbar test -p kelvin-app -- shell::agentbar shell::attach`: 14 passed (5 new agent-bar tests, 9 attach tests with the new `run` field).
  - `a_stand_in_agent_proposes_through_the_bar_and_the_accepted_move_undoes_in_one_step`: the stand-in, started by the bar through a `claude` shim on a scratch `PATH`, attaches with its run id, proposes `item.move U1 2 mm`; the ghost shows U1 moved 2,000,000 nm while the board is unchanged; the DRC delta arrives; accept moves U1; the turn ends `Answered` with steps `summary`, `find  kind part, ref U1`, `edit  item.move U1`; one undo restores U1; the second request resumes the same session; the conversation file holds both turns.
  - `stop_ends_the_run_and_drops_its_proposal`, `a_ghost_follows_the_users_edit_and_the_stale_proposal_waits_for_a_second_accept`, `only_agents_on_the_given_folders_are_found_and_a_listed_key_comes_from_the_environment`, `each_agent_gets_the_kelvin_server_and_resumes_its_own_session`, `claude_and_codex_streams_give_the_session_and_the_answer`.
- Engine tests, `ax::review`: 3 passed (voltages incl. `+3,3V`; coldfire crystal loop 679.6 mm² and 6 decoupling findings on pic_programmer; openair sense nets are no pair, logo references are no silk).
- Scripted run in the real program (`e2e/flow.json`: ⌘J, type "slow: move U2 by 2 mm", Enter, ⌘↩ at 17 s, Esc, ⌘Z at 22 s), HOME and PATH in scratch, `KELVIN_ATTACH_PORT=47991`, the stand-in reaching Kelvin through the real `kelvin mcp --attach`: 52 frames at 2 fps in 26.0 s. Strip `e2e/strip.png` judged: reading state with clock and Stop; steps ticking; at 13 s the ghost with "DRC near the change: 21 new, 0 cleared" and the bar's "The proposal is on the canvas" row; after ⌘↩ the toast "Proposal accepted"; the answer "Moved U2 by 2 mm; you accepted it."; after ⌘Z "Undone" and U2 back. The conversation file holds the turn, steps and session id; the run's MCP config file is removed. The board file on disk is unchanged (nothing saved).
- Snapshots judged, 1440×900: `snaps/agent-bar.png`, `agent-bar-dark.png`, `agent-bar-empty.png`, `agent-ghost.png`, `agent-ghost-dark.png` (the ghost ones at `--realtime --at 3`). Faults found and fixed: speaker label truncated to "Cl…" beside a wrapped reply; the config path clipped in the empty state; the proposal framed at 849 % so the DRC badge ran off screen (now `go_to`, 491 %, badge above the change's top-left corner); the moved part's body tint muddied its pads (the body is an outline now).
- Motion: the bar opens and closes at once (keyboard action); the busy dot loops opacity only; a proposal flies the canvas to the change with the shared `motion::SLOW`, as cross-probing does.
- MCP `tools/list` (12 tools): 9,982 B, ~2,495 tokens (9,969 B before). `review` is one boolean on `check`; `per_rule` limits findings per check; `checks` and `pin` are accepted but not in the schema, to stay under 10,000 B.
- Agent-facing text: the brief the bar appends to the agent's system prompt is 344 B, ~86 tokens. `check {review: true}` on pic_programmer: 1,872 B text, ~468 tokens, 25.8 ms; with `checks: [decoupling], per_rule: 2`: 670 B, ~167 tokens.
- Review on the corpus copies (findings warnings/infos; time 0.4 to 3.6 s, RSS under 115 MB): stickhub 1/34, royalblue54L_feather 0/16, pic_programmer 6/0, cm5_minima 3/17, openair-max 17/65, tiny_tapeout 4/55, kit-dev-coldfire 3/0.
- Three boards with screenshots (`renders/`): kit-dev-coldfire `coldfire-crystal.png` (Y101 loop 679.6 mm², U102 pin 23.3 mm away, 2 vias); pic_programmer `pic-decoupling.png` (U2.14 nearest capacitor C1 100 µF at 33.3 mm); cm5_minima `cm5-pairs.png` (USB2P skew 4.75 mm, USB_C 2.97 mm). Also `tt-silk.png` and `openair-battery.png` for the sample below.

## False alarms: a classified sample

| Board | Finding | Class | Reason |
| --- | --- | --- | --- |
| kit-dev-coldfire | Y101 crystal loop 679.6 mm², driver 23.3 mm | true | HC-49 crystal routed through R125 to U102 across the board (render) |
| kit-dev-coldfire | U102.49 /VCCA nearest C109 at 5.1 mm | true, marginal | 0.1 mm past the 5 mm limit |
| pic_programmer | 6 decoupling warnings (U1 to U5) | true | only bulk C1 100 µF on VCC and C6 on VCC_PIC; no local 100 nF per chip (render) |
| cm5_minima | USB2P skew 4.75 mm, USB_C 2.97 mm | true by the rule, low impact | 0.5 mm is a high-speed limit; USB 2.0 tolerates this skew |
| cm5_minima | U602.5 +5V nearest C704 at 6.3 mm | true, marginal | |
| openair-max | U7 (TPS2117) +5VUSB: no capacitor on the rail | true | no two-pad capacitor joins +5VUSB to ground |
| openair-max | U7.6 +5VBAT nearest C45 at 49.3 mm | true | |
| openair-max | Battery1.2, DC1.4 solid PGND joins | true by the rule, likely intended | power pads joined solidly for current (render) |
| openair-max | 6 back-silk findings (C20, C30/C23, C67/R7, D3, R8/R61) | not judged by eye | the stroke test that gave 0 on stickhub's back silk (checked against its SVG export) flags them; no back-side render was made |
| tiny_tapeout | R31/R32 references overlap and cover pads | true | (render `tt-silk.png`) |
| tiny_tapeout | U2.2 +3V3 nearest C58 at 6.2 mm | true, marginal | |
| stickhub | /U2D± skew 1.13 mm | true by the rule, low impact | USB 2.0 |

Fixed false alarms found on the way (each now excluded): `/CM5/PWR_BUT` read as a rail, kibuzzard logo "references" 0.001 mm tall, single-pad stitching and mounting holes as THT joins, duplicate pad names, openair SRP/SRN current-sense nets as a pair, axis-aligned boxes of rotated text as silk overlaps (55 on stickhub; 0 with the real strokes).

No finding in the sample is wrong about the board. The noise is in judgement: solid THT joins that the designer chose, and the 0.5 mm skew limit applied to USB 2.0. The tombstone infos (two-pad SMD with one solid pad) are the bulk of the infos on boards whose pours use `connect_pads yes`.

## Decisions

- Kelvin bundles no key and makes no network call: it starts the agent CLI the user installed, which uses its own login or the endpoint and key the user put in `agents.json` (`$VAR` copies from Kelvin's environment; no value is stored by Kelvin).
- Claude runs with `--tools ""`, `--strict-mcp-config` and `--allowedTools mcp__kelvin`: only Kelvin's tools, no shell or file tools. Codex runs `-s read-only`. Droid gets the MCP server through `--settings`; that adapter is not verified against a real Droid (no account on this machine).
- Every edit is a proposal: the agent's `edit` call returns only when the user accepts or rejects. The bar never applies anything on its own.
- Conversations live beside Kelvin's settings, not in the project folder, so a repository never picks them up.
- A plugin's parked proposal gets a ghost but no DRC delta (the parked draft is not re-runnable as calls).
- Review pins go through `vcs.pin_add` (from `lane/diff`, in `v02` since its merge). This lane did not merge `lane/diff` on its own: it calls the command by name, and a build without it refuses `pin: true` with "this Kelvin build keeps no review pins".
- `checks` and `pin` are left out of the MCP schema of `check` to stay under 10,000 B; the server accepts them, and the review's own hints name them.

## Review pins, proven on a trial merge with `lane/diff`

Before `v02` took `lane/diff`, a trial merge (aborted afterwards) built `kelvin` with both lanes. On a copy of pic_programmer, `kelvin ax review --checks decoupling --per-rule 3 --pin` wrote 6 pins to `pic_programmer.kelvin-review.json`: 3 on `pic_programmer.kicad_pcb` at the findings (186.69, 109.22 and so on) and 3 on the sheets that hold the parts' symbols (U1 on `pic_sockets.kicad_sch` at 93.98, 33.02; U2 and U3 on `pic_programmer.kicad_sch`), author "Kelvin review", note "decoupling · U2.14, C1: 1 pin on VCC has no capacitor within 5 mm; nearest is C1 (100µF) at 33.3 mm". A second run wrote none (`already: 6`). The pins appear in `lane/diff`'s compare view like any other pin; no screenshot of them was made in this lane (that view needs a project with git history).

The merge of `v02` (commit `1d563bea5`, which brings `lane/diff`) conflicted in three places, resolved as follows: `crates/cli/src/ax/shell.rs` takes `Operand::None` for the `review` command and counts 7 commands; the `check` description in `surface.rs` keeps `v02`'s scope sentences and adds "a design review with `review: true`"; `attach.rs` keeps `v02`'s numbered agent names and adds the `run` field and `agentbar::joined`, and `agents_forget_project` stops the bar's agent and bumps the project counter. `v02` no longer exports `ax::drawing_box`; the ghost uses the engine's `pcb::item_bbox::drawing_bbox` (the same box, dimensions included).

## State after the merge of `v02` (2026-12-04, 17:30)

- `lane-cargo agentbar check -p kelvin-app --tests` passes on the merged tree.
- `cargo test -p kelvin-engine --lib ax::review` on the PC: 3 passed.
- The app tests (`shell::agentbar`, `shell::attach`) and `cargo xtask comments` were not run after the merge: the PC's drive D is under its floor (23,084 MB of 25,000, `pc-sh` exit 75) and the Mac disk too (11,398 MB of 12,000, `lane-cargo` exit 75). Before the merge they passed on the Mac (14 tests; comments: 0 forbidden), and no file of this lane holds a comment (grep). The first command when space returns: `pc-sh agentbar 'cargo test -p kelvin-app -- shell::agentbar shell::attach; cargo xtask comments'`.
- `tools/list` was not measured again after the merge: the `check` description now carries `v02`'s scope sentences plus "a design review with `review: true`" (9,982 B before the merge).
- The Mac build dir was cut from 6.7 GB to 4.8 GB (stale binaries removed).

## What does not work or is not done

- The ghost and the bar on the schematic: a schematic proposal keeps the existing ghost of the attach lane (lit items, sheet switch); the was/now drawing, arrows and DRC delta are board only.
- The canvas framing on a proposal does not count the open bar as an inset, so a change near the bottom of the view can sit under the bar.
- Real-agent runs were not made: `claude`, `codex` and `droid` are installed here, but a run would use the user's accounts; every run used the stand-in. The flags were checked against each CLI's `--help`.
