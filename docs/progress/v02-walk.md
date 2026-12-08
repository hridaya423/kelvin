# v0.2 lane `walk`: use the whole app like a normal user

The user's words: "use the whole app like a normal user would". Branch `t3/walk` from `v02` at `b3ccf29bc`. Started 2026-12-08 13:34.

## How the walk runs

- App: Mac debug build (`~/kelvin-build/lane-cargo walk build -p kelvin-app -p kelvin-cli --bin kelvin-app --bin kelvin`), headless only, through `~/kelvin-build/tmp-walk/kapp` (refuses a run without `--snap`, refuses `--native`; `--scene` alone opens a window). `HOME` points into the lane's scratch folder, so no user setting is read or written.
- Input: `--script FILE.json` (click, drag, key, type, wheel, file-dialog), 1440x900 at scale 1.
- Library tables: ERC and DRC read Kelvin's own global table. A `--snap` run reads no user settings, so a run that needs the table sets `KICAD_CONFIG_HOME` to a scratch folder with chained tables (`kcfg/10.0`).
- Agent path: `kelvin mcp` over stdio (`~/kelvin-build/tmp-walk/mcp.py`).
- Projects: copies of `pic_programmer`, `complex_hierarchy`, `stickhub` and a new project, under `~/kelvin-build/tmp-walk/proj`.
- KiCad comparison: `C:/kelvin-build/kcli` on the PC, on copies.
- Times are debug-build times on a loaded Mac (load average 40 to 54): indicative only.
- Headless runs hold every pick result for 0.5 s (`HEADLESS_PICK_WAIT`): wait at least 0.6 s after a click before a key.
- Script key names are `Down`, `Enter`, `Escape`, `Backspace`.
- Builds: Mac through `lane-cargo walk` until 14:17, then the PC through `pc-sh walk` (Mac disk at its floor).

## Steps

Paths in "Evidence" are under `~/kelvin-build/tmp-walk/`.

