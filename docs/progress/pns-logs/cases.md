# PNS regression logs: the cases to record

Status 2026-11-24: recorded; `simple_shove1` ends at the 20th event (see the ledger row); the recorder centres the route with F4, writes `pns.view`, and waits 1.2 s after each move of a route (`MOVE_SLEEP`), so prefix cases `shove_pNN` are true prefixes. Earlier status 2026-11-23 19:09: 10 cases in `xtask/fixtures/pns/` (`drag_free1` and `via_toggle1` dropped: the log holds no free-angle mode and no layer switch; the via-drag cases are named `end_drag_*` because the recording hit a segment, not the via; the table below is the plan, not the result).

Purpose: the row `Router: PNS regression logs compared with a KiCad 10 log` (`docs/parity/13-core.md`) closes when `cargo xtask pns-regressions` prints `STRICT SUMMARY: N/N` on logs that a KiCad 10.0.8 build wrote. The logs in `D:/kelvin/ref/kicad/qa/data/pcbnew/pns_regressions` come from a KiCad 7 build. Two of the four fail in KiCad 10 itself. Therefore each case below is recorded again with pcbnew 10.0.8.

## What one log holds

KiCad writes four files when the user presses `0` during a route or a drag, with the advanced setting `EnableRouterDump=1` (`pcbnew/router/router_tool.cpp`, `saveRouterDebugLog`). The name is the one that the user types in the file dialog.

| File | Content | Read by |
| --- | --- | --- |
| `pns.log` | line `mode N`, one `event x y type uuid [sizes]` line per router event, then `added`, `removed` and `head` lines of the result | `xtask/src/pns/pns_log_file.rs` |
| `pns.dump` | the board at the moment of the key press, in `kicad_pcb` format | same |
| `pns.kicad_pro` | the project file of the board | same |
| `pns.settings` | the router settings as JSON (`mode`, `corner_mode`, `shove_vias`, `smart_pads`, ...) | same |

`pns.kicad_prl` is a fifth file that KiCad writes beside the others. The replay ignores it. Keep it out of the folder.

Event types in the log: 0 start route, 1 start drag, 2 fix, 3 move, 4 abort, 5 toggle via, 6 unfix (backspace), 7 start multidrag. Router mode in the first line: 1 single track, 2 differential pair.

## Boards

Every board starts as a copy of a file in `D:/kelvin/ref/kicad/qa/data/pcbnew`. The copy goes to the mounted folder. The original stays untouched. For the first nine cases the starting board is the `pns.dump` of the KiCad 7 case, because it holds the layout that the old log used and the item ids that the log names.

| Short name | Source file |
| --- | --- |
| SHOVE | `pns_regressions/simple_shove1/pns.dump` and `pns.kicad_pro` |
| DRAG | `pns_regressions/simple_drag_shove1/pns.dump` and `pns.kicad_pro` |
| BACK | `pns_regressions/backspace1/pns.dump` and `pns.kicad_pro` |
| VIA | `pns_regressions/via_drag_walkaround1/pns.dump` and `pns.kicad_pro` |
| SKEW | `skew_within_diff_pairs_drc.kicad_pcb` and its `.kicad_pro`, with every `(segment` and `(via` removed from the copy (the script does it) |

## The cases

Router modes: highlight collisions (`mark`) is `mode 0` in `pns.settings`, shove is 1, walkaround is 2. The script switches with Shift+R and checks the saved `pns.settings`.

The mouse path of a case is read from the old log of the same name: the events of type 0, 1 and 2 are key points, and every fifth event of type 3 is a waypoint. Cases with no old log give the path in the table.

