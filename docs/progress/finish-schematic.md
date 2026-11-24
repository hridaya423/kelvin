# Finish: schematic (lanes schematic and symedit)

Worktree branch `t3/schematic-lane-implementation`. Build dir `C:/kelvin-build/target-schematic`.

## Closed

- Symbol chooser panel (`panel_symbol_chooser`): unit rows, preview by unit, pick by unit. The WIP commit of the stop was unchecked; it compiled, and its test assertion was wrong (KiCad ends the chain at the wrap to unit 1). Test fixed, snapshot `sheet-chooser-units` judged.
- Symbol chooser dialog (`dialog_symbol_chooser`): was `done` without a note.

## Open

(see below, updated per row)
- Click and Double-click for a running tool, Default hotkeys of the symbol editor: closed (keyboard click with no prior press, test in the symbol editor).
- Rescue Symbols, Remap Legacy Library Symbols, Project rescue of cached symbols, Project Rescue Helper: closed (legacy rescuer ported; previews on polish-list).
- Page Settings (Embed file), Pin Properties, Import Symbols: closed (embed check box, library list, previews on polish-list).
- Properties, Edit with Symbol Editor: closed (setters complete, test; sheet path already passed).
- Repeat Last Item: closed (stored copies in the engine, undo restores the list, two tests).
- Draw Sheet from File, Import Sheet: closed (sub-sheets load, instances and page numbers, two engine tests; the file dialog options are on the polish list).
- Schematic table cell editing: closed (menu order and conditions test, Edit Table enabled in the schematic, snapshot judged).
- Pin layout cache, stacked pin handling: closed (seven QA cases ported and pass).
- Preferences Symbol Editor > Toolbars: closed (one strip only; polish list).
- Cross-probing pin and pad as target: closed (unit of the library pin checked, test added; status text on sheet change on the polish list).
- Export Netlist (03:161): closed (plugin exporter list was built by the dialogs row; test passes).
- Context menu 04:198: closed (Pin Wire starts the drag of the new wire end, one undo step, Escape removes the wires; a click on a symbol pin selects the pin, a pin is promoted to its symbol for a move; tests in `shell/tools/pin_select_tests.rs` and `sch_drag/tests.rs`).
- Simulator (03:13): closed (live plot and console during `bg_run`, tests `a_run_shows_the_vectors_that_exist_while_it_goes_and_a_stop_ends_it` (engine) and `the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces` (app); tab and tuner order is creation order, one line on the polish list).
- Update Schematic from PCB (04:184): closed (swap steps compared with `backannotate.cpp`; fixed the unit of the pin list, the unit names, the junctions after a pin swap; four tests; group order on the polish list).
- Open, SaveCopyOfDocument (12:120): needs a KiCad GUI process to compare the `.kicad_prl`.
- Unrelated failing tests on this branch (not caused by it): `core::pcb_tests::box_selection_promotes_and_filters` (fails on `dev` too), seven preference-page tests in `shell::dialog_tests`/`board_display_tests`, and `microwave_tests::place_reference_images...`.

## Plugin runner of the IPC route (2026-11-24)
### Closed
- `Python scripting: pcbnew package, plugin runner of the IPC route (Refresh Plugins ...)` (done, 2026-11-24). Private Python `C:/kelvin-build/plugin-venv` (CPython 3.14, wxPython 4.3.2, `kicad-python` 0.8.0, numpy 2.5.5); pins with sha256 in `xtask/fixtures/kipy/requirements-wx.txt`; `cargo xtask kipy-wx` makes it when it is missing (refused under `KELVIN_OFFLINE=1`). Gate `cargo xtask kipy-wx`: `kipy-wx gate: 5 plugins listed and run headless with wx and kipy, 0 failed`.
- Runner fixes: no second `defaults()` call, `wx.App` before the plugins load and `MainLoop` for a window left shown, `GetFileName` of an attached session.

### Interactive test (part 2, needs the user's desktop)
- `a_wx_plugin_shows_its_window_on_the_desktop` in `crates/app/src/shell/plugin_runner.rs`. Add it to `tests2` of `C:/kelvin-build/run-interactive-tests.cmd`. It needs `kelvin.exe` in `C:/kelvin-build/interactive-bin` (or `KELVIN_BINARY`), the venv above and `D:/kelvin/plugin-fixtures`. Not run by this agent: no desktop session.

### Live document route (2026-11-24)
- A SWIG action plugin runs on the open board: the app starts its API socket for the run when the preference is off and stops it after; the runner sets `KICAD_API_SOCKET` and `KICAD_API_TOKEN`; `pcbnew.GetBoard()` attaches. `IsSelected()` and `GetCurrentSelection()` read the selection of the app (`take_api` copies it to the API session before each batch). The edits go to the open document through the commits of the API. After the run `Engine::merge_undo_since` joins all entries of the run into one step, `Apply Action Script`. Without a socket the run falls back to the saved file (refuses unsaved changes).
- Python of the runner: Preferences interpreter, then `KELVIN_PYTHON`, then `plugin-venv` next to the settings folder (`C:/kelvin-build/plugin-venv` next to `kicad-config`), then `python`.
- Test: `a_python_plugin_works_on_the_open_board_sees_the_selection_and_the_unsaved_change_and_one_undo_takes_its_edits_back` (plugin reads selection and an unsaved move, moves two footprints in two commits, one Undo restores both). `the_private_python_is_the_plugin_venv_next_to_the_settings_folder`. Gates: `cargo xtask kipy-wx` 5 plugins, 0 failed; `cargo xtask kipy` 147/147.
- `ApiHost` now stops its listener on drop (tests leaked sockets).

### Left, with the reason
- A plugin that changes the selection (`AddToSelection`) does not change the selection of the app: only app to API is copied. No plugin of the gate does it.
- The merge of undo entries refuses when a human edit came in during the run: the run then keeps its separate steps.
- `a_wx_plugin_shows_its_window_on_the_desktop` still needs the user's desktop session.
