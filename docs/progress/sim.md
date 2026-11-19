# Stream sim: simulator (ngspice runs, workbook, measurements, kibis)

Branch `t3/sim-models-port` until slice 1; lane `schematic` (branch `t3/schematic-lane-port`, build directory
`C:/kelvin-build/target-schematic`) since slice 2. Every command sets
`TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`; cargo uses `-j 4`. `.cargo/config.toml`
sets `KELVIN_NGSPICE` to the ngspice console build.

## Status

- Slice 1 (run OP, TRAN, AC, DC, NOISE, SP, PZ, FFT; raw reader; queries `sim.run`, `sim.signals`, `sim.trace`;
  `kelvin sch sim`): done. Reported at merge `20c61a5`.
- Slice 2 (workbook read and write, measurements, cursor data, tuning): done. Workbook JSON v7 and legacy read, JSON
  write, `InitWorkbook`, tab runs with trace pruning and data, measurements with KiCad's units, user-defined signals,
  tuner commands, Fourier, cursor values and the cursors grid, the query `sim.workbook` (094fd3d7), the command
  `sim.update_tuner_value` (`UpdateTunerValue`, bfffc5d7 and its test commits), the multi-run tuner
  (`prepareMultiRunState`, `calculateMultiRunSteps`, the multi-run data of `updateTrace`, the multi-run cursor;
  99419e4b) with `kelvin sch sim --multi-run`.
- Slice 3 (kibis): in work. Plan: `crates/engine/src/sim/kibis/` with `ibis_types.rs` (`ibis_parser.h` and the
  `Check` functions of `ibis_parser.cpp`), `ibis_parser.rs` (`IbisParser`; raw pointers of the parser become indices
  and an enum of the table being read), `kibis.rs` and the drivers (`kibis.cpp`; the Ku/Kd extraction runs ngspice
  through `simulator/ngspice.rs`), then `sim/ibis.rs` (`SIM_MODEL_IBIS`, `SIM_LIBRARY_IBIS`) and the exporter writes the
  `<ref>.cache` file that the netlist includes. Oracle: `kicad-cli sch export netlist --format spice` on a private copy
  of `demos/simulation/ibis` with `KICAD_CACHE_HOME` set to a private folder keeps KiCad's `U1.cache` to `U6.cache`
  (each export deletes the old `*.cache` files first). Tests: `qa/tests/spice/test_kibis.cpp` as a unit test.

## ngspice

ngspice-46 console build (`ngspice_con.exe`), BSD licence, from sourceforge `ngspice/ng-spice-rework/old-releases/46`,
archive `D:/kelvin/dl/ngspice46/ngspice-46_64.7z`, installed at `D:/kelvin/tools/ngspice`. KiCad 10.0.8 ships the
ngspice-46 DLL. The console build uses the SPARSE solver; the DLL uses KLU. Its `spinit` loads the same 7 code
models as KiCad and disables OSDI.

## Gate numbers

`cargo run --release -p xtask -- sim-compare` (see `xtask/src/sim.rs`). Last full run at `526a8cfe` (lane
`schematic`, branch `t3/schematic-lane-port`), exit 1 because of the two slice 3 cases:

- KiCad QA simulation tests (`qa/tests/spice/test_netlist_exporter_spice.cpp`, `test_sim_regressions.cpp`, with
  their tolerances): 18 passed (94 values), 1 failed. The failure is issue16223, an IBIS model (slice 3).
  Cases that KiCad disables: 4 pass; chirp and instance_params fail (KiCad's own export fails on them,
  `Sim.Pins field:1:1`), issue13112 fails.
- Export checks: 5 passed, 0 failed (RepeatedExportIsDeterministic x3, SharedSubcktModelKeepsItsName,
  FFTCommandNotBareInNetlist).
- Corpus (every `spice_netlists` and `demos/simulation` project; KiCad's netlist from the netlist oracle and Kelvin's
  netlist both run in ngspice, every vector of the current plot compared): 30 projects equal (469 vectors identical,
  49 within 1e-9 relative, 16 within ngspice's `reltol` 1e-3 and `abstol` 1e-12, 6 that two runs of KiCad's own
  netlist give differently), 1 different, 1 without a plot from either netlist (sources), 3 without a KiCad netlist
  (chirp, instance_params, Q17ng: KiCad's export fails). The 1 different is ibis (slice 3). The 6 unrepeatable
  vectors are `/itrnoise`, `/vtrnoise` and `v8#branch` of legacy_sources and v_i_sources (see Decisions).
- Simulator on the project's workbook: 29 projects ran every tab, 3 failed (dual_subckt and legacy_pspice have no
  simulation command and no workbook, as in KiCad; ibis needs kibis).
