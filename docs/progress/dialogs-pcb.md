# Scope dialogs-pcb

Lane `shell`, branch `t3/shell-lane-implementation`. Brief: `docs/briefs/ui.md`, section "dialogs-pcb and dialogs-sch"; `docs/briefs/lane-shell.md`, the placement rule of the design bar. Owned: `crates/app/src/dialogs/` and the rows of `docs/parity/11-dialogs.md` with stream `dialogs-pcb`.

## The dialog form

A KiCad dialog that sets the arguments of one engine command is a palette form with KiCad's controls (`crates/app/src/dialogs/`):

- `Dialog` names KiCad's title, the engine command, and the controls. A `Control` has KiCad's label, its static box (section), a static `ArgDef` that gives its kind, unit and KiCad's default, and the labels of its choices.
- `Dialog::args` turns the control values into the command's arguments (for example polar coordinates into an offset). `Dialog::control` names the control that shows an argument error of the engine.
- The palette form (`shell/palette/form.rs`) holds the controls as its fields, previews the call with `Engine::preview_batch` after each edit, shows an argument error at its control, and applies with Enter as one transaction.
- Remembered state: `DIALOG_SHIM::SaveControlState` keeps every control value in `kicad_common.json`, key `dialog.controls`, under the dialog's title. Kelvin keeps its values there under the same title, one entry per control name (a length as its value in nanometres, as `UNIT_BINDER` stores it, so that it survives a change of units). A headless run reads and writes nothing.

## Slice 1

- `crates/app/src/dialogs/mod.rs` (`Dialog`, `Control`, `open`, `remember`, the `dialog.controls` merge), `dialogs/pcb.rs` and one file per dialog: `pcb/move_exact.rs`, `pcb/create_array.rs`, `pcb/outset.rs`.
- The palette form (`shell/palette/form.rs`) has a dialog mode: `Form::of_dialog`, `values`, `saved`, `restore`, `fill_length`, `fill_number`, `choose`; KiCad's labels beside the controls, the static boxes as section titles, KiCad's tooltips as hover help, the error under its control. A tall dialog scrolls inside the window. A text that does not convert shows "The text is not a length." or "The text is not a number." at its control; the engine's argument errors show at the control that `Dialog::control` names.
- Keys: `pcbnew.InteractiveEdit.moveExact` (shift+m), `pcbnew.Array.createArray` (mod+t), `pcbnew.Convert.outsetItems` (no key), board view only. Without a selection, a toast says "Select the items first.". The palette lists the action rows; it hides the engine row of a command that has a dialog, and the engine row opens the dialog where it is reached (context menu, agent).
- Move Item: Move X and Move Y, or Distance and Angle with "Use polar coordinates" (`OnPolarChanged` turns the values over, `GetTranslationInIU` gives `r cos q, r sin q` with `EDA_ANGLE`'s cosine and sine), Rotate, the rotation anchor (first value by the selection count, as `EDIT_TOOL::MoveExact`), KiCad's `m_hash_key` (`Move Item|with_selection|pcb_editor`).
- Create Array: the Grid Array and Circular Array tabs as a choice; KiCad's first values of `CREATE_ARRAY_DIALOG_ENTRIES`; Full circle sends the angle 0 (`calculateCircularArrayProperties` spreads the items over the circle); Item Source and Footprint Annotation. The pad numbering panels belong to the footprint editor and are not shown, as in the board editor.
- Outset Items: the board editor's first values of `CONVERT_TOOL::OutsetItems`; Grid size shows while rounding is on, Layer while item layers are not copied; "Line width must be a positive value." as `TransferDataFromWindow` says it.
- Tests (`shell/dialog_tests.rs`): `move_item_turns_polar_coordinates_into_the_offset_and_remembers_its_values`, `create_array_sends_the_open_tab_and_a_full_circle_sends_the_angle_zero`, `outset_refuses_a_line_width_that_is_not_positive_and_rounds_only_when_asked`, `a_save_keeps_the_other_dialogs_and_replaces_the_controls_it_names`.
- Snapshots (`D:/kelvin/snaps/dialogs-pcb/`, judged): `pic-move-exact.png`, `pic-move-exact-polar.png`, `pic-move-exact-error.png`, `pic-create-array.png`, `pic-create-array-circular.png`, `pic-create-array-error.png`, `pic-outset.png` (U1 and U2 are footprints, so the engine's refusal "KiCad is unable to outset the selected items" shows in the footer), `pic-outset-error.png`.

Decisions:

- A dialog is the palette form, not a window of its own: one sheet, Enter applies, Escape closes, the preview shows the change before it applies. A dialog closes the palette; a command form returns to the list.
- Labels drop KiCad's trailing colon. The rotation anchor shows all three anchors that the engine has; KiCad shows the item anchor or the selection centre, not both. The radio pairs of Create Array are choices with a label that names them.
- A value that the dialog computes (polar conversion) keeps six decimals, so that a round trip gives the same nanometres.
- KiCad's Reset buttons are left out: an empty field takes the first value.
- The remembered state is kept for the session and written to `kicad_common.json` when the dialog closes, as `SaveControlState` does on every close. Tests and headless runs write nothing.

Open in slice 1's dialogs:

- Move Item: "Rotate around local coordinates origin" (Kelvin has no local origin yet).
- Create Array: "Select Point..." and "Select Item..." pick the centre on the canvas.
- Outset Items: the layer is a text field, not KiCad's layer list; "Layer Default"; the preset and recent values of the outset, width and grid fields.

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

## Slice 2: the export form (order c; written before the code, 19:05)

The user's task (the rule of 2026-11-19, step 2):

- Who: the engineer who hands a board to a mechanical engineer (IDFv3), a signal-integrity tool (Hyperlynx), a router (Specctra DSN) or a viewer (VRML).
- How often: a few times in a board's life, never in a burst.
- Shortest path: File > Export > the format (or the palette), the form opens with KiCad's first values and an output file beside the board; Enter writes the file; the toast names the files. One key press from the menu when the defaults are right.
- The form is the palette's argument form with one added field, the output file (an arguments form generated from the query's own arguments, so a new export query needs a row of the table and no screen). A file that exists is not asked about before the write: the export is a rewrite of a derived file next to the board, and the engine's output is the same on each run. A refusal (the query's, a write failure) shows in the footer in the form; the form stays open and keeps its input.
- States: no project or no board (the menu item is disabled by `enable`; the form says it if it opens), required argument empty, query refused, write failed (names the file, the cause, and that another path can be typed), written (the toast).

