# Deviations from KiCad 10.0.8

Kelvin is an exact port. This file lists each place where Kelvin does, on purpose, something other than KiCad 10.0.8. A place that is not in this file must behave as KiCad does.

## The rule

The relay's ruling of 2026-11-22 05:40, under the user's order of 2026-11-21 to decide for the user of Kelvin.

1. A deviation is allowed only where KiCad's behaviour does one of these:
   - it loses or corrupts the user's work;
   - it crashes;
   - it cannot exist outside KiCad's own program.
2. No file that Kelvin writes may differ because of a deviation. No number and no order in an output may differ because of it.
3. Everything else stays an exact port, with KiCad's faults.
4. Each deviation has one entry here, in the form below. The entry is written in the same commit as the code.
5. The orchestrator decides a new deviation. A lane that finds a case writes it under `## For the orchestrator` in its progress file and keeps the exact port until the answer.

## The form of an entry

```
### <short name>

- Lane: <owner>
- Reason class: <loses or corrupts work | crashes | cannot exist outside KiCad>
- KiCad source: <file and lines>
- KiCad does: <what>
- Kelvin does: <what, with the file and the function>
- Why: <the harm that the exact port would do>
- Test: <the test that pins Kelvin's behaviour>
- Outputs: <which files, numbers and orders stay equal to KiCad's>
- Decided: <date, by whom>
```

Each lane edits only its own section, so that merges stay clean.

## Lane board

No entry yet.

## Lane schematic

### Symbol Checker: a power symbol without pins

- Lane: schematic
- Reason class: crashes
- KiCad source: `eeschema/symbol_checker.cpp`, lines 257 to 285 (`CheckLibSymbol`, the power symbol block; `pinList[0]` at line 271)
- KiCad does: after the message "A Power Symbol should have only one pin" it reads `pinList[0]` and tests `pin->GetType()` and `pin->IsVisible()`. With no pin in the list the vector access is out of bounds (undefined behaviour, in practice a crash of the program).
- Kelvin does: `check_lib_symbol` (`crates/engine/src/sch/symbol_editor/checker.rs`) takes `pin_list.first()` and runs the two pin tests only when a pin exists.
- Why: the exact port would read memory that it does not own, in a checker that a person runs on a symbol that is half drawn.
- Test: `a_power_symbol_without_pins_reports_the_pin_count_and_does_not_read_a_missing_pin` (`crates/engine/src/sch/symbol_editor/tests.rs`).
- Outputs: the messages for every symbol that has a pin are the messages of KiCad, in KiCad's order. For a power symbol without pins the output is the messages before the read, which is what KiCad prints before it fails.
- Decided: 2026-11-22 06:05, the orchestrator.

### Simulator: Save Plot Data with traces of unequal length

- Lane: schematic
- Reason class: crashes
- KiCad source: `eeschema/tools/simulator_control.cpp`, lines 312 to 336 (`SIMULATOR_CONTROL::ExportPlotAsCSV`: `rowCount` from the first trace, then `GetDataY().at( curRow )` for every trace)
- KiCad does: the row count is the length of the first trace. A trace with fewer values makes `std::vector::at` throw `std::out_of_range`, which nothing catches, so the program ends and the file is half written.
- Kelvin does: `export_csv` (`crates/engine/src/sim/simulator/plot_tab.rs`) writes `nan` (the output of `%g`) for the missing value.
- Why: the exact port would end the program and leave a part of the file.
- Test: `the_csv_export_writes_nan_for_a_trace_with_fewer_rows_than_the_first` (`crates/engine/src/sim/simulator/tests.rs`).
- Outputs: every plot whose traces have equal length gives the file of KiCad (separator `;`, line end `\r\n`, `%g` numbers). The corpus has no plot with unequal traces.
- Decided: 2026-11-22 06:05, the orchestrator.

### Edit Table: the text of a covered cell

- Lane: schematic
- Reason class: corrupts work, cannot exist outside KiCad
- KiCad source: `eeschema/dialogs/dialog_table_properties.cpp`, lines 136 to 152 (the dialog fills each covered cell of the grid with `coveredColor.GetAsString()`, the button face colour of the desktop theme) and lines 322 to 345 (`TransferDataFromWindow` writes `m_grid->GetCellValue( row, col )` of every cell, covered or not, into `tableCell->SetText( txt )`)
- KiCad does: when the dialog closes with OK, each cell that a merged cell covers (column span or row span 0) gets the colour string of the grid, for example `rgb(240,240,240)`, as its text. The string depends on the theme of the machine and on the dark mode of the desktop.
- Kelvin does: `table.edit` (`crates/engine/src/core/sch_table_edit.rs`, `edit_table`) writes the empty text into each covered cell.
- Why: the exact port would write a text that no person typed into a cell that no person can see, and the text would change from one machine to the next. KiCad has no such value outside its own window system (`wxSystemSettings`).
- Test: `a_saved_table_with_a_merged_cell_keeps_the_covered_cells_without_text_after_table_edit` (`crates/engine/src/core/sch_table_cells_tests.rs`): it merges two cells, runs `table.edit`, saves, and reads the file.
- Outputs: this is the one case where a written file differs from the file of KiCad. The difference is the text of the covered cells (`span 0` in a column or a row) of a table that was edited with Edit Table: KiCad writes the colour string, Kelvin writes an empty text. No other part of the file differs: the texts of the cells that are shown, the lines, the widths and the order of the cells are those of KiCad.
- Decided: 2026-11-22 06:18, the orchestrator, as an exception to point 2; reported to the relay

