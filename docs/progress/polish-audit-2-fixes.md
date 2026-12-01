# Polish audit 2 fixes (agent PJ)

Branch `polish/audit-2-fixes`, from `dev` at `7f53f9ef9`. Build folder `D:/kelvin/build/target-polish-a` (profile `perf`), scratch `C:/kelvin-build/tmp-polish-fixes` (tools in `tools/`, binaries in `bin/`). Pictures: `D:/kelvin/polish/audit-2-fixes/`. The before pictures are the pictures of `D:/kelvin/polish/audit-2/` (same code as the start commit) and a start binary for the scenes that audit 2 did not capture.

## Findings

| Finding | State | Decision / change | Test |
| --- | --- | --- | --- |
| G2 | code written | no view tab is lit while the manager covers the board; a press on any tab (also the one of the open view) leaves the manager | `audit_fix_tests::no_view_tab_is_lit...` |
| G3 | code written | Delete All is a Danger button at the right end of the toolbar, apart from Assign; the confirm buttons "Delete All" and "Discard" are Danger | `assign_tests::the_search_field_and_every_button...` |
| G4 | code written | a menu taller than the window takes 24 px rows (the pointer floor) and fits; only a menu still too tall scrolls | `menu::tests::a_menu_taller_than_the_window...` |
| G5 | code written | the Selection menu is one submenu for each KiCad tool group (Select, Edit Items, Pads, ...); it lists only what no other menu has | `audit_fix_tests::the_selection_menu...` |
| G6 | code written | the search field and the three filters moved from the toolbar into the footprint pane, where they act; the field grows with the pane | `assign_tests::...` |
| G8 | code written | the footer sentence of an export reads "Writes into …\parent\folder: files." so that the end of the path stays | `form_export::near_end_tests` |
| G9 | code written | Assign Footprints starts with "Symbol filters" and "Pin count" on (KiCad starts with none): the first candidate of a capacitor is a footprint with two pads. No file changes; the pills turn them off | `assign_tests::the_tool_filters...` (changed) |
| G10 | decided: stays modal | see below | |
| G11 | code written | the Find bar shows the Enter keycap beside the next and previous buttons | |
| G14 | code written | "Building the board… Large boards take a while." | `viewer3d::stage::tests` |
| G15 | code written | the overall bar of a failed package change is red | |
| G17 | code written | a report dialog whose run changed nothing says "Nothing changed: the design was already up to date." in its footer, as the toast does | |
| G18 | code written | a zero length shows a quiet dash (the exact text stays in the tooltip) | |
| G19 | code written | an empty text value shows a muted dash, not the word "Empty" | |
| G20 | code written | the empty Gerber view has no tool strip | `audit_fix_tests::the_empty_gerber_view...` |
| G21 | code written | the disabled choice "Import tables" says why in its description | |
| G23 | code written | grouped check rows cut the start (the group header names the rule) and keep the verb and the differing end | |
| F17, F39 | code written | engine form labels: "Items", "X offset", "Y offset", other names in sentence case | |
| F63 | recorded | the demo's own plot settings: `pic_programmer.kicad_pcb` line 97 `(layerselection 0x00000000_00000000_00000030_80000001)` | |
| F65 | code written | the import choice no longer reads "(none found)" once it is selected | |
| F67 | code written | the sheet disclosure arrow is 24x24 | |
| F68 | code written | names for the Layers/Objects/Nets tabs, the layer eye and swatch, the sheet and checks step buttons, the sheet arrow | |

Not mine (other agents hold them): G1, G12, G13 (PE); F6, F7, F10, F25, F26, F27, F31, F36, F52, F57 (PG); G16, G22, F21, F42, G24 (PH); PF items.
