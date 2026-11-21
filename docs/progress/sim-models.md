# Stream sim-models: simulation models, SPICE libraries, SPICE netlists

Branch `t3/sim-models-netlist-compare`. Build directory `D:/kelvin/target-sim-models`. Every cargo command uses `-j 4`,
`TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`, and builds `-p kelvin-engine -p xtask` only.

## Status

2026-11-17: brief items 1, 2, 3, 5, 6, 7 and 8 are done. Item 4 (IBIS) is partial: the model class is ported, but the
kibis parser is not (see "Remaining"). Every gate result below was measured at the last commit of this branch.

## Gate numbers

`cargo xtask netlist-compare` on this branch (241 corpus roots):

| Format | Equal | Different | KiCad failed | Kelvin failed | Before this stream |
| --- | --- | --- | --- | --- | --- |
| spice | 113 | 121 | 6 | 1 | not ported |
| spicemodel | 113 | 121 | 6 | 1 | not ported |
| kicadsexpr | 217 | 22 | 2 | 0 | 209 / 30 / 2 |
| kicadxml | 218 | 21 | 2 | 0 | 210 / 29 / 2 |
| orcadpcb2 | 239 | 0 | 2 | 0 | 238 / 1 / 2 |
| cadstar | 239 | 0 | 2 | 0 | 238 / 1 / 2 |
| pads | 239 | 0 | 2 | 0 | 238 / 1 / 2 |
| allegro | 239 | 0 | 2 | 0 | 234 / 5 / 2 |
| pythonbom | 218 | 21 | 2 | 0 | 210 / 29 / 2 |

The legacy-sim-field files are now equal in every format.

Why the spice files differ:

- 118 of the 121 `spice` files and 118 of the 121 `spicemodel` files have the same lines in another order. I checked
  this with an order-insensitive comparison: sort the lines of both files, then compare.
  KiCad visits symbols and texts in `EE_RTREE` order (`sheet.LastScreen()->Items()`). This branch visits them in file
  order. The tree order exists only on the plot branch.
- The other 3 files also follow from order: issue1768 and issue24328 in both formats, and tiny_tapeout in spicemodel.
  `findNextSymbol` exports the first unit that it meets, and that unit decides which `Sim.Pins` and unit pins are
  used. For spice, the third file in the first check was generic_opamp_bip, but that run did not set `KICAD_CLI`, so
  `${KICAD7_SYMBOL_DIR}` did not resolve. The compare run sets it, and there the file differs only in order.
- In kicadsexpr, kicadxml and pythonbom, every remaining difference is the order of the unit `tstamps`. This is the
  same tree order, plus `nested_groups`, which is not reproducible because `SCH_GROUP::GetItems()` is an
  `unordered_set`.

Measurement on a temporary merge with `t3/implement-schematic-plotters`. The merge was never committed, and its
worktree, branch and build directory are deleted. To repeat it, merge that branch into a scratch worktree and change
`SpiceExporter::screen_items` to use `Netlist::item_orders`. Results:

- spice: 212 equal, 22 different, 6 KiCad failed, 1 Kelvin failed. spicemodel: the same numbers.
- All 22 spice files differ only in order. They are the files where the plot stream's tree shape is still wrong: cm5,
  complex_hierarchy, jetson, kit-dev-coldfire, multichannel, openair, royalblue, tiny_tapeout, video, vme-wren,
  issue19646, BusAndVectors, legacy_hierarchy, netlists/complex_hierarchy, complex_hierarchy_shared, netlists/video,
  4 legacy spice_netlists, sources, and topology_mismatch. `docs/progress/plot.md` lists this as an open item.
- kicadsexpr: 235 equal, 4 different (jetson, vme-wren and complex_hierarchy_shared tstamps; nested_groups).
  On the plot branch alone it was 227 / 12. The 8 legacy-Spice files that it lists are now equal.
- Computing the tree from the schematic as it was before `MigrateSimModels` changed nothing (KiCad never updates the
  tree after the migration, but the result was the same).

The Kelvin failure is `demos/simulation/ibis/ibis.kicad_sch`, because the kibis parser is not ported.

KiCad fails on these 6 files: Q17ng (`all_devices.lib:306:50: expected newline`), issue16223 (library not found
relative to the working directory), chirp and instance_params (`Sim.Pins field:1:1: expected end of string`),
issue24543 and issue24544 (`Failed to load schematic`).

Other gates:

- `cargo xtask sch-roundtrip`: 689 identical, 0 different, 0 errors, 2 newer than KiCad 10. It holds.
- `cargo test -j 4 -p kelvin-engine -p xtask`: 615 passed, 0 failed. Of these, 592 are engine library tests, and 25 of
  those are the sim tests.
