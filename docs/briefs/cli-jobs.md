# Brief: cli-jobs

Stream name: `cli-jobs`. Build directory: `D:/kelvin/target-cli-surface` (the cache of a finished stream; drive D is short of space). Build `-p kelvin-engine -p kelvin-cli -p xtask`. Milestone 1 stream: report in slices.

## Goal

Every `kelvin` job whose engine code is on `dev` runs and gives the files, the output text, and the exit code of `kicad-cli`. An agent and a CI script use Kelvin through these jobs; a job that answers "not implemented yet" while its engine code exists is the cheapest gap to close.

## What exists on your branch

- `crates/cli/src/cli/` and `crates/engine/src/jobs/` (`docs/progress/cli-surface.md`): the whole command tree, the `Job` types, `kelvin_cli::cli::run`, `cargo xtask cli-parity`. Read "Inputs that later streams must supply".
- Engine code with a job that already runs: `pcb drc`, `sch erc`, `sch export netlist`, `sch export python-bom`, `pcb export drill`, `pos`, `ipcd356`, `stats`, `gencad` (`pcb::export::jobs::run`, `pcb::drc::job::run`, `cli/sch_jobs.rs`).
- Engine code without a job: the four `upgrade` jobs (`cargo xtask roundtrip`, `pcb-roundtrip`, `sch-roundtrip` hold the read and write code), `version`.
- Not on `dev` yet, arriving from other streams: `sch export svg|pdf|ps|dxf` and `sym export svg` (plot-2), `pcb export gerber|gerbers|svg|pdf|dxf|ps` and `fp export svg` (board-plot), `pcb export ipc2581|odb` (fab-export). Do not write these; when one merges, check its job in your gate.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/cli/src/cli/` (the dispatch and one file per job family), `crates/engine/src/jobs/`
- `xtask/src/cli.rs` and a new `xtask/src/cli_jobs.rs`
- `docs/progress/cli-jobs.md`

Other streams add one arm each to `cli::run`. Keep your edits there small and merge `dev` often.

## Work, in slices (commit and report after each)

1. `pcb upgrade`, `sch upgrade`, `sym upgrade`, `fp upgrade` (`kicad/cli/command_*_upgrade.cpp`, the job handlers in `pcbnew/pcbnew_jobs_handler.cpp` and `eeschema/eeschema_jobs_handler.cpp`: the `--force` rule, the output path rule, the messages), `version` with the build's commit hash, and `LayerRef` resolution through the board layer table. Then report.
2. `sch export bom` (`eeschema/fields_data_model.cpp`, `JOB_EXPORT_SCH_BOM`, the presets and format presets of `crates/engine/src/settings/bom_settings.rs`, every option of `command_sch_export_bom.cpp`). Then report.
3. `jobset run` (`kicad/cli/command_jobset_run.cpp`, `JOBS_RUNNER` in `kicad/jobs_runner.cpp`, `JOBSET`, output path variables, the folder and archive destinations) over every job that runs. Then report.

## Gate

- `cargo xtask cli-jobs-compare`: for each job that runs, on 10 demo projects (private copies under `D:/kelvin/oracle/cli-jobs/`), run `kicad-cli` and `kelvin` with 3 option sets each, among them one that must fail. Equal: the set of output files, each file's bytes (dates and generator version lines masked, and say which lines), stdout, stderr, the exit code. Report jobs equal and different. Target: 0 different.
- `cargo xtask cli-parity` keeps its numbers. `cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4` passes.
