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
- Context menu 04:198 stays open: Pin Wire does not start the drag tool afterwards; a click on a symbol pin selects the symbol, not the pin (hit-test change); the pin highlight is done.
- Open, Simulator (03:13): live plot during `bg_run` is not built (the plot updates when the run ends); the tab and tuner orders follow KiCad's pointer order, which has no defined value.
- Open, Update Schematic from PCB (04:184): no KiCad oracle for the swap steps; the group order in KiCad follows pointer order.
- Open, SaveCopyOfDocument (12:120): needs a KiCad GUI process to compare the `.kicad_prl`.
- Open, Context menu (04:198): Pin Wire drag afterwards and a click that selects a pin, see above.
- Unrelated failing tests on this branch (not caused by it): seven preference-page tests in `shell::dialog_tests`/`board_display_tests`, and `microwave_tests::place_reference_images...`.