- `cargo clippy -p kelvin-engine --all-targets`: no warning in `sim/`, `sch/netlist/spice.rs` or `eeschema_helpers.rs`.
- `kicad-cli sch upgrade` on a private copy of `legacy_rectifier` (`D:/kelvin/oracle/sim-models/upgrade/`) keeps
  every `Spice_*` field and writes no `Sim.*` field. `JobUpgrade` loads the file again with
  `SCH_IO::LoadSchematicFile` and saves it, so `MigrateSimModels` does not run. Kelvin's roundtrip load
  (`sch::load_schematic`) agrees, because it does not migrate. Only `eeschema_helpers::load_schematic` migrates.

## Done

All files are under `crates/engine/src/sim/` unless a path says otherwise.

- Values:
  - `value.rs` (`sim_value.cpp`, with the PEGTL grammar emulated in `peg.rs`).
  - `spice_value.rs` (`spice_value.cpp`: `SpiceValue`, `SpiceValueFormat`).
- Models:
  - `model.rs` (`sim_model.cpp`), `serializer.rs`, and `types.rs` plus `ngspice_data/`, which
    `tools/sim-tables/gen.py` generates from the KiCad sources.
  - The model classes: `ideal`, `behavioral`, `r_pot`, `l_mutual`, `tline`, `switch`, `source`, `subckt`, `xspice`
    (as kind), `ibis`, `raw_spice`, `ngspice`, `spice` (`sim_model_spice.cpp`), and the spice fallback.
- Generators: `generator.rs` (every `SPICE_GENERATOR_*`, as one struct that matches on the model kind).
- Libraries:
  - `library.rs` (`sim_library.cpp`, `sim_library_spice.cpp`, `spice_library_parser.cpp`).
  - `spice_model_parser.rs`.
  - `spice_grammar.rs` (a hand-written port of `spice_grammar.h`).
  - `xspice_parser.rs` (`sim_xspice_parser.h`).
  - `lib_mgr.rs` (`sim_lib_mgr.cpp` and the `FILENAME_RESOLVER::ResolvePath` subset it reaches).
  - `infer.rs` (`InferSimModel`).
- Migration: `migrate.rs` (`SIM_MODEL::MigrateSimModel`). It is called from `eeschema_helpers::load_schematic`, after
  `FixLegacyPowerSymbolMismatches`, as `LoadSchematic` does.
- Exporters: `crates/engine/src/sch/netlist/spice.rs` (`netlist_exporter_spice.cpp` and
  `netlist_exporter_spice_model.cpp`). `Netlist::write` routes `Spice` and `SpiceModel` to it.
- Tests in `sim/tests/`:
  - test_library_spice (all 6 cases);
  - test_sim_model_inference;
  - test_sim_model_ngspice (ParamDuplicates, ParamCount);
  - test_sim_model_source_pwl (all 12 cases);
  - test_issue23687_sim_value_field. Its `RestoreInferredValue` step is written in the test, because that function
    belongs to the dialog.

## Remaining, with reasons

- The tree order:
  - After the plot branch merges, `SpiceExporter::screen_items` must return the items in `self.n.item_orders[screen]`
    order. That is a one-line change, measured above. `Netlist::sheet_symbols` follows the tree on that branch already.
  - The remaining 22 files need the plot stream's tree-shape fix.
- kibis (`eeschema/sim/kibis/ibis_parser.cpp`, 3117 lines, and `kibis.cpp`, 1715 lines):
  - `SIM_LIBRARY_IBIS::ReadFile` needs the full IBIS parse to decide `m_valid` and to list the components and their pins.
  - `SPICE_GENERATOR_IBIS::IbisDevice` needs kibis to write the `.cache` file.
  - `ibis.rs::read_library` is a stub that reports "Invalid IBIS file". The exporter already writes the `.include` of
    `<user cache>/ibis/<Ref>.cache` for an IBIS model.
  - Gate files: `demos/simulation/ibis/ibis.kicad_sch` (Kelvin failed). issue16223 fails in KiCad too.
- Behaviour kept out on purpose:
  - KiCad's `ReadSchematicAndLibraries` deletes every `*.cache` file in the user IBIS cache directory and writes new
    ones. Kelvin writes no cache file and deletes nothing, because that is a destructive side effect outside the design.
  - The exporter also does not create the cache directory.
- Netlist options that no `kicad-cli` job sets are not ported: `OPTION_ADJUST_INCLUDE_PATHS`, `OPTION_SAVE_ALL_*` and
  `OPTION_CUR_SHEET_AS_ROOT`. The simulator stream needs them; the code to port is in `WriteDirectives` and
  `writeInclude`.
- Rule areas that are excluded from simulation (`SCH_RULE_AREA::ResolveExcludedFromSim`) are not checked in
  `ReadDirectives`. No corpus file uses one.
- `migrate.rs`: the subtype is read as `GetShownText` does (a text variable in `Sim.Type` resolves before the `POT`, `RAND` and `MUTUAL` checks; test `a_potentiometer_subtype_is_found_after_the_text_variable_is_resolved`). The new `Sim.Params` field is offset by the bounding box of the name.
- Tests that need ngspice, which belong to the simulator stream:
  - `test_netlist_exporter_spice.cpp`: every case runs ngspice and compares vectors, not text. The netlist text of those
    schematics is in the netlist-compare gate.
  - `test_sim_regressions.cpp`: TestTranPoint, and `SPICE_CIRCUIT_MODEL::GetNetlist` for FFTCommandNotBareInNetlist.
  - `test_ngspice_helpers.cpp`.
  - `test_kibis.cpp` needs kibis.

