# Finish: dialogs

2026-11-24. All 15 rows of `python C:/kelvin-build/next-rows.py dialogs 99` are `done` in `docs/parity/11-dialogs.md`. Snapshots are in `D:/kelvin/snaps/dialogs/`.

Closed with new code:

- Footprint chooser panel: group `-- Recently Used --` (`Tools.footprint_history`, 7 entries), first recent footprint preselected, `No footprint selected` in the preview. Test in `shell/footprint_chooser_tests.rs`. Scenes `place-footprint-chooser-recent` and `place-footprint-chooser-unselected`.
- Items list: `Dialog::items_list` in `shell/confirm.rs`; `items_on_removed_layers` and the argument `delete_items` of `board_layers.set` in the engine; the Board Setup OK asks first. Test `setup::tests::disabling_a_layer_that_holds_items_...`. Scene `board-setup-removed-layer-items`. The `Pad %s of %s on %s` lines are not built: they need a copper layer to leave, and the Physical Stackup page handles that case (`board.set_enabled_layers`).

Closed by evidence of the earlier work (tests re-run on 2026-11-24, snapshots judged): Hotkeys page, Hotkeys editor, Hotkey list, Edit library tables, Notebook base panel, Edit Advanced Configuration, Base display options, GAL options, Footprint and Graphics Defaults, Drawing Sheet Editor Grids and Toolbars.

Closed by ruling: Footprint wizard log (native wizards, row `Footprint Generators`), Data Collection (build without Sentry, row `Data collection`).

Rows left open: none.

## pcbnew Python notes, rows 155 to 169 of `docs/parity/12-programs.md` (2026-11-24)

- Closed: 14 rows (155–158, 160–169; row 159 had no note). No `unverified: ` text is left.
- Gate: `cargo xtask pcbnew-compare --notes-b` (`xtask/fixtures/pcbnew/pyapi_notes_b_only.py` and `pyapi_notes_b_calls.py`): 42,496 of 42,496 calls equal on the four boards; the same calls on 20 more boards (`D:/kelvin/ref/kicad/demos` and `qa/data/pcbnew`): 212,424 of 212,424 equal.
- No regression on pic_programmer: `read_calls`, `pyapi_read`, `pyapi2`, `pyapi`, `pyapi3`, `pyapi_shapes`, `pyapi_zmisc`, `pyapi_containers`, `pyapi_plugins` all equal; `--plugins` 82 of 82.
- Ported from KiCad: BOX2I and vector range/type rules, `wxPoint`/`wxSize`, `PRETTIFIED_FILE_OUTPUTFORMATTER` (sibling temp file), `SHAPE::GetWidth` of chains, `PointInside` bbox cache, `TITLE_BLOCK.TextVarResolver` with a project, `IPC356D_WRITER` argument checks, `Groups()` tuple, `PCB_FIELDS` and `ZONES` returns of `FOOTPRINT`.
- No difference (oracle crashes, hangs or opens an assert dialog): listed per row in the ledger.
