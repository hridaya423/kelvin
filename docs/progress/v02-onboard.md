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

## Remaining and gates

See the last report to the orchestrator.
