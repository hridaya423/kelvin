# v0.2 onboard: first run and support prompt

Branch `t3/onboard-full-window-first-run`. Snapshots: `~/kelvin-build/tmp-onboard/snap` (script `~/kelvin-build/tmp-onboard/snaps.sh`, runs on the PC).

## The user's task

A new user does this once. Shortest path: press Next three times, then pick what to open. Each step has a working default. Writes happen at Finish, except appearance (at once) and agent configs (at Connect, Replace, or Next with boxes ticked).

## Done

- Full-window setup in `crates/app/src/start_wizard/`: Welcome (Light, Dark, Follow the system), Your KiCad, Connect your agents, Start.
- Agent detection and install in `crates/ax/src/ax/clients.rs` and `install.rs`: claude-code, codex, droid, cursor, claude-desktop, vscode, windsurf, gemini, zed. Zed and VS Code files keep comments and trailing commas. A different `kelvin` entry is replaced only on request (`--force`, or Replace in the setup).
- Update checks are on unless `kelvin.json` holds `false`. The first check waits for the setup to close.
- Support prompt (`crates/app/src/support.rs`) at the 5th start, again 10 starts after "Remind me later".

## Decisions

- Cancel keeps KiCad's behaviour: it asks, then writes default settings and library tables. It touches no agent config.
- Codex needs its program to connect (Kelvin does not edit `config.toml` by hand). Claude Code without its program gets `~/.claude.json` edited.
- "Star on GitHub" and "Sponsor" end the prompt for good, as "Never show again" does.

## Orchestrator review, 2026-12-08

- One Connect button (the footer one). Agents that were not found are one line; "Show files" lists their paths. Preferences has no agent page, so the line points to the attach command under "Any other agent".
- Each agent has its mark (`start_wizard/marks.rs`, sources in `docs/credits/agent-marks.md`).
- The support card sits at the window's bottom edge on the welcome screen, below the recent-project cards.
- The setup's top and bottom bars are `MASTHEAD_H` and `ACTIONS_H`: they are page bars, not dialog bars.

## Gates, 2026-12-08, on the PC

- `cargo check --workspace --all-targets`: exit 0.
- `cargo xtask comments`: 0 forbidden.
- `kelvin-ax` `ax::install`, `ax::clients`: 13 passed, 0 failed.
- `kelvin-engine --lib start_wizard`: 7 passed, 0 failed.
- `kelvin-app` `start_wizard support:: update_notice preferences:: theme:: chrome_feel agentbar`: 161 passed, 1 failed, 3 ignored. The failure is `theme::tests::spacing_literals_off_the_four_pixel_grid_only_go_down_in_each_file` on `shell/tools/autoroute_card.rs` (`.px(6.0).py(2.0)`), which this branch does not touch; `v02` at 8d8602506 has the same lines and no budget entry.

## Remaining

- A Preferences page that connects agents, so the setup is not the only place to do it with one click.
- `docs/design-bar.md` asks for a `design-slop` audit before merge; this lane judged the snapshots by eye only.