## Slice 3: Edit Text and Graphic Properties (2026-11-20)

- Engine: `board.edit_text_and_graphics` visits fields, footprint and board texts, text boxes, dimensions and shapes by scope, filters them (layer, wildcard on the reference, wildcard on the library link, selected items with their footprint and group), and sets each property through the one setter of `item.set` (`set_item_property`), so every side effect of KiCad's setter stays. Action `defaults` applies the text size, thickness, italic, keep upright, mirrored-on-back and line width of the layer class (`text_defaults`, `line_thickness`). A text width or height under 0.001 mm or over 250 mm is refused, as in KiCad.
- App: the palette form with the sections Scope, Filter Items, Action and Set to Specified Values; the three-state boxes of KiCad are choices (Leave unchanged, Yes, No); lengths are typed in the units of the board. Menu: Edit > Edit Text and Graphic Properties; scenes `edit-text-graphics`, `edit-text-graphics-defaults`.
- Open (see the parity row): Center on footprint, text boxes' text size (the property names Width and Height belong to the shape there), table cells, barcodes, dimension defaults of the board setup, the footprint editor variant.
- Round 28 fault: layer and font fields are pickers. `Control::picker(Picker::Layer(first) | Picker::Font(first))` makes a text field with a row of suggestion chips below it (a swatch and the board's layer name, or a font name), filtered by what is typed, twelve at most with a count of the rest, and a first chip with the empty value ("Any layer", "No change"). The picker is in the shared form (`palette/form.rs`, `picker_field`), so any dialog can use it. Test `the_text_dialog_offers_the_layers_of_the_board_and_the_fonts_instead_of_free_text`.

## Slice 4: Delete Items (2026-11-20)

- Engine: `board.delete_items` ports `DoGlobalDeletions`: zones and teardrops, drawings (graphics and board outlines by the locked and unlocked filters; texts only when no graphic kind is chosen, as in KiCad), footprints, tracks and vias by their filters, all of it on one layer or on every layer, and Clear board. One commit, one undo step.
- App: the dialog with Items to Delete, Filter Settings and Layers (All layers, or Current layer only with the layer picker prefilled with the active layer). Menu: Edit > Delete Items; scene `delete-items`.
- Open: Markers, tuning patterns without members.

## Slice 5: Swap Layers (2026-11-20)

- Engine: `board.swap_layers` takes `map`, an object from copper layer names to copper layer names. Tracks take the new layer, blind and buried vias take the new pair, zones take the mapped layer set, board drawings take the new layer through the one property setter (`Layer`). Through vias, footprint items and tuning pattern members stay. A layer that is not an enabled copper layer is refused.
- App: the dialog has a row for each of the 32 possible copper layers; `shown` hides the rows that the board does not have (the hidden field `copper_layers`, set by `load`, holds the count). `Picker::Copper` lists the copper layers with their swatches. Menu: Edit > Swap Layers; scene `swap-layers`.
- Open: none known.

## Slice 6: Set Track and Via Properties (2026-11-20)

- Engine: `board.edit_tracks_and_vias` visits tracks (and arcs) and vias by type, filters them by net, net class (the effective class, with its constituent classes), layer, track width, via diameter and selection, and sets width, via diameter, via drill, the annular ring mode and the track layer through the one property setter. Action `netclass` sets the track width or the via diameter and drill of the effective net class (microvias take the microvia values).
- App: the dialog, with `Picker::Net` (unescaped names, stored names as values), `Picker::NetClass` and `Picker::Copper`. Menu: Edit > Set Track and Via Properties; scene `edit-tracks-vias`.
- Open: KiCad takes width and via size from the preset lists of the board setup (`SetTrackSegmentWidth`); Kelvin takes numbers. Via protection features and custom rule values are not ported.

## Slice 7: Remove Unused Pads (2026-11-20)

- Engine: `board.remove_unused_pad_layers` ports `updatePadsAndVias`: through-hole pads and the vias that can have unused layers (a through via on a board of more than two copper layers; a blind or buried via that spans more than one layer step) take the mode Remove all unused, or Remove unused but keep start and end when preserve_external is set, or Keep all when restoring. A selection may hold vias, pads and footprints.
- App: the dialog and the scene `unused-pads`. Menu: Edit > Remove Unused Pads.

## Swap Layers source rows (2026-11-20)

- The source rows show the board's layer name with its colour chip (`Control::source`, `Field.source`), as `DIALOG_SWAP_LAYERS` does with `GetLayerName`. Test: `the_swap_layers_dialog_names_its_source_rows_with_the_layer_names_of_the_board`. Judged `D:/kelvin/snaps/inspfit3/a-swap-layers.png`.

## Slice 8: Dimension Properties and Zone Properties (2026-11-20)

Who and how often (rule 13, step b). A board designer edits a zone many times in a session: net, name, priority, clearance, minimum width, pad connection, thermal values. These stay inline in the inspector, one edit each, and they are undo steps. The layers of a zone, its outline display, its corner smoothing and its hatch values change rarely; the complete form holds them in one place with the other values. A dimension is edited a few times per board; every function of KiCad's dialog is already a row of its inspector.

- Dimension Properties: no new surface. A test pins the rows of the inspector against the functions of the dialog.
- Zone Properties: `board.edit_zone` applies the layers, name, net, lock, fill, clearance, thermal, island, corner and outline values in one commit, with the checks of the dialog (at least one layer, clearance up to 25 mm, minimum width of 0.025 mm or more, spoke width of at least the minimum width, hatch width and gap of at least the minimum width in a hatched zone, outline pitch from 0.1 to 2 mm). The Copper and the Non Copper dialog share the controls; the inspector of a zone has a Zone properties button and the palette lists both dialogs. The layer rows use the board's layer names with the colour chip (`Control::source`).
- The inspector actions are now `ItemAction` (was `SymbolAction`): Update from library and Change symbol for a symbol, Zone properties for a zone.
- Open: the Open Zone Manager button (Zone Manager is a separate row), the per-layer hatch offset grid, the rule area dialog (the keepout flags are rows of the inspector), the conversion settings.

## Slice 9: Footprint Properties of the board (2026-11-20)

Who and how often. A designer moves, rotates, flips and locks footprints all the time (canvas, inspector rows), sets Do not populate and the exclusions a few times per project, and sets clearance overrides or the zone connection of one footprint rarely. The inspector holds the frequent values inline; the dialog is the complete form for the rest, one undo step.

- `board.set_footprint_properties` sets position, orientation, side (the flip of KiCad), locked, type, attributes, overrides, bridged mask and zone connection of the selected footprints in one commit. The values come through the property setters of the item, so the flip moves the children as the inspector does.
- The dialog opens from the Footprint properties button of the inspector. It has no keymap row (KiCad names no action for it; E shows the inspector).
- Open: see the parity row.

## Slice 10: Set Teardrops (2026-11-20)

Who and how often. A designer runs Set Teardrops a few times per board, before the fab output, on the whole board or on one net class. It is global and rare, so the complete dialog is the right surface; the inspector of a pad or via keeps its own teardrop rows for one item.

- `board.edit_teardrops` ports `TransferDataFromWindow`, `visitItem`, `processItem` and `setSpecifiedParams`: it sets the target options in the project (`td_onvia`, `td_onpthpad`, `td_onsmdpad`, `td_ontrackend`, `td_onroundshapesonly`), changes the teardrop values of the vias and pads that pass the filters, switches track-to-track teardrops with the action, and rebuilds the teardrop zones with the new settings. The rebuild is always the full one; KiCad does it incrementally with filters, and the result is the same for the items that did not change.
- The options persist in the project, as in KiCad: a round-pads-only filter or a via scope that one call sets stays set for the next call until the call changes it.
- Form: Action, Specified Values (shown for the specified action), Scope, Filter Items. The order differs from KiCad so that the decision comes first and the values follow it.
- Open: legacy teardrop zones (the command refuses the board; KiCad clears the flag), groups in the selected filter, the dynamic radio labels with existing only (the help says it), the Edit default values link.
- Zone Properties (same session): Fill now comes before Electrical and Outline, so that the hatch fields show with the hatch pattern chosen at the default window size. KiCad's dialog has no hatch hole ratio field; it is a property in the inspector.

## Slice 11: Pad Properties (2026-11-20)

Who and how often. A footprint designer edits pads all day (number, size, shape, layers, overrides), and a board designer edits a few pads per board (net, zone connection, teardrops). The inspector comes first: a selected pad had no inspector at all (`props::board_items` skipped pads), so the first change is to list pads there; its rows come from the property tables (position, net, orientation, type, shape, number, pin, size, corner radius, hole, fabrication property, copper layers, pad to die, overrides, zone connection, thermal values, backdrill, teardrops). The dialog is the complete form for the functions that have no row: trapezoid delta and axis, chamfered corners, the offset of the shape from the hole, the technical layers, the knockout of a custom pad and the layer choice per pad type.

- `board.set_pad_properties` ports `transferDataToPad` for the normal padstack and the checks of `CheckPad`; `footprint.set_pad_properties` runs the same edit on a library footprint (no net). A call that changes nothing makes no undo step.
- Percentages round to six decimals of the fraction (`fraction`), so the value the form loads and returns equals the stored ratio.
- `Commit::modify_changed` skips a change that leaves the item equal. The footprint and zone commands use it, so their forms no longer add an undo step when they return the loaded values. `Commit::modify` keeps KiCad's behaviour (Annotate records every symbol).
- Open: see the parity row.


## Slice 12: Property tables of the board item dialogs (2026-11-20)

- The test `the_property_tables_hold_every_function_of_the_board_item_dialogs_and_each_is_writable` checks that the property tables of text, text box, shape, target, reference image, table, and barcode hold every function of the matching KiCad dialog, and that each property is writable.
- The inspector replaces those dialogs; the parity rows for Text, Text Box, Shape, Target, Reference Image, Table, and Barcode are done. Table Cell is partial: table cells are not selectable in the inspector.

## Slice 13: Rule Area Properties (2026-11-20)

- Who and how often: a designer sets the keepouts and the placement source of a rule area a few times per board, right after drawing it. The inspector of a rule area already holds the keepout, placement, name and locked rows; the dialog is the complete form with the layers and the outline display.
- Engine: `board.edit_zone` takes `keepout_tracks`, `keepout_vias`, `keepout_pads`, `keepout_zone_fills`, `keepout_footprints`, `placement` (none, sheet, component_class, group) and `placement_source`. They apply to rule areas only. A changed name is made unique, as KiCad does; an unchanged name stays. Placement none clears the source and keeps the source type.
- Dialog `dialogs/pcb/rule_area_properties.rs`: every layer of the board has a row (a new `Control::row`), as in KiCad's layer list. The sheet name and the group name have pickers (`Picker::Sheets`, `Picker::Groups`). The component class is a free name.
- The inspector of a rule area has the button Rule area properties.
- Tests: `edit_zone_sets_the_keepout_and_placement_of_a_rule_area_and_keeps_its_name_unique`, `the_rule_area_dialog_loads_the_keepouts_and_ok_sets_keepouts_placement_and_layers_in_one_step`, `the_rule_area_scene_shows_the_keepouts_and_the_placement_source_whole`.
- Snapshots judged: `D:/kelvin/snaps/ra1/r-rule-area-properties.png`, `r-rule-area-properties-placement.png`.
- Open: a component class picker; the convert-to-rule-area settings (bounding hull or centerline).

## Slice 14: Update and Change Footprints (2026-11-20)

- Who and how often: a designer updates footprints from the library after a library change, and changes a footprint when a part changes package. Both happen a few times per board and need the scope (all, selected, by reference, value or library id) and the reset options, so the dialog is the whole surface; the inspector has no part in it.
- Engine: `board.exchange_footprints` (mode update or change, the match, the pattern, the new library id, and the eight options of the dialog). `core/sync/exchange.rs` now takes `ExchangeFlags`; the netlist updater passes `ExchangeFlags::ALL`, the former fixed behaviour. The command returns the report rows (info, action, error) like Update PCB.
- Differences from KiCad: a change with an id that is not `library:name` is an error (KiCad does nothing); the report text has one colon where KiCad prints two (`: : (no changes)`).
- Dialogs: `dialogs/pcb/exchange_footprints.rs` (two dialogs, modeless with the report panel, Check all and Uncheck all buttons). Update starts with the match all, or the selection when a footprint is selected. Change starts with the reference match.
- Fix: Set Teardrops and Remove Unused Pads refused to open without a selection (`selection: true`); the selection is optional there, as in KiCad.
- Tests: `exchange_footprints_follows_the_dialog_scope_flags_and_report_in_one_undo_step`, `the_update_and_change_footprint_dialogs_load_the_selection_and_send_the_scope_and_flags`.
- Snapshots judged: `D:/kelvin/snaps/xf1/x-update-footprints-report.png`, `x-update-footprints.png`, `x-change-footprints.png`.
- Open: the library browse buttons (the id is typed); a test for each text flag with a changed text in the engine test.

## Slice 15: Zone Manager (2026-11-20)

- Who and how often: a designer opens the manager when two or more copper zones overlap and the fill order matters, a few times per board.
- Engine: `zone.set_priorities` takes a map from zone uuid to priority and sets copper zones only, in one undo step; a call that changes nothing makes no step.
- Dialog `dialogs/pcb/zone_manager.rs`: rows in KiCad's order (priority descending, then uuid descending), up to 100 zones. A new `Control::zone` ties a row to the manager list. The buttons are Auto-assign priorities and Refill all zones.
- Open: the filters, the preview canvas and the embedded properties panel; Auto-assign applies at once.
- Snapshots judged: `D:/kelvin/snaps/zm1/z-zone-manager.png`, `D:/kelvin/snaps/zm2/` (stickhub, several zones).

## Slice 16: Cleanup Graphics (2026-11-20)

- Who and how often: a designer cleans up imported or drawn graphics once or twice per board, before the fab output.
- Engine: `board.cleanup_graphics` with `merge_rects`, `delete_redundant`, `fix_board_outlines`, `tolerance` (default 2 mm) and `dry_run`; the output is the report. The tolerance, the null-shape test (500 nm) and the duplicate test follow KiCad.
- Dialog `dialogs/pcb/cleanup_graphics.rs`: the Preview button runs a dry run and lists the changes; OK applies in one undo step.
- Open: the pad merge of the footprint editor.
- Snapshot judged: `D:/kelvin/snaps/zm1/z-cleanup-graphics.png`.

## Round 38 correction: toast title

- A toast title that is wider than its place now ends in an ellipsis (`shell/toasts.rs`), with the full title as help text, so Undo and its key hint stay whole. The report label of the footprint forms has no colon.
- Test `a_toast_title_that_is_too_long_ends_in_an_ellipsis_and_keeps_undo_and_its_keys_whole`; snapshots `D:/kelvin/snaps/toast1/t-toast-long-title.png`, `t-update-footprints-report.png`.

## Slice 17: Cleanup Tracks and Vias (2026-11-21)

- Who and how often: a designer cleans a routed board once before the fab output, or after an import. The dialog is the whole surface.
- Engine: `board.cleanup_tracks_and_vias` ports `tracks_cleaner.cpp`: the work runs on a copy of the board, rebuilds the connectivity after each removal, repeats the dangling pass until none is left, and reports a row for each change. A dry run changes nothing. KiCad removes duplicate segments even with every option off; so does the command.
- Dialog `dialogs/pcb/cleanup_tracks.rs`: six actions (all on at the start), filters (net, net class, layer, selected only), Preview changes, Update PCB. Scene `cleanup-tracks`.
- Differences: the segment that stays after a merge is the first in the board file; the selection filter does not look at groups; refilling zones stays a separate step.
- Fix in the shared form: a dialog with a report panel that is taller than the window now scrolls its fields and keeps the report above the footer (it overlapped before). Test `a_dialog_taller_than_the_window_scrolls_its_fields_and_keeps_the_report_above_the_footer` (fails without the fix).

## Slice 18: Round 39 corrections (2026-11-21)

- Generic command form: the fields scroll and the footer stays inside the window (`shell/palette.rs` gives the form its room). Scene `long-command-form` (`board_defaults.set`, 34 parameters); test `a_command_form_with_many_parameters_scrolls_its_fields_and_keeps_the_footer_in_the_window` (fails without the fix). Snapshot `D:/kelvin/snaps/zm4/p-long-command-form.png`.
- Zone Manager: one ordered list with move buttons, facts per zone, canvas selection, Edit zone properties (see the parity row). Scene `zone-manager` runs on `StickHub` (five copper zones, two +5V zones on B.Cu).

## Slice 19: Position Relative To (2026-11-21)

- Who and how often: a designer places a connector or a part at a measured distance from another part or from the board corner, a few times per board. The dialog is the whole surface.
- Engine: `board_item.position_relative` (ids, reference grid_origin, item or point, offset). The anchor of the selection follows `POSITION_RELATIVE_TOOL::PositionRelative`. `core::selection_anchor` is public so that the dialog can load the current offset (Reset offset).
- Dialog: reference choice with a footprint picker (`Picker::Footprints`) or a point, Cartesian or polar offset (same conversion as Move Item), Reset offset.
- Not done in this slice: Offset Item (the dialog is only the vector step of the interactive Offset tool, which has no entry without that tool); Track and Via Dimensions (the Custom Track/Via Size card of the router, `shell/tools/size_card.rs`, already sets the same custom sizes: the row stays open until lane board confirms it covers `dialog_track_via_size`).

## Slice 20: Generator Objects (2026-11-21)

- Who and how often: a designer who routes length-tuned nets rebuilds the tuning patterns after a routing change, a few times per board. The dialog is the whole surface.
- Dialog `dialogs/pcb/generators.rs`: a list of the generators (`Picker::Generators`), Rebuild selected, Rebuild this type (all generators of the name of the chosen one, in board order), Rebuild all (OK, no ids). All three call `board.regenerate_generators`; the action `pcbnew.Generator.showManager` was added to its `kicad_actions`. Scene `generators`.
- Not done: the notebook with one table for each generator name; selection of several rows.

## Slice 21: Geographical Reannotation and the round 41 corrections (2026-11-21)

- Who and how often: a designer renumbers the references once, before the schematic back-annotation, when a placement is final. The dialog is the whole surface.
- Engine: `board.reannotate` ports `BuildFootprintList`, `BuildChangeArray` and `ReannotateBoard`. The front and the back both start at 1 by default and KiCad's duplicate check refuses that on a board with parts on both sides: use a different back start (or 0 to continue). Empty or invalid references stop the command unless `accept_invalid` (KiCad asks "Reannotate anyway?").
- Dialog: eight orders as chips (rows or columns from a corner), location, sort grid, scope, exclusions, start numbers, prefixes, Preview changes, Reannotate PCB. Scene `reannotate`.
- Zone Manager: a move now swaps the priority values of two rows, as `SwapZonePriority` does (round 41 ruling: KiCad's exact behaviour). `Form.rows` keeps the order of the rows. The scene draws four overlapping zones on two nets and two layers. Buttons shortened (Edit properties, Auto-assign) so that the footer text stays on one line; "No item changes." is now "No changes.".
- Report dialogs: the list is four whole rows high (no cut row), has no empty band below the footer, and the label has no colon. A picker field shows its choices only after a key in the field or a press on the arrow at its right end. Layout test `a_dialog_taller_than_the_window_scrolls_its_fields_and_keeps_the_report_above_the_footer` checks the whole rows and the band.


## Open rows after slice 21 (resume here)

Rows of `docs/parity/11-dialogs.md` that stay with lane shell (lane output took the export, print, plot and job dialogs on 2026-11-21 22:40):

- Partial, with the open items listed in the row: Zone Manager, Cleanup Tracks and Vias, Cleanup Graphics, Position Relative To, Update and Change Footprints, Generator Objects, Geographical Reannotation, Copper Zone Properties, Pad Properties, Create Array, Track and Via Properties, Edit Text and Graphic Properties, Delete Items.
- Not started, with an engine command or data already present: Footprint Associations (read-only: library row and footprint description, symbol path; needs a query), Edit Mapping of Imported Layers, Import Netlist, Select Layer, Find, Filter Selected Items (selection only, no engine command), Get and Move Footprint (interactive), Pad Enumeration Settings (tool setting), Differential Pair Dimensions and Interactive Router Settings (router card of lane board), Track and Via Dimensions (probably the router size card `shell/tools/size_card.rs`: lane board confirms), Table Cell Properties, Tuning Pattern Properties, Migrate 3D Models, Footprint Checker, Generate Multichannel Rule Areas and Repeat Multichannel Layout (need `board.repeat_layout` and placement rule areas in the engine), Offset Item (the vector step of the interactive Offset tool).
- Common dialogs: Report, HTML reporter, Display html text, Grid settings, Paste Special, Plugin options, Text entry, Title, list dialogs, Image editor, About.
- Picker field: choices show after a key or a press on the arrow (`Form.picker`); Rune has no per-element focus event.
- Known flake: `font_oracle::outline_font_matches_kicad_gerber` failed once when kicad-cli plotted into a folder of another stream.