- Workbooks (13 `.wbk` files under `demos`): 13 saved as KiCad 10 saves them, 0 failed.

`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` at merge `20c61a5`: 974 passed, 0 failed.

## Public API (`crates/engine/src/sim/simulator/`)

- `ngspice.rs`: `Ngspice::locate`, `Ngspice::run(&Session) -> SimResults`; `SimResults` reads vectors as KiCad's
  `NGSPICE` does (`get_real_vector`, `get_gain_vector`, `get_phase_vector`, `get_x_axis`, `all_vectors`).
- `raw.rs`: `read_raw` for binary raw files with appended plots.
- `circuit_model.rs`: `SPICE_CIRCUIT_MODEL` (command parsers, `vector_to_signal`, `sch_text_sim_command`).
- `frame.rs`: `simulate(netlist, ngspice, command, options, &RunExtras, timeout) -> Simulation`, `signals`,
  `trace_data`, `vector_name_from_signal_name`, `op_points`.
- `measure.rs`: `RunExtras` (user-defined signals, measurements, tuners, Fourier), `parse_measurement`,
  `measurement_text`, `quote_net_names`, `tuner_commands`, `fourier_command`.
- `plot_tab.rs`: `SimTab`, `PlotTab`, `TabTrace`, `generate_color`, `set_trace_data`, `export_csv`.
- `workbook.rs`: `Workbook::{load, save, run_tab}`, `init_workbook`.
- `queries.rs`: `sim.run`, `sim.signals`, `sim.trace`, `sim.workbook` (registered in `core/queries.rs`).
- `multi_run.rs`: `MultiRunTuner`, `new_multi_run_tuner` (the range of a new `TUNER_SLIDER`),
  `calculate_multi_run_steps`, `simulate_multi_run -> MultiRun`, `MultiRun::trace` (the combined trace with a label
  per run). `PlotTrace::multi_run_labels` marks a multi-run trace; `PlotTrace::cursor_y` reads its first run.
- `core/sim_tuner.rs`: the command `sim.update_tuner_value` (id, value, sheet_path): the tuned value into the symbol's
  model fields, with undo. `sch/netlist/spice.rs` `symbol_model_input` is the model input that ERC and the command
  share.
- CLI: `kelvin sch sim` (`crates/cli/src/cli/sim.rs`), dispatched before the kicad-cli table.

## Decisions

- ngspice runs as a process, not as the shared library. A control deck sources the circuit, runs, and writes every
  plot to one binary raw file; marker echoes give the current plot. Command words go to ngspice without quotes, so a
  path with white space is refused.
- `AllVectors` comes in the raw file's order, which `write` sorts by name; KiCad's list order differs.
- The run's working directory is the project directory (it stands in for `ngCM_Input_Path`).
- Measurements: ngspice keeps a `meas` result as a vector of the plot, so it comes back through the raw file at full
  precision (`echo $&vec` prints 6 digits). A noise analysis measures after `setplot previous` and returns with
  `setplot next`, which equals KiCad's `setplot noise<N-1>`.
- `CUR_SHEET_AS_ROOT` is not ported (nothing sets it). `ReadyToNetlist` (the annotation check) is not ported.
  `GetLocalEnvVariables` is approximated by the environment variables whose names start with `KICAD`.
- The queries are stateless: each one exports and runs again.
- `kelvin sch sim` without `--command` runs every tab of the workbook in turn (KiCad runs the current tab on each
  press of Run). With `--command` it runs one analysis without a workbook.
- `StartSimulation` asks before it replaces the first tab's command when the schematic's directive changed; a
  headless run keeps the tab's command.
- KiCad visits plot tabs for traces in the order of their addresses (`std::map<SIM_PLOT_TAB*, ...>`); this port
  visits them in file order. Only the cursor formats can differ, when two tabs set them.
- A colour that `wxColour::Set` cannot read is black.
- The CSV export writes NaN for a missing row, where KiCad would index out of range.
- The legacy workbook's cursor formats go to `m_cursorFormats`, which nothing reads after `CustomCursorsInit`; they
  are dropped.
- A tuner names its symbol by reference; a reference that the exporter does not hold is reported as "not found".
- `sim.update_tuner_value` refuses a schematic with a current design variant: this port's simulator reads no variant,
  so a value written into a variant would not be the one that ran.
- A multi-run labels each run with the values of its tuners in the order of `--multi-run`; KiCad orders them by the
  addresses of the tuner sliders (`std::map<TUNER_SLIDER*, double>`). The combination limit is the default of
  `SimulatorMultiRunCombinationLimit`, 12; the step count is clamped to the spin control's 2 to 100.
