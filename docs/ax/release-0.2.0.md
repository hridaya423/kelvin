# Agent benchmark for 0.2.0: three repeats (2026-12-08)

Setup and checks are those of [scoreboard.md](scoreboard.md). Kelvin: `perf` build of `80eadc5d8`, default MCP surface (`open`, `do`, `render`, `search`). KiCad: 10.0.8. Model `claude-sonnet-5-5`, Claude Code 2.1.337, both arms on the Windows PC. The three repeats ran side by side while other builds used the machine, so wall seconds are not results.

## Totals over 12 tasks (median of three repeats)

| | Kelvin | KiCad | Kelvin / KiCad | per repeat |
| --- | ---: | ---: | ---: | --- |
| Passed checks | 34 of 36 | 36 of 36 | | |
| Tokens | 3,396,561 | 2,349,579 | 1.45 | 1.62, 0.96, 1.45 |
| Cost-weighted tokens | 1,168,950 | 1,044,650 | 1.12 | 1.14, 0.80, 1.15 |
| Cost-weighted, dev tasks 1 to 8 | 986,250 | 823,450 | 1.20 | 1.20, 0.82, 1.23 |
| Cost-weighted, held-out tasks 9 to 12 | 184,800 | 225,700 | 0.82 | 0.90, 0.73, 0.85 |
| Tool calls | 191 | 90 | 2.12 | 2.24, 1.71, 2.12 |

Over all tasks Kelvin does not use fewer tokens than KiCad: 1.12 times the cost-weighted total and about twice the tool calls. On the held-out tasks it uses less (0.82). Task 6 (differential pair) is the largest gap.

## Per task (median of three)

| # | Kelvin tokens | KiCad tokens | Kelvin cost-weighted | KiCad cost-weighted | Kelvin calls | KiCad calls | Kelvin pass | KiCad pass |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |
| 1 | 120,174 | 64,919 | 41,350 | 42,000 | 9 | 4 | 3/3 | 3/3 |
| 2 | 202,592 | 144,277 | 65,550 | 71,700 | 15 | 5 | 3/3 | 3/3 |
| 3 | 100,215 | 85,925 | 32,200 | 42,550 | 8 | 6 | 3/3 | 3/3 |
| 4 | 524,196 | 316,101 | 162,750 | 137,650 | 23 | 12 | 3/3 | 3/3 |
| 5 | 116,637 | 43,146 | 30,200 | 20,500 | 8 | 3 | 3/3 | 3/3 |
| 6 | 1,115,984 | 713,231 | 441,400 | 287,800 | 37 | 17 | 3/3 | 3/3 |
| 7 | 220,652 | 282,002 | 103,200 | 136,300 | 13 | 9 | 1/3 | 3/3 |
| 8 | 332,959 | 171,502 | 104,300 | 78,250 | 27 | 11 | 3/3 | 3/3 |
| 9 | 225,004 | 69,478 | 64,200 | 42,100 | 16 | 4 | 3/3 | 3/3 |
| 10 | 80,364 | 60,199 | 37,700 | 41,300 | 9 | 3 | 3/3 | 3/3 |
| 11 | 142,430 | 98,071 | 46,650 | 60,550 | 13 | 4 | 3/3 | 3/3 |
| 12 | 101,220 | 131,166 | 43,300 | 58,750 | 9 | 8 | 3/3 | 3/3 |

## Notes on the runs

- Kelvin's two failures are task 7, "layer pictures". The Gerbers, drill files, BOM and placement file pass. The agent plotted each copper layer cropped to the board, so the outermost pixel column is the board outline, and the check (which takes the edge columns as background) reads 0 to 1 % background. Measured 6 px in, the same pictures give 93 % (top) and 22 % (bottom), over the 10 % bar. The check was not changed and the verdict stays a failure.
- KiCad, repeat 3, task 4 first hit the 30-minute limit under load: no usage record, 47 of 50 vias. The tables use one rerun of that run (pass, 1,680 s).
- In repeat 3, the Kelvin agent of task 7 ran Microsoft Edge headless with a profile in its own scratch folder to turn SVG into PNG.

## Tables per repeat

### repeat-1

Model claude-sonnet-5-5, Claude Code 2.1.337.

| Arm | Pass, all | Pass, dev 1-8 | Pass, held-out 9-12 | Tokens, median | Tokens, total | Fresh input | Cache read | Output | Cost-weighted | Tool calls, total | Wall s, total | Cost USD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| kelvin | 11/12 | 7/8 | 4/4 | 166776 | 3609675 | 290522 | 3225974 | 93179 | 1168950 | 197 | 980 | 2.34 |
| kicad | 12/12 | 8/8 | 4/4 | 117020 | 2225529 | 284421 | 1860246 | 80862 | 1025600 | 88 | 2546 | 2.05 |