## Scope of the later simulator stream

`ngspice.cpp`, `spice_simulator.cpp`, `spice_circuit_model.cpp`, `simulator_frame*`, `sim_plot*`, `sim_property.cpp`.
Add the netlist options listed above, the tuner and the dialogs (`dialog_sim_model`, `dialog_sim_command`,
`dialog_sim_format_value`), and the tests that need ngspice.

## Public interface for later streams

- `crate::sim::model::SimModel`:
  - Created with `create_type`, `create_with_pins`, `create_with_base`, `create_from_fields` or
    `create_with_base_and_fields`.
  - Read and changed with `read_data_fields`, `write_fields`, `get_param*`, `find_param`, `set_param_value*`,
    `get_pins`, `is_enabled` and `get_tuner_param`.
- `crate::sim::model::SimField { name, text, is_reference }` holds the field copies that every model function reads.
  Free functions `get_field_value`, `set_field_value` and `reference_field_value`.
- `crate::sim::generator::{SpiceGenerator, SpiceItem}`: `model_line`, `item_line`, `item_name`, `item_params`,
  `tuner_command`, `current_names` and `preview`.
- `crate::sim::lib_mgr`:
  - `SimLibMgr::new(project_dir, environment)`, with `create_symbol_model(SymbolModelInput, resolve, depth, reporter)`,
    `create_model_from_fields`, `create_library_model`, `resolve_library_path`, `expand`, and `libraries` (by resolved
    path).
  - `sim_environment(text_variables, project_dir)`.
- `crate::sim::library::SimLibrary::create(path, reporter, resolver)`, with `find_model` and `find_shared_model`.
- `crate::sim::infer::infer_sim_model`, `crate::sim::migrate::migrate_sim_models` and `migrate_sim_model`.
- `crate::sim::spice_value::{SpiceValue, SpiceValueFormat}`, and `crate::sim::value` (`SIM_VALUE` functions).
- `crate::sim::{Reporter, Severity, SimError}`.
- `crate::sch::netlist::spice::{SpiceExporter, OPTION_SIM_COMMAND, convert_to_spice_markup}`:
  `SpiceExporter::new(&netlist, model)`, then `write_netlist(options)`, then check `reporter.has_error()`.

## Decisions

- The C++ `SIM_MODEL` hierarchy is one `SimModel` struct with a `Kind` enum. Base models are shared as
  `Arc<SimModel>`. Generators are one struct that matches on the kind.
- `NETLIST_EXPORTER_SPICE_MODEL` is the same `SpiceExporter` with `ports: Some(..)`. No separate `spice_model.rs`
  exists, because the subclass only overrides the head, the tail, the port read and the net-name map.
- PEGTL is emulated in `peg.rs`. The position of a PEGTL error is cosmetic, so only the message text is ported exactly.
- The field copies that `CreateModel` and the exporter make are USER fields in KiCad, so
  `GetFieldValue( FIELD_T::REFERENCE )` finds nothing. This explains the oracle text "Error reading simulation model
  from symbol '':". `SimField::is_reference` models this.
- `CreateModel` resolves the field text again with `CurrentSheet`, which is the first top-level sheet. The exporter
  passes sheet index 0 for that call.
- On Windows, a SPICE library is read in text mode: CRLF becomes LF. A missing file reports "File '%s' does not exist."
- The exporter returns the reporter text as an error when the reporter holds an UNDEFINED or ERROR message. This is
  `HasMessageOfSeverity( RPT_SEVERITY_UNDEFINED | RPT_SEVERITY_ERROR )`, which makes `JobExportNetlist` fail.

## KiCad bugs that are kept

- The SPICE fallback model has no params.
- `SPICE_GENERATOR::ItemLine` fills defaults into a copy of the item but formats the original item.
- `SIM_MODEL_SOURCE::doSetParamValue` behaviour is kept as it is.
- The duplicate scan in `WriteFields` covers only `[0, ii-1)`.
- In the HFET1 table, the description becomes the default value.
- In `InferSimModel`, the fraction class `[-1-9 ]` excludes '0'.
- In migration, a V/I tokenizer that has more values than params goes to the raw-SPICE fallback (the `out_of_range`
  path).

## Notes

- `docs/parity/14-unassigned.md` has no row whose nearest stream is sim-models.
- The CLI `sch export netlist` arm already accepts `spice` and `spicemodel` and runs through `export_file`. No CLI
  job was missing.
- One mechanical rename (`powi` to `pow10` in `spice_value.rs`, and `pow10` made public in `value.rs`) was done with
  `sed`, not with Edit.
