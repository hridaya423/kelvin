# Polish wave 3: one visual system (agent PC)

Branch `polish/visual-system`, from `dev` at `4ccbf04fc` (the start commit). Build directory `D:/kelvin/build/target-speed-rune`, profile `perf`, scratch `C:/kelvin-build/tmp-polish-visual`.

Pictures: `D:/kelvin/polish/visual/before/<group>/` (start commit, 1920x1080, 333 pictures), `before-small/small/` (1280x720, 28 pictures), `wip/` (work in progress), and `after/` (branch head, made at the end). Tools: `D:/kelvin/polish/visual/tools` (copies of the audit's tools; `all.sh <tag> <exe>` makes a full set, `wip.sh <size> <scene>...` a few, `targets.py <tree.json>...` checks pointer targets and names). Binaries: `bin-start/` (start commit) and `bin-wip/`.

## Items

| # | Item | State | Check |
| --- | --- | --- | --- |
| 1 | Buttons | done | `theme::tests::buttons_take_one_of_the_three_weights_at_full_size` |
| 2 | One dialog system | done | `theme::tests::dialog_bars_take_their_heights_from_the_theme` |
| 3 | Glyphs | done | `theme::tests::every_character_in_the_interface_has_a_glyph_in_the_bundled_font` |
| 4 | Tokens | done | `theme::tests::radii_type_sizes_and_colours_come_from_the_theme` |
| 5 | Numbers | done | `theme::tests::a_length_shows_kicad_decimals_for_its_unit` |
| 6 | Truncation and overflow | done | pictures; `checks::edit_tests::a_run_of_one_rule_shows_what_tells_its_markers_apart` |
| 7 | Targets and names | done | `tools/targets.py` over `--tree` output |
| 8 | Weight and colour | done | pictures (F49 kept: bright is editable, grey is read-only; F62 count amber only when required) |
| 9 | Rows that do not apply | done | `dialog_tests::the_dimension_inspector_holds_every_function_of_kicads_dimension_properties_dialog` (rows stay, quiet); pictures `inspect-zone`, `selection` |
| 10 | First run | done | `start_wizard::tests::the_wizard_counts_the_steps_after_the_welcome_page` |
| 11 | 3D view | done | pictures `3d` (loaded); `viewer3d::export::tests::an_exported_picture_keeps_kicads_background_while_the_view_shows_the_chrome_ground` |
| 12 | Motion | done | audit below |

## What changed, per item

1. Buttons. `shell::chrome::Weight` (Primary, Secondary) maps to kit `Submit` and `Neutral`; quiet actions use kit `Ghost`; destructive ones `Danger`. Primary is a flat accent fill (no sheen, no shadow). Secondary is 13/500 on the `overlay` fill. 186 kit chains moved off `Outline`, `GhostMuted`, `GhostFaint` and the small sizes; Cancel and Close became Secondary. Hand-rolled buttons (project manager, hotkeys, gerber export, agent, colour picker, break card, design blocks, sheet sync, alternates, calculator, pair card, size card, symbol editor save, inspector actions) now call the shared functions.
2. Dialogs. Form dialogs, About, the hotkey editor and the 26 classic dialogs share `space::DIALOG_HEADER_H` (48), `DIALOG_FOOTER_H` (56), `DIALOG_PAD` (16) and `BUTTON_GAP` (8). Dialogs are centred on the window. Footer order: secondary actions, status text, Cancel, primary. The primary shows an Enter keycap only where Enter runs it (form dialogs, About).
3. Glyphs. U+21B5 became the keycap word "Enter"; the mono keycap style is only for one ASCII punctuation character. ▾ ▴ ▸ became drawn chevrons (`choice_mark`, `disclosure`, `sort_mark`), ⋅ became ·, ✔ became ✓, ➜ became →.
4. Tokens. 66 radius literals moved to `radius::FULL`, `MARK`, `CHECK` and the existing tokens; plot colours moved to `theme::plot`; `text::SCRIPT` and `text::BODY_MEDIUM` added.
5. Numbers. Lengths use KiCad's `MessageTextFromValue` rule (mm 4 decimals, mil 2, in 4) with the unit in muted ink. Edit fields that the app fills (size card, vertices, repeat offset, preset points, import size) keep the old field format (`model::field_length`: mm 3 decimals, mil 1, in 4): a field that the user runs unchanged gives the command the same value as before, so no file changes. Orientation choices carry a degree sign. The 3D zoom reads as a percent.
6. Truncation. Check rows show the whole message cut in the middle (start and differing end both stay). Footprint and symbol tree names and chooser names cut in the middle with a tooltip. Toast titles wrap to two lines. Pin table headers use the micro style and wrap. Hotkey descriptions have a tooltip when cut. Inspector labels stay on one line with a tooltip (two-line labels overflowed the fixed-height virtual rows: that was the clipping of F51). Context menus taller than the window scroll with an edge fade. The schematic tool strip keeps one row; tools that do not fit move to the top of the More menu.
7. Targets and names. Layer swatch targets are 24x28 (were 22x28 and 22x10). Run ERC/DRC are 24 px tall. Form choice chips carry their label as name; the search pill is a named button; the Checks options have keys.
8. Weight and colour. Value weight: bright ink is editable, muted is read-only, everywhere. The many-field count is amber only when the field is required.
9. Rows. A row whose writability condition fails (hatch rows on a solid zone) stays, with its value in muted ink: KiCad shows these rows greyed (`SetWriteableFunc`, not `SetAvailableFunc`), and hiding them broke the dimension inspector's parity test. Empty text values show "Empty" in muted label style, as the symbol editor does.
10. First run. The step label starts after Welcome ("Step 1 of 3"); Back is hidden on the first page. The import choice is never disabled: with no previous version found, the radio and the path field each waited on the other, so a user could not import from a typed path, and a scene could select the disabled radio (F65).
11. 3D. When the 3D background colours are KiCad's defaults, the view uses the chrome ground colour. A user colour still wins; nothing is written to the settings. Export Image and Copy to Clipboard draw over KiCad's stored colours, so an exported picture is the same as before (`viewer3d::export::tests::an_exported_picture_keeps_kicads_background_while_the_view_shows_the_chrome_ground`).
12. Motion. See the audit.

## Motion audit (principles section 2)

Found: 171 motion sites. Keyboard commands already commit instantly (`shell::on_key` calls `tx.instant()`). Rune fades every new element for 0.2 s in a commit that a click caused.

Changed:
- Context menus: the 80 ms fade is gone (`motion::at_once()`).
- Palette: the sheet and scrim appear at once; the selection highlight moves at once (`motion::AT_ONCE`).
- View switch: the canvas slot fade (0.24 s spring with bounce) and the 3D stage fade are gone; the view-switch indicator and its labels move at once; a click on a view tab commits instantly.
- Panel switches: the Layers/Objects/Nets mark and the Checks tab underline move at once; their clicks commit instantly.
- The agent card rises on the moderate spring (0.16 s) instead of the slow one (0.24 s with bounce).
- The icon swap (eye, chevrons) lost its blur; it keeps the 0.6 scale and the 80 ms fade.

Kept, and why:
- Hover and press colour springs (80 ms) on rows and buttons: feedback in the same frame, under 200 ms.
- Dialog, toast, disclosure and detail fades on the fast (80 ms) and moderate (160 ms) springs: rare, short, ease out, interruptible.
- Camera flights (`motion::SLOW`, 0.24 s with bounce) on zoom to selection, cross-probe and fit: these are canvas motion that A44 starts from tools and commands. Reported below.
- There is no theme switch in the app, so no transition runs on one.

## Decisions

- Primary on the trailing edge, Cancel before it. This is the order most of the app already used, and Enter and Esc work regardless of order; the Windows order (OK left of Cancel) would have moved most dialogs.
- One length rule for display: KiCad's `MessageTextFromValue` with the board scale. Area and time keep their own formats.
- Dialogs with two or more secondary actions put them on a wrapping strip above the footer bar; the bar keeps the status text, Cancel and the primary. With one secondary action, the action stays in the bar.
- The schematic tool strip drops a trailing separator when tools move into the More menu, so that two separators do not stand together.
- The inspector keeps its 20-row cap: more visible rows cost UI pass time, and the edge fade shows that more rows exist.
- Library table cells are text inputs and clip like inputs; they scroll when focused. Not changed.

## Findings beyond the items

- The 3D appearance swatches Background Start/End show the stored KiCad colours while the view uses the chrome ground (the colours are KiCad's defaults). Picking a colour there switches the view to the stored pair.

- Camera flights animate also when a key starts them (zoom to selection, fit). Principles section 2 asks for no motion there. Owner: A44 (tools and commands), PA (key routing).
- Most classic dialogs do not run their primary on Enter (only Preferences, the pin, pad and fields tables, and the rule editor handle Enter). Owner: PA.
- A prefilled edit field rounds to 0.001 mm (0.1 mil): a vertex or track width with a finer value loses its digits when the user runs the form unchanged. KiCad fills its fields with full precision. A fix changes command values, so it is outside this branch. Owner: A44 (edit call sites).
- The status bar angle in `shell/mod.rs` does not use the shared formatting; that file belongs to A43.

## Text changes for PB

- Form titles still show engine names ("Plot pcb.plot").
- The wizard's "(none found)" reads oddly once the user has typed a path.
- "Enter" is now a keycap word in footers and the palette; check that it reads well next to the labels.

## Proof

Branch head binary: `D:/kelvin/polish/visual/bin-after/kelvin-app.exe`, built at `adb9d1c6c` in `C:/kelvin-build/target-speed-undo` (the orchestrator moved this agent there on 2026-12-01, when drive D fell under its 60 GB floor). Start binary: `bin-start/` (`4ccbf04fc`).

- `cargo check --profile perf --workspace --all-targets`: exit 0.
- kelvin-app suite: 1547 passed, 1 failed, 26 ignored. The failure is `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in` (known, not this agent's: a path that does not exist on this machine).
- kelvin-render tests: 84 passed, 0 failed.
- `xtask comments`: 0 forbidden in 0 files.
- Targeted groups after the last fixes (`theme::`, `viewer3d::export`, `sheet_strip`, `menu`): 95 passed, 0 failed.
- px.sh: not run. The `pcb_snap` binaries that it names (`bin-swap`, `bin-dev`) do not exist any more, and `git diff --stat 4ccbf04fc -- crates/render crates/engine vendor` is empty: the branch cannot change a render or engine picture. `snaps.py` checks the canvas inside the app (below).
- Pictures: `after/` and `after-small/` (361 captures, all exit 0) against `before/` and `before-small/`. `compare/diff.txt`: 359 pairs, 352 changed, 7 identical. The 7 identical pairs are 3D pictures that show "Building the 3D view" in both sets (the batch does not wait for the build). Loaded 3D pairs: `loaded3d/` (`--frames 400`, 1920x1080 and 1280x720, OpenGL and ray traced): the models and board are the same; the background is the chrome ground instead of KiCad's lavender; the zoom reads "100%" instead of "1.00". Sheets: `compare/sheet-000.png` to `sheet-082.png`.
- `snaps.py` (1440x900, jetson board), start against head:
  - 4070: board 7172, selection 16378, menu 7172, drag 17434, dropped 18001, edit-click 17443, click-menu 8201, click-end 18051 pixels. Every difference is in the chrome: the layers panel (swatch cell 24 px), the status bar (KiCad decimals), the inspector (KiCad decimals, Secondary action button), the Checks card (Run ERC 24 px, Secondary), the search pill. The canvas regions are identical.
  - UHD: board 7171, selection 16381, menu 7171, drag 17538, dropped 18004, edit-click 17446, click-menu 8200, click-end 18054. The same chrome regions, plus 101 canvas pixels in `drag`: short lines of the dragged footprint at 741..757, 412..414. This is a timing race, not a picture change: five runs of the start binary give the same canvas; five runs of the head binary give 101, 75, 0, 75 and 75 differing pixels (one run equals the start exactly). The UHD adapter also differs between two runs of one binary in `dropped` and `edit-click` (22,890 and 22,082 pixels, whole window). See frame times.
- Frame times (`loop.py`, jetson board, 1440x900, CPU ms per frame in the gesture windows, p50 / p95). The machine was not quiet: 2 to 11 cargo or rustc processes of other lanes ran beside every run, and sometimes another kelvin-app. Start and head runs alternate.
  - Click, 20 clicks: UHD start 3.72 / 7.64 and 3.56 / 8.31, head 3.31 / 7.10 and 3.25 / 7.68; 4070 start 2.35 / 5.45 and 2.28 / 5.70, head 2.11 / 5.32 and 2.07 / 4.86. Head is faster in all four pairs (fewer fades on a click).
  - Drag, 240 moves: UHD start 10.01 / 13.59 and 9.31 / 13.81, head 9.96 / 14.34 and 9.43 / 12.01; 4070 start 8.43 / 16.81 and 10.61 / 27.65, head 9.57 / 19.00 and 9.66 / 23.00. Inside the spread of one binary.
  - Pan, 20 middle-button drags: 4070 start 6.21 / 8.11 and 6.95 / 10.38, head 6.96 / 10.53 and 6.74 / 10.57. UHD, six pairs: start p50 9.08, 8.96, 10.59, 10.39, 10.25, 9.23 (median 9.7); head 9.22, 9.80, 9.96, 10.20, 11.33, 10.42 (median 10.1). Head was faster in two pairs and slower in four; the spread of one binary is 1.6 ms. Not settled on this machine under load.
  - Load-independent: the frames of both binaries have the same scene edges (pan 1480, drag 2100) and the same number of animating frames (pan 145 of 1776, drag 199 of 419, click 380 of 1788). The UI tree has 2 to 3 more elements in the head (pan median 117 against 115): a length shows its unit as a separate muted text.
- Memory (`measure/mem.py`, pan script, 1500 frames, peak working set / peak private bytes): UHD start 1585 / 1579 and 1573 / 1562 MB, head 1558 / 1555 and 1560 / 1558 MB; 4070 start 1171 / 1681 and 1171 / 1684 MB, head 1175 / 1617 and 1104 / 1483 MB. No growth.
- Tools: `snaps.py` read two click scripts from other lanes' folders, and one of them was deleted during this work. The copies that the start run had written (`measure/snaps/click-*.json`) are now in `measure/scripts/`, and the tool reads them from there.

