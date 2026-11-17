# Brief: sim-models

Stream name: `sim-models`. Build directory: `D:/kelvin/target-sim-models`. Needs `sch-connectivity` on `dev`.

## Goal

Kelvin knows KiCad's simulation models as data: it reads the `Sim.*` fields of a symbol, loads the SPICE libraries they name, migrates the legacy `Spice_*` fields at load exactly as KiCad does, and writes the `spice` and `spicemodel` netlists that `kicad-cli sch export netlist` writes. Running a simulation (ngspice, the plot window) is a later stream; it builds on this one.

Three results depend on this stream:

- `kelvin sch export netlist --format spice` and `--format spicemodel` equal `kicad-cli`.
- The 9 schematics with legacy simulation fields stop to differ in the other netlist formats, because `MigrateSimModels` rewrites their fields at load.
- ERC's `TestSimModelIssues` gets the model loader it calls.

## What exists on your branch

Read the progress file of each:

- `crates/engine/src/sch/` (`docs/progress/sch-io.md`): the schematic and symbol model, the reader, the writer, the hierarchy loader.
- `crates/engine/src/sch/connectivity/`, `crates/engine/src/sch/netlist/` (`docs/progress/sch-connectivity.md`): the load path (`sch::eeschema_helpers::load_schematic`), the connection graph, `Netlist::new`, the exporters, `export_file`. Its section on differences names the files with legacy simulation fields. `netlist_exporter_base.cpp` is ported there; the SPICE exporter derives from it.
- `crates/engine/src/text_eval.rs`, `crates/engine/src/sch/connectivity/text_vars.rs`: text variables and `@{...}` arithmetic.
- `crates/engine/src/project/` (`docs/progress/project-io.md`): the project file and the library tables; the path resolution with environment variables that a library path needs.
- `xtask/src/netlist.rs`: `cargo xtask netlist-compare <format>`; it lists `spice` and `spicemodel` as not ported.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/engine/src/sim/` (new module)
- `crates/engine/src/sch/netlist/spice.rs` and `spice_model.rs` (new files), plus the smallest edit that makes `export_file` serve the two formats
- the call of the migration in the load path (`crates/engine/src/sch/eeschema_helpers.rs`): the smallest edit; the erc stream also works near that file
- `xtask/src/netlist.rs`: the two formats (smallest edit)
- `docs/progress/sim-models.md`

Do not edit `crates/engine/src/sch/erc/` or the `sch export netlist` arm of the CLI; the erc stream owns them. The arm calls `export_file`, so it serves the new formats without a change.

## Work

KiCad source is in `D:/kelvin/ref/kicad/eeschema`.

1. Values: `sim/sim_value.cpp`, `sim/spice_value.cpp` (number parsing with SI and SPICE suffixes, the notation conversion, the normalisation that KiCad writes back).
2. Models: `sim/sim_model.cpp` with every type table and the field reading and writing (`ReadDataFields`, `WriteFields`, the pin map, the inferred models of R, L, C, sources: `InferSimModel`), `sim/sim_model_serializer.cpp`, and each model class: `ideal`, `behavioral`, `source` (every waveform), `switch`, `tline`, `l_mutual`, `r_pot`, `subckt`, `raw_spice`, `spice`, `spice_fallback`, `xspice`, `ngspice` with all `sim_model_ngspice_data_*.cpp` parameter tables. The tables are 11,000 lines of data: translate them with a script from the C++ source (put the script in `tools/` and name it in the progress file), do not type them.
3. Libraries: `sim/sim_library.cpp`, `sim_library_spice.cpp`, `spice_model_parser.cpp`, `spice_grammar.h` (a PEGTL grammar: port it as a hand-written parser that accepts and rejects the same input), `sim_xspice_parser.h`, `sim/sim_lib_mgr.cpp` (path resolution, the model cache, `CreateModel` for a symbol).
4. IBIS (`sim/sim_library_ibis.cpp`, `sim_model_ibis.cpp`, `sim/kibis/`): two corpus schematics name an IBIS library (`demos/simulation/ibis/ibis.kicad_sch`, `qa/data/eeschema/issue16223.kicad_sch`). Port what their netlists need. If that is the whole of `kibis` (it generates the driver model text), do it last, and say in the progress file what remains.
5. `SCH_SCREEN::MigrateSimModels` and `SIM_MODEL::MigrateSimModel` (in `sim/sim_model.cpp` and `sch_screen.cpp`): the migration of `Spice_Primitive`, `Spice_Model`, `Spice_Node_Sequence`, `Spice_Lib_File`, `Spice_Netlist_Enabled`, and of the V6 and V7 field forms, at the point of the load path where KiCad calls it. `sim/legacy_workbook.cpp` is not part of this stream.
6. Generators: `sim/spice_generator.cpp` and the generator of each model class (model line, item line, pin sequence, `.include` and `.lib` lines, the tuner and preview lines where the exporter calls them).
7. Exporters: `netlist_exporters/netlist_exporter_spice.cpp` (directives from schematic text, `.include` collection, the node name rules, the options of the job: `--variant` and what `JobExportNetlist` sets for SPICE) and `netlist_exporter_spice_model.cpp`.
8. Not in this stream: `ngspice.cpp`, `spice_simulator.cpp`, `spice_circuit_model.cpp`, every `simulator_frame*` and `sim_plot*` file, `sim_property.cpp` (the properties panel binding). List them in the progress file as the scope of the later simulation stream.

## Gate

- `cargo xtask netlist-compare spice` and `cargo xtask netlist-compare spicemodel`: for every corpus schematic, the port's file equals the `kicad-cli sch export netlist --format <format>` file after the masks that the other formats use (private copies, as `xtask/src/netlist.rs` does). Report equal, different, and failed by `kicad-cli`; for a different file, its first differing line and its cause. Target: 0 different.
- `cargo xtask netlist-compare kicadsexpr`, `kicadxml`, and the other formats: each number of `docs/progress/sch-connectivity.md` holds or improves. The files that differed because of legacy simulation fields must now be equal; name each one that is not.
- `cargo xtask sch-roundtrip` keeps its numbers: 689 identical. The migration changes the model in memory after load. Find out what KiCad's upgrade writes for a file with legacy fields (`kicad-cli sch upgrade` on a private copy), and make the port write the same.
- KiCad's tests that reach this code, ported with their data: `qa/tests/spice/` (`test_library_spice.cpp`, `test_sim_model_inference.cpp`, `test_sim_model_ngspice.cpp`, `test_sim_model_source_pwl.cpp`, `test_sim_regressions.cpp`, and `test_netlist_exporter_spice.cpp` as far as it compares netlist text; its data is `qa/data/eeschema/spice_netlists/`) and `qa/tests/eeschema/test_issue23687_sim_value_field.cpp`. List each test that needs ngspice as left for the later stream.
- `cargo test -p kelvin-engine -p xtask -j 4` passes.

## Interface for later streams

Write in the progress file: how a caller gets the model of a symbol (type, parameters with units and defaults, pin map) and writes a changed model back to the symbol's fields (the simulation model dialog and the agent command `symbol.set_sim_model` need it); how ERC calls the model check; what the later simulation stream gets (the circuit netlist as text with the map from net names to signals).
