# Polish list

The relay's ruling of 2026-11-23 19:58 on the user's word ("if its really a text difference then it can lowk just be ignored"): a row whose only difference from KiCad is a wording, a label or message text, a look or a colour, or a missing snapshot verdict is verified, and its difference goes here. The user's polish phase takes this list. One line per row or dialog: `- <lane> | <row name> | <the difference, or "snapshot verdict open">`. Add lines at the end; the file merges by union.

- views | Footprint Generators | the wizards are native; a user plug-in wizard is not loaded (relay ruling)
- views | Export Netlist | the exporters are buttons below the fields, not notebook pages; snapshot verdict open
- views | Select 3D Model | the tree is rooted at the chosen folder with a Parent folder button, not at the file system root; the filter list has no X3D, IDF or .gz entry; snapshot verdict open
- views | Schematic painter: group tab text size | the tab text size at a zoom other than the page zoom is not compared by eye with KiCad
- board | Update Footprints from Library | snapshot verdict open
- board | Find | snapshot verdict open
- board | Footprint Checker | snapshot verdict open
- board | Edit Mapping of Imported Layers | snapshot verdict open
- board | Import Netlist | snapshot verdict open
- board | Migrate 3D Models | snapshot verdict open
- board | Generate Multichannel Rule Areas | snapshot verdict open
- board | Table Cell Properties | snapshot verdict open
- board | Zone Manager | snapshot verdict open
- board | Grid settings | it is a form in the page and not a modal dialog
- board | Paste Special | snapshot verdict open
- board | Title | the footprint editor takes the same dialog through the same handle code but has no snapshot verdict
- schematic | Draw Text Boxes | the text of a new box is edited in a form, KiCad edits it in place on the canvas
- schematic | Probe Schematic | the cursor is the crosshair of the tool, KiCad has a voltage-probe bitmap cursor
- schematic | Compare Symbol with Library | the slider of KiCad over two layers is three buttons here; Both draws the two symbols in the same colours
- schematic | SyncSelection | a brightened item shows the highlight look of a selection, KiCad draws the colour of LAYER_BRIGHTENED with a halo
- schematic | New Library (symbol editor) | the shared option dialog has no judged snapshot for the symbol editor
- schematic | Image converter: Bitmap to symbol | snapshot verdict open
- schematic | Image converter: Bitmap to drawing sheet | snapshot verdict open
- schematic | Image converter: Bitmap to PCB layer image | snapshot verdict open
- schematic | Image Converter action | snapshot verdict open
- schematic | Context menu of the schematic editor: Body Style submenu | snapshot verdict open (no test project holds a symbol with two body styles)
- checks | DRC engine: Interactive courtyard clearance (live during move) | result correct; time open: the query is not cached over the moves, about 0.5 s a move in the debug build on boards of 1,100 to 1,500 footprints
- checks | DRC engine: cache the courtyard conflicts over the moves of the move tool | result equal to a fresh engine on 3 corpus boards (test `the_cached_conflicts_equal_those_of_a_fresh_engine_on_the_boards_of_the_corpus`); time not measured in the release profile
- checks | **Electrical Rules Checker** (`dialog_erc`) | snapshot verdict open; the Show all errors choice has no KiCad oracle
- output | Render PCB Job Options | the dialog does not use a second display (Rune has no display query)
- output | Draw Bounding Boxes | the board boxes are the bounds of the painted handles, not `GetBoundingBox` of each item; the margins can differ by the stroke width
- output | View Selected Footprint | Kelvin has one window, so the viewer is a pane of the Assign Footprints window
- output | Atomic save and file lock | the temp file of a save has not the name `.kicad-save-*` of KiCad (the write goes through the one writer `atomic_write`; no result differs)
- output | Board painter: text box plot position | `textbox-border` F.SilkS plots the N stem about 0.036 mm right of KiCad's plot (the plot passes with the editor fudge of 0.16 of the pen, IoU 0.9737, and fails without it, 0.9617)
- output | Print... (`common.Control.print`) | the print on a real paper printer is not run; the hand-over passed on `Microsoft Print to PDF` in the desktop session of 2026-11-23 17:59
- pcbdlg | Footprint Properties | the messages of the Fields page name millimetres, not the units of the user
