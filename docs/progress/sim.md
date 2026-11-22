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
- Slice 3 (kibis): done. `crates/engine/src/sim/kibis/`: the IBIS types and checks (`ibis_types.rs`), `IbisParser`
  (`ibis_parser.rs` with `ibis_parser/model.rs` and `ibis_parser/package.rs`), KIBIS (`mod.rs`), its waveforms
  (`waveform.rs`), the driver and device writers and the Ku/Kd extraction through ngspice (`pin.rs`);
  `SIM_LIBRARY_IBIS::ReadFile` and `SPICE_GENERATOR_IBIS::IbisDevice` in `sim/ibis.rs`; the SPICE exporter writes the
  `<ref>.cache` file of each IBIS symbol and empties the cache directory first. `qa/tests/spice/test_kibis.cpp` is
  `sim/kibis/tests.rs`.
- Round 2 (lane `schematic`, 2026-11-19): `migrate_sim_model` places the `Sim.Params` field of a library model with
  parameters as `SIM_MODEL::MigrateSimModel` does (be305c81): the old field's position, plus the width of the name
  field's box, then plus (or, for a right-justified name, minus) that width and 1.25 times its height. The port had kept
  the old position, so the plots of `qa/data/eeschema/spice_netlists/legacy_pot` drew "k=0.3 r=1k" on "pot". Release
  xtask at be305c81: `plot-compare <format> default qa/data/eeschema/spice_netlists/legacy_pot`: Equal 1 of 1 for svg,
  pdf, ps and dxf; over `qa/data/eeschema/spice_netlists`: svg 21 equal and 1 equal in pixels
  (`legacy_sources`, its bitmap) of 22, dxf 22 equal of 22.
