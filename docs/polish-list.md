# Polish list

The relay's ruling of 2026-11-23 19:58 on the user's word ("if its really a text difference then it can lowk just be ignored"): a row whose only difference from KiCad is a wording, a label or message text, a look or a colour, or a missing snapshot verdict is verified, and its difference goes here. The user's polish phase takes this list. One line per row or dialog: `- <lane> | <row name> | <the difference, or "snapshot verdict open">`. Add lines at the end; the file merges by union.

- output | Render PCB Job Options | the dialog does not use a second display (Rune has no display query)
- output | Draw Bounding Boxes | the board boxes are the bounds of the painted handles, not `GetBoundingBox` of each item; the margins can differ by the stroke width
- output | View Selected Footprint | Kelvin has one window, so the viewer is a pane of the Assign Footprints window
- output | Atomic save and file lock | the temp file of a save has not the name `.kicad-save-*` of KiCad (the write goes through the one writer `atomic_write`; no result differs)
- output | Board painter: text box plot position | `textbox-border` F.SilkS plots the N stem about 0.036 mm right of KiCad's plot (the plot passes with the editor fudge of 0.16 of the pen, IoU 0.9737, and fails without it, 0.9617)
- output | Print... (`common.Control.print`) | the print on a real paper printer is not run; the hand-over passed on `Microsoft Print to PDF` in the desktop session of 2026-11-23 17:59
