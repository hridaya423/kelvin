# Glossary of the interface

Agent PB wrote this file on 2026-12-01 (polish phase, wave 2). It gives one form for each term that the interface shows. The rule of the porting phase stays: where KiCad has a name, Kelvin keeps it, because KiCad users look for it. Where a clearer word helps, Kelvin adds it as a tooltip, a description, or a search keyword, and does not replace KiCad's name.

## Rules

| Kind of text | Rule | Example |
| --- | --- | --- |
| Menu items, buttons, dialog titles, action names, property names in the inspector | KiCad's text and KiCad's capitals (Title Case) | Assign Footprints…, Restore Defaults, Exclude From Bill of Materials |
| Labels and check boxes inside a dialog | KiCad's text for that dialog (KiCad uses sentence case there) | Exclude from bill of materials |
| Messages: toasts, errors, notes, empty states, status lines | Sentences in sentence case, with a full stop | Nothing changed: the design was already up to date. |
| Spelling | US English, as KiCad | color, center, behavior, neighbor |
| Ellipsis | The character … (U+2026) on screen, never three full stops. KiCad's source strings keep "..." so that translations still match; the menu, the palette, and the context menus convert at display time (`chrome::ellipsis`). | Assign Footprints… |
| Engine identifiers | Never on screen: no UUID, no command name such as `pcb.plot`, no argument name. The log keeps them (`kelvin: <command> refused: <raw error>`). | |
| Environment variables, renderer names | Never in settings or progress texts. The log keeps them. | |
| Net names | Unescaped, as KiCad shows them (`UnescapeString`) | /VPP/MCLR, never /VPP{slash}MCLR |

## Terms

| Term (the one form) | Where it is used | Not | Note |
| --- | --- | --- | --- |
| Board | The view tab, messages about the document | PCB (for the document) | The tab tooltip says "Show the board in the PCB Editor". |
| PCB Editor | The project manager button, Preferences pages, tooltips | Board editor | KiCad's name of the program. |
| Schematic | The view tab, messages about the document | | |
| Schematic Editor | The project manager button, Preferences pages, tooltips | | KiCad's name of the program. |
| Gerber Viewer | The tab tooltip | gerber (lower case) | KiCad's name of the program. |
| Output folder | Plot, Generate Drill Files, Placement files, Netlist, other fab outputs, jobset options | Output directory | KiCad uses both; "folder" is the word of Windows and macOS. The agent argument stays `output_directory`. |
| Restore Defaults | The hotkey row action (one command) | | KiCad's name. Its tooltip says "Restore the default hotkeys of the selected command". |
| Reset to Defaults | A whole page or dialog (preferences, calculator, BOM) | | KiCad's name. |
| Generate Drill Files | The dialog title | | The File menu entry stays KiCad's "Drill Files (.drl)…"; both are KiCad's texts for one task. |
| Layer names | Everywhere a layer is shown to a person: Layers panel, plot and print lists, inspector | F.SilkS, F.CrtYd (the old canonical names) | The board's own name of the layer, as KiCad's `GetLayerName`: the user name when the board has one (top_layer), else the standard name (F.Silkscreen, F.Courtyard). Files and agent arguments keep the canonical names. |
| Search keywords | The palette (`KEYWORDS` in `crates/app/src/shell/palette.rs`) | | Extra words that find a KiCad command without renaming it: ERC finds Electrical Rules Checker, DRC finds Design Rules Checker, Add Symbol (KiCad's legacy hotkey name) finds Place Symbols, Rotate finds the R-key rotate. |
| Engine command | The palette tag of a command that the engine offers as a form for agents | Engine · symbol.assign_footprints | Ranks below every human command. |
| Nothing changed | The answer of a bulk command that changed nothing (annotate, update PCB, fill zones, cleanup) | "124 items changed" for a no-op | |
| Not saved | The toast title of a failed save; the detail names the file and the cause and offers Save As… | | |
| Not done | The toast title of an action that the engine refused; the detail is a sentence with the item's reference | | |
| Already Placed, Recently Used | Group names of the symbol and footprint choosers | -- Already Placed -- | The dashes were decoration. |

## Left as KiCad has it, on purpose

- "Edit Properties" in History for an inspector edit, next to the sentence-case titles of engine commands ("Move items"). The label is KiCad's undo text and is stored in the command log; changing it changes a file that Kelvin writes. A later wave can map labels at display time.
- "-- mixed values --" in tables: KiCad's sentinel for a mixed value; code compares against it.
- "Attempt Finish Selected (Autoroute)": KiCad's action name.
- The command line of a BOM generator: KiCad shows and edits it as typed.
