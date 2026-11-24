# Finish: dialogs

2026-11-24. All 15 rows of `python C:/kelvin-build/next-rows.py dialogs 99` are `done` in `docs/parity/11-dialogs.md`. Snapshots are in `D:/kelvin/snaps/dialogs/`.

Closed with new code:

- Footprint chooser panel: group `-- Recently Used --` (`Tools.footprint_history`, 7 entries), first recent footprint preselected, `No footprint selected` in the preview. Test in `shell/footprint_chooser_tests.rs`. Scenes `place-footprint-chooser-recent` and `place-footprint-chooser-unselected`.
- Items list: `Dialog::items_list` in `shell/confirm.rs`; `items_on_removed_layers` and the argument `delete_items` of `board_layers.set` in the engine; the Board Setup OK asks first. Test `setup::tests::disabling_a_layer_that_holds_items_...`. Scene `board-setup-removed-layer-items`. The `Pad %s of %s on %s` lines are not built: they need a copper layer to leave, and the Physical Stackup page handles that case (`board.set_enabled_layers`).

Closed by evidence of the earlier work (tests re-run on 2026-11-24, snapshots judged): Hotkeys page, Hotkeys editor, Hotkey list, Edit library tables, Notebook base panel, Edit Advanced Configuration, Base display options, GAL options, Footprint and Graphics Defaults, Drawing Sheet Editor Grids and Toolbars.

Closed by ruling: Footprint wizard log (native wizards, row `Footprint Generators`), Data Collection (build without Sentry, row `Data collection`).

Rows left open: none.
