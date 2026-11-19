# Scope dialogs-pcb

Lane `shell`, branch `t3/shell-lane-implementation`. Brief: `docs/briefs/ui.md`, section "dialogs-pcb and dialogs-sch"; `docs/briefs/lane-shell.md`, the placement rule of the design bar. Owned: `crates/app/src/dialogs/` and the rows of `docs/parity/11-dialogs.md` with stream `dialogs-pcb`.

## The dialog form

A KiCad dialog that sets the arguments of one engine command is a palette form with KiCad's controls (`crates/app/src/dialogs/`):

- `Dialog` names KiCad's title, the engine command, and the controls. A `Control` has KiCad's label, its static box (section), a static `ArgDef` that gives its kind, unit and KiCad's default, and the labels of its choices.
- `Dialog::args` turns the control values into the command's arguments (for example polar coordinates into an offset). `Dialog::control` names the control that shows an argument error of the engine.
- The palette form (`shell/palette/form.rs`) holds the controls as its fields, previews the call with `Engine::preview_batch` after each edit, shows an argument error at its control, and applies with Enter as one transaction.
- Remembered state: `DIALOG_SHIM::SaveControlState` keeps every control value in `kicad_common.json`, key `dialog.controls`, under the dialog's title. Kelvin keeps its values there under the same title, one entry per control name (a length as its value in nanometres, as `UNIT_BINDER` stores it, so that it survives a change of units). A headless run reads and writes nothing.

## Placement of each KiCad dialog

Rule of the design bar: a property changes in the inspector or in place on the canvas; a dialog is for a task with its own flow; no dialog opens above another one.

| KiCad dialog | Place in Kelvin | State |
| --- | --- | --- |
| Move Item (`dialog_move_exact`) | palette dialog on `board_item.move_exact` | slice 1 |
| Create Array (`dialog_create_array`) | palette dialog on `board_item.create_array` | slice 1 |
| Outset Items (`dialog_outset_items`) | palette dialog on `board_item.outset` | slice 1 |
| Text, Text Box, Shape, Dimension, Target, Barcode, Reference Image, Table, Table Cell, Track & Via, Pad, Footprint, Zone, Rule Area, Tuning Pattern Properties | the inspector (`ui-inspector`): each is the property list of one item kind | not in this scope |
| Set Track and Via Properties, Edit Text and Graphic Properties, Delete Items, Cleanup Tracks and Vias, Cleanup Graphics, Swap Layers, Unused Pads, Update Footprints from Library, Migrate 3D Models, Geographical Reannotation, Set Teardrops | palette dialogs | wait for their engine commands (lane `board`, stream `pcb-edit`; teardrops: `zones`) |
| Plot, Generate Drill Files, Generate Placement Files, Export 2581, Export ODB++ | dialogs with their own flow | wait for the export jobs in the app (`cli-jobs`) |