| # | Task | Arm | Pass | Tokens | Fresh input | Cache read | Output | Cost-weighted | Tool calls (MCP) | Wall s | Cost USD | Host | Failed checks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | decoupling capacitor: add, place, route | kelvin | pass | 120174 | 11934 | 105151 | 3089 | 41350 | 9 (9) | 72 | 0.08 | windows-pc |  |
| 1 | decoupling capacitor: add, place, route | kicad | pass | 55632 | 10645 | 40637 | 4350 | 42000 | 3 (0) | 80 | 0.08 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kelvin | pass | 191123 | 16740 | 171050 | 3333 | 55600 | 15 (15) | 39 | 0.11 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kicad | pass | 138754 | 23526 | 111872 | 3356 | 65350 | 5 (0) | 83 | 0.13 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kelvin | pass | 142332 | 11550 | 128305 | 2477 | 38650 | 11 (10) | 78 | 0.08 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kicad | pass | 90149 | 10262 | 75407 | 4480 | 42550 | 6 (0) | 69 | 0.09 | windows-pc |  |
| 4 | perimeter GND stitching vias | kelvin | pass | 524196 | 35211 | 473991 | 14994 | 165200 | 23 (14) | 148 | 0.33 | windows-pc |  |
| 4 | perimeter GND stitching vias | kicad | pass | 316101 | 31091 | 272016 | 12994 | 137650 | 12 (0) | 1162 | 0.28 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kelvin | pass | 116637 | 8731 | 105607 | 2299 | 30200 | 8 (6) | 21 | 0.06 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kicad | pass | 43146 | 6507 | 34690 | 1949 | 20100 | 3 (0) | 19 | 0.04 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kelvin | pass | 1347359 | 79001 | 1223290 | 45068 | 441400 | 41 (36) | 364 | 0.88 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kicad | pass | 655131 | 62127 | 567694 | 25310 | 276200 | 17 (0) | 332 | 0.55 | windows-pc |  |
| 7 | export a verified fab package | kelvin | fail | 202329 | 40361 | 158425 | 3543 | 103200 | 13 (4) | 36 | 0.21 | windows-pc | layer pictures |
| 7 | export a verified fab package | kicad | pass | 282002 | 43879 | 230115 | 8008 | 136300 | 9 (0) | 109 | 0.27 | windows-pc |  |
| 8 | author, test and run a plugin | kelvin | pass | 395456 | 28938 | 358925 | 7593 | 110650 | 28 (18) | 91 | 0.22 | windows-pc |  |
| 8 | author, test and run a plugin | kicad | pass | 283887 | 25727 | 249692 | 8468 | 103300 | 14 (0) | 339 | 0.21 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kelvin | pass | 261746 | 17626 | 239919 | 4201 | 65150 | 20 (19) | 36 | 0.13 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kicad | pass | 69478 | 12215 | 53683 | 3580 | 42100 | 4 (0) | 57 | 0.08 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kelvin | pass | 91375 | 13195 | 76060 | 2120 | 37700 | 9 (9) | 25 | 0.08 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kicad | pass | 57208 | 11828 | 42334 | 3046 | 38050 | 3 (0) | 152 | 0.08 | windows-pc |  |
| 11 | replicate a channel's placement | kelvin | pass | 142430 | 13522 | 125622 | 3286 | 46650 | 13 (12) | 29 | 0.09 | windows-pc |  |
| 11 | replicate a channel's placement | kicad | pass | 97382 | 21955 | 72394 | 3033 | 59700 | 4 (0) | 46 | 0.12 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kelvin | pass | 74518 | 13713 | 59629 | 1176 | 33200 | 7 (3) | 42 | 0.07 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kicad | pass | 136659 | 24659 | 109712 | 2288 | 62300 | 8 (0) | 97 | 0.12 | windows-pc |  |

### repeat-2

Model claude-sonnet-5-5, Claude Code 2.1.337.

| Arm | Pass, all | Pass, dev 1-8 | Pass, held-out 9-12 | Tokens, median | Tokens, total | Fresh input | Cache read | Output | Cost-weighted | Tool calls, total | Wall s, total | Cost USD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| kelvin | 11/12 | 7/8 | 4/4 | 171853 | 2389867 | 245236 | 2079228 | 65403 | 879700 | 156 | 781 | 1.76 |
| kicad | 12/12 | 8/8 | 4/4 | 146204 | 2480189 | 301511 | 2092393 | 86285 | 1101150 | 91 | 2792 | 2.20 |