## Lane checks

No entry yet.

## Lane output

### Render PCB Job Options: the size of an unset job

- Lane: output
- Reason class: cannot exist outside KiCad (the toolkit of Kelvin has no query for the display size)
- KiCad source: `pcbnew/dialogs/dialog_render_job.cpp`, lines 212 to 220
- KiCad does: a job with no width and height shows the size of the display that holds the dialog (`wxDisplay::GetFromWindow`, `GetGeometry`).
- Kelvin does: the fields start at 1920 by 1080 (`DEFAULT_SIZE` in `crates/app/src/render_job/mod.rs`, with the note `Forced by Rune`).
- Why: Rune at the pinned revision gives no display size. The value is only the start of two fields that the person can change.
- Test: `crates/app/src/render_job/tests.rs` (the shown width and height of an unset job are 1920 and 1080).
- Outputs: a job with a set size is written and rendered as in KiCad. A job that the person saves from the dialog without a change holds 1920 by 1080 where KiCad holds the display size; on a display of that size the two are equal.
- Decided: 2026-11-21, lane output proposed it (`docs/progress/project-manager.md`), accepted with the row.

## Lane shell

### Import of a PADS Logic schematic with the extension `.asc`

- Lane: shell (the file detection is in the engine; lane interchange owns the importers)
- Reason class: loses work (the person cannot import the file by its type)
- KiCad source: `eeschema/sch_io/sch_io_mgr.cpp`, `SCH_IO_MGR::GuessPluginTypeFromSchPath` (line 195); `eeschema/sch_io/ltspice/sch_io_ltspice.h` line 49 and `eeschema/sch_io/pads/sch_io_pads.h` line 49 (both plugins take the extension `asc`)
- KiCad does: the search asks the LTspice plugin before the PADS plugin, and the LTspice plugin accepts every `.asc` file. A PADS Logic file with that extension goes to the LTspice reader.
- Kelvin does: `guess_schematic_file_type` (`crates/engine/src/import/schematic_format.rs`) keeps KiCad's order, but a file that the PADS reader's own content check accepts is taken as PADS Logic.
- Why: with the exact port a PADS Logic schematic named `.asc` does not import.
- Test: `a_pads_logic_file_with_the_asc_extension_imports_as_pads_logic_and_not_as_ltspice` (`crates/app/src/shell/dialog_tests.rs`).
- Outputs: an LTspice file and a PADS file with another extension take the same reader as in KiCad. No written file differs.
- Decided: 2026-11-19, the orchestrator (`docs/handoff.md`).

## Lane views

### Migrate Buses: the proposed new label

- Lane: views
- Reason class: loses work (a person who accepts the proposal loses the width of the bus)
- KiCad source: `eeschema/dialogs/dialog_migrate_buses.cpp`, lines 135 to 171 (`getProposedLabels`); `eeschema/sch_connection.cpp`, lines 140 to 173 (`ConfigureFromLabel`)
- KiCad does: `getProposedLabels` reads `VectorStart()` and `VectorEnd()` of a connection that `ConfigureFromLabel` configured. `ConfigureFromLabel` never sets the two fields, so both are 0 and the proposal is `<prefix>[0..0]` for every bus.
- Kelvin does: `proposals` (`crates/engine/src/core/sch_bus_migration.rs`) takes the lowest start and the highest end of the real vectors of the labels and writes `<prefix>[<highest end>..<lowest start>]`, KiCad's own format string. For `DATA[0..7]` and `ADR[0..7]` the proposals are `DATA[7..0]` and `ADR[7..0]`.
- Why: the range `[0..0]` makes a bus of one member. KiCad's code shows what it means to compute.
- Test: owed by lane views with the change (order of 2026-11-22 05:07).
- Outputs: the text is a proposal in a dialog. A label that the person accepts is written as any label is.
- Decided: 2026-11-22, the orchestrator; accepted by the relay at 05:40.

## Lane interchange

No entry yet.

## Lane plugins

No entry yet.

## Results that KiCad itself does not repeat

These are not choices of Kelvin. KiCad orders some results by the heap addresses of its objects, so two runs of KiCad can give different results, and no program outside KiCad can give the same order. Kelvin uses a fixed order. A gate may take such a result as equal apart from order only with the proof of rule 28 (f) of `docs/briefs/lanes.md`: two runs of KiCad that differ on the same input. This part of the file is the one place where an order in an output can differ; each entry names the proof.

| Result | KiCad source | What differs | Proof and gate |
| --- | --- | --- | --- |
| ERC markers of the pointer-order types (for example `multiple_net_names`) | `eeschema/connection_graph.h` line 267 (`std::set<SCH_ITEM*> m_drivers`) | which item of a net a marker names, and the order of markers | `docs/progress/erc.md` (`issue22694`); `erc-compare` counts these files as "equal apart from KiCad pointer order"; the two `sch erc` cases of One-Air-Max wait for their own proof (row in `docs/parity/01-cli.md`) |
| DRC reports of `kicad-cli pcb drc` and of a jobset | the DRC providers that walk pointer-keyed sets | the order of items in a report | `reorderable` in `xtask/src/cli_jobs.rs` compares header and item count for these paths |

The owner lanes complete this table (source lines, the name of each proof) in their ledger slice for this file.
