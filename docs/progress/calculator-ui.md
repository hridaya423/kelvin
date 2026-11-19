# calculator-ui progress

Last: Slice 2 is verified on lane `views` (2026-11-19): every panel, the regulator data file and its dialogs, and the
settings file. 48 snapshots judged; three faults fixed (menu width, narrow pages, the calculator hidden behind the
drawing sheet editor). Each parity row of the scope is done, except `kicad.Control.showCalculator` (the project
manager's launcher, lane `shell`).
Next: nothing in this scope. A later round takes the launcher when the project manager has its launcher row.
Snapshot script: `D:/kelvin/views/calc-snaps.sh SLUG[:SCRIPT][@AT]...` (fresh settings in `D:/kelvin/views/calc/config`,
never the user's KiCad settings; the regulator fixture `D:/kelvin/views/calc/fixture.pcbcalc`). Gestures:
`D:/kelvin/views/calc/scripts/*.json`.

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

## Slice 2 on lane views (2026-11-19)

Verified on the lane head; the code came from `t3/calculator-ui` (`fb25f00`) in the lane base.

Faults found by the snapshots and fixed:

- A choice menu and the regulator menu were 72 px wide under a 196 px selector. Each menu now has the width of its
  selector (`widgets::SELECT_W`); a unit menu keeps the width of its unit button.
- At 960 px the two cards of a page shared the width and cut their labels ("Unit propagati...", "Finished hole...").
  The cards now wrap: each card is at least 480 px wide, so they stack when the window is too narrow for both.
- Calculator Tools (`common.Control.showCalculatorTools`) runs everywhere, but the drawing sheet editor did not draw the
  calculator: the command changed hidden state. The editor now draws it. KiCad offers the command in the schematic and
  board editors only; Kelvin keeps it in every view.

Tests: engine `calc::*` 94 passed (the `.pcbcalc` round trip among them); app `calculator::*` 25 passed (the
`pcb_calculator.json` round trip and one test per panel with numbers).

The default numbers on the pages equal the engine tests: via 5.753e-4 ohm, 0.5995 pF, 1.2072 nH; external track
0.300 mm for 1 A, 10 deg C, 35 um (internal 0.781 mm); 29.9792 cm in vacuum and 14.1324 cm in er 4.5 at 1 GHz;
a 1 mm copper wire 0.0219 ohm/m.

Snapshots judged (`D:/kelvin/snaps/calculator-ui/`):

| Snapshot | Shows |
| --- | --- |
| `v2-<slug>` (23 pages) | every page at its defaults, 1440 by 900 |
| `v2-regulators-load`, `-menu`, `-pick` | the fixture loaded; the list menu as wide as its selector; LM317 fills Vref, Iadj and the type |
| `v2-regulators-edit`, `-add`, `-add_done` | the Edit dialog with the name fixed; the Add dialog filled; LM1117 added, selected and written to `new.pcbcalc` |
| `v2-regulators-add_invalid` | a 3 terminal regulator without Iadj: the hint, the dialog stays open |
| `v2-regulators-no_file` | Add without a file name: KiCad's "No data filename to save modifications." |
| `v2-regulators-remove`, `-remove_done` | the Remove list; AMS1117 removed and the file written again |
| `v2-regulators-replace` | Load over a list asks to replace it, as KiCad does |
| `v2-regulators-vref_zero` | Calculate with Vref 0: KiCad's "Vref set to 0 !" |
| `v2-transline_microstrip-analyze`, `-synthesize` | Z0 66.9548 ohm from W 0.2 mm; W 0.355542 mm for 50 ohm |
| `v2-transline_stripline-analyze` | KiCad's default stripline breaks `a + T < H`: NaN and the three fields flagged, as in KiCad |
| `v2-resistor_calculator-resistor`, `-resistor_bad` | 5.1 kOhm in E6; -2 gives "Incorrect required resistance value: -2" |
| `v2-via_size-unit_menu` | the unit menu of a length |
| `v2-narrow-regulators-menu`, `-transline_microstrip`, `-transline_microstrip-analyze`, `-via_size`, `-galvanic_corrosion` | 960 by 640: the cards stack, the galvanic table scrolls sideways |
| `v2-palette`, `v2-palette_open` | the command palette finds Calculator Tools; Enter opens the calculator over the editor |

## Open

- `kicad.Control.showCalculator`: the project manager's launcher button belongs to `project-manager` (lane `shell`).
  The calculator opens with `kelvin-app --calculator [slug]` and with `common.Control.showCalculatorTools`.
- The app has one theme (`Theme::cold`), so there is no light-theme snapshot.
- Bench `scripts/bench.json` on `jetson-agx-thor-baseboard`: not run. The bench measures the board canvas, and the
  calculator draws no canvas.