| # | Task | Arm | Pass | Tokens | Fresh input | Cache read | Output | Cost-weighted | Tool calls (MCP) | Wall s | Cost USD | Host | Failed checks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | decoupling capacitor: add, place, route | kelvin | pass | 141114 | 13652 | 123768 | 3694 | 48750 | 11 (10) | 52 | 0.10 | windows-pc |  |
| 1 | decoupling capacitor: add, place, route | kicad | pass | 88186 | 13598 | 69958 | 4630 | 50750 | 5 (0) | 78 | 0.10 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kelvin | pass | 202592 | 20047 | 178625 | 3920 | 65550 | 15 (14) | 42 | 0.13 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kicad | pass | 188065 | 28965 | 155230 | 3870 | 80900 | 6 (0) | 87 | 0.16 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kelvin | pass | 97878 | 10557 | 85304 | 2017 | 32200 | 8 (7) | 70 | 0.06 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kicad | pass | 73588 | 13977 | 55181 | 4430 | 49750 | 4 (0) | 63 | 0.10 | windows-pc |  |
| 4 | perimeter GND stitching vias | kelvin | pass | 204916 | 17863 | 181428 | 5625 | 69750 | 12 (7) | 63 | 0.14 | windows-pc |  |
| 4 | perimeter GND stitching vias | kicad | pass | 215576 | 23701 | 181458 | 10417 | 105500 | 10 (0) | 1116 | 0.21 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kelvin | pass | 120285 | 9157 | 108533 | 2595 | 32150 | 10 (8) | 22 | 0.06 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kicad | pass | 54583 | 12387 | 40399 | 1797 | 32850 | 3 (0) | 27 | 0.07 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kelvin | pass | 630226 | 53605 | 548877 | 27744 | 270250 | 26 (19) | 320 | 0.54 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kicad | pass | 977648 | 69596 | 876710 | 31342 | 336750 | 20 (0) | 808 | 0.67 | windows-pc |  |
| 7 | export a verified fab package | kelvin | fail | 220652 | 38918 | 178682 | 3052 | 98900 | 11 (4) | 33 | 0.20 | windows-pc | layer pictures |
| 7 | export a verified fab package | kicad | pass | 205319 | 37420 | 160911 | 6988 | 114800 | 8 (0) | 65 | 0.23 | windows-pc |  |
| 8 | author, test and run a plugin | kelvin | pass | 219509 | 23299 | 191358 | 4852 | 77350 | 19 (13) | 53 | 0.15 | windows-pc |  |
| 8 | author, test and run a plugin | kicad | pass | 171502 | 18413 | 145672 | 7417 | 78250 | 11 (0) | 211 | 0.16 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kelvin | pass | 225004 | 17361 | 203167 | 4476 | 64200 | 16 (13) | 40 | 0.13 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kicad | pass | 226545 | 24333 | 195103 | 7109 | 91000 | 10 (0) | 147 | 0.18 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kelvin | pass | 80364 | 14594 | 63685 | 2085 | 39700 | 10 (9) | 22 | 0.08 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kicad | pass | 60199 | 13215 | 43859 | 3125 | 41300 | 3 (0) | 94 | 0.08 | windows-pc |  |
| 11 | replicate a channel's placement | kelvin | pass | 129572 | 11369 | 115385 | 2818 | 37600 | 9 (9) | 23 | 0.08 | windows-pc |  |
| 11 | replicate a channel's placement | kicad | pass | 98071 | 22628 | 72516 | 2927 | 60550 | 4 (0) | 42 | 0.12 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kelvin | pass | 117755 | 14814 | 100416 | 2525 | 43300 | 9 (3) | 43 | 0.09 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kicad | pass | 120907 | 23278 | 95396 | 2233 | 58750 | 7 (0) | 56 | 0.12 | windows-pc |  |

### repeat-3

Model claude-sonnet-5-5, Claude Code 2.1.337.

| Arm | Pass, all | Pass, dev 1-8 | Pass, held-out 9-12 | Tokens, median | Tokens, total | Fresh input | Cache read | Output | Cost-weighted | Tool calls, total | Wall s, total | Cost USD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| kelvin | 12/12 | 8/8 | 4/4 | 174345 | 3396561 | 302697 | 2996516 | 97348 | 1201300 | 191 | 978 | 2.40 |
| kicad | 12/12 | 8/8 | 4/4 | 133223 | 2349579 | 287839 | 1980368 | 81372 | 1044650 | 90 | 3560 | 2.09 |

