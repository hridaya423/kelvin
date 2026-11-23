# Polish list

The relay's ruling of 2026-11-23 19:58 on the user's word ("if its really a text difference then it can lowk just be ignored"): a row whose only difference from KiCad is a wording, a label or message text, a look or a colour, or a missing snapshot verdict is verified, and its difference goes here. The user's polish phase takes this list. One line per row or dialog: `- <lane> | <row name> | <the difference, or "snapshot verdict open">`. Add lines at the end; the file merges by union.

- shell | Eeschema display options: directive labels | snapshot verdict open (pic_programmer has no directive label; scene `sheet-directive` shows the sheet without one)
- shell | Configure Paths: library table variable rows | snapshot verdict open
- shell | Color settings: footprint editor and gerber viewer swatches | snapshot verdict open for the page after New Theme (the judged snapshot shows it before a user theme exists)
- shell | Interactive drawing overlays | pixel compare with KiCad open; the look of each preview item was judged by eye, no pixel diff
- shell | Plugin settings: API server status line | snapshot verdict open for the "Listening at" line
- shell | Frame menu: Set Language | the net inspector rows, the enumerated choice values of the inspector, `Edited` and `Saved` of the status line and the toasts are Kelvin's own words or untranslated; the section names and descriptions of the hotkey editor are not looked up; the Norwegian catalogue of wxWidgets strings is missing (no wxWidgets source in `D:/kelvin/ref`)
