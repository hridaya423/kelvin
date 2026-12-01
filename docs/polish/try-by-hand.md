# Try by hand: the feel of the chrome

No agent saw a live window. These are the interactions to try in the live app (agent PH, branch `polish/feel-chrome`). Each line says what to do and what you should feel. Open a board with a few footprints and run with the pointer and the keyboard.

1. **Press a tool button** (the top toolbar, for example Draw Text). Hold the pointer down. The button shows its full pressed look in the frame of the press (no ramp), and eases back in 0.1 s on release. The icon does not move or shrink. The same holds for a list row and a dialog button.
2. **Move over a row of the Layers panel, then press and hold.** Hover is a soft wash. Pressing adds a second, clearly darker step. Releasing selects the layer.
3. **Hover a selected row or a selected tool.** The selected look stays; hover adds a light step on top. You can tell selected, hovered and pressed apart at a glance.
4. **Press Run ERC or Run DRC.** The button takes a clear pressed look (darker than hover). Hold the pointer on the button after it starts: it is grey, and its tooltip says why ("A check is running. Cancel it to start DRC again.").
5. **Start a DRC on a board that takes under a tenth of a second.** No progress bar flashes in. On a longer run the progress block appears after 0.1 s and fades in, without old text showing through it.
6. **Press Tab many times.** The focus ring walks the chrome in reading order. It is two pixels wide, never cut by a panel edge, and stays on the control that has the focus.
7. **Hover a toolbar button and wait.** The tooltip opens after 0.2 s, below the button, never under the pointer. Move to the next button: its tooltip opens at once. Click: the tooltip goes away and does not come back until you leave and return.
8. **Trigger a toast with the pointer** (for example copy an item from the context menu). It rises eight pixels and fades in within 0.16 s. After four seconds it fades out in 0.12 s. A key press that makes a toast shows it at once, without motion.
9. **Make two toasts, then wait.** The first one fades away where it is, and only then the second slides down to its place in one short move. The two never overlap.
10. **Press Home (zoom to fit) and Ctrl+Home with the keyboard.** The view jumps at once. Press the fit control with the pointer: the view glides to the new place in under 0.2 s, without overshoot.
11. **Press F1 and F2 (zoom in and out).** Each step lands in the next frame. The point under the pointer stays fixed.
12. **Click a violation in the Checks list.** The view glides to it (about 0.17 s, no bounce). Step with the arrow keys in the list: the view still glides there (known gap: that path has no key flag).
13. **Collapse the Layers panel with its minus button, then open it again from the small pill.** The panel and the pill swap in 0.16 s. Look for old text showing through the new one for a frame or two.
14. **Click the "Technical" row in the Layers panel.** The extra rows fade in over 0.16 s and the rows below them move down together. Click again: they leave in 0.06 s.
15. **Click the eye of a layer.** The eye swaps to the crossed eye with a short fade. Pressing the eye first shows the darker pressed step.
16. **Open the right-click menu on the canvas.** The menu is there in the next frame. Open the search pill: the sheet is there in the next frame. Switch between Board and Schematic: the view changes in the next frame.
17. **Click a property in the Inspector, then press the Up arrow in its field.** A number goes up by 0.1 mm (1 mil, 0.01 in, 1 degree). Shift+Up goes by ten steps. Text and expressions such as `2.54 + 1` stay as typed.
18. **Open a form from the palette that has number fields** (Move Exactly, Create Array). Up and Down in a number field step it the same way. In the field Shift steps by ten.
19. **Click the label "X" (or any label of a text field) in a form.** The field takes the focus with its caret. Nothing is typed into the canvas.
20. **Scroll with the wheel over a number field that has no focus.** The page scrolls and the number does not change.
21. **Hover the Search pill and the status bar fields.** The pointer is an arrow on labels, a hand on things you press, a grabbing hand on the opacity sliders, and a text bar in fields.
22. **Hover a disabled item** (the Place button in Design Blocks with no block chosen; the OK button of the symbol chooser with nothing selected). Its tooltip says what to do first.
23. **Select a tool, then press Escape.** The tool buttons, the status bar and the cursor all say which tool is active, and Escape returns to Select with no motion.
24. **Leave the app alone for ten seconds with a board open.** The window draws no frame (the GPU load goes to zero). Nothing blinks, pulses or loops.
25. **Pan and drag on the largest board with the pointer.** The canvas follows the hand as before; this branch changes nothing there.
26. **Open a dialog and close it.** It fades in over 0.16 s and out over 0.12 s, with no bounce and no scale.
27. **Look at a checkbox, a switch and a radio button** (Preferences, the version control panel). Hover is a soft step, pressed a clearly darker one. The switch knob is a round dot that sits left when off and right when on. A disabled unchecked checkbox is an empty box, not a grey one.
28. **Open the Selection menu in the menu bar and rest on Items and Groups.** Its submenu opens after a short rest (0.12 s), at once on a click or the Right arrow. Move the pointer down toward the open submenu across other rows: it stays open. Rest on another row for 0.3 s: it closes. The path never says "Select" twice.
29. **Set Preferences, Mouse, right button drag to none. Press the right button on the board, drag onto an item of the menu and let go.** The menu opens on the press and the release chooses the item. A plain right click opens the menu and leaves it open. With right drag set to pan or zoom the menu opens on the release as before.
30. **Click into a text field near its top or bottom edge** (inside the 28 point box). The field takes the click: its pointer target is at least 24 points high.