| Step | Result | Evidence |
| --- | --- | --- |
| Welcome screen | works; demo plates are blank for about the first second | `snap/00-welcome.png`, `00-welcome-b.png` |
| New project (form, create) | works; the folder field cuts off the end of the path | `snap/01-new-form.png`, `02-created.png` |
| Symbol chooser, place, auto-annotate | works (22,911 symbols); button says "OK" | `snap/03-chooser.png`, `04-placed.png` |
| Wire, junction, label, save | works; headless save wait 47.6 ms | `snap/05-wired.png` |
| ERC panel and run | works; counts equal `kelvin sch erc`; false library warnings with a chained global table (fix 1) | `snap/06-erc-panel.png`, `07-erc-run.png`, `erc.rpt` |
| Assign Footprints | works through the Assign button; double-click did nothing (fix 2) | `snap/08-assign.png` to `12-after-assign.png` |
| Update PCB from schematic | 47 changes applied; new footprints stayed stacked at the page origin, not selected (fix 3) | `snap/13-update.png`, `14-attached.png`, `15-board.png` |
| Board view, outline, ratsnest | works | `snap/20-board-unrouted.png` |
| Interactive routing, 5 connections, attempt finish | works; heads-up box shows layer, width, impedance, mode | `snap/21-route-routing.png`, `21-route-five.png` |
| Undo on the board | works, with a toast and a history bar | `snap/23-undone.png` |
| Redo on the board (`⌘⇧Z`) | wrong: opened Draw Zone, nothing redone (fix 5) | `snap/23-redone.png` |
| Draw Zone dialog | opens | `snap/22-zonekey.png` |
| MCP: open, search, place symbols, wire, label, ERC | works; ERC down to 0 errors with PWR_FLAGs | `mcpjob*.py` |
| MCP: footprints, update board, outline, place, route, zone, fill, DRC, save | works; DRC 0 errors; saved `proj/agent/blinky.*` | `mcp16.json`, `snap/mcp-8-1.png` |
| MCP: save with a new error | refused, nothing written, message says why | `mcp17.json` |
| `kelvin.find` with a string filter | wrong: the filter is ignored (fix 4) | `mcpjob*.py` |
| Shove routing | works: the other track bends away from the head | `snap/33-shove.png` |
| Differential pair (StickHub, D+/D- removed first) | works: P and N lengths, skew and impedance shown | `snap/31-dp.png`, `31-dpdone.png` |
| Autoroute selected | 3 of 4 routed, the fourth handed to the manual router (KiCad's Route Selected, no vias); see "For other lanes" | `snap/27-auto.png` |
| Zone draw, net pick, fill | works; the first corner is the cursor place at the hotkey, as KiCad | `snap/24-netmenu.png`, `25-filled.png` |
| DRC run on the board | works, 0.06 to 0.11 s; Checks opened on the ERC tab (fix 6) | `snap/23-checks.png`, `26-drc.png` |
| DRC violation, locate, fix | works: shorts and courtyard overlap found; a marker pans to its item; each DRC run that refills zones adds an undo step, as KiCad | `snap/58-drc.png`, `57-picked.png` |
| Footprint editor: library tree | single click opens; Down and Enter in the filter do nothing (fix 9) | `snap/36-open.png`, `37-open.png` |
| Footprint editor: from board (`⌘E`), pad properties | works; "Autosave failed" appeared, and said "Ctrl+S" on a Mac (fix 8) | `snap/42-e.png`, `41-padprops.png` |
| Symbol editor: library tree | opens, filter focused | `snap/35-sym.png` |
| 3D view | works; built in 68 ms, 2918 triangles; parts are synthesized (this stock has no 3D models) | `snap/44-3d.png` |
| Gerber viewer on the export | works from the command line, files and job file | `snap/47-gbrjob.png`, `48-gbrfiles.png` |
| Gerber viewer, empty-state button | a job file there gives "cannot be loaded as a plot file" (KiCad's autodetect does the same) although the hint offers job files by drop | `snap/46-gbr.png` |
| Command-line exports: gerbers, drill, pcb PDF and SVG, pos, STEP, VRML, sch PDF and SVG, BOM, netlist, IPC-D-356, IPC-2581, ODB++, DRC, ERC | all exit 0, 75 to 441 ms; compared with `kicad-cli` below | `out/*.log` |
| Plot and drill dialogs | work, files written, toast names the folder | `snap/49-dlg.png`, `50-plotted.png`, `51-done.png` |
| BOM, STEP, VRML from the app | files written | `snap/52-*.png`, `out/app-x/` |
| Open `complex_hierarchy`, enter a sheet, ERC | opens in 270 ms; the parent's sheet box stays selected inside the child, with resize handles (fix 10) | `snap/55-erc.png`, `56-root.png` |
| Symbol editor: open from the filter with Enter, move a pin, save | works: only pin 7 moved (2.54 mm); the library is rewritten in the version 10 format | `snap/59-open.png`, `out/sym-before.kicad_sym` against `proj/symed/` |
| 3D first open, UI thread | slow: blinky 308 ms of thread CPU in one frame, `pic_programmer` 318 ms (view built in 1.06 s, 80,340 triangles); debug build, load average 30 to 60 | `out/3d.jsonl`, `out/pp3.jsonl`, `snap/66-d3.png` |
| Footprint edit from the board, save back, save board, undo, redo | works: only the edited pad changed in the file (`size 1.025 1.4` to `1.6`) | `snap/62-board.png`, `63-redone.png`, `fs2.json` |
| ERC error fixed in the app (two PWR_FLAGs), run, save | works: 0 errors, 0 warnings, the same as `kelvin sch erc` | `snap/65-ercfix.png`, `ef1.json` |
| ERC list with rules that alternate | confusing: one header per run of a rule, so "Library symbol issue" heads two groups and single rows show only the rule name (intended: `the_rows_of_a_page_have_a_header_for_each_run_of_a_rule`) | `snap/64-ercfix.png` |
| Update PCB after the fix | works: the new footprints ride the cursor | `snap/69-attached.png` |
| Whole job (2 symbols, Update PCB, move), save, undo all, redo all, save | works: board and schematic hold the same items as before the undo; one more `⌘Z` says "Nothing to undo" | `job.json`, `items.py`, `snap/69-undone.png` |
| `pic_programmer`: open, board, schematic, DRC with refill, 3D | works: engine open 237 to 349 ms (debug); DRC 0 violations, 0 unconnected, in 2.8 s; no UI frame over 22 ms of thread CPU in the DRC run | `snap/66-board.png`, `66-sch.png`, `66-drc.png`, `67.log` |
| Saved projects of the walk (5) in `kicad-cli` and `kelvin` | works: ERC and DRC reports identical; `kelvin ... upgrade --force` and `kicad-cli`'s give identical files (10 of 10) | `walk-compare.sh`, `pc-compare.log`, `pc-diffs5.log` |
| Exports of the MCP board against `kicad-cli` | gerbers and job file, drill, pos, SVG, netlist equal apart from the `10.0.8-kelvin` version string, dates and folder (29 files); PDF, schematic SVG and PDF, BOM, IPC-D-356 equal | `pc-diffs2.log`, `pc-compare.log` |
| STEP of the MCP board | works: the same 4 part products and the same z range (-3.0 to 8.54) as KiCad's; parts are surfaces, not solids (no OpenCascade) | `pc-diffs8.log` |
| VRML of the MCP board | written; structure differs from KiCad's (18 shapes against 164); geometry not compared here (`model3d-compare vrml-library` is the gate for stock STEP parts) | `pc-diffs6.log` |

## Gates

Windows PC, 2026-12-08, `pc-sh walk` (`pc-gates.log`, `pc-libgates.log`, `pc-libgates2.log`):

- `cargo check --workspace --all-targets`: pass. `cargo xtask comments`: 0.
- `kelvin-app` related modules: 234 passed, 0 failed, 2 ignored. `kelvin-engine` library and ERC tests: 168 passed, 0 failed. `kelvin-plugins`: 109 passed, 0 failed.
- `erc-compare` and `drc-compare` on `pic_programmer`, `complex_hierarchy`, `stickhub`: no difference.
- Library change (`e02e045bc`), 8 demos (`openair-max` has no project `sym-lib-table`). Stored oracle, whose settings folder has no global table: ERC 19 equal, 2 equal apart from pointer order, 0 different; DRC 10 of 10 equal.
- The same 8 demos with the stock global tables in a scratch settings folder, fresh `kicad-cli` reports in a scratch oracle folder: ERC 18 equal, 3 equal apart from pointer order, 0 different; DRC 10 of 10 equal. The counts change with a global table and `kicad-cli` agrees (`pic_programmer` ERC footprint links 51 to 1, DRC library footprints 46 to 5). `oracle erc` copies no project subfolders: use `erc-oracle` for projects that have them.

## Small-machine pass (`RAYON_NUM_THREADS` default 14, 4, 2)

Mac debug build, jetson-agx-thor-baseboard unless named. Timeouts of 20 to 30 minutes per step. No crash, no hang, no panic line in any run.

| Step | Result across the three counts | Time (14 / 4 / 2) |
| --- | --- | --- |
| `kelvin` DRC with refill and parity | identical report: 222 violations, 0 unconnected, 113 parity | 44 / 60 / 78 s |
| `kelvin` ERC | identical report: 3012 violations | 2 / 2 / 2 s |
| `kelvin` fill all zones and save | byte-identical board (`c1084a421c400b5d`) | 31 / 69 / 109 s |
| `kelvin` Gerber and STEP export | 43 output files identical (with the reports) | gerbers 6 / 8 / 11 s, STEP 5 / 5 / 8 s |
| App open, ERC, Plot, STEP export | ERC 3012 as the command; 19 exported files identical | `out/small/app*` |
| App fill all zones and save | byte-identical to the command's saved board | 128 / 144 / 160 s run, headless |
| App autoroute (`unrouted` blinky; StickHub without D+/D-) | identical boards; StickHub routes 0, "/D- no route found" | 3 to 12 s run |
| App DRC with refill (panel button) | identical counts: 222+ violations (3 errors), 0 unconnected, as the command; parity not run (the app's default) | check itself 37 / 79 / 50 s, load varying |

`kelvin-app --scene drc --snap` without `--at` takes its picture on the first frame, "Not checked yet" (also on `pic_programmer`, `snap/70-scenedrc.png`), and the process ends while the check may still run: such a run cannot catch a DRC crash. With `--at 8` it finishes (`snap/71-scenedrc.png`). The app DRC runs above use the panel button.

## Fixes

Red runs, 2026-12-08, on the tests without their fixes: PC (`pc-red.log`); fixes 9 and 10 and the wording of 8 on the Mac (`mac-red2.log`, `mac-red-word.log`). Whole gates: see "Gates".

| Fix | Test | Commit |
| --- | --- | --- |
| 1. ERC and DRC read the global and chained library tables | `erc_and_drc_take_libraries_from_a_chained_global_table` | `e02e045bc` |
| 2. Double-click assigns the footprint | `a_double_click_on_a_footprint_assigns_it_to_the_selected_symbol` | `de87f4595` |
| 3. Closing Update PCB puts the new footprints on the cursor | `closing_update_pcb_puts_the_new_footprints_on_the_cursor` | `7964cfa14` |
| 4. `kelvin.find` refuses a filter that is not an object | `find_refuses_a_filter_that_is_not_an_object` | `9e2653cbb` |
| 5. Draw Zone leaves `⌘⇧Z` to Redo (now `⌥Z` in the Kelvin keys, KiCad's macOS key) | `the_redo_key_redoes_in_every_view` | `0a864efa3` |
| 6. Checks opens on the editor's own checker | `checks_opened_from_an_editor_show_that_editors_checker` | `6d46f1cad` |
| 8. No "Autosave failed" when autosave has nothing to write; the key reads `⌘S` on a Mac | `an_edit_that_autosave_does_not_cover_...`, `an_autosave_that_fails_says_so_once_...` | `fdcc5092b` |
| 9. Footprint tree: Up, Down, Enter, Escape in the filter | `the_filter_of_the_footprint_tree_steps_with_the_arrows_and_opens_with_enter` | `e14c942df` |
| 10. Changing sheet drops what was selected elsewhere (KiCad clears it) | `what_is_selected_on_one_sheet_is_not_selected_on_the_next_one` | `cabb0c63d` |

Fix 7 (the autoroute card) is pf-router's; pf-router has fixed it (the orchestrator's message).

## Snapshots judged for the app fixes (`docs/design-bar.md`)

| Fix | Snapshot | Seen |
| --- | --- | --- |
| 1 | `snap/65-ercfix.png` | ERC 0 errors, 0 warnings with a chained global table |
| 2 | `snap/72-fix2.png` | four symbols assigned by double-click |
| 3 | `snap/69-attached.png` | new footprints on the cursor, "Move" in the status bar |
| 5 | `snap/63-redone.png` | "Redone" after `⌘⇧Z` |
| 6 | `snap/73-fix6.png` | from the board, Checks opens on DRC after ERC was shown |
| 8 | `snap/62-board.png` | no "Autosave failed" after a footprint edit |
| 9 | `snap/74-fix9.png` | the row reached with Down is lit like a hovered row |
| 10 | `snap/75-fix10.png` | no sheet box or handles inside the child sheet |

Interactive (`#[ignore]`) tests added by this lane: none.

## For other lanes (not fixed here)

- pf-router: the autoroute card stayed after undo: fixed by pf-router.
- pf-router: on that board, `⌘A` then `⇧F` leaves VCC J1.1 to C1.1 unrouted: the GND track it routed first walls C1.1 in (`snap/27-auto.png`). KiCad's Route Selected may do the same; not compared.
- pf-router: `board.autoroute_selected` runs on the UI thread: 454 ms to 1,078 ms in one frame on StickHub (debug, "engine command ... on the frame", `out/small/app*/auto.log`).
- pf-exports: the STEP export log clips long "File not found" paths at the right edge (`snap/52-step-done.png`).

## Noted, not fixed

- For the orchestrator: `--scene drc` without `--at` ends before the check does (see the small-machine pass).
- jetson after a DRC shows "1356 board updates from the schematic" on an untouched demo, while parity in `kelvin pcb drc` lists 113; not investigated and not compared with KiCad's Update PCB.
- Palette search matches command names only: "position file" finds nothing ("Component Placement (.pos, .gbr)...").
- Every DRC run that refills zones adds a "Fill all zones" toast, also when nothing changed.
- The Gerber empty state's button reads "Open Autodetected File(s)...".

- An empty new board has no hint about what to do next.
- Assign Footprints and Update PCB keep KiCad's dialog layout: Title Case labels, a cramped half-width options column.
- Accessibility warning: unnamed focusable button `chooser-rows/chooser-row-8`.
- With Assign Footprints open: "`poll` of window \"Kelvin\" returned true but nothing changed (30 frames in a row)" (it keeps redrawing).
- The symbol chooser falls back to the stock table when the user has none; ERC and DRC (as KiCad) do not.
- MCP: the default tool surface cannot create a project (`--full-tools` can); `search` does not find `project.new`.
- MCP: `board.place_footprints` rejects reference names ("each entry names a footprint id").
- MCP: a `wire.connect` refusal does not name `from` and `to` (`crates/engine/src/core/sch_create.rs:694`).
- MCP: `render {view:"schematic"}` has wide margins; text is unreadable at 800 px.
- MCP: `kelvin.find({kind:'symbol'})` omits power symbols.
- MCP: placing 6 symbols takes 1.0 to 1.7 s of engine time in a debug build (library load).
- `kelvin --help` lists only the kicad-cli commands.

## Remaining

Every step of the brief is walked. Not covered, with the reason:

- Live window behaviour (menus of the system, drag and drop, native file dialogs, the Gerber drop target): this lane opens no window.
- VRML geometry against KiCad on the walk's board: not compared (pf-exports' `model3d-compare vrml-library` is the gate).
- Release-build timings: every time here is a debug build on a loaded Mac.