| # | Task | Arm | Pass | Tokens | Fresh input | Cache read | Output | Cost-weighted | Tool calls (MCP) | Wall s | Cost USD | Host | Failed checks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | decoupling capacitor: add, place, route | kelvin | pass | 116275 | 10961 | 103055 | 2259 | 35150 | 9 (8) | 38 | 0.07 | windows-pc |  |
| 1 | decoupling capacitor: add, place, route | kicad | pass | 64919 | 10760 | 50018 | 4141 | 41650 | 4 (0) | 67 | 0.08 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kelvin | pass | 205576 | 20101 | 181207 | 4268 | 67500 | 18 (18) | 48 | 0.14 | windows-pc |  |
| 2 | fix a cluster of 5 DRC violations | kicad | pass | 144277 | 25574 | 115158 | 3545 | 71700 | 5 (0) | 80 | 0.14 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kelvin | pass | 100215 | 10540 | 88054 | 1621 | 30300 | 7 (7) | 67 | 0.06 | windows-pc |  |
| 3 | swap a footprint, clean up collisions | kicad | pass | 85925 | 9852 | 71959 | 4114 | 40750 | 6 (0) | 113 | 0.08 | windows-pc |  |
| 4 | perimeter GND stitching vias | kelvin | pass | 584566 | 34938 | 535558 | 14070 | 162750 | 26 (19) | 162 | 0.33 | windows-pc |  |
| 4 | perimeter GND stitching vias | kicad | pass | 320739 | 32861 | 275089 | 12789 | 140300 | 12 (0) | 1680 | 0.28 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kelvin | pass | 114956 | 8321 | 104230 | 2405 | 29850 | 8 (6) | 21 | 0.06 | windows-pc |  |
| 5 | audit the VCC rail across schematic and board | kicad | pass | 42107 | 6859 | 33646 | 1602 | 20500 | 3 (0) | 22 | 0.04 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kelvin | pass | 1115984 | 80414 | 987716 | 47854 | 446350 | 37 (27) | 378 | 0.89 | windows-pc |  |
| 6 | route a USB differential pair, length matched | kicad | pass | 713231 | 64799 | 622426 | 26006 | 287800 | 16 (0) | 431 | 0.58 | windows-pc |  |
| 7 | export a verified fab package | kelvin | pass | 298379 | 44770 | 246665 | 6944 | 133450 | 15 (5) | 54 | 0.27 | windows-pc |  |
| 7 | export a verified fab package | kicad | pass | 363382 | 45605 | 308581 | 9196 | 149600 | 13 (0) | 123 | 0.30 | windows-pc |  |
| 8 | author, test and run a plugin | kelvin | pass | 332959 | 30197 | 296115 | 6647 | 104300 | 27 (19) | 75 | 0.21 | windows-pc |  |
| 8 | author, test and run a plugin | kicad | pass | 135280 | 14868 | 113573 | 6839 | 66650 | 8 (0) | 189 | 0.13 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kelvin | pass | 186810 | 14380 | 168948 | 3482 | 51550 | 14 (13) | 31 | 0.10 | windows-pc |  |
| 9 | re-annotate a sheet, update the board | kicad | pass | 66972 | 11309 | 52254 | 3409 | 39350 | 4 (0) | 43 | 0.08 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kelvin | pass | 77741 | 13341 | 62342 | 2058 | 37000 | 8 (7) | 21 | 0.07 | windows-pc |  |
| 10 | fix dangling wires and unconnected pins via ERC | kicad | pass | 82801 | 15961 | 64051 | 2789 | 46100 | 4 (0) | 26 | 0.09 | windows-pc |  |
| 11 | replicate a channel's placement | kelvin | pass | 161880 | 16484 | 141672 | 3724 | 55550 | 13 (12) | 36 | 0.11 | windows-pc |  |
| 11 | replicate a channel's placement | kicad | pass | 198780 | 26098 | 167731 | 4951 | 82350 | 7 (0) | 728 | 0.16 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kelvin | pass | 101220 | 18250 | 80954 | 2016 | 47550 | 9 (3) | 47 | 0.10 | windows-pc |  |
| 12 | find missing 3D models, export a 3D render | kicad | pass | 131166 | 23293 | 105882 | 1991 | 57900 | 8 (0) | 59 | 0.12 | windows-pc |  |
