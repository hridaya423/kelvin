# Stream: cli-surface

Branch `t3/cli-surface-parity`. Owns `crates/engine/src/jobs/`, `crates/cli/src/cli/`, `crates/cli/src/main.rs`, `crates/cli/src/lib.rs`, `xtask/src/cli.rs`. Build with `CARGO_TARGET_DIR=D:/kelvin/target-cli-surface cargo ... -p kelvin-engine -p kelvin-cli -p xtask -j 4`. Run one cargo or kicad-cli process at a time.

## State

Done: every `kicad-cli` 10.0.8 command line is accepted by the `kelvin` binary. One command table gives the help text, the parser, the JSON Schema and the `Job`. No job runs yet: `run` answers `not implemented yet: <command path>` with exit code 70.

| Item | State |
| --- | --- |
| Port of `common/jobs/` (job structs, KiCad defaults, enums with serialized names, jobset file) | done, `crates/engine/src/jobs/` |
| Port of `kicad/cli/` and the registration in `kicad_cli.cpp` as a table, with an `argparse` compatible parser | done, `crates/cli/src/cli/` |
| One function per leaf command that turns parsed arguments into the `Job` (`doPerform` checks and messages) | done, 42 job commands |
| `main.rs`: parse, help, version, run | done |
| `kelvin version`, plain, commit and about | done, own version text |
| JSON Schema per command, `Job` from a JSON object | done, `cli::schema` |
| `cargo xtask cli-parity` | done |

Not done: see "Remaining".

## Gate numbers

Run `cargo run -j 4 -q -p xtask -- cli-parity` (the `cargo xtask` alias passes `-j 4` on to the program, so call `cargo run` with the flag first).

| Gate | Compared | Result |
| --- | --- | --- |
| Command set, from `kicad-cli --help` recursively | 53 nodes (root, 9 groups, 43 leaves) in `kicad-cli`, 53 in `kelvin` | same set |
| Help text of every node, line by line, and the exit code | 53 texts | 0 differences |
| Corpus `.kicad_jobset` files | 3 | 0 byte-identical, 3 canonical, 0 failed, see below |
| Total printed as `differences:` | | 0 |

`cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4`: all pass. The CLI crate has 14 tests, one per representative command (`pcb export gerbers`, `pcb export drill`, `pcb drc`, `sch export pdf`, `sch erc`, `pcb render`, `jobset run`) that build the `Job` from a command line and from the same arguments as JSON and require both to be equal, and tests for the BOM boolean, the 3D origin and distance, help and version exit codes, the "not implemented" exit code, the schemas and the JSON argument checks.

The real kicad-cli has 43 leaf commands: the 42 job commands and `version`. `docs/parity/01-cli.md` says 42 rows and has no row for `pcb export hpgl`, which is a command that exists in 10.0.8 and answers "No longer supported as of KiCad 10.0." That file is outside this stream. Someone with ownership of it should add the row.

### The jobset files

The three files are `qa/data/cli/jobset_unknown_type`, `qa/data/pcbnew/issue24474/common.kicad_jobset` and `qa/data/pcbnew/issue25107`. None can be byte-identical after a write by KiCad 10 itself, because they were not written by KiCad 10:

- KiCad writes every key of a destination, including `only`. One file omits it.
- KiCad writes every parameter of every job. The files lack parameters that 10 added, for example `refill_zones` and `component_filter`.
- KiCad 10 no longer registers the HPGL settings (`hpgl_page_size`, `hpgl_pen_size`, `hpgl_plot_origin`), `include_excluded_from_bom`, and `output_dir` for the schematic PDF job (`output_filename` in 10). Its writer drops them.

The gate therefore checks what can be checked against the KiCad sources: the file re-reads to an equal value, a second write equals the first write byte for byte, no value of the source changes, and no dropped key is one that `common/jobs/*.cpp` registers (`output_dir` and `output_filename` are exempt, because which one a job writes depends on its type). Result: 1 file gains 1 key, 1 file gains 17 keys and drops 5, 1 file gains 10 keys.

## Public API

Engine, `kelvin_engine::jobs`:

- `Job`, one enum variant per job class, each a plain struct with KiCad's defaults (`Default`). `Job::create(type)`, `registered_type()`, `base()`, `base_mut()`, `read_params(&Value)`, `to_settings()`, `REGISTERED_TYPES`.
- `jobset::{Jobset, JobsetJob, JobsetDestination, DestinationType, JobsetError}`: `Jobset::parse(text)`, `to_text()`, `find_destination`, `jobs_for_destination`.
- `params::{JobBase, JobError, Param, LayerRef, MillimetresInFile}` and the macros `json_enum!`, `job_params!`.
- `JobsetRun`, the arguments of `jobset run`. It is a command, not a `JOB`.

CLI, `kelvin_cli::cli` (the crate has a library next to the `kelvin` binary):

- `execute(argv) -> Outcome { code, stdout, stderr }`: `PGM_KICAD::OnPgmRun` for one command line, `argv[0]` is the program name.
- `execute_to_job`, `job_from_argv`: the same, up to the job.
- `run(&Job) -> Result<(), CliError>`: the only place where a job meets the code that does the work. `CliError::NotImplemented(path)` has exit code 70.
- `tree() -> Command`, `command_path(&Job)`, `job_command_paths()`.
- `schema::command_schema(&["pcb", "export", "gerbers"]) -> Option<Value>`, `schema::job_from_json(path, &Value) -> Result<Job, Failure>`, `schema::argv_from_json`.

JSON arguments use the long option name without dashes, in snake case (`schematic_parity`), `input` for the positional, an array of strings for `define_var` and `variant`. A JSON object is turned into the command line that carries the same arguments and goes through the same parser and the same checks, so the two routes cannot differ.

## Inputs that later streams must supply

1. Every job. `run` matches nothing yet. Each stream replaces `NotImplemented` for its own `Job` variants.
2. `LayerRef` resolution. `JOB_EXPORT_PCB_PLOT` layer lists keep what the file said (`Name` or `Id`). KiCad resolves them through `LSET::NameToLayer`; the board layer table has to come from the stream that owns layers. The command line keeps `--layers` and `--common-layers` as the raw text in `PcbPlot.arg_layers` and `arg_common_layers`.
3. `jobset run`: loading the project (`SETTINGS_MANAGER::LoadProject`, exit code 3 when it fails), `JOBS_RUNNER`, the `${PROJECTNAME}` style variable expansion of output paths, and the folder and archive destination handlers. The engine only reads and writes the file.
4. The version text. `kelvin version --format about` prints a short own text, `commit` prints `KELVIN_COMMIT_HASH` from the build environment or `unknown`. The build has to set that variable.

## Deviations from kicad-cli

- `--sort-asc` of `sch export bom` accepts `true` and `false` as its value. KiCad throws `std::bad_any_cast` for any value, because the option has no implicit value; the JSON route needs `false`.
- `pcb export drill` does not check that `--output` is a directory. KiCad builds `wxFileName( path, wxEmptyString )`, and `IsDir()` is always true for that object, so the check never fails.
- `sch export bom --include-excluded-from-bom` prints its deprecation notice with a line end. KiCad prints it without one.
- File checks use `std::fs`: `is_file` for `wxFile::Exists`, `is_dir` for `wxDir::Exists`. A symbolic link to a file counts as a file, as in wxWidgets.
- `--help` is a plain flag, as in KiCad. Output and exit codes follow `OnPgmRun` and `COMMAND::Perform`: help after a parse error exits 0, a parse error without help exits 1, a group command prints its help and exits 0, `kicad-cli` without arguments prints the help and exits 1.
- `render -h` means `--height`, because KiCad registers `-h` for the height after the help option. The table keeps the later entry in the name map.
- Only quirks that a command line can show are copied. For example `--user-origin 1x1in` multiplies internal units by 25.4, `--user-origin 1x1MM` prints the help and fails, and a value without a unit gives 0. The note in `export3d.rs` says why.

## Remaining

- The jobs themselves, listed under "Inputs".
- A row for `pcb export hpgl` in `docs/parity/01-cli.md`.
- `mcp.rs` is another stream's file. It can call `kelvin_cli::cli::schema` for tool input schemas and `job_from_json` for tool calls.
