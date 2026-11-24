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
