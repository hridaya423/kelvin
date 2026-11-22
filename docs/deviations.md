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

### `pcb upgrade` of a board that does not load

- Lane: board (streams pcb-io and pcb-edit; the job handler is `crates/engine/src/jobs/upgrade.rs`)
- Reason class: crashes
- KiCad source: `pcbnew/pcbnew_jobs_handler.cpp`, `JobUpgrade` lines 2684 and 2685 (`BOARD* brd = getBoard( job->m_filename ); if( brd->GetFileFormatVersionAtLoad() < ... )`); `getBoard` lines 419 to 463 (it reports `Failed to load board` and returns `nullptr`)
- KiCad does: `JobUpgrade` calls a member of the null board and the process ends with the exit code 0xC0000005 (-1073741819). The check of `job == nullptr` on line 2676 is for the job, not for the board. Measured with `kicad-cli` 10.0.8 on the three boards of the corpus that Kelvin's parser refuses (`pcb-roundtrip`, `rejected by both 3`).
- Kelvin does: `pcb_upgrade` (`crates/engine/src/jobs/upgrade.rs`) takes the `None` of `get_board`, which has reported `Failed to load board: <reason>`, and returns `ERR_INVALID_INPUT_FILE` (3), the code that every other job of KiCad returns for the same report. The file is not touched.
- Why: a crash of the program loses the report and leaves a caller with no exit code that it can read.
- Test: `upgrading_a_board_that_does_not_load_reports_the_failure_and_ends_with_the_invalid_input_code` (`crates/engine/src/jobs/upgrade.rs`). The gate side is `crashes_like_kicad_on_a_board_that_does_not_load` (`xtask/src/pcb.rs`): `pcb-roundtrip` counts a board as refused by both only when KiCad ends with 0xC0000005 and Kelvin's parser refuses it, and names every other end as a failure.
- Outputs: a board that loads is upgraded as in KiCad, byte for byte. No file that Kelvin writes differs. Only the exit code and the report of a board that does not load differ.
- Decided: 2026-11-22 06:15, the orchestrator.

### `kicad-cli pcb drc` ends with 0xC0000005 on `issue24853` after some edits

- Lane: board (stream pcb-edit; the gate is `cargo xtask pcb-edit-oracle`, the list is `KNOWN_DRC_CRASHES` in `xtask/src/pcb_edit.rs`)
- Reason class: crashes
- KiCad source: cause not found; `kicad-cli pcb drc` ends with 0xC0000005 in 3 of 3 runs after the edits of sequence 272 of seed 1
- KiCad does: after those edits, `kicad-cli pcb drc` on the saved board of `qa/data/pcbnew/issue24853` crashes. The unedited board does not crash. The crash is not tied to one command and repeats at each run.
- Kelvin does: the DRC of the engine runs on the same board and ends with a report. The gate does not compare it with KiCad's, because KiCad gives none. `known_crash` (`xtask/src/pcb_edit.rs`) names the case only when the board is `issue24853`, the failing command is `kicad-cli pcb drc`, and the exit code is 0xC0000005; every other failure of KiCad fails the gate.
- Why: a crash of the program loses the report. A port that copied the crash would give the user no DRC result for a board that has one.
- Test: `a_known_case_needs_its_board_and_its_edit_and_a_crash_needs_the_exit_code_of_the_crash` (`xtask/src/pcb_edit.rs`).
- Outputs: every board that KiCad checks gives the same DRC report as in KiCad. No file that Kelvin writes differs. Only the case of this board after those edits has no KiCad report to equal.
- Decided: 2026-11-22 06:15, the orchestrator (cause not searched for, by order).

## Lane schematic

No entry yet.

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
| Netlist `kicadsexpr` of `nested_groups` | the group members, ordered by heap address | the order of the members of a group | `netlist-compare`: 238 equal, 1 different, named in the row `kicad-cli sch export netlist` |

The owner lanes complete this table (source lines, the name of each proof) in their ledger slice for this file.
