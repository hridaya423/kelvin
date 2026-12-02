# Polish phase: ranked list

Written by the orchestrator on 2026-12-01 from three inputs: the audit of the app (`docs/polish/audit.md`, findings F1 to F70), the pains of KiCad users (`docs/polish/kicad-pains.md`, pains 1 to 30) and the rules (`docs/polish/principles.md`). The order is by cost to the user: first what misleads or damages work, then what costs time on every use, then what looks unfinished.

A wave is one agent with its own paths. State: `open`, `runs`, `done`, `waits`.

## Wave 1: input goes where the user means it (done: PA, merged 2026-12-01)

The keyboard must never do something that the user did not ask for.

| Item | Source |
| --- | --- |
| The find bar takes the focus when it opens; typed text never reaches the canvas as hotkeys | F1 |
| A dialog never opens with the focus on a destructive control; the focus starts on the first field or the main action | F3 |
| Tab reaches every control of the editor chrome in reading order; a visible focus ring on every control, text fields included | F11, F69 |
| Enter does the main action and Escape closes without change, in every dialog and form; arrow keys move in every list and table | F30 (pain 30), rules 5 |
| A single key that changes a setting silently shows what it changed, at once and near the pointer or in the status bar (grid, layer, line mode, units) | pain 7 |
| Tooltips go away on click and on key press | F15 |

## Wave 2: words and messages (done: PB, merged 2026-12-01)

Every message says what happened, to which item, and what to do next, in the user's words.

| Item | Source |
| --- | --- |
| No UUID, command name or engine wording in a toast, an error or a title; each engine error maps to a sentence with the item's name (R12, net GND) and an action where one exists | F4, F17, F35 |
| Rotate of a footprint text works, as in KiCad; if the engine refuses a normal action, that is a fault to fix, not a message to reword | F4 |
| No error toast at the start of a route | F5 |
| The palette ranks the tool that a person wants above the engine (agent) command of the same name; engine forms are marked as such and stay out of the first results unless the user asks for them | F2, F39 |
| Format strings (`%s`) never reach the screen | F13 |
| Save, install and library errors name the file or package and offer the next step | F16, F19, F20, F43 |
| The new-project form: a placeholder that reads as a placeholder, a button that is disabled until the form is valid, one error that is true | F18 |
| Net names are shown unescaped everywhere (`/VPP/MCLR`) | F70 |
| One name for one thing: board/PCB editor, output folder, restore defaults, drill files, layer names; one rule for capital letters; one spelling variety; one ellipsis character | F34, F44, F48 |
| Commands that do not exist yet are not listed | F28 |
| A no-op reports that nothing changed and does not mark the file as edited (annotate on an annotated design; opening a library footprint) | F8, F38 |
| Jargon out of settings and tools (environment variable names, "Load OpenGL") | F66 |

## Wave 3: one visual system (done: PC, merged 2026-12-01)

| Item | Source |
| --- | --- |
| One primary button, one secondary, one quiet text button, used the same way in every dialog and form; the main action is the strongest control | F41, F42 |
| One dialog system: the form dialogs and the classic dialogs share header, footer, button order and position on screen | F14, F58 |
| The Enter glyph and every other glyph in use exist in the font | F40 |
| Radii, spacing and type sizes only from the theme tokens | F46 |
| One number format per quantity (decimals, degree sign, percent) | F45 |
| Nothing is cut where the cut hides the part that differs: check messages, library names, toast titles, table headers; a context menu that does not fit scrolls or flips | F50, F51, F53, F54, F55 |
| Pointer targets of at least 24 px; every control has an accessible name | F67, F68 |
| Value weights and colours carry one meaning; amber only for a warning | F49, F62 |
| Rows that do not apply are hidden or quiet (hatch rows on a solid zone); empty fields show a quiet placeholder | F59, F60 |
| The first-run wizard counts its steps right and never selects a disabled choice | F64, F65 |
| The 3D view fits the dark chrome by default | F47 |

