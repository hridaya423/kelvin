# Finish: views

## Closed
- Text Item Properties (`11-dialogs.md`): generated field text is read-only; double click on a field of an unselected symbol, sheet or label.
- Common settings effect on the session (`11-dialogs.md`): the tools that ask first are primed, the symbol and power chooser follows `First hotkey selects tool`, more WX_GRID tables are striped, a real stand-in PDF viewer starts.
- Search (`04-actions-common.md`): default sort on column 0, Drills sort on numeric keys, missing library symbol test. Pane placement is in `docs/polish-list.md`.
- Footprint viewer (`12-programs.md`): the Resistor_SMD STEP models are in the install; the 3D tab draws the body.
- Drawing Sheet Editor Toolbars (`11-dialogs.md`): placement difference only, moved to `docs/polish-list.md`.

## Open, with the reason
- Pl editor color settings (`11-dialogs.md`): the palette is an enum with one user slot, and no other named theme file exists to list. It needs a palette model change in every editor.
- Drawing Sheet Editor start (`05-actions-apps.md`): the window of the second process needs the desktop session.
- Spacemouse (`11-dialogs.md`, `12-programs.md` x2): no 3Dconnexion device.

## Test failing on HEAD before my changes
- `shell::tools::sheet_draw::tests::the_symbol_chooser_places_all_units_in_turn_repeats_copies_when_asked_and_asks_again_otherwise` (units [2,3] instead of [1,2,3]).
