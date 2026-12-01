# Polish phase: rules for the interface

The user's order (2026-11-30): "start thinking deeply about pleasant software, interface design, and how each and every single thing in the app should be built around the USER. UX maximizing."

This file is the standing brief for every polish agent. Each rule names its source. A change that breaks a rule needs a written reason. `docs/design-bar.md` stays in force; this file adds to it.

Kelvin is manipulation software: the user spends hours in it, repeats the same actions thousands of times, and works mostly by keyboard and mouse on a canvas. Most rules below follow from that.

The user's direction of 2026-12-01: "polish phase should just be EXTREME plish intio UI/motion/animation/interaction design and Hyperfocus on UX. how to make the user experience literally feel built for the user. like it should feel that pleasant to use. don't need to overdo animations whatsoever. i just said where it is, and perhaps small places where it can be added. in the right amount."

The orchestrator's reading: the depth goes into interaction (what each action answers, how fast, how exactly) and into the finish of every surface. Motion is refined where the app already has it, and added only in small places where it explains a change. Section 2 holds the limits.

## 1. Time

| Limit | What the user must get | Source |
| --- | --- | --- |
| Next frame (8.33 ms) | Pan, zoom, hover, drag and selection follow the hand | speed phase bar |
| 100 ms | A visible answer to every action: the item highlights, the button reacts, the edit shows | Nielsen |
| 1 s | The result, or a sign that work runs (busy cursor) | Nielsen |
| 10 s | A progress bar with real progress and a Cancel that works | Nielsen |

- Feedback comes first, the result second. The answer to an action must not wait for the work behind it.
- A job over 10 s shows what it does and how far it is. A job of unknown length shows the amount done (items checked, files written).
- Saving never stalls the frame and never asks the user to wait. A recovery prompt appears only when there is really something to recover. (Figma, autosave)

## 2. Motion

- No animation on an action that the user starts from the keyboard. (Kowalski)
- No animation on an action that happens tens or hundreds of times a day: context menus, the command palette, tool changes, selection, panel switches. They appear at once. (Freiberg; Kowalski)
- Where motion explains something that happens rarely (a dialog opens, a panel collapses, an item moves to a new place), it is shorter than 200 ms, eases out, starts from the control that caused it, and can be interrupted. No element grows from scale 0. (Freiberg; Kowalski)
- A press gives a subtle answer in the same frame. A theme change triggers no transitions. (Freiberg)

## 3. Show, do not ask

- Before a control asks the user something, check whether the program already knows it: the last value used, the selection, the open document, the layer in use, the net under the pointer. Start from that guess and let the user correct it. (Victor)
- Show the facts that a decision needs where the decision is made. A list that forces a click on each row to see what the row is has too little on it. (Victor)
- The canvas is for the design. Controls that are not in use stay out of it; secondary information is quiet (grey, small) and never competes with the copper. (Victor)
- No hidden mode. When a tool is active, the cursor, the status bar and the toolbar all say so, and Escape always leads back to selection. (Victor)
- An empty panel says what belongs in it and offers the action that fills it. (Freiberg)
- A disabled control says why, where the user looks (status bar or inline text).

## 4. Direct manipulation

- The item under the pointer answers within 100 ms: highlight on hover, handles on selection. (Nielsen)
- A drag shows the true result while it runs, not an outline of it.
- A destructive result takes effect on release or on confirmation, never when a drag passes a threshold. Everything that an action changes, one undo restores. (Freiberg)
- Feedback appears at the place of the action: an error marks its field, a copy shows a tick on its button. A toast is for results that have no place on screen. (Freiberg)
- One rule for the answer to an edit (agent PG, 2026-12-01, audit F31). An edit that the user makes on the canvas, where the result is visible at the pointer or on the selection (place, draw, route, move, rotate, flip, paste), gets no toast: the picture is the answer, and Ctrl+Z and the History panel hold the undo. A delete and an autoplace keep the toast with Undo: the result is an absence or a small change that the eye can miss. An edit made in the inspector or in a dialog field shows its new value in place and gets no toast. An edit whose result is not visible at the pointer (annotate, update PCB, assign footprints, fill zones, cleanup, import) gets one toast with what changed and an Undo button; a dialog that shows a report puts one summary line above the detail. A refused edit says why, at the item or in the toast. The list of in-place commands is `ANSWERED_IN_PLACE` in `crates/app/src/shell/words.rs`.
- A tool that starts answers in the frame of its key or click, at the pointer: the first point of a line, wire or shape, the start of a route, the via that will be placed, the symbol or footprint that follows the pointer. For the first three uses of a tool in a session a hint sits beside the pointer, on the side away from the item, until the first click; after that the status bar holds it. (agent PG, 2026-12-01, audit F6, F7, F10, F25)
- Zoom keeps the point under the pointer fixed. (Freiberg)

## 5. Keyboard

- Every command is reachable from the command palette and shows its shortcut there, in its menu and in its tooltip. (Linear)
- Lists move with the arrow keys. Enter does the main action of a dialog, Escape closes it without change, Tab order follows reading order, and the focus ring is always visible. (Freiberg)
- A click on a label focuses its field. A unit sits inside its field. Numbers that change (coordinates, lengths) use tabular figures so that nothing jumps. (Freiberg)

## 6. Words

- One name for one thing, everywhere. A label says what the control does, in the user's words, not the program's.
- An error says what happened, to which item, and what the user can do next. It offers that action as a button where it can.
- KiCad's names stay where a KiCad user would look for them: Kelvin is a port, and the user's habits are an asset. A clearer word is added, not swapped in silently.

## 7. Consistency and craft

- One scale for spacing, type sizes, radii and icon stroke across all surfaces. A pointer target is at least 24 px. No dead gaps between neighbouring list rows. (Freiberg)
- Weight does not change on hover or selection. No font weight under 400. (Freiberg)
- Do less and do it well: a half-working surface is worse than a missing one. Nothing reaches the user that the agent did not look at with its own eyes, in both themes, at 1920x1080 and 1280x720. (Saarinen)
- The written task is the minimum. Ask of each change: is the app better for the user after it? (Saarinen)

## 8. What must not be lost

- Speed. No polish change may make a frame slower or add memory without a measured reason. Each change that touches a frame path is measured before and after.
- Exact results. No polish change alters a file that Kelvin writes or a number in an output.
- KiCad habits: shortcuts, command names and file handling that a KiCad user knows keep working.

## Sources

- Rauno Freiberg, Invisible Details of Interaction Design: https://rauno.me/craft/interaction-design
- Rauno Freiberg, Web Interface Guidelines: https://interfaces.rauno.me/
- Emil Kowalski, Great Animations: https://emilkowal.ski/ui/great-animations
- Emil Kowalski, 7 Practical Animation Tips: https://emilkowal.ski/ui/7-practical-animation-tips
- Jakob Nielsen, Response Times: The 3 Important Limits: https://www.nngroup.com/articles/response-times-3-important-limits/
- Bret Victor, Magic Ink: https://worrydream.com/MagicInk/
- Figma, Behind the feature: the hidden challenges of autosave: https://www.figma.com/blog/behind-the-feature-autosave/
- Karri Saarinen, 10 rules for crafting products that stand out: https://www.figma.com/blog/karri-saarinens-10-rules-for-crafting-products-that-stand-out/
- Linear, Why is quality so rare: https://linear.app/blog/why-is-quality-so-rare

The essays by Freiberg and Victor were read in part (the first 40,000 and 80,000 characters). Rules without a named source are the orchestrator's own.
