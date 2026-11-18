# calculator-ui progress

Last: Slice 1 panels and the nine transmission-line pages are done and snapshotted. Slice 2 code (regulator data file, list dialogs, settings load and store) builds on lane `views` (2026-11-18); the app tests pass there. The lane base gave each pick button (`...`) the title of its list as its help text; the field `title` of `Row::Pick` was not read before.
Next: Build `kelvin-app`, fix compile errors, run the tests (`cargo test --release -j 4 --no-fail-fast -p kelvin-app -p kelvin-engine -p kelvin-cli`), snapshot the regulators page and its three dialogs, then merge `dev-next` and report slice 2.
First command on resume: `export TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp CARGO_TARGET_DIR=C:/kelvin-build/target-calculator-ui KICAD_CLI=D:/KiCad/bin/kicad-cli.exe; cargo build --release -j 4 -p kelvin-app`

## Files

- `crates/app/src/calculator/`: `mod.rs` (page state, settings load and store, KiCad page index map), `form.rs`, `widgets.rs`, `help.rs`, `lists.rs`, `units.rs`, `format.rs`, `regulator_book.rs` (regulator list, data file, dialog state), `regulator_dialogs.rs` (dialog views), `panels/*.rs` (one file per KiCad panel; `transline_models.rs` holds the nine models).
- `crates/engine/src/calc/regulator_data.rs`: `.pcbcalc` reader and writer, `RegulatorList`.
- Engine queries `calc.*` in `crates/engine/src/core/calc.rs` (15 rows).
- Snapshot script: `D:/kelvin/calculator-ui/snap.sh PREFIX SLUG...`. Snapshots: `D:/kelvin/snaps/calculator-ui/`.

## Decisions

- The brief names the action `common.SuiteControl.showCalculator`. The engine action table has `common.Control.showCalculatorTools` (wired) and `kicad.Control.showCalculator` (not wired in the calculator view). The calculator opens with `--calculator [slug]` and the first action.
- Electrical Spacing is two navigation items (IPC 2221, IEC 60664) instead of two tabs.
- Transmission Lines is nine navigation items in KiCad's list order, which equals `translines.type`. Each page has two columns: parameters left, electrical parameters, buttons and results right.
- The cable-size slider is a 10-option select. The PCB-material option of IEC 60664 is a checkbox.
- The C_STRIPLINE model keeps KiCad's settings name `Coupled_MicroStrip`.
- The Color Code panel is a static chart, as in KiCad 10. It runs no calculation.
- The resistor calculator shows input errors as a note, not a message box.
- No bitmaps or legend images are ported.
- Settings: the file is `pcb_calculator.json` in the KiCad user settings directory (`KICAD_CONFIG_HOME` overrides it). `last_page` uses KiCad's tree-book index (group headings count as pages). `translines.type` stores the last transline page. The file is written on page switch, on every button press and on close. The window close of a standalone calculator has no hook.
- KiCad quirk kept: `PANEL_REGULATOR::SaveSettings` sets the Vout field from the settings and never saves it, so `regulators.voutTyp` stays at its loaded value. The UI field is not reset on save.
- Regulator data file: written right after each Add, Edit or Remove when a file name is set (KiCad writes on close). With no file name the panel shows "No data filename to save modifications.". The file name is a text field with a Load button, because the shell has no file dialog. Loading over a non-empty list asks for confirmation, as KiCad does.
- KiCad writes the `.pcbcalc` header with an increasing nest level (`version`, `date`, `tool` each one level deeper) and ends the file with three unmatched `)` lines. The writer keeps both, and the reader ignores trailing content after the root list. The `tool` text is `kelvin <build version>`.
- The Add and Edit dialog shows a hint when the values are invalid. KiCad shows nothing and keeps the dialog open.
- The Remove dialog is a list of names (KiCad uses `wxGetSingleChoice`).

## Open

- Snapshots of the regulators page with the list card and the three dialogs.
- Interaction strips (`--script`): Analyze, Synthesize, unit menu, error states.
- Both themes, narrow width (960 px).
- Bench `scripts/bench.json` on `jetson-agx-thor-baseboard`.
- Parity rows in `docs/parity/04, 05, 11, 12` still read "in progress" or "partial": the orchestrator owns those files.