| Case | Board | Operation | Start | Mode | Path and keys | Expected log |
| --- | --- | --- | --- | --- | --- | --- |
| `simple_shove1` | SHOVE | route single track | pad at 167.82 mm, 92.71 mm | shove | key `x`, path of the old log (26 moves, end at 165.62 mm, 109.99 mm), key `0` while routing | mode 1, 1 event of type 0, about 26 of type 3, `added` and `removed` lines |
| `simple_drag_shove1` | DRAG | drag a track segment, 45 degree | segment `9633da32-dcf8-42c1-8dfe-d20d28bda089` at 129.825 mm, 21.255 mm | shove | key `d`, 40 moves to 129.22 mm, 27.45 mm, key `0` | 1 event of type 1, about 40 of type 3 |
| `backspace1` | BACK | route single track with 13 fixes and 9 backspaces | pad at 76.4 mm, 48.8 mm | shove | key `x`, left click at the 13 fix points of the old log, 9 times BackSpace, move to 29 mm, 47.8 mm, key `0` | 1 of type 0, 13 of type 2, 9 of type 6 |
| `via_drag_walkaround1` | VIA | drag a via | via `ec15b4c3-2120-4ae7-a438-6bdbcfcdc7e7` at 52.314 mm, 103.495 mm | walkaround | key `g`, 26 moves to 51.85 mm, 102.43 mm, key `0` | mode 1, 1 event of type 1, 26 of type 3 |
| `route_walkaround1` | SHOVE | route single track, same path as `simple_shove1` | as `simple_shove1` | walkaround | as `simple_shove1` | same events, other result |
| `route_mark1` | SHOVE | route single track, same path | as `simple_shove1` | highlight collisions | as `simple_shove1` | same events, other result |
| `drag_free1` | DRAG | drag the segment of `simple_drag_shove1` at a free angle | as `simple_drag_shove1` | shove | key `g` instead of `d` | 1 of type 1, about 40 of type 3 |
| `via_drag_shove1` | VIA | drag the via of `via_drag_walkaround1` | as `via_drag_walkaround1` | shove | as `via_drag_walkaround1` | as `via_drag_walkaround1`, other result |
| `via_toggle1` | BACK | route with a via change in the middle | as `backspace1` | shove | key `x`, 4 fixes of the old log, key `v`, 2 more fixes, key `0` | 1 of type 0, 6 of type 2, 1 of type 5 |
| `diffpair_shove1` | SKEW | route differential pair | the pads of `/NET_3P` (at 74.97 mm, 84.86 mm) and `/NET_3N` (at 75.01 mm, 87.89 mm); the script reads the exact pad centres from the file | shove | key `6`, move to the facing pads of the same nets (98.43 mm, 84.9 mm and 94.99 mm, 87.89 mm), 3 left clicks at the corners (86 mm, 86 mm), (90 mm, 86 mm), (94 mm, 86 mm), key `0` | mode 2, 1 of type 0, 3 of type 2 |
| `diffpair_walkaround1` | SKEW | as `diffpair_shove1` | as `diffpair_shove1` | walkaround | as `diffpair_shove1` | mode 2 |
| `multidrag1` | DRAG | select the two tracks next to the old segment (box select), then drag | the box from 125 mm, 18 mm to 133 mm, 30 mm; key `d` at 129.825 mm, 21.255 mm | shove | 20 moves of 0.2 mm to the right, key `0` | 1 of type 7 |

The last four cases are new ideas of the lane. The first nine reuse recorded layouts. If a case gives no log (the key press shows nothing, or a case needs a layout that the board does not hold), the script prints `SKIP <case>: <reason>` and the folder has no entry for it.

## Output

Per case a folder `<case>/` with `pns.log`, `pns.dump`, `pns.kicad_pro`, `pns.settings` in the mounted folder `C:/kelvin-build/tmp-checks/pns-logs`, and a file `tests.lst` of the recorded names (the format of the KiCad one: names, one per line, no trailing newline).

`cargo xtask pns-regressions` reads a fixed folder (`$KELVIN_REF/kicad/qa/data/pcbnew/pns_regressions`). A later change of `xtask/src/pns/mod.rs` adds an environment variable `KELVIN_PNS_LOGS` for the folder of the new logs. Nothing in the engine changes for that.

## Limits that the script enforces

One container at a time, memory limit 4 GB, one mounted folder, no file of the user in it, the image pinned by digest. The head of `record.sh` has the exact command. No network is needed after the packages `xvfb`, `xdotool`, `imagemagick` and `tesseract-ocr` are in the container; the relay decides whether the first start may install them or builds an image from the pinned one with them.
