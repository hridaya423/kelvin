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
- Gate: `cargo xtask pcbnew-compare --notes-b` (`xtask/fixtures/pcbnew/pyapi_notes_b_only.py` and `pyapi_notes_b_calls.py`): 42,508 of 42,508 calls equal on the four boards; the same calls on 20 more boards (`D:/kelvin/ref/kicad/demos` and `qa/data/pcbnew`): 212,484 of 212,484 equal.
- No regression on pic_programmer: `read_calls`, `pyapi_read`, `pyapi2`, `pyapi`, `pyapi3`, `pyapi_shapes`, `pyapi_zmisc`, `pyapi_containers`, `pyapi_plugins` all equal; `--plugins` 82 of 82.
- Ported from KiCad: BOX2I and vector range/type rules, `wxPoint`/`wxSize`, `PRETTIFIED_FILE_OUTPUTFORMATTER` (sibling temp file), `SHAPE::GetWidth` of chains, `PointInside` bbox cache, `TITLE_BLOCK.TextVarResolver` with a project, `IPC356D_WRITER` argument checks, `Groups()` tuple, `PCB_FIELDS` and `ZONES` returns of `FOOTPRINT`.
- No difference (oracle crashes, hangs or opens an assert dialog): listed per row in the ledger.

## Outline-font text box and STEP extent guard (2026-11-25)

- Cause 1 (the 3.9 µm of issue22475): `OUTLINE_FONT::getTextAsGlyphsUnlocked` reads `face->size->metrics.ascender` and `descender`. FreeType keeps those in `root.metrics` (unhinted: ascender rounded up, descender rounded down, scale from the unrounded ppem). Kelvin used the hinted metrics of `tt_size_reset` (rounded ppem, `head` flag 8), one pixel too small for fonts with that flag. `font/outline.rs` `Scales`: now the unhinted values; the field `rounds_ppem` is gone.
- Cause 2 (found by the synthetic board): HarfBuzz's kern machine (`hb-kern.hh`) scales the whole `kern` table value with `em_scale_x` and then splits it (`kern >> 1`, rest) between the two glyph advances. rustybuzz splits in font units. `OutlineFont::kern_table_adjustments` redoes the split in scaled units when the font has a `kern` table and no GPOS `kern` feature (the rule of `ot_shape.rs`). Left out: cross-stream and state-machine subtables, and a glyph that the skipping iterator would pass (marks) between the pair.
- Gate: `cargo xtask pcbnew-compare --font` (new; `pyapi_font_calls.py`, `pyapi_font_only.py`, board `xtask/fixtures/pcbnew/fonts.kicad_pcb` with 207 texts in 23 Windows fonts, bold, italic, mirror, rotation 0/37/90, markup, kerning pairs, accents) plus issue22475: 576 of 576 calls equal (bounding box of every text, text box of every unrotated text). Also run as `cargo xtask pcbnew-compare --font` (576 of 576).
- Other outline-font boards of the corpus: issue14549 (Calibri, 6 texts, same box as KiCad before and after). `cargo xtask render-cache-compare`: 5 boards, 223 caches, 0 files differ (run after cause 1, before cause 2). jetson-agx-thor-baseboard, RoyalBlue54L-Feather, tinytapeout-demo: KiCad's Python needs over 23 minutes to load them or hangs on a font that this machine lacks (Lato, Ubuntu Sans, FreeMono, Liberation Mono); no oracle values. Kelvin's `GetBoundingBox` of the first text of jetson did not answer in 25 minutes (old binary too: not caused by this change).
- `cargo te font`: 13 of 13 pass.
- STEP extent guard (`Extent::holds`, `BLOW_UP_DIAMETERS`): kept. All 7141 stock models in `D:/KiCad/share/kicad/3dmodels` were loaded with a counter in the guard: one model triggers it, `Inductor_THT.3dshapes/L_CommonMode_Toroid_Vertical_..._Bourns_8100.step` (4 faces of 2 shells). Fixture `step/toroid_shell.step` (93 entities, one of those shells); test `the_two_faces_of_a_stock_toroid_lead_...` expects `NoGeometry`; without the guard the shell meshes to 51 triangles in a box of 0.07 mm. No KiCad value says which is right; the faces are tiny.
- Open: whole-board run of `cargo xtask pcbnew-compare` on issue22475 (65,000 calls; oracle side alone over 50 minutes). Not needed for the rows: the failing call is in the `--font` gate.

## Dialogs without a ledger row (2026-11-26)

The 14 dialogs of `docs/parity/11-dialogs.md` (last 14 rows) were checked against the KiCad 10.0.8 source. Snapshots: `D:/kelvin/snaps/finish-dialogs/`.

| Dialog | Kelvin file | Missing before | State |
| --- | --- | --- | --- |
| `DIALOG_EXPORT_3D_IMAGE` | `viewer3d/export_dialog.rs` | nothing | had it; behaviour test and scene `3d-export-dialog` added |
| `DIALOG_GENCAD_EXPORT_OPTIONS` | `shell/board_outputs.rs` | the question before a file is replaced; Browse | built now (the question); Browse on the polish list |
| `DIALOG_MAP_LAYERS` | `dialogs/pcb/imported_layers.rs` | the two lists as lists (rows with pickers instead) | had it; polish list |
| `DIALOG_PRINT_PCBNEW` | `shell/print_board.rs` | five layer commands; edges box enabled only with one page per layer; info text; Page Setup | commands and edges rule built now; info text and Page Setup on the polish list |
| `DIALOG_PRINT_GERBVIEW` | `gerbview/print.rs` | nothing | had it |
| `DIALOG_SELECT_ONE_PCB_LAYER` | `gerbview/export.rs` | nothing | had it |
| `DIALOG_MULTI_UNIT_ENTRY` | none (generic form `board_item.dogbone_corners`) | the dialog with its title, label and tooltip | built now: `dialogs/pcb/dogbone.rs` |
| `DIALOG_GIT_PROGRESS` | none | not built by KiCad (no `CMakeLists.txt` names it, class never defined) | row closed by that evidence; progress bar on the polish list |
| `PANEL_GIT_REPOSITORIES` | `preferences/pages.rs`, `vcs/` | nothing | had it (rows `Git repos`, `Version Control`) |
| `PANEL_DESIGN_BLOCK_CHOOSER` | `shell/design_blocks.rs` | `-- Recently Used --` group; search string kept | built now |
| `DIALOG_BOM_HELP_MD` | `bom_dialog/help.rs` | nothing (text compared line by line with `dialog_bom_help.md`) | had it |
| `DIALOG_DRC_JOB_CONFIG` | `check_job/` | nothing | had it |
| `DIALOG_ERC_JOB_CONFIG` | `check_job/` | nothing | had it |
| `DIALOG_REMOTE_SYMBOL_CONFIG` | `remote_symbols/` | wording only | had it; polish list |

Design-bar notes: the dogbone dialog and the print layer buttons use the existing form and chip components (tokens only, no new colour or size). Judged snapshots: `b-dogbone-corners.png`, `b-print-board.png`, `b-sheet-design-blocks-recent.png`, `c-export-gencad.png`, `c-3d-export-dialog.png`, `c-import-non-kicad-board-layers.png`, `c-gerber-export-pick.png`, `c-bom-dialog-help.png`. The scene `dogbone-corners` shows the engine refusal because the scene selects footprints, not lines.