- Round 2 (2026-11-19 16:48): `${OP:pin}` of a symbol (`SCH_SYMBOL::ResolveTextVar`): `sch/operating_point.rs` parses the
  token (`^OP(:[^.]*)?(.([0-9])?([a-zA-Z]*))?$`) and, for a pin, builds the symbol's model as
  `SIM_LIB_MGR::CreateModel( ..., aResolve true, aDepth + 1 )` and walks `SIM_MODEL::GetPins`: a pin that names a model
  pin by name or number, in any case, gives "--" (no results, `SCHEMATIC::GetOperatingPoint`); another gives "?". Both
  resolvers use it (`sch/plot/resolve.rs`, `sch/connectivity/text_vars.rs`). Oracle: `kicad-cli sch export svg` on a
  private copy of `npn_ce_amp` with a `Note` field (`D:/kelvin/oracle/text-vars/op-pin`): equal. Decisions: a model
  library that cannot be read gives "?" (KiCad's `CreateModel` would let the exception go); the connectivity resolver
  builds the model's fields at depth 0, not `aDepth + 1`; no simulation results exist in Kelvin, so a token never gives a
  value.

## ngspice

ngspice-46 console build (`ngspice_con.exe`), BSD licence, from sourceforge `ngspice/ng-spice-rework/old-releases/46`,
archive `D:/kelvin/dl/ngspice46/ngspice-46_64.7z`, installed at `D:/kelvin/tools/ngspice`. KiCad 10.0.8 ships the
ngspice-46 DLL. The console build uses the SPARSE solver; the DLL uses KLU. Its `spinit` loads the same 7 code
models as KiCad and disables OSDI.

## Gate numbers

`cargo run --release -p xtask -- sim-compare` (see `xtask/src/sim.rs`). Last full run at `61b8d6fc` (lane
`schematic`, branch `t3/schematic-lane-port`), exit 0:

- KiCad QA simulation tests (`qa/tests/spice/test_netlist_exporter_spice.cpp`, `test_sim_regressions.cpp`, with
  their tolerances): 19 passed (96 values), 0 failed. Cases that KiCad disables: 4 pass; chirp and instance_params
  fail (KiCad's own export fails on them, `Sim.Pins field:1:1`), issue13112 fails.
- Export checks: 5 passed, 0 failed (RepeatedExportIsDeterministic x3, SharedSubcktModelKeepsItsName,
  FFTCommandNotBareInNetlist).
- 13:55 2026-11-22: the simulator runs through the ngspice shared library (`ngspice.dll` of KiCad, `libloading`), not the process `ngspice_con.exe`: one instance behind a lock, `bg_run` with `bg_halt` for Stop and the time limit, the vector lists in the order of `ngSpice_AllVecs`. A run that ends with `quit` unloads the library and the next run loads it again, as KiCad does. The run waits until `ngSpice_running` is false after the background thread reports that it finished: without that wait the thread still ran while the next call started, and the gate died with an access violation. The figures of the corpus below are from before the port; after it: 31 equal, 546 vectors identical, 0 different, IBIS 18 equal.
- Corpus (every `spice_netlists` and `demos/simulation` project; KiCad's netlist from the netlist oracle and Kelvin's
  netlist both run in ngspice, every vector of the current plot compared): 31 projects equal (481 vectors identical,
  49 within 1e-9 relative, 16 within ngspice's `reltol` 1e-3 and `abstol` 1e-12, 6 that two runs of KiCad's own
  netlist give differently), 0 different, 1 without a plot from either netlist (sources), 3 without a KiCad netlist
  (chirp, instance_params, Q17ng: KiCad's export fails). The 6 unrepeatable vectors are `/itrnoise`, `/vtrnoise` and
  `v8#branch` of legacy_sources and v_i_sources (see Decisions).
- Simulator on the project's workbook: 30 projects ran every tab, 2 failed (dual_subckt and legacy_pspice have no
  simulation command and no workbook, as in KiCad).
- Workbooks (13 `.wbk` files under `demos`): 13 saved as KiCad 10 saves them, 0 failed.
- IBIS cache files: 18 equal to KiCad's byte for byte, 0 different (6 of `demos/simulation/ibis`, 6 of issue16223, 6
  of the `ibis_v5_1` copy of the demo, whose two drivers with waveform pairs hold 5.5 MB and 1.1 MB of Ku/Kd values
  that ngspice computes).

`cargo xtask netlist-compare spice spicemodel` at `61b8d6fc`: spice equal 227, different 8, KiCad failed 6, Kelvin
failed 0; spicemodel the same. The 8 differ only in the order of their lines (checked with sorted lines; the paths of
3 differ only in the corpus root that the gate masks): the tree order of sim-models.md.

`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` at `61b8d6fc`: 1,319 passed, 0 failed, 2
ignored (engine library 1,200).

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

IBIS (`crates/engine/src/sim/kibis/`, `crates/engine/src/sim/ibis.rs`):

- `Kibis::new(file, reporter)`: the components, pins and models of an IBIS file; `get_component`, `get_model` give
  indices. `KibisPin::write_spice_driver`, `write_spice_device`, `write_spice_diff_driver`, `write_spice_diff_device`
  write the subcircuits; `KibisParameter` holds the corners and the `KibisWaveform`.
- `IbisParser::new(reporter).parse_file(file) -> bool`, then `ibis_file`.
- `sim::ibis::read_library` (an IBIS library: a device model per component), `sim::ibis::ibis_device` (the text of a
  symbol's `<ref>.cache` file).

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
- IBIS oracle: `kicad-cli sch export netlist --format spice` on a private copy of the schematic, its project and the
  `.ibs` files beside it, in the copy's directory, with `KICAD_CACHE_HOME` set to a private folder; KiCad's cache files
  are kept under `KELVIN_ORACLE/sim/ibis-cache/<schematic path without extension>` (made by sim-compare on first
  use). KiCad's netlist runs on KiCad's cache files, Kelvin's on Kelvin's, and each Kelvin cache file must equal
  KiCad's byte for byte. The corpus has IBIS ramps only, so sim-compare also exports a copy of the IBIS demo on
  `qa/data/eeschema/ibis_v5_1.ibs` (`KELVIN_ORACLE/sim/ibis-writers`): drivers on a model with two waveform pairs (the
  Ku/Kd extraction runs ngspice) and a device with a dynamic clamp submodel.
- A QA schematic without a project file exports in its own directory: KiCad's QA fixture opens it in a new project
  beside it, while Kelvin's loader, as `kicad-cli`, resolves its paths against the working directory (issue16223).
- The IBIS parser turns each `std::out_of_range` that KiCad's `at()` and `substr` would throw into a failed parse
  ("Error on line N"). A header file name shorter than 4 bytes is compared whole with the `.ibs` extension. Bytes
  above 127 are not white space (`isspace` in the C locale). `stod` reads no hexadecimal floats.
- A KIBIS writer that reads past a table where KiCad's `at()` throws returns the error "invalid vector subscript"
  (MSVC's text), which the exporter reports; where KiCad reads past the end of an empty vector (`back()`), the value is
  NaN.
- The IBIS library keeps no KIBIS and no differential pin list: only the model dialog reads them (`ChangePin`,
  `isPinDiff`). KiCad's `KIBIS()` default constructor, and so the QA case `Null`, are not ported.
- `KIBIS_PARAMETER::m_Ccomp` and `m_accuracy` keep their defaults (`TYP`, `LEVEL_2`) in all of KiCad, so they are not
  fields. A pin keeps no Ku and Kd between two writes; KiCad's would keep them for a driver without a waveform written
  after one with a waveform, which no caller does.
- The Ku/Kd extraction runs the netlist of `getKuKdTwoWaveforms` (or one waveform) in the ngspice console with
  `Ngspice::run`; the netlist's own control block writes the ASCII raw file into the cache directory, as KiCad's.
  Without ngspice the writer returns KiCad's "Could not create simulator instance". KiCad on Windows leaves
  `temp_output.spice` in the cache directory (its stream is still open when it removes the file); Kelvin removes it.
- The exporter empties the `*.cache` files of the cache directory itself (KiCad's `wxDir::GetAllFiles` also visits
  subdirectories, which the cache directory does not have).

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
- `IbisDevice` builds its KIBIS without a reporter, so the messages of the pin and the model go nowhere; only the
  waveform's checks reach the netlist reporter.
- `SetCornerFromString` compares with `MIN` and `MAX`, while the corner parameters hold `min` and `max`: every corner
  is typical.
- `writeSpiceDevice` replaces its destination, so a differential device file holds only its `_N` half and the
  trailer.
- The bit sequences of the stuck-high and stuck-low waveforms are empty; a PRBS ignores its delay; the PRBS ramp check
  compares the typical corner three times; `dvdtTypMinMax::Check` checks the minimum twice and never the maximum.
- `TrimWaveform` returns an empty waveform for a waveform of two points. `KIBIS_FILE::Init` does not copy the source.
- `KIBIS_MODEL` stops reading added submodels at the first one that is not a static dynamic clamp.
- The pullup-only branch of `getKuKdTwoWaveforms` names `VmeasIout`, `VmeasPC`, `VmeasGC` and `VmeasPU`, which its
  netlist does not define.

## Plot cursors (app, 2026-11-20 21:30)

Drag in the plot area to place the selected cursor (pills Cursor 1 and Cursor 2 in the view strip; Clear cursors). A vertical line and its number mark each cursor. The Cursors tab of the bottom panel lists the x value, the value of every plotted trace at that x (linear interpolation as `cursor_y`), and with both cursors the differences. Test `a_cursor_reads_a_trace_by_linear_interpolation_and_a_pixel_by_the_axis`; snapshot `simulator-cursors-1x.png` judged. Each tab keeps its two cursors. Save workbook writes them as `cursor1` and `cursor2` of every trace of the tab (`sim.workbook_text` argument `cursors`); Open workbook reads them back (`saved_cursors` of `sim.workbook`). Tests: `the_workbook_text_of_tabs_loads_back_as_the_same_tabs_and_traces`, `analysis_tabs_keep_their_runs_and_the_workbook_brings_them_back`. Open: custom cursors beyond two, cursor formats, snap to a sample, the cursor markers on the traces, cursors per trace (the app places one x for all traces).

## Remaining

- The GUI rows (app stream). The model dialog's IBIS paths (`SIM_MODEL_IBIS::ChangePin`,
  `SIM_LIBRARY_IBIS::isPinDiff`) wait for that dialog.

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
| IBIS model `.ibs` parser | done | test_kibis (4 cases), sim-compare IBIS cache files equal to KiCad's |
| Run Simulation, New Analysis Tab, Edit Analysis Tab, Show SPICE Netlist | done (headless) | `kelvin sch sim`, `sim.run` (netlist field) |
| Open Workbook, Save Workbook, Save Workbook As | done (headless) | `Workbook::load`, `Workbook::save`, query `sim.workbook`; workbook gate 13 of 13 |
| Export Current Plot as CSV | done (headless) | `kelvin sch sim --signal` |
| User-defined Signals | done (headless) | workbook runs |
| Add Tuned Value | done (headless) | `--tune`, `--multi-run`, `sim.update_tuner_value` |
| Simulator, Mark sim exclusions, Show OP voltages and currents, Stop Simulation, Probe, PNG, clipboard, to schematic, side panel, console panel, legend, dotted, dark mode | open | GUI (app stream) |
| Dialogs: Ibis parser, Simulation Analysis, Format, Simulation Model Editor, User-defined Signals, Simulator preferences, Simulator frame, Tuner slider | open | GUI (app stream); their data paths are listed above |

## Simulator window (app)

Done on `t3/schematic-lane-implementation`: the window with the command field, Run Simulation, the signal list, the plot (`plot.rs`: nice ticks, log frequency axis, dB and degrees, two y axes), and the Console, Netlist and Operating point tabs. `sim.run` takes a `signals` list and returns the `traces`. A run without chosen signals plots the first two voltages. The run is on a worker thread (`simulator/job.rs`) with Stop Simulation; the first Probe before any run waits for the run. The dock, Probe and Tune are in the sections below. Open: analysis tabs and the workbook, cursors, measurements, user signals, exports, the dialogs, the power axis.

## Analysis tabs and the workbook (app, 2026-11-20)

The Simulator has a tab strip (`simulator/tabs.rs`): each tab keeps its command, chosen signals, tuners and last run; the active tab's values live in the `Simulator` fields and `tabs[active]` is an empty slot. Switching, adding and closing a tab stop a running simulation first (`simulator_settle`). The Save workbook button writes `<schematic name>.wbk` beside the root sheet from the engine query `sim.workbook_text` (tabs as `{command, signals}`; the unit test loads the text back with `Workbook::load`); Open workbook reads that file with `sim.workbook` and runs its first tab. Decision: the app has no file chooser, so the file is fixed by the schematic name; KiCad stores the name in the project setting `schematic.ngspice.workbook_filename`, which the engine has no way to write yet.

## Operating point display (app, 2026-11-20)

`sim.run` gives each operating point a `key` (`SCHEMATIC::SetOperatingPoint`: the signal without `V(`, `I(` or `P(`; `:power` added for power). The app keeps the values of the last `.op` run in `Sheets.op_values` and `operating_point_overlay` (render crate, `sch/operating.rs`) maps them to wires and pins as `SCH_EDIT_FRAME::RefreshOperatingPointDisplay` does; the painter's `LAYER_OP_VOLTAGES` and `LAYER_OP_CURRENTS` text (already ported) shows them. A value stays until another run or Close. Quirk kept from KiCad: the lookup lowers the name but a current key such as `R1` keeps its upper case, so the current of a resistor reads "?" and is not shown; the current of a voltage source shows. Not done: symbols with more than two pins (the model pin names), sheets excluded from simulation, resolution of `${OP:...}` in text.

## How the application finds ngspice

`Ngspice::locate_with` (query `sim.ngspice`, argument `ngspice` of `sim.run`) tries, in this order: the path that the user names in the Simulator window (saved in `ngspice_path.txt` in the user settings directory; not saved in tests and headless runs), the `KELVIN_NGSPICE` variable, the folders `ngspice/bin` and `ngspice` and the folder of the executable, then the `PATH`. If none holds a file, the window shows "The simulator program is missing" with a field for the path.

Open item for the final report: a release build must ship ngspice. The plan is to put the ngspice-46 console build (BSD licence) in an `ngspice` folder beside the executable, so that the user needs no setting. The installer layout is not made yet. Until then a user without ngspice names its path in the window.

## Plan: the simulator beside the schematic (probe and tune tools)

KiCad's simulator is a separate frame that leaves the schematic editor usable. Probe adds a signal when the user clicks a wire or a pin in the schematic. Tune changes a component value from a slider and re-runs. Both need a live schematic, so a modal window cannot hold them.

Plan, in this order:
1. The window becomes a dock. In the schematic view it takes the right column (the place of the Checks panel) at a width of 480 to 640 px, with the same parts in a compact layout: command, plot, signal list, console tabs. The existing full-size layout stays as the "Expand" state, a floating window without the scrim, so that the plot gets room.
2. Probe is a sheet tool (`Active::Probe`, key Shift+P, `eeschema.Simulation.probe`): the pointer shows the probe cursor; a click on a wire, a pin or a label resolves the net name with the engine (`sim.signals` names the voltages and currents) and calls `simulator_toggle`; a click on a symbol pin adds its current. The tool stays active until Esc, as in KiCad.
3. Tune is a sheet tool (`eeschema.Simulation.tune`): a click on a resistor, capacitor or inductor opens a tuner row in the dock (slider, min, max, value) that calls `sim.update_tuner_value` and re-runs; the schematic shows the tuned value.
4. The run moves to a worker thread (`Stop Simulation` needs it): the state keeps a channel; the dock shows the running state and the Stop button. Done at 17:30.
Each step is its own slice with snapshots; this note is the plan that the 10:17 relay asked for before the tools.