- A multi-run of `kelvin sch sim` reports the last step, as KiCad's console after the last run (each run clears it).
- The sim-compare gate runs KiCad's netlist a second time when a project differs, and counts apart each vector that
  differs between those two runs. ngspice-46 seeds TRNOISE from the clock whatever `setseed 1` and `.options seed=1`
  say (measured in `D:/kelvin/tmp/simtest`: two runs of one netlist differ); TRRANDOM repeats.

## KiCad bugs kept

- TestOpPoint compares the difference with the relative error (QA fixture).
- Cursor formats: `loadJsonWorkbook` reads cursors 1 and 2 into the slot before them (`m_cursorFormatsDyn[id-1]`)
  and a custom cursor into its own slot, but `SaveCursorToWorkbook` writes cursors 1 to 3 from the slot of their
  number and cursors above 3 from the slot before it. A load and save therefore writes cursor 1 with cursor 2's
  formats and cursor 2 with the difference cursor's formats.
- `custom_cursors` above the frame's count is doubled less the count on load (`2 * temp - cnt`).
- A user-defined power signal (`vectorNameFromSignalName` with `looksLikePower`) maps to the vector `:power` in
  `updateTrace` and gets no data.
- A multi-run trace takes the x values of the first step that gave the trace data, drops each step whose x axis has
  another point count (a transient analysis with adaptive steps can drop runs), and labels the runs it keeps with the
  steps of their index, so a dropped step shifts the labels.

## Remaining

- Slice 3: `eeschema/sim/kibis/` (ibis_parser.cpp, kibis.cpp), `qa/tests/spice/test_kibis.cpp`, issue16223,
  `demos/simulation/ibis`.
- issue16223 also needs the project directory of a schematic without a project file: KiCad's QA fixture loads a
  project next to the schematic; `kicad-cli` resolves the library relative to the working directory and fails.

## Parity rows (stream `sim`)

Open until the slice that owns them reports; the GUI rows stay open for the app stream.

| Row | State | Gate or reason |
| --- | --- | --- |
| Simulator: ngspice shared-library adapter | done | sim-compare QA tests; ngspice runs as a process |
| Simulator: Analysis commands OP, DC, AC, TRAN, NOISE, DISTO, SP, FFT | partial | OP, TRAN, AC, DC, NOISE, FFT in the QA tests and corpus; SP, PZ, DISTO run but no QA test covers them |
| Simulator: Simulation model library, Ideal models, Sources/behavioural/switch/tline, ngspice device models, XSPICE, serialization, SPICE netlist generator | done by sim-models | netlist-compare; the simulator runs them in sim-compare |
| Simulator: Plot tabs: traces, cursors, measurements, user-defined signals, legend, dark mode, export | partial | traces, measurements, user signals, cursor values, CSV and multi-run traces in sim-compare (29 workbooks ran) and unit tests; PNG, clipboard, to-schematic, legend, dark mode are GUI |
| Simulator: Tuner and probe tools | partial | tuner commands, `sim.update_tuner_value` (test `a_tuned_value_is_written_into_the_model_fields`), multi-run (test `a_multi_run_runs_each_step_and_combines_the_runs`); the slider and the probe are GUI |
| Simulator: settings and preferences | partial | `model_mode`, `workbook_filename` read; preferences are GUI |
| Simulator workbook `.wbk` and legacy workbook | done | workbook gate (13 files), legacy unit test |
| IBIS model `.ibs` parser | open | slice 3 |
| Run Simulation, New Analysis Tab, Edit Analysis Tab, Show SPICE Netlist | done (headless) | `kelvin sch sim`, `sim.run` (netlist field) |
| Open Workbook, Save Workbook, Save Workbook As | done (headless) | `Workbook::load`, `Workbook::save`, query `sim.workbook`; workbook gate 13 of 13 |
| Export Current Plot as CSV | done (headless) | `kelvin sch sim --signal` |
| User-defined Signals | done (headless) | workbook runs |
| Add Tuned Value | done (headless) | `--tune`, `--multi-run`, `sim.update_tuner_value` |
| Simulator, Mark sim exclusions, Show OP voltages and currents, Stop Simulation, Probe, PNG, clipboard, to schematic, side panel, console panel, legend, dotted, dark mode | open | GUI (app stream) |
| Dialogs: Ibis parser, Simulation Analysis, Format, Simulation Model Editor, User-defined Signals, Simulator preferences, Simulator frame, Tuner slider | open | GUI (app stream); their data paths are listed above |
