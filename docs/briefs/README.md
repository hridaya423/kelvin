# Stream briefs

Since 2026-11-18 the work runs in seven lanes: read `lanes.md` and the seven `lane-<name>.md` files first. The files below are the briefs of the scopes inside the lanes.

One file per planned stream. The orchestrator starts a stream with `delegate_task` (`isolation: "worktree"`, `mode: "async"`) and this task text:

> Act as the implementation sub-agent for this task. You are a delegate on the Kelvin project: a full port of KiCad 10.0.8 to Rust. Read `AGENTS.md` in the repository root first and obey it. Then read `docs/briefs/README.md`, section "Rules for every stream", and `docs/briefs/<stream>.md`, and do that brief completely. The user is away; ask no questions.

A brief is committed on `dev` before its stream starts, so the child's worktree holds it. Before the start, the orchestrator fills the section "What exists on your branch" of the brief from the progress files of the streams that were merged since the brief was written.

## Rules for every stream

- Add `CARGO_TARGET_DIR=<your build directory>` and `-j 4` to every cargo command. The build directory is the one that the brief names last (a block of the orchestrator can replace it with the directory of a finished stream, because drive D is short of space). An engine stream builds only `-p kelvin-engine -p xtask` (add `-p kelvin-cli` only if the brief says so).
- Set `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` on every cargo, `kicad-cli`, and test command. Since 2026-11-17 19:08 the build directory is `C:/kelvin-build/target-<stream>` (it replaces every `D:/kelvin/target-*` that a brief names); oracle output and scratch data stay on drive D.
- Do not end your turn while a build, a gate, or a monitor still runs. A turn that ends counts as your final report. Wait for the result inside the turn.
- Run one cargo or `kicad-cli` process at a time. The machine is short of memory, and an agent process can die at any moment with exit code 3221226505. Commit your work before every build and at least every 20 minutes. Bring `docs/progress/<stream>.md` up to date in the same commits.
- Write Rust source with the Edit and Write tools, not with Python or shell heredocs (they corrupt backslashes).
- Every `kicad-cli` run works on a private copy under `D:/kelvin/oracle/<stream>/`, with a timeout. Never run it on a file inside `D:/kelvin/ref`.
- Compare check results as sets. KiCad's iteration order depends on its thread pool and on pointer values.
- KiCad runs many loops on a thread pool. The port is single-threaded and must give the same result: keep every sort that follows a parallel step.
- Read your rows in `docs/parity/14-unassigned.md` (column "Nearest stream" equal to the stream named in your brief) and port them, or list each one that you leave with its reason.
- A job of the `kelvin` binary that your stream fills: replace `CliError::NotImplemented` for that `Job` variant in `kelvin_cli::cli::run` (`docs/progress/cli-surface.md`, section "Inputs that later streams must supply"). The output files and the exit codes must equal those of `kicad-cli`.
- Report in slices. A slice is a part that passes its gate on a committed head. Before each report: `git merge dev` on your branch, resolve, run the tests and your gate on the merged head, write the numbers to the progress file, commit. The orchestrator merges the slice and resumes you on the new `dev`.
- Finish: the progress file holds what is done, what remains with reasons, the gate numbers, the public API in a short list, decisions, and kept KiCad bugs. Commit. Report the real gate numbers in your final message. Do not push and do not merge.

## Order and inputs

| Stream | Needs on `dev` | Model | Brief |
| --- | --- | --- | --- |
| erc | sch-connectivity | Opus 5.5 high | `erc.md` |
| drc-engine | connectivity, properties | Opus 5.5 xhigh | `drc.md`, part 1 |
| drc-clearance | drc-engine | Opus 5.5 high | `drc.md`, part 2 |
| drc-misc | drc-engine, sch-connectivity | Opus 5.5 high | `drc.md`, part 3 |
| zones | connectivity, drc-engine | Opus 5.5 xhigh | `zones.md` |
| board-plot | plot, connectivity | Opus 5.5 high | `board-plot.md` |
| pcb-edit | engine-core, connectivity | Opus 5.5 xhigh | `pcb-edit.md` |
| sch-edit | engine-core, sch-connectivity | Opus 5.5 xhigh | `sch-edit.md` |
| app-wire | engine-core, pcb-scene (sch-scene for the schematic view) | Opus 5.5 xhigh | `app-wire.md` |
| router-board | router-placers, router-tuning, engine-core, connectivity, drc-engine | Opus 5.5 xhigh | `router-board.md` |

The drc stream of the roadmap is three streams here. Reason: zones and router-board need only the constraint evaluation of the DRC engine, so they start when part 1 is merged, and the check providers split cleanly by file.

The UI streams have briefs in `ui.md` and the last engine streams in `wave6.md` since 19:20 on 2026-11-17; each section names its model. `library` (`library.md`, Sonnet 5.5 high), `cli-jobs` (`cli-jobs.md`, Sonnet 5.5 high), and the eleven streams of `wave5.md` have briefs since 17:40 on 2026-11-17; a child of a `wave5.md` stream reads that file's rules and its own section. `sync` (`sync.md`, Opus 5.5 xhigh, needs pcb-edit and sch-edit) has a brief since 15:20 on 2026-11-17. `barcode` (`barcode.md`, Sonnet 5.5 high, needs pcb-scene and fab-export) has a brief since 13:50 on 2026-11-17. `plot-2` (`plot-2.md`, Opus 5.5 xhigh, needs plot) and `properties-2` (`properties-2.md`, Sonnet 5.5 high, needs properties) have briefs since 11:00 on 2026-11-17. `sim-models` has a brief since 09:20 on 2026-11-17 (`sim-models.md`, Opus 5.5 high, needs sch-connectivity). Later streams that these briefs name but do not cover: `sim-models` (`eeschema/sim`: SPICE library parser, model pin tables, `MigrateSimModels` at load, the `spice` and `spicemodel` netlist exporters; about 14,000 lines in KiCad; it closes the 9 netlist differences from legacy simulation fields), `sync` (update the board from the schematic, back-annotation; after pcb-edit and sch-edit), `app-tools` (interactive tools on the canvas; after app-wire and pcb-edit), `cleanup` (the duplicated types that `docs/handoff.md` lists; after all board streams).

Only one stream that builds `kelvin-app` runs at a time. That build compiles Rune and needs the most memory.
