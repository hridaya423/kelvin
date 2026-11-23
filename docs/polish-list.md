# Polish list

The relay's ruling of 2026-11-23 19:58 on the user's word ("if its really a text difference then it can lowk just be ignored"): a row whose only difference from KiCad is a wording, a label or message text, a look or a colour, or a missing snapshot verdict is verified, and its difference goes here. The user's polish phase takes this list. One line per row or dialog: `- <lane> | <row name> | <the difference, or "snapshot verdict open">`. Add lines at the end; the file merges by union.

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