## Wave 4: tools answer at once (done: PG, merged 2026-12-01; open: via ring one frame late, tool started from the strip has no pointer, both in PK)

| Item | Source |
| --- | --- |
| A tool that starts shows it at the pointer in the same frame: the wire's first point, the symbol or footprint that is being placed, the via that will be placed | F7, F25, F6 |
| The via key during a route places a visible via and changes the layer, or says why not | F6 |
| The tool hint appears near the pointer for the first uses and stays in the status bar after that | F10 |
| Go-to never loses the context: a jump to a part, net or violation zooms to fit the item with its surroundings, keeps the list on screen and keeps the message visible | F9, F26, F27 |
| The Checks panel does not take the right column when nothing was checked; the inspector and the list share the column without clipping | F51, F52 |
| Update PCB and Annotate end with one summary line (what changed, or that nothing did) above the detail | F36 |
| Every edit answers the same way (toast with Undo, or none for inspector edits: one rule) | F31 |
| Frequent commands of the schematic (annotate, ERC, assign footprints) have a visible control | F22 |

## Wave 5: find things (done: PD, merged 2026-12-01; dialogs that do not block: partial)

| Item | Source |
| --- | --- |
| The menus are visible or one key away (Alt), and every context-menu command also lives in a menu and in the palette | F12, pain 4 |
| Icon buttons: a tooltip with name and shortcut at once after the first one; the long-press flyouts show that they hold more | F21, pain 4 |
| The symbol and footprint choosers rank whole-word and exact matches first, mark the match, open in under 100 ms and search while libraries load | pains 8, 21 |
| The status bar's "Kelvin keys" is a control that says what it is | F24 |
| The Gerber viewer's empty state offers Open | F23 |
| Dialogs do not block the canvas where the work allows it: pan, zoom and selection stay alive behind a properties dialog | pain 5 |
| DRC and ERC results: group by rule, exclude several at once, the marker's context menu holds the actions of the list | pain 25 |
| A missing 3D model is marked on the footprint and in the 3D view | pain 16 |

## Wave 6: feel (done: PH, PL, PK, merged 2026-12-02; open: via ring one frame late, hover cost 1 to 3 ms)

The user's direction of 2026-12-01: extreme polish of interaction, with motion in the right amount. Every state of every control and every canvas interaction is judged frame by frame.

| Item | Source |
| --- | --- |
| Every control has all its states, each distinct and quiet: rest, hover, pressed, focused, selected, disabled, busy | rules 2, 4, 7 |
| Canvas feel: hover highlight within one frame, selection handles, the cursor shape for each tool and each grab zone, snap that shows what it snapped to, a drag that starts after a small dead zone and never jumps | rules 4 |
| The motion that exists is tuned: one set of durations and one ease-out curve in the theme, origin at the trigger, interruptible; frequent actions have none | rules 2 |
| Small places where motion explains a change, and only those: a panel that collapses, an item that moves to a new place in a list, a toast that leaves, the busy state that appears after 100 ms and not before | rules 2 |
| Judged from frame sequences captured headless (each frame of the first 300 ms after an action), since no agent sees a live window; the user's own hand is the last judge | this machine |

## For the user to decide (not polish; product features)

- A light theme. The app has only the dark one today (`--theme light` gives the same pixels).
- One library entry for a part with symbol, footprint, 3D model and part number; adding a part by its part number (pains 1, 2, 10).
- Schematic wires that stay attached when a symbol moves (pain 3). KiCad's behaviour is the port's behaviour today.
- Several projects open at once; a read-only review mode; panelization (pains 20, 23, 24).

## Rules for every wave

- Read `docs/polish/principles.md` and `docs/design-bar.md` first. Judge every changed surface by eye in a picture at 1920x1080 and 1280x720, before and after, and list the pictures in the report.
- No frame slower, no more memory, no change of a file that Kelvin writes. KiCad shortcuts and command names keep working.
- Each finding closes with a test where a test can hold it (focus, text, ranking), so that it cannot come back.
