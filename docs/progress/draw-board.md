# draw-board progress

Lane `board`, branch `t3/footprint-editor-tools`, build directory `C:/kelvin-build/target-board`. Scope: the board's drawing tools (`DRAWING_TOOL`: Draw Lines, Rectangles, Circles, Arcs; then the rest by ledger weight). Engine commands exist (`core/pcb_draw.rs`: `board.add_line`, `board.add_rectangle`, `board.add_circle`, `board.add_arc`, `board.add_bezier`). The app tool is `crates/app/src/shell/tools/draw.rs`.

## UX decisions (written before the code; rule of 2026-11-19 18:05)

- Who and how often: a board designer who draws the board outline, silkscreen, fab and courtyard graphics: a few dozen shapes per board, in bursts. The shortest path is the hotkey, one click per point, no dialog. Nothing may sit between the hotkey and the first point.
- The mistake that costs most is a shape on the wrong layer. The layer and the line width are therefore always in the status strip ("Draw Lines · Edge.Cuts · 0.05 mm"), and the preview draws in the colour of the active layer. The layer keys keep working during a draw, and a shape commits on the layer that is active at the second click (KiCad commits the layer of the tool's item at the time of the click).
- Before the first click the strip says what to click ("click the first point"); after it, what the next click does ("click the next point · double-click or Esc to finish").
- Readout next to the cursor as `TWO_POINT_ASSISTANT` shows it: line length and angle, rectangle width and height, circle radius; the same card as the ruler.
- Cancel works as in KiCad: Esc with a shape started drops that shape, a second Esc leaves the tool. Backspace removes the last point of a line chain.
- Keyboard flow complete: Ctrl+Shift+L, Ctrl+Shift+C, Ctrl+Shift+A for line, circle, arc (KiCad's keys; rectangle has none in KiCad and gets the palette and menu); Shift while moving disables the grid snap (as everywhere); Ctrl while moving limits the angle to 45° for rectangle and circle. For a line and an arc the angle limit follows `editing.pcb_angle_snap_mode`, whose default is direct (no limit), and Ctrl turns it off (`drawShape`, `drawArc`). Shift+plus and Shift+minus change the line width, `/` switches the arc posture, Backspace removes the last point.
- Result is one undo step per shape with the toast that every committed change gets.

## States

Written with the code; each state has a scene and a judged snapshot (see Reports in `lane-board.md`).

## Status

Not started in code at the time of writing this file.
