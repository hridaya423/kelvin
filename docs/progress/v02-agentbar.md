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
| Agent detection and launch: `claude`, `codex`, `droid` on `PATH` and the usual install folders; agents the user lists in `agents.json` (bring your own key: a `like` CLI pointed at the user's endpoint through `env`, `$VAR` copies a variable from Kelvin's environment, `$$` writes a literal `$`, no key is stored; an entry named like a detected agent replaces it; two entries with one name are an error). Launch: see "How an agent runs" | `crates/app/src/shell/agentbar/agents.rs` |
| The agent process: started in Kelvin's work folder with a cleared environment, prompt on stdin; stdout read as Claude stream-json, Codex `exec --json` or plain lines; stderr tail kept for the error; stop kills and waits | `agentbar/run.rs` |
| Conversation per project, beside Kelvin's settings (`<settings>/agent/conversations/<stem>-<hash>.json`), 50 turns kept, the agent's session id kept per agent and passed back (`--resume`, `exec resume`, `-s`) when it matches `^[A-Za-z0-9_-]{1,128}$`; a file that does not parse is kept aside as `.json.unreadable` and the bar says so | `agentbar/store.rs` |
| The bar: transcript of the last 3 requests, live step rows, the waiting row with Accept/Reject keys, elapsed time and Stop, the agent chip (cycles agents), the empty state naming the config file with a "Look again" button; every open rescans the agents. While a proposal of the bar's agent waits, the bar collapses to the waiting row and the input, and the canvas frames the change above it (`agentbar::covered_below` in `panel_insets`) | `agentbar/view.rs`, `agentbar/mod.rs` |
| Canvas ghost diff: added copper tinted, removed items struck, moved parts as was/now with an arrow and a "U2 2.00 mm" pill, changed items as was/now (the move arrow runs under both outlines over a panel-coloured halo); on the schematic the changed items are lit on the proposed sheet, with the old box outlined, an arrow and the distance; a region DRC before and after on a worker thread (1 mm around the change) gives "DRC near the change: N new, M cleared"; a stale proposal is shown again on the current design and waits for a second accept, never applied over the user's edit; a proposal is keyed by project identity (`ProjectKey`: design folder and the engine's nonce) and is refused on any other project; the proposal card lists the agent's own named calls (`item.move  ids U2, dx 3`), not resolved uuids and nm; a DRC that cannot run says why | `crates/app/src/shell/ghost_diff.rs`, `attach.rs` (`propose`, `ghost_tick`), `plugins/ghost.rs` |
| Keys: `kelvin.Agent.bar` ⌘J, `kelvin.Agent.stop` ⌘.; palette entries disabled without a project or a run | `keymap.rs`, `palette/enable.rs` |
| Attach protocol: the hello carries `run` (from `KELVIN_AGENT_RUN`), so the bar knows which attached session is its own agent | `crates/cli/src/session.rs`, `attach.rs` |
| Design review in the engine facade: power, decoupling, crystal, pairs, thermal (silk is left to KiCad's DRC), with the thresholds and their sources in `CHECKS` and the constants at the top of `review/mod.rs`; findings are warnings, and advisories where no published number exists | `crates/engine/src/ax/review/` |
| Review on every surface: MCP `check {review: true, checks, pin}` (`review: false` runs the plain DRC; all three described in the schema), `kelvin ax review [--checks A,B] [--per-rule N] [--pin]`, the bar (an agent calls `check {review: true}`) | `crates/cli/src/ax/{mod,shell,surface,reply}.rs` |
| Review pins: `pin: true` drops one pin per shown finding on the board and one on the first part's symbol, through `vcs.pin_add`; an open pin by "Kelvin review" for the same check and items is not repeated, whatever its measured numbers | `review/pins.rs` |
| Stand-in agent for tests and scripted runs (speaks Claude's stream-json; reaches Kelvin through the configured `kelvin mcp --attach`, or the attach port directly) | `tools/agentbar/stand-in-agent.py` |
| Scenes `agent-bar`, `agent-bar-dark`, `agent-bar-empty`, `agent-bar-waiting`, `agent-ghost`, `agent-ghost-dark`, `agent-ghost-added`, `agent-ghost-removed`, `agent-ghost-stale` (the plugin ghost is the plugins lane's `plugin-proposal`, the schematic one `proposal`) | `agentbar/scenes.rs`, `shell/mod.rs` |

## How an agent runs (since the critic's review of 2026-12-04)

Every agent starts in a folder that Kelvin owns, one per project and stable, so that session resume finds it:
`<settings>/agent/work/<stem>-<hash>/` (the same key as the conversation file, `store::key_of`). It never runs in the project folder.
The environment is cleared and rebuilt from an allowlist: `PATH`, `HOME`, `USER`, `LOGNAME`, `LANG`, `TZ`, `TMPDIR`, every `LC_*`,
the Windows equivalents (`USERPROFILE`, `USERNAME`, `HOMEDRIVE`, `HOMEPATH`, `APPDATA`, `LOCALAPPDATA`, `SystemRoot`, `SystemDrive`,
`TEMP`, `TMP`, `PATHEXT`, `ComSpec`), the agent's own config pointer (`CLAUDE_CONFIG_DIR` for Claude, `CODEX_HOME` for Codex, so a
user who moved them stays logged in), the variables the user's `agents.json` entry names, and `KELVIN_AGENT_NAME`/`KELVIN_AGENT_RUN`.
A detected agent that logs in through an API-key variable needs an `agents.json` entry that names it (`"env": {"ANTHROPIC_API_KEY": "$ANTHROPIC_API_KEY"}`).
The prompt goes on stdin; no user text and no stored session id becomes an option. A session id is used only if it matches
`^[A-Za-z0-9_-]{1,128}$` (when read from the agent's output, when loaded from the conversation file, and at launch).

| Agent | Flags | What they do (source) |
| --- | --- | --- |
| Claude | `-p --output-format stream-json --verbose --setting-sources user --mcp-config <inline JSON> --strict-mcp-config --tools "" --allowedTools mcp__kelvin --append-system-prompt <brief> [--resume <id>]`, prompt on stdin | `--setting-sources user`: no project or local settings, so no project hooks, `apiKeyHelper` or `statusLine`; `--tools ""`: no built-in tools; `--strict-mcp-config`: only Kelvin's server (`claude --help`, 2.1.336). The MCP config is passed inline, so no config file is left behind. The MCP tool timeout is 100,000,000 ms by default (`MCP_TOOL_TIMEOUT ?? 1e8` in the 2.1.336 binary), so a waiting proposal is not cut |
| Codex | `exec --json --ignore-user-config --skip-git-repo-check --ignore-rules -C <work> --disable shell_tool,apps,browser_use,browser_use_external,computer_use,image_generation,in_app_browser,plugins,remote_plugin,view_image,tool_suggest -c approval_policy="never" -c web_search="disabled" -c default_permissions="kelvin" -c permissions.kelvin.filesystem={":minimal"="read","<work>"="read","<codex dir>"="read","/tmp"="none","/private/tmp"="none","/var/tmp"="none"} -c mcp_servers.kelvin.{command,args,env} -c mcp_servers.kelvin.tool_timeout_sec=86400 [resume <id>] -`, prompt on stdin | `codex exec --help` and `codex features list` (0.172.0); permission profiles from developers.openai.com/codex/permissions. `unified_exec` cannot be switched off (it stays `true` under `--disable` and `-c features.unified_exec=false`), so Codex keeps an exec tool, fenced by the profile. `--ignore-user-config` keeps the user's `config.toml` out (its MCP servers, which run outside the sandbox, and any `sandbox_mode`); the login in `$CODEX_HOME` still works ("auth still uses `CODEX_HOME`", `codex exec --help`). The program's folder is readable unless it is the home folder itself. The shared temporary folders are closed (unix only) |
| Droid | `exec -o stream-json --cwd <work> --only-tools MCP:kelvin --append-system-prompt <brief> [-s <id>]`, prompt on stdin; the MCP server in `<work>/.factory/mcp.json` | `droid exec --help`. Droid does not read MCP servers from `--settings` (measured: `--only-tools MCP:kelvin` answers "Unknown tool identifier(s)" with the server in a `--settings` file, and lists `mcp_kelvin_summary` with it in the working folder's `.factory/mcp.json`), so the lane's first Droid adapter never had Kelvin's tools |

Measured restrictions (no account used: scratch `HOME`, the CLIs stop at their login):

- Claude, `~/kelvin-build/tmp-agentbar/proof/hook-proof.sh`: the real `claude` 2.1.336 with a project whose `.claude/settings.json` has a `SessionStart` and a `UserPromptSubmit` hook. Started the old way (cwd = project): both hooks ran, 3 hook files written, the hook's environment held `CANARY_SECRET=leak-me`. Started the new way (Kelvin's work folder, `--setting-sources user`): no hook ran. Output in `proof/claude-old-way.jsonl` (2 `SessionStart` hook events) and `proof/claude-new-way.jsonl` (no hook event).
- Codex, `codex sandbox -P kelvin` with the profile above: `cat` of a file in the home folder: "Operation not permitted"; `ls` of the home folder: not permitted; a write in the work folder: not permitted; `curl https://example.com`: "Could not resolve host"; a read in the work folder: allowed. `codex exec` with the full flag set starts, opens a thread and stops at the login (401). The profile needs Codex's own folder readable: without it the fs helper fails "execvp() of codex: Operation not permitted".
- Droid, `droid exec --list-tools --only-tools MCP:kelvin` with the server in the work folder: allowed tools `mcp_kelvin_summary`, `script-cli`, `tool-search-cli`, `wait-for-script-cli`. Script is Droid's tool composer ("no imports, require, Node globals, or direct filesystem or network access; every external action goes through tools"). `--remove-tools` cannot be combined with `--only-tools`.

Since the final critic (N1, N2), measured with the real `codex` 0.172.0, scratch `CODEX_HOME`, no account (it stops at its 401):

- A user MCP server in `config.toml` (`~/kelvin-build/tmp-agentbar/final/codexspy/`, the critic's spy): with the old flags it starts beside Kelvin's (`started usertool`); with `--ignore-user-config` only `started kelvin`.
- `codex sandbox -P kelvin`, old profile against new: `cat` of a canary in `/tmp` and `/private/tmp`, `ls /var/tmp` and a write in `/tmp` all worked before; all answer "Operation not permitted" now. A read in the work folder still works.

Windows (N3): no fence of Codex has been measured there, and the PC's rules forbid the machine-wide setup that Codex's Windows sandbox may need. On Windows the bar does not offer Codex and says "Codex is not offered on Windows yet: Kelvin has not yet seen Codex's sandbox hold it to Kelvin's tools and folder there." The `#[ignore]` test `interactive_codex_is_fenced_to_kelvins_tools_and_folder` (no window, no person, about 2 minutes) proves the fence with the real `codex`: the user's MCP server never starts, a file outside the work folder cannot be read, nothing can be written outside or inside it, the home folder cannot be listed. When it passes in `C:/kelvin-build/run-interactive-tests.cmd`, delete `agents::offered`'s Windows branch. It needs the name added to the runner's part 2 list (the runner is the orchestrator's file). A network probe is left out: no test may reach the network.

## What `lane/workspace` must keep when it merges (critic I8)

Checked on the merged tree (`9b7d41429`, `v02` at `663d5201c`): `hand_app_to` and `hand_tab_to` never touch `engine_nonce` or `agent_bar` (1, 3); `agents` is swapped twice, so it stays with its tab and only `events` moves to the shown tab (2, 4); 5 is fixed by N4 (`95e6ba3fd`), 6 by N5 (`612ac190b`), and the parked bars are polled in `workspace::poll` since N5 (3). The merge had one compile fault: two workspace tests built `Event::Connected` without this lane's `run` field; they pass `run: None` now (in the merge commit).

A proposal is keyed by project identity, not by the active tab: `Pending.project` is `ProjectKey { dir, nonce }`, where `dir` is the design folder and `nonce` is `State::engine_nonce`, a fresh random number set in `State::install` each time an engine is installed. `settle_proposal` refuses and drops a proposal whose key differs from the State in front ("the proposal was made on a project that is no longer in front"); `ghost_tick` hides the ghost and `ghost()` draws nothing in that case. Test: `a_proposal_settles_only_on_the_project_it_was_made_on` (two tabs with a copy of the same project are two keys).

For the workspace lane's `hand_app_to`/`hand_tab_to`:

1. Do not swap `engine_nonce` between tabs: it belongs to the tab's engine, like `engine`. If a tab's engine moves to another `State`, move its nonce with it.
2. `agents` (with `pending` and `ghost`) moves to the incoming tab today. That is safe now: a pending proposal from the parked tab no longer applies to the incoming tab's design, its ghost is hidden, and accept or reject refuses it. Better: settle (reject) the pending proposal of the leaving tab on a switch, as `agents_forget_project` does, or keep `agents.pending` with its tab.
3. `agent_bar` (the running `Process`, the conversation, the run's sessions) stays with its tab. Either move `agent_bar` together with `agents` in `hand_app_to`, or call `agentbar::poll` for parked tabs too; otherwise a parked tab's agent output is read only when the tab returns (nothing is lost: the reader threads buffer it).
4. `agentbar::waiting` and `covered_below` read `s.agent_bar` and `s.agents` of the same `State`; keep them together or the canvas inset is wrong.
5. `agents.port` (final critic N4): `setup` sets it once, on the first `State`; `hand_tab_to` moves only `agents.events`. Move `port` with `events`, or a second tab's bar says the port is taken. Fix and test after `v02` holds `lane/workspace` (the orchestrator says when).
6. `Event::Connected` has no session (final critic N5), so it goes to the front tab. Route it by the run: to the `State` whose `agent_bar.running.run` matches the connecting agent's `KELVIN_AGENT_RUN`, else the front tab. Fix and test at the same merge.

## Review thresholds (since the critic's review)

Rails: a net is a rail when a global power symbol names it (ground when the symbol's name is a ground word: GND, VSS, EARTH, CHASSIS; `PWR_FLAG` is not a rail symbol), or when it has a `power_out` pin, or `power_in` pins on two or more parts; without a symbol, a pin-identified rail is ground only by its name (`GND*`, `*GND`, `VSS*`, `EARTH*`, `0V` exactly). Volts come from the name. Parts: capacitors by reference (`C`, `CP`, `CT`, `CV`; not `CR`, the IEEE 315 diode prefix) or library (`Capacitor*`, `Device:C*` but not a crystal) with two pads; connectors and sockets by reference (`J`, `P`, `CN`, `CON`, `BUS`, `TP`) or by words in the symbol id, or in the footprint id outside the `Package_*` and `Housings_*` libraries, so a chip in a DIP or PLCC socket footprint is still a chip (socket, SIMM/`SIM<n>`, DIMM, conn, header, edge, slot, module, bus, PCI, terminal, jack, testpoint, mounting hole); passives by the `Device` and `Jumper` symbol libraries; active parts have a `power_in` pin.

| Check | Rule | Severity | Source |
| --- | --- | --- | --- |
| decoupling | each `power_in` pin of an active part on a power rail has a two-pad capacitor from that rail to ground within 6.35 mm in a straight line (a pin at exactly 6.35 mm passes); no such capacitor anywhere on the board is reported first | warning | Microchip, "Decoupling Capacitors": trace from pin to capacitor within one-quarter inch |
| pairs | P/N nets (KiCad's `match_dp_suffix`) routed side by side for half their length: USB 2.0 1.27 mm; PCIe, SATA, USB 3, HDMI, MGT/GTx 0.127 mm; DDR4 DQS and CK 0.15 mm; any other pair over 0.127 mm; USB-C sideband (`SBU`, `CC`, `VBUS`, `AUX`) and DisplayPort lane names are not USB 2.0 | warning; advisory for other pairs | TI SPRAAR7J (50 mil USB 2.0, 5 mil high-speed serial); Intel Agilex 7 EMIF DDR4 skew matching (under 1 ps, 0.15 mm at 6.7 ps/mm) |
| thermal | through-hole leads join a pour solidly: one finding per pour; mounting holes and pads named `SH`, `MP*` or without a number are not leads | warning | IPC-2221A 9.1.3 (qualitative) |
| thermal | two-pad SMD parts with pads up to 1 mm joined solidly on one pad only: one per pour | advisory | none published |
| crystal | crystal, load capacitors and the IC pins on its nets span over 50 mm², or the IC pin over 10 mm away; no load capacitor | advisory | ST AN2867 is qualitative |
| power | a rail with one pad; two names for one voltage; power tracks under 0.2 mm and over 3 mm long | advisory | none published |

The driver of a crystal is a part on its nets with four or more pads that is not a capacitor, a connector or a passive (an IC whose symbol declares no power pins counts). A rail's `fed_by` is a part with a `power_out` pin on it, else the first connector on it that is not a test point. Silk is left to KiCad's DRC (`silk_over_copper`), which already reports it.

## Evidence (after the critic's review, 2026-12-04)

Tests on the PC (`pc-sh agentbar`, debug build in `C:/kelvin-build/target-v02-agentbar`, `KELVIN_OFFLINE=1`):

- `cargo test -p kelvin-app -- shell::agentbar shell::attach`: 19 passed, 0 failed (at bc3beaa17, 14.2 s).
  - `a_stand_in_agent_proposes_through_the_bar_and_the_accepted_move_undoes_in_one_step`: the project copy holds a hostile `.claude/settings.json` (a `SessionStart` hook). The stand-in records its cwd, argv and environment names: the cwd is Kelvin's work folder, not under the project; `KELVIN_REF` and `CARGO_PKG_NAME` from the test's environment are absent; argv holds `--setting-sources user`; the prompt arrived on stdin. A second prompt that starts with `-` ("-5 V rail aside: how many parts") reaches the agent as text. One undo restores the accepted move. A conversation file that does not parse is renamed to `.json.unreadable` and the bar says so.
  - `a_proposal_settles_only_on_the_project_it_was_made_on`, `a_waiting_proposal_is_framed_above_the_open_bar`, `a_schematic_proposal_shows_where_the_symbol_was` (the was box sits 25,400 IU left of C1's new box, overlay of 2 shapes).
  - Detection and launch tests: typed `ConfigError`s, `SameName`, `$$` for a literal `$`, a configured "Claude" replaces the detected one, the environment allowlist, an invalid session id dropped at launch and at load, Codex's and Droid's flag sets, `sets_sandbox_mode`.
- `cargo test -p kelvin-engine --lib ax::review`: 5 passed (`only_active_parts_with_power_pins_need_decoupling`, `a_renamed_rail_keeps_its_findings`, `a_crystal_loop_is_advisory_and_a_usb2_skew_under_50_mil_passes`, voltages, pair interfaces).
- `cargo test -p kelvin-cli`: 2 passed, including `the_agent_tool_list_stays_within_ten_thousand_bytes`.
- MCP over `kelvin mcp` on pic_programmer: `tools/list` 10,006 B as one JSON-RPC line, 9,972 B as the compact result object, 12 tools. `check` lists `review` ("Design review."), `checks` ("Review checks; default all.") and `pin` ("Review: pin findings."). `check {review: false}` runs the plain DRC (`check: drc | scope: board | warnings: 46`, 128 ms); `check {review: true, checks: ["decoupling"], pin: false}` returns the 2 decoupling warnings.
- Snapshots judged, 1440×900, `--realtime --at 3`: `snaps2/agent-bar-waiting.png` (the bar collapsed to "The proposal is on the canvas above" with Accept and Reject keys, the input row with Stop and the clock; the U2 ghost, its 3.00 mm arrow with a halo and the DRC pill sit above the bar); `snaps2/proposal.png` (schematic: the card reads `item.move  dx 2.54, ids C1`, the was box around C1's old place, the arrow and "moved 2.54 mm"). Earlier this round: `agent-ghost-added`, `agent-ghost-removed`, `agent-ghost-stale` scenes.
- The hostile-project proof with the real `claude` 2.1.336 (scratch `HOME`, no account; it stops at the login): see "How an agent runs".

## Review on the critic's boards (rerun after the fixes)

Warnings / advisories: video 10/3, pic_programmer 2/0, pic_programmer with VCC renamed `+10V` 2/0 (the rail reads 10 V and keeps both findings), vme-wren 17/46, multichannel 0/0, stickhub 0/2, royalblue54L_feather 0/1, cm5_minima 4/5, openair-max 5/5, tiny_tapeout 0/1, kit-dev-coldfire 0/1. Outputs in `~/kelvin-build/tmp-agentbar/rev2/`.

Every finding of video and pic_programmer, classified against the schematic (pin types read from the symbols) and the board:

| Board | Finding | Class | Reason |
| --- | --- | --- | --- |
| video | U6.20 +5V, nearest C38 at 50.6 mm | right | 74-series chip, `power_in` VCC on +5V, no 100 nF near it |
| video | U3.20, U5.20, U4.20 +5V, nearest 21 to 24 mm | right | same: 20-pin logic, VCC `power_in` |
| video | U22: 8 pins on +5V, nearest C11 at 22.9 mm | right | the FPGA's VCC pins are `power_in`; its capacitors sit on the other side |
| video | U1.8, U21.8 +5V, nearest 21.9 and 21.4 mm | right | 8-pin chips, VCC `power_in` |
| video | U24: 2 of 8 pins, nearest 14 mm | right | 6 of its pins have a capacitor within 6 mm, 2 do not |
| video | U23: 3 of 8 pins, nearest 9.6 mm | right | same, 3 pins past 6 mm |
| video | U2.10 +5V, nearest C18 at 7.4 mm | right, marginal | 1.4 mm past the limit |
| video | X1 loop with U23, C49, C50: 96.8 mm², pin 19.1 mm (advisory) | right as a heuristic | U23 drives X1 (its nets), routed across |
| video | X3 loop with U20 and CV1: 65.5 mm², pin 7.8 mm (advisory) | right as a heuristic | CV1 is the trimmer load capacitor, U20 the driver |
| video | X2 loop with U10, C65, C66: 55.3 mm², 2 vias (advisory) | right as a heuristic | U10 drives X2 |
| pic_programmer | U2.14 VCC, nearest C1 (100 µF) at 33.3 mm | right | 74HC125 `power_in` VCC, only the bulk capacitor on the rail |
| pic_programmer | U4.5 VCC, nearest C1 at 16 mm | right | pin 5 is the regulator's `power_in` Vin |

Wrong: 0 of 13 on video (the critic counted 9 of 22 wrong before: SIMM sockets U12 to U19 and the PCI edge BUS1 as chips, CV1 as a crystal driver; all gone, test `only_active_parts_with_power_pins_need_decoupling`), 0 of 2 on pic_programmer (the DIP sockets U1, U5, U6 and the output side of U3 are no longer checked).

Known limit: a part whose symbol declares no `power_in` pin (video U10 BT812, openair U7 from easyeda2kicad with unspecified pins) is not checked for decoupling. It is still found as a crystal driver (four or more pads).

## Outcome of each critic finding

| Finding | Outcome | Evidence |
| --- | --- | --- |
| B1 project folder, hooks, environment | fixed | Kelvin-owned work folder, `env_clear` plus allowlist, `--setting-sources user`; real `claude`: old way 3 hook files and `CANARY_SECRET` in the hook, new way no hook; app test: cwd outside the project, no Kelvin variables (3e8933823) |
| I1 Codex and Droid not fenced | fixed, Codex with one opt-in case | Codex permission profile checked with `codex sandbox -P kelvin` (home read, home list, write, network denied; work folder read allowed); Droid `--only-tools MCP:kelvin` lists only Kelvin's tool plus its composer; a user `sandbox_mode` makes the bar ask once (`consent.json`) |
| I2 Codex 60 s timeout | fixed | `mcp_servers.kelvin.tool_timeout_sec=86400`; Claude's default is 1e8 ms |
| I3 user text and session ids as options | fixed | prompt on stdin, `session_id_ok` at read, load and launch; test prompt "-5 V rail aside: …" |
| I4 open bar hides the proposal | fixed | the bar collapses to `WAITING_H` while a proposal waits and `covered_below` joins the canvas insets; test `a_waiting_proposal_is_framed_above_the_open_bar`; `agent-bar-waiting.png` |
| I5 rail names misread | fixed | rails by power symbols, `power_out`, `power_in` on 2+ parts; ground only by its words; `a_renamed_rail_keeps_its_findings` (+10V keeps 2 findings) |
| I6 sockets as ICs, 9 of 22 wrong | fixed | 0 wrong of 13 on video, 0 of 2 on pic (table above) |
| I7 one skew limit | fixed | per interface with sources (TI SPRAAR7J, Intel DDR4), unknown pairs advisory; stickhub U2D at 1.13 mm passes |
| I8 proposals keyed by the tab | fixed for this lane, notes for `lane/workspace` | `ProjectKey {dir, nonce}`; `a_proposal_settles_only_on_the_project_it_was_made_on`; the section "What `lane/workspace` must keep" |
| I9 MCP schema | fixed | `review`, `checks`, `pin` described; `review: false` runs the DRC; 10,006 B line, test caps it at 10,000 B of result |
| I10 one choice, dozens of findings | fixed | thermal: one finding per pour; tombstones advisory; power tracks only over 3 mm long and advisory (vme-wren 17 warnings, the rest advisory) |
| m1 silk duplicates DRC | fixed | the silk check is gone; KiCad's `silk_over_copper` reports it |
| m2 leftover `mcp-<run>.json` | fixed | Claude's config is inline, Codex's is `-c` options, Droid's `.factory/mcp.json` lives in the work folder and is rewritten each run; nothing is written beside the conversations |
| m3 card shows uuids and nm | fixed | the card shows the asked calls (`item.move  dx 2.54, ids C1`; `proposal.png`) |
| m4 literals | fixed | `view.rs` and `ghost_diff.rs` use `space::*`, `chrome::lifted`, `presence_dot` |
| m5 empty state, rescan | fixed | "Look again" button; `toggle` rescans whenever no run is active |
| m6 ghost states without scenes, faint arrow | fixed | scenes `agent-ghost-added`, `-removed`, `-stale`, `agent-bar-waiting`; arrow with `ARROW_GAP` and a panel halo |
| m7 ghost on the UI thread | not fixed, measured | `of_calls` per revision: video 0.4 to 16.6 ms, stickhub 29 to 164 ms on a loaded PC; moving it off the UI thread needs a second engine copy, left for the polish phase |
| m8 typed errors | fixed | `ConfigError`, `Drc::Unavailable(cause)` shown in the pill, `Drc::NotRun`, `pad_name` forward removed |
| m9 unparseable conversation replaced | fixed | renamed to `.json.unreadable`, the bar shows the problem |
| m10 pin dedup on note text | fixed | key is `check · items:`, matched as a prefix of the open pin's note |
| m11 literal `$` | fixed | `$$` writes `$` |
| m12 name collision | fixed | a configured agent replaces the detected one of the same name; two configured with one name is `ConfigError::SameName` |
| m13 full environment inherited | fixed | allowlist (see B1) |

## Final critic (2026-12-05): outcome of each finding

The report is `~/kelvin-build/critic/agentbar-final.md`. The orchestrator's order: N1, N2 and N3 in one commit each; the named minors; N4 and N5 after `lane/workspace` is in `v02`; N6 a follow-up row.

| Finding | Outcome | Evidence |
| --- | --- | --- |
| N1 Codex loads the user's MCP servers | fixed | `--ignore-user-config`; the critic's spy: old flags start `usertool`, new flags only `kelvin`; launch test asserts the flag |
| N2 Codex profile opens `/tmp` | fixed | `"/tmp"`, `"/private/tmp"`, `"/var/tmp"` = `"none"` on unix; `codex sandbox -P kelvin`: canary read, `/var/tmp` list and `/tmp` write worked with the old profile and are refused with the new one; the work folder still reads |
| N3 fence unproven on Windows | withheld until proven | Codex is not offered on Windows and the bar says why (test `codex_is_withheld_on_windows_and_the_bar_says_why`); `#[ignore]` test `interactive_codex_is_fenced_to_kelvins_tools_and_folder` for the runner; not run by this lane anywhere |
| N4 second tab's port | fixed | `hand_tab_to` gives both tabs the window's port; test `a_new_tab_reaches_agents_on_the_windows_port` opens a second tab and starts the stand-in there |
| N5 `Connected` routed to the front tab | fixed | `State::owns_agent_event`: a `Connected` with a run goes to the tab whose bar started that run, the rest by session as before; `workspace::poll` reads parked bars; test `an_agent_that_connects_after_a_tab_switch_works_on_the_tab_that_started_it` (the switch happens before the agent connects; the proposal waits in the first tab, the shown tab has no session, the accepted move lands in the first tab's copy only) |
| N6 ghost on the UI thread | fixed | `Engine::aside` (a `Design::snapshot` with the project and revision) and `ghost_diff::of_calls` on a `kelvin-ghost` thread, its `JoinHandle` tagged with the revision; `ghost_tick` takes a finished job and starts one for a newer revision; a proposal is framed when its ghost arrives. The test asserts that a tick after the user's edit returns with the job still out. Scenes `agent-ghost` and `agent-bar-waiting` judged after the change (`~/kelvin-build/tmp-agentbar/snaps4/`): framed at 491 % as before, the waiting one above the open bar; the DRC delta from the snapshot engine reads "51 new, 0 cleared", the same as from the live engine before. Left on the UI thread: the one preview in `propose` that decides whether the proposal changes anything at all (once per proposal, not per edit) |
| m1 stale ghost shows a UUID | fixed | "U1 no longer exists": the stale text names what the agent asked for (`ghost_diff::stale_words`); test `a_ghost_follows_the_users_edit_and_the_stale_proposal_waits_for_a_second_accept` deletes U1 under a waiting proposal; scene `agent-ghost-stale` judged (`~/kelvin-build/tmp-agentbar/snaps3/agent-ghost-stale.png`: the pill reads "No longer applies: U2 no longer exists" above the old place, the card still lists `item.move  dx 3, ids U2`) |
| m2 Accept and Reject twice | follow-up row | judgement: the waiting row names the keys, the card holds the buttons; left for the design pass |
| m3 socketed ICs skipped | fixed | footprint words count only outside `Package_*` and `Housings_*`; pic_programmer now checks U1, U5, U6 (3 new warnings on VCC_PIC, nearest C6 at 10.6 to 19.6 mm, right by the rule); video's SIMM sockets and PCI edge stay connectors |
| m4 `CR` as a capacitor | fixed | capacitor references are `C`, `CP`, `CT`, `CV` |
| m5 reach 6 mm, straight line | fixed | 6.35 mm, "in a straight line" in the rule text; sonde xilinx U1.14 at exactly 6.35 mm passes (test `a_pin_at_a_quarter_inch_passes`) |
| m6 pairs by substring | fixed | `SBU`, `_CC`, `VBUS`, `AUX` and DisplayPort lane names are not USB 2.0; jetson's SBU pair is an advisory now |
| m7 schema text | fixed | `checks` names the five checks; the review's default per check is 3, the same as the DRC's and the schema's; `tools/list` test passes |
| m8 Codex config layers, home folder readable | fixed | `--ignore-user-config` makes the layer question moot; a program directly in the home folder no longer opens it (launch test) |
| m9 pins written without a proposal | recorded | listed as an exception under Decisions |
| m10 mechanical pads as leads | fixed | mounting holes (reference `H`, or `mountinghole` in the footprint id with separators removed) and pads `SH`, `MP*` or without a number are skipped; jetson's GND finding drops `H5.1`, `J7.SH`, and `J8.MP1`, `J19.SH` vanish |
| m11 test point as a rail feed | fixed | `fed_by` skips test points; jetson's `+3V3` is fed by `J12`, `+1V8` by none |

Tests on the PC after the merge of `lane/workspace` and N4 to N6 (`027f97a35` plus the progress commit): `cargo check --workspace --all-targets` passes; `cargo test -p kelvin-app -- shell::agentbar shell::attach shell::workspace` 51 passed, 1 ignored; `cargo test -p kelvin-engine --lib ax::review` 7 passed; `the_agent_tool_list_stays_within_ten_thousand_bytes` passes; `cargo xtask comments`: 0 forbidden.

Tests on the PC after the minor fixes, before that merge (`C:/kelvin-build/target-v02-agentbar`): `cargo test -p kelvin-app -- shell::agentbar shell::attach` 20 passed, 1 ignored (the interactive Codex test); `cargo test -p kelvin-engine --lib ax::review` 7 passed; `the_agent_tool_list_stays_within_ten_thousand_bytes` passes; `cargo xtask comments`: 0 forbidden.

Review after these fixes (PC, `kelvin ax review --per-rule 1000`, warnings/advisories, time): video 10/3 (915 ms), pic_programmer 5/0 (151 ms), sonde xilinx 1/0 (112 ms), jetson 7/39 (1,598 ms), interf_u 6/1, complex_hierarchy 1/0, vme-wren 17/46 (2,726 ms), stickhub 0/2. Outputs in `D:/kelvin/build/tmp-v02-agentbar/rev3/`.

## Re-check (2026-12-05): outcome of each finding

The report is `~/kelvin-build/critic/agentbar-recheck.md`; its tests are in this lane's `agentbar/tests.rs` under their own names.

| Finding | Outcome | Evidence |
| --- | --- | --- |
| I1 run ids repeat across tabs | fixed | a run id is 128 bits from two `RandomState` hashes of the time, as `engine_nonce`; `recheck_two_tabs_two_runs_each_agent_joins_its_own_tab` passes on the PC |
| I2 Stop leaves a shim's child; a closed tab's session moves on | fixed | unix: `process_group(0)` at spawn, `killpg(SIGKILL)` on stop and drop; Windows: a Job object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, `TerminateJobObject` on stop, closing the handle on drop. Stop denies the run's id and sessions (`Agents::deny`); `route_agent_event` turns a denied session's call away with an error in any tab; `hand_sessions_to` stops the closing tab's bar first and hands its deny lists on. `recheck_stop_stops_the_agent_for_good` and `recheck_a_closed_tabs_agent_does_not_reach_the_next_tab` pass on the PC (Windows, the `claude.cmd` shim running python); after the run only the PC's two older `python.exe` processes remain. Unix measured with a standalone program on the Mac: a shim's grandchild survives `child.kill`, and `killpg` on the group ends it. Not covered: a grandchild started in the microseconds between spawn and `AssignProcessToJobObject` |
| I3 `propose` previews on the UI thread | fixed | `propose` hands the preview to a `kelvin-proposal` thread on `Engine::aside` and returns; `proposal_tick` takes the result, answers "changes nothing" or the error, or makes the proposal and starts the ghost; a design that moved meanwhile is previewed again. A proposal in flight is dropped with an answer when the agent leaves, the project changes or the user stops the run. Test: the stale-ghost test asserts that `propose` returns with the preview out and no proposal yet. The critic's `recheck_jetson_ghost_timings` on jetson (PC, debug, run on a throwaway snapshot, not kept in the lane): `propose` on the UI thread 2.3 ms (511 ms before); proposal and ghost arrive after 1.08 s (the preview, then the ghost's own preview, one after the other); a tick after a user edit 1.5 to 2.2 ms with the job out; the ghost catches up in 0.87 to 1.02 s; the DRC delta in 18.3 s, "27 new, 0 cleared" |
| m1 USB-C receptacle as an active part | fixed | `receptacle`, `typec` are connector words, `USB` a connector reference; test `a_usb_c_receptacle_is_a_connector` (cm5_minima USB701) |
| m2 USB-C SuperSpeed lanes as USB 2.0 | fixed | interfaces are read from the last path segment; `USBSS*` and `USBC*` with `_TX`/`_RX` are high-speed serial; the sheet path still marks a plain `D_P` under `/USB/` as USB 2.0 (test `pair_limits_follow_the_interface`) |
| m3 Codex hooks | fixed | `--disable hooks` (`codex features list`: `hooks stable true`); the launch test asserts it |
| m4 Droid's `Script` | interactive test | `interactive_droids_script_tool_cannot_read_outside_its_folder` (`#[ignore]`; it uses the user's Droid login and one short model call): asks Script to print a canary outside the work folder and fails if the canary appears. Needs a name in the runner |
| m5 Codex without config.toml | fixed | a failed Codex run ends with "Kelvin starts Codex without your config.toml, so its model and provider settings do not apply: sign in with `codex login`, or name your key in agents.json" |

Tests on the PC after the re-check fixes (`ec7a95829`): `cargo check --workspace --all-targets` passes; `cargo test -p kelvin-app -- shell::agentbar shell::attach shell::workspace` 54 passed, 2 ignored (the two interactive tests); `cargo test -p kelvin-engine --lib ax::review` 8 passed; `the_agent_tool_list_stays_within_ten_thousand_bytes` passes; `cargo xtask comments`: 0 forbidden; after the runs only the PC's two older `python.exe` processes are left. Five tests that read a proposal right after the agent's call now wait for the preview thread (`previewed` in the attach tests, the workspace `agent_ask`, `until` in the bar tests); the tab-switch test ticks parked tabs through `workspace::poll`, as the app does each frame.

## Decisions

- Kelvin bundles no key and makes no network call: it starts the agent CLI the user installed, which uses its own login or the endpoint and key the user put in `agents.json` (`$VAR` copies from Kelvin's environment; no value is stored by Kelvin).
- Each agent is fenced to Kelvin's tools and its work folder by its own CLI's flags: see "How an agent runs". Codex ignores the user's `config.toml`, so a user `sandbox_mode` no longer applies and the consent prompt is gone. On Windows Codex is not offered until its fence is measured there.
- Every edit is a proposal: the agent's `edit` call returns only when the user accepts or rejects. The bar never applies anything on its own.
- Conversations live beside Kelvin's settings, not in the project folder, so a repository never picks them up.
- A plugin's parked proposal gets a ghost but no DRC delta (the parked draft is not re-runnable as calls).
- Review pins go through `vcs.pin_add` (from `lane/diff`, in `v02` since its merge). This lane did not merge `lane/diff` on its own: it calls the command by name, and a build without it refuses `pin: true` with "this Kelvin build keeps no review pins".
- Review pins are the one write an agent makes without a proposal: `check {review: true, pin: true}` adds pins to `<project>.kelvin-review.json`. A pin is a note beside the design, not a design edit, in a file of Kelvin's own beside the project (final critic minor 9: listed here as an exception rather than routed through a proposal).
- `review`, `checks` and `pin` are described in the MCP schema of `check` (the orchestrator's decision 7); `review: false` is the plain DRC.
- Review thresholds come from a published source per interface; a check with no published number (crystal loop, one-pad rail, two names for one voltage, thin power tracks, tombstone pads, unknown pairs) is an advisory, listed apart from the findings and never counted as one.

## Review pins, proven on a trial merge with `lane/diff`

Before `v02` took `lane/diff`, a trial merge (aborted afterwards) built `kelvin` with both lanes. On a copy of pic_programmer, `kelvin ax review --checks decoupling --per-rule 3 --pin` wrote 6 pins to `pic_programmer.kelvin-review.json`: 3 on `pic_programmer.kicad_pcb` at the findings (186.69, 109.22 and so on) and 3 on the sheets that hold the parts' symbols (U1 on `pic_sockets.kicad_sch` at 93.98, 33.02; U2 and U3 on `pic_programmer.kicad_sch`), author "Kelvin review", note "decoupling · U2.14, C1: 1 pin on VCC has no capacitor within 5 mm; nearest is C1 (100µF) at 33.3 mm". A second run wrote none (`already: 6`). The pins appear in `lane/diff`'s compare view like any other pin; no screenshot of them was made in this lane (that view needs a project with git history).

The merge of `v02` (commit `1d563bea5`, which brings `lane/diff`) conflicted in three places, resolved as follows: `crates/cli/src/ax/shell.rs` takes `Operand::None` for the `review` command and counts 7 commands; the `check` description in `surface.rs` keeps `v02`'s scope sentences and adds "a design review with `review: true`"; `attach.rs` keeps `v02`'s numbered agent names and adds the `run` field and `agentbar::joined`, and `agents_forget_project` stops the bar's agent and bumps the project counter. `v02` no longer exports `ax::drawing_box`; the ghost uses the engine's `pcb::item_bbox::drawing_bbox` (the same box, dimensions included).

## What does not work or is not done

- The schematic ghost has no ERC delta (the board has the DRC delta); it shows the lit items, the old box, the arrow and the distance.
- Real-agent runs were not made: `claude`, `codex` and `droid` are installed here, but a run would use the user's accounts; every run used the stand-in. The flags were checked against each CLI's `--help`.
- Codex on Windows is withheld until `interactive_codex_is_fenced_to_kelvins_tools_and_folder` passes in the user's runner. That test and `interactive_droids_script_tool_cannot_read_outside_its_folder` need their names in `C:/kelvin-build/run-interactive-tests.cmd` (the Droid one needs a person's login, so part 3).
- Final critic minor 2 (Accept and Reject shown twice while a proposal waits): a design call, not changed.

## State after the merge of `v02` (2026-12-05, `fc4bc91fc`)

`v02` brought 97 commits (lane/parity, lane/smooth). One conflict, the import lines of `crates/cli/src/ax/mod.rs` (both sides kept: `ReviewArgs` and `CREATE_PROJECT_CALL`). On the PC: `cargo check --workspace --all-targets` passes (4 min 28 s; its warnings sit in 30 files, none on a line this lane wrote: the lane adds 4 lines to `keymap.rs`, the warnings there are at lines 12 and 696); app tests `shell::agentbar shell::attach` 19 passed; engine `ax::review` 5 passed; `the_agent_tool_list_stays_within_ten_thousand_bytes` passes; `cargo xtask comments`: 0 forbidden.
