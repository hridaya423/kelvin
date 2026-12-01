# Polish audit 2 fixes (agent PJ)

Branch `polish/audit-2-fixes`, from `dev` at `7f53f9ef9`. Build folder `D:/kelvin/build/target-polish-a` (profile `perf`), scratch `C:/kelvin-build/tmp-polish-fixes` (tools in `tools/`, binaries in `bin/`). Pictures: `D:/kelvin/polish/audit-2-fixes/`. The before pictures are the pictures of `D:/kelvin/polish/audit-2/` (same code as the start commit) and a start binary for the scenes that audit 2 did not capture.

## Findings

| Finding | State | Decision / change | Test |
| --- | --- | --- | --- |
| G2 | fixed | no view tab is lit while the manager covers the board; a press on any tab (also the one of the open view) leaves the manager | `audit_fix_tests::no_view_tab_is_lit...` |
| G3 | fixed | Delete All is a Danger button at the right end of the toolbar, apart from Assign; the confirm buttons "Delete All" and "Discard" are Danger | `assign_tests::the_search_field_and_every_button...` |
| G4 | fixed | a menu taller than the window takes 24 px rows (the pointer floor) and fits; only a menu still too tall scrolls | `menu::tests::a_menu_taller_than_the_window...` |
| G5 | fixed | the Selection menu is one submenu for each KiCad tool group (Select, Move and Route, Edit Items, Footprints and Clipboard, Pads, ..., While Routing, While Drawing; the Footprint editor has its own three); it lists only what no other menu has | `audit_fix_tests::the_selection_menu...` |
| G6 | fixed | the search field and the three filters moved from the toolbar into the footprint pane, where they act; the field grows with the pane | `assign_tests::...` |
| G8 | fixed | the footer sentence of an export reads "Writes into …\parent\folder: files." so that the end of the path stays | `form_export::near_end_tests` |
| G9 | fixed | Assign Footprints starts with "Symbol filters" and "Pin count" on (KiCad starts with none): the first candidate of a capacitor is a footprint with two pads. No file changes; the pills turn them off | `assign_tests::the_tool_filters...` (changed) |
| G10 | decided: stays modal | see below | |
| G11 | fixed | the Find bar shows the Enter keycap beside the next and previous buttons | |
| G14 | fixed | "Building the board… Large boards take a while." | `viewer3d::stage::tests` |
| G15 | fixed | the overall bar of a failed package change is red | |
| G17 | fixed | a report dialog whose run changed nothing says "Nothing changed: the design was already up to date." in its footer, as the toast does | |
| G18 | fixed | a zero length shows a quiet dash (the exact text stays in the tooltip) | |
| G19 | fixed | an empty text value shows a muted dash, not the word "Empty" | |
| G20 | fixed | the empty Gerber view has no tool strip | `audit_fix_tests::the_empty_gerber_view...` |
| G21 | fixed | the disabled choice "Import tables" says why in its description | |
| G23 | fixed | grouped check rows cut the start (the group header names the rule) and keep the verb and the differing end | |
| F17, F39 | fixed | engine form labels: "Items", "X offset", "Y offset", other names in sentence case | |
| F63 | recorded | the demo's own plot settings: `pic_programmer.kicad_pcb` line 97 `(layerselection 0x00000000_00000000_00000030_80000001)` | |
| F65 | fixed | the import choice no longer reads "(none found)" once it is selected | |
| F67 | fixed | the sheet disclosure arrow is 24x24 | |
| F68 | fixed | names for the Layers/Objects/Nets tabs, the layer eye and swatch, the sheet and checks step buttons, the sheet arrow | |

Pictures: before in `D:/kelvin/polish/audit-2-fixes/before/<size>/<name>.png`, after in `.../after/<size>/<name>.png`, sizes 1920x1080 and 1280x720 (names: g2-manager, g3-assign, g4-menu-place, g4-menu-edit, g5-menu-selection(-0,-1), g8-plot, g11-find, g14-3d, g15-pcm-failed, g17-annotate, g18-net-inspector, g19-selection, g19-symbol, g20-gerber-empty, g21-wizard-libraries, g21-wizard-settings-invalid, g23-checks, f39-palette-form, f68-sheet, g9-assign-tool). Task pictures: `after/tasks/`.

## Frame times (jetson board, CPU ms p50, start binary / branch binary, ABBA order, machine shared with other builds)

- RTX 4070: pan 7.2 / 7.1 (4 cycles, medians), drag 8.1 / 8.5. No consistent gap: the pairs of one cycle differ by more than the two binaries (cycle 4 drag: 10.1, 10.4 / 12.6, 12.6 under a load spike).
- UHD 770: pan 11.3 / 10.9, drag 11.5 / 11.7 (6 cycles).
- The changes touch no frame path of the canvas: tab lit state, menus, dialogs, labels.

Decisions not coded: G10 dialogs stay modal (KiCad); F61 hidden fields are drawn dimmed by KiCad (canvas); F51 the half row and edge fade signal more rows; F32 "OK" is KiCad's label; F63 is the demo's plot settings.

Not done: F20, F28, F30, F37, F16, F55, F60, F49, F67 (inner text node of the kit TextInput measures 20 px, its box is 28), F13, F14 leftovers (belong to the dialog look held by PE).

Not mine (other agents hold them): G1, G12, G13 (PE); F6, F7, F10, F25, F26, F27, F31, F36, F52, F57 (PG); G16, G22, F21, F42, G24 (PH); PF items.

## Proof (head of branch)

- `cargo check --profile perf --workspace --all-targets`: exit 0.
- `cargo test --profile perf -p kelvin-app --bin kelvin-app`: 1588 passed, 2 failed, 28 ignored. The two are the known ones: `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in` and `the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces`.
- `xtask comments`: 0 forbidden in 0 files.
- `snaps.py`, start against head, 1440x900: RTX 4070 0 different pixels in board, selection, menu, edit-click, click-menu; 195 in drag and dropped (repeats in two runs; the box 1296..1332 x 585..597 is the inspector value of an empty field: the word "Empty" became a dash, G19). UHD 770: same 0 cases; dropped 195 (G19); drag 342 = 195 + the known run-to-run variance of the UHD drag case.
- Build folder from now: `C:/kelvin-build/target-pj`.
- Pictures list: `docs/progress/polish-audit-2-fixes-pictures.md`.
