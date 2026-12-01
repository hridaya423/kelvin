# Polish: tools answer (agent PG)

Branch `polish/tools-answer`, from `dev` at `13a380db9`. Started 2026-12-01 about 17:13 local. No push, no merge.

## State

All seven items are done except two parts, named below: the via ring in the key frame (1 frame late, one cause) and a tool started from the tool strip with the pointer outside the canvas. Tests: 12 new tests in `shell/tools_answer_tests.rs`, 3 unit tests of `summary_line` in `palette/form_report.rs`. Whole kelvin-app suite: 1596 passed, 2 failed (the two known ones: `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, `the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces`). `cargo check --profile perf --workspace --all-targets`: ok. `xtask comments`: 0 forbidden in 0 files.

Build folder: `D:/kelvin/build/target-polish-a` until the orchestrator moved the work to `C:/kelvin-build/target-pg`. Binaries for the pictures: `D:/kelvin/build/run-tools-answer/bin/{start,after,ref}.exe` (`ref` is `after` with the Checks card open by default, for the pixel comparison).

## Items

| Item | What changed | Test | State |
| --- | --- | --- | --- |
| 1 Tool answers in the key frame | `draw_marks::start_mark` (dot and ring) at the first point of wire, bus, line and the board shapes, and at the start of a route; `Ui.pointer_held` keeps the last pointer when a chooser or a modal takes the hover, so the symbol ghost and the footprint go to the pointer, not to the canvas centre; the via ring uses a cached `via_size` and needs no engine read | `the_wire_tool_shows_its_first_point...`, `the_line_and_the_circle...`, `the_via_tool_shows...`, `a_symbol_chosen_with_the_pointer_off_the_canvas...`, `a_footprint_chosen_with_the_pointer_off_the_canvas...` | done, except the via ring (below) |
| 2 Via key in a route (F6) | The engine already ends the head in a via and switches the layer at the next click (seen: status layer `top_layer` to `bottom_layer` after V and a click). New: while the head ends in a via the status bar says "Via at the end of the track · click places it and changes the layer · V takes it back" | `route::action_tests` (via actions) unchanged and passing | done |
| 3 Tool hint (F10) | `shell/tools/hint.rs`: beside the pointer, on the side away from the first point, for the first 3 uses of a tool in a session; gone at the first click; the status bar keeps the words. Not shown for tools that carry a ghost (symbol, move) so it never covers the edited item. Shown in the key frame (`tools::hint::watch` runs in the hotkey path) | `the_hint_sits_beside_the_pointer...`, `the_first_click_takes_the_hint_away`, `a_hint_never_covers_the_item...` | done |
| 4 Go-to (F26, F27) | `travel_to_component` and `travel_to_net` use `State::go_to` (context kept, list and message on screen); a net pick clears the old selection so the inspector no longer shows the old part (`palette::go_to_net`) | `the_palette_jump_to_a_part_keeps_the_context...` | done |
| 5 Columns (F51, F52) | The Checks card is closed by default (`checks_open: false`): a pill until a check runs, and the checks open the card. The inspector gets the room: at 1280x720 the footprint inspector shows 11 rows (was 8) with the pill under it, nothing cut | `the_checks_panel_waits_as_a_pill...`; `layout_tests` set `checks_open` for the cut-card cases | done |
| 6 Summary line (F36) | `summary_line` above the report detail: annotate, clear annotation, update PCB, dry run | `summary_tests` (3) | done |
| 7 Answer to an edit (F31) | A canvas edit gets no toast when its result is at the pointer (`words::ANSWERED_IN_PLACE`); delete and autoplace keep the toast with Undo; inspector edits get none; the route-fix toast went. Rule in `docs/polish/principles.md` section 4. This also removes the toast over a label in F57 | `an_edit_with_its_result_at_the_pointer...`, `the_in_place_list...` | done |

## Frames from key to the first visible answer (RTX 4070, 1920x1080, `scen.py`, 120 fps)

Extra frames, before / after. Every start is 0 / 0 except `b-via` 1 / 1. In the "after" run the answer is the mark, ring or hint in the key frame; "pixels" is the number of pixels that differ from the frame before the key (a larger number means a larger answer).

| Tool | Key | Extra frames before / after | Pixels before / after |
| --- | --- | --- | --- |
| Route single track | X | 0 / 0 | 997508 / 8998 |
| Route diff pair | 6 | 0 / 0 | 5129 / 35917 |
| Line | Ctrl+Shift+L | 0 / 0 | 325 / 25866 |
| Circle | Ctrl+Shift+C | 0 / 0 | 325 / 23816 |
| Arc | Ctrl+Shift+A | 0 / 0 | 7698 / 23806 |
| Polygon | Ctrl+Shift+P | 0 / 0 | 325 / 31507 |
| Zone | Ctrl+Shift+Z | 0 / 0 | opens the zone form (dialog) |
| Rule area | Ctrl+Shift+K | 0 / 0 | opens a form |
| Bezier | Ctrl+Shift+B | 0 / 0 | 319 / 24095 |
| Text | Ctrl+Shift+T | 0 / 0 | opens a form |
| Via | Ctrl+Shift+X | 1 / 1 | 21103 / 20348 |
| Dimension | Ctrl+Shift+H | 0 / 0 | 319 / 27759 |
| Measure | Ctrl+Shift+M | 0 / 0 | 319 / 241 |
| Footprint | A | 0 / 0 | opens the chooser |
| Wire | W | 0 / 0 | 319 / 28006 |
| Wire from a pin | W | 0 / 0 | 319 / 27460 |
| Bus | B | 0 / 0 | 319 / 28006 |
| Schematic line | I | 0 / 0 | 319 / 28006 |
| Junction | J | 0 / 0 | 18535 / 33989 |
| No connect | Q | 0 / 0 | 23715 / 42812 |
| Label, global label, hier label, text | L, Ctrl+L, H, T | 0 / 0 | open a form |
| Sheet | S | 0 / 0 | 319 / 16084 |
| Bus entry | Z | 0 / 0 | 23877 / 49592 |
| Symbol, power | A, P | 0 / 0 | open the chooser |
| Symbol after Enter in the chooser | Enter | 0 / 0 | ghost at the pointer in the frame of Enter (before: none until the pointer moved) |
| Power after Enter | Enter | 0 / 0 | same |
| Footprint after Enter | Enter | 0 / 0 | footprint at the pointer (before: at the canvas centre) |

Via: 1 extra frame in both runs. The hotkey places the via at once (as KiCad's immediate action does), the engine runs on its own thread, and a frame that waits for the engine (`s.away`) is `live_only`: the view, and so the ring, is built in the next frame. A rebuild during the away frame would draw overlays without the engine, so it was not changed.

Pictures (each opened and looked at): `D:/kelvin/polish/tools/keyframes/{before,after}/{1920x1080,1280x720}/<tool>-f12.png` (key frame) and `-f13.png` for b-route, b-line, b-via, b-footprint-enter, s-wire, s-bus, s-symbol-enter, s-sheet; contact sheets `keyframes/sheet-1280x720.png` and `sheet-1920x1080.png`. F6: `D:/kelvin/polish/tools/f6/after/frame_*.png` (X, V, click: hint text "Via at the end of the track", status layer changes to `bottom_layer`). Columns: `D:/kelvin/polish/tools/{before,after}/{1280x720,1920x1080}/{board,selection,default,inspect-zone,checks-detail,route-tool}.png`.

## Frame cost (jetson board, 1440x900, CPU ms, median of 4 runs, ABBA order, `loop.py`)

Other agents were building during the runs (7 to 9 cargo/rustc processes), so p95 and max are noisy.

| Kind | Adapter | p50 before / after | p95 before / after |
| --- | --- | --- | --- |
| pan | RTX 4070 | 8.50 / 7.96 | 16.63 / 12.98 |
| pan | UHD 770 | 11.23 / 10.38 | 18.08 / 18.27 |
| hover | RTX 4070 | 3.38 / 3.16 | 10.11 / 10.17 |
| hover | UHD 770 | 5.17 / 5.05 | 12.40 / 14.57 |
| drag | RTX 4070 | 8.45 / 8.10 | 17.38 / 14.57 |
| drag | UHD 770 | 10.09 / 9.20 | 15.70 / 15.29 |
| click (edit) | RTX 4070 | 2.00 / 1.87 | 4.76 / 6.05 |
| click (edit) | UHD 770 | 3.92 / 3.90 | 9.35 / 16.61 |

No p50 is slower. The p95 of hover UHD and click UHD is higher after; the p50 of the same runs is equal, and 15 clicks give about 60 frames in the window, so one slow frame sets the p95. Memory: no new buffer; `Hint` holds a small map of tool names.

## Pixel comparison (`snaps.py`, jetson board, 7 cases, start binary against the branch)

First run, `start` against `after`: the cases `board`, `selection`, `menu`, `drag`, `dropped`, `edit-click`, `click-menu` differ in 500k to 850k pixels on the RTX 4070 and in 50k to 760k on the UHD. Cause: the Checks card is closed by default, so the first fit of the board uses the right column, and the camera differs.

To prove that nothing else changed, the same branch with `checks_open: true` (binary `ref.exe`) against `start`:

| Case | RTX 4070 | UHD 770 |
| --- | --- | --- |
| board | 0 | 0 |
| selection | 818469 | 25977 |
| menu | 0 | 0 |
| drag | 0 | 201 |
| dropped | 34751 | 34761 |
| edit-click | 0 | 0 |
| click-menu | 0 | 0 |

Explained: `selection` uses `travel_to_component`, which now frames the part with its surroundings (go-to rule), so the camera differs (UHD: the same camera, 25977 pixels in the inspector). `dropped` shows no "Move" toast after a canvas move (rule 7); 34.7k pixels are the toast. UHD `drag` 201 pixels: known noise of that case (polish-focus: a second start run differs by 118 pixels).

## Decisions

- Delete and autoplace keep their toast (principle 7): the result is an absence or a small change that the eye can miss. The test of the engine-away group and the autoplace key test encode this.
- The hint text is the first two clauses of the status text, so the status bar and the hint never disagree.
- `Checks` default closed also answers F52 for every editor: footprint, symbol and Gerber views have no pill (`checks_shown` false there).

## Findings beyond the items (not fixed)

1. A tool started from the tool strip or the menu has no pointer on the canvas, so the ghost and the start mark wait for the pointer to enter. `pointer_held` helps only after the pointer was on the canvas once.
2. A test run with a name filter (`cargo test ... tools_answer`) hands the filter to the app as a file name: the toast "Errors: File not found: tools_answer" appears in every runtime test. Tests that count toasts must compare with a count taken before the action.
3. All runtime tests print "agents cannot attach on port 47913" when tests run at the same time.
4. The via ring waits one frame for the engine thread (above). A way to draw the ring in the away frame would close it.
5. The schematic `selection` scene and every caller of `travel_to_component` now zoom out to keep 10 mm of context; a scene that expects a tight zoom changes.
6. `snaps.py` and `timing.sh` hold paths of other agents' scratch folders (`tmp-bench-app`, `tmp-speed-ui`); the `click-end` case needs a script that no longer exists.
