# v0.2 lane `parts`

State: done, ready for the critic. Branch `lane/parts`, worktree `kelvin-wt/parts`, builds on the PC through `~/kelvin-build/pc-sh parts`.

## For the orchestrator

1. `sh C:/kelvin-build/user-files-check` reports "USER KICAD SETTINGS FILES CHANGED: now 2026-11-20 01:23:13 2026-11-24 22:24:35, baseline 2026-11-20 01:23:13 2026-11-21 14:45:02". The write time is 2026-11-24, ten days before this lane's first `kicad-cli` call, and it was the same after every later call of this lane. Nothing of the user's was repaired or touched. All calls went through the wrapper `C:/kelvin-build/kcli` (`T=D:/kelvin/build/tmp-v02-parts`):
   - `sym upgrade --force -o <out> <lib>` and `fp upgrade --force -o <outdir> <lib.pretty>` on copies under `$T/k/up` and `$T/up`
   - `sym export svg -o <dir> <lib>` and `fp export svg -o <dir> [--layers ...] <lib.pretty>` into `$T/k`, `$T/k2`, `$T/csvg`, `$T/hsvg`
   - on a copy of the test project `$T/copy`: `pcb render --side top`, `pcb render --side top --perspective --rotate -35,0,20`, `sch export svg --exclude-drawing-sheet`, `pcb drc --severity-error`, `sch erc --severity-error`
2. Licence point for the release: every EasyEDA API reply carries a `license` field (copyright JLCEDA/EasyEDA; it asks that the source is named as "JLCEDA/EasyEDA Official Library" with links to https://lceda.cn/ and https://easyeda.com, and that the notice stays). Kelvin writes the source into a hidden `Source` field of every imported symbol, and the recorded test replies keep the notice. Whether recorded replies may stay in a GPL repository is a decision for the owner.
3. `cargo xtask kicad-cli-check` on this branch: "1 places name the kicad-cli program outside xtask/src/kicad_cli.rs": `xtask/fixtures/savecopy/savecopy-oracle.cmd:31`, from commit e1ab24016 on `v02`. Not a file of this lane.
4. Seen, not changed (outside this lane): the chooser's footprint preview fits the footprint with its texts (`crates/render/src/library.rs` `preview_of`, `footprint_bbox(.., true)`). KiCad's `FOOTPRINT_PREVIEW_PANEL::fitToCurrentFootprint` fits without texts unless the footprint holds only text. With long footprint names (most LCSC ones) the part is drawn very small in the symbol chooser's footprint well.

## The user's task (design-bar section 5)

Who: a hobbyist or engineer who picked a part on LCSC or JLCPCB and wants it on the schematic or board now. How often: several times in each new design. Shortest path: open the symbol or footprint chooser (the key they already press to place a part), paste the number, press Enter, press Enter again to place. No new dialog, no new menu. A name instead of a number gets one row "Search LCSC for ..." below the library hits; nothing goes to the network before the user presses it.

## What works

Engine (`crates/engine/src/parts`), CLI (`kelvin lib import`, `lib search`, `lib create-part`), and rows in the symbol and footprint choosers (`crates/app/src/shell/chooser_online.rs`).

- Import writes `libs/kelvin-parts.kicad_sym`, `libs/kelvin-parts.pretty`, `libs/kelvin-parts.3dshapes`, and one row in each project library table. Fields LCSC, MPN, Manufacturer, Package, Source. Replies are cached; offline with no cache entry it names the part and the recovery and writes nothing.
- Search lists number, MPN, package, stock, price. Listings of the brand "JLCPCB Assembly" are left out: they have no drawing.
- create-part draws a symbol (pins by function, supply top, ground bottom, unconnected hidden) and an IPC-7351B footprint (chip, SOIC, SOT, QFP, QFN, BGA).

### Changes to the source drawing (an import is not a straight conversion)

Courtyard added around pads, body and silk. Silk clipped off pads. A pin 1 dot added where the source marks pin 1 only under the body. The source's small pin 1 dot inside a chip symbol removed. Hidden fields stacked below the symbol. Fabrication reference sized and turned to fit the body. All-lowercase ground names (`vss`) in capitals. `℃ ℉ Ω 、 ， （ ）` replaced in descriptions, because KiCad's stroke font does not draw some of them.

## Evidence

Tests, on the PC, after the merge of `v02` at 33484f650 (commit 88701e816):

| Command | Result |
| --- | --- |
| `cargo test -p kelvin-engine --lib -- parts::` | 13 passed, 0 failed (recorded replies for C25804, C529356, C165948, C20917, C2286; network forbidden) |
| `cargo test -p kelvin-app chooser` | 21 passed, 0 failed, 2 ignored |
| `cargo test -p kelvin-cli` | 25 passed, 0 failed |
| `cargo xtask comments` | 0 forbidden in 0 files |
| `cargo check --workspace --all-targets` | exit 0 |

Real network, empty cache, `KELVIN_OFFLINE` unset, `kelvin lib import <n> --project <dir>`, PC, debug build:

| Number | First run | Second run |
| --- | --- | --- |
| C25804 | 1751 ms | 1082 ms |
| C529356 | 1062 ms | 1353 ms |
| C165948 | 1011 ms | 1267 ms |
| C20917 | 1045 ms | 906 ms |
| C2286 | 844 ms | 948 ms |

All "symbol checker: 0 messages; footprint checker: 0 messages", all with a 3D model. `lib search AMS1117-3.3` 654 ms (5 of 70 parts shown). Two cached parts again, offline: 380 ms. An uncached number offline: exit 2, "network access is off and the drawing of C999999999 is not in the part cache; connect, then try again". The same online, and the drawingless C9900171795: exit 2, "LCSC has no drawing for ...; check the number, or search by name for another listing".

Hard parts, real network (all 0 messages from both checkers; all with a 3D model except C469454):

| Number | Part | Pins, units | Time |
| --- | --- | --- | --- |
| C1521698 | XC7A35T-1FTG256C, BGA | 256, 1 | 9793 ms |
| C129442 | STM32H743IIK6, BGA | 201, 2 | 3769 ms |
| C2683482 | LM358D | 8, 2 | 1654 ms |
| C7426 | NE5532DR | 8, 2 | 823 ms |
| C2913202 | ESP32-S3-WROOM-1-N16R8 | 41, 1 | 1270 ms |
| C83916 | tactile switch | 4, 1 | 774 ms |
| C8678 | SS34 diode | 2, 1 | 798 ms |
| C32346 | 32 kHz crystal | 2, 1 | 2582 ms |
| C14663 | 100 nF capacitor | 2, 1 | 1019 ms |
| C96493 | through-hole buzzer | 2, 1 | 2834 ms |
| C5149201 | SK6812MINI-E, reverse-mount LED with a board cutout | 4, 1 | 3704 ms |
| C469454 | 4-terminal shunt, no 3D model in the source | 4, 1 | not timed |

Their symbol and footprint SVGs from `kicad-cli` were opened and judged. C469454 imports without a model and says "the part has no 3D model in the EasyEDA library".

On a board (item 5 of the lane): a new project, `kelvin lib import` of the five parts, then `kelvin mcp` calls `board_add_rectangle`, `board_place_footprint` ×5, `symbol_place` ×5, `save` (no error reply). `kicad-cli pcb drc --severity-error`: "Found 0 violations", "Found 0 unconnected items". `sch erc --severity-error`: 80 violations, all from unwired pins (72 pin_not_connected, which is every pin, 7 power_pin_not_driven, 1 pin_not_driven). `pcb render` top and perspective: all five 3D models sit on their pads, pin 1 marks of model and silk agree.

In the editors: each of the five parts opened with a temporary scene in the symbol editor and the footprint editor (`--scale 2`, 1440x900); the ten pictures were judged.

create-part: ten specs (NE555DR SOIC, QFN-32 with pad, LQFP-48, AMS1117 SOT-23, chip R, C, L, LED, BGA-256 in two units, a DFN with non-ASCII names). All: 0 checker messages. `kicad-cli sym upgrade --force` and `fp upgrade --force`: no difference except line ends (`diff --strip-trailing-cr` → 0 lines for both, repeated after the last change). SVGs judged.

Datasheet checks:

| Part | Source | Result |
| --- | --- | --- |
| STM32G431CBU6 | ST DS12589 Rev 2, Figure 7 p45, Table 12 pp51-57, Table 93 p172, Figure 47 | all 49 pins match. The LCSC land is 0.85×0.28 at ±3.475, exposed pad 5.5; ST recommends 0.55×0.30, outer 7.30, pad 5.6. At the maximum lead length the heel is 0.05 mm short |
| TYPE-C-31-M-12 | HRO drawing 2020.12.08 | 16 signal names, pad positions, two 0.6 mm holes and shield slots match; LCSC slots are 1.2×2.0 (drill 0.8×1.5), the drawing recommends 0.9 pad, 0.6 hole |
| AO3400A | AOS Rev 3, Dec 2011, p1 | gate alone on one side, pin 1 dot at gate: G=1, S=2, D=3. The datasheet prints no pin numbers |
| KT-0603R | KENTO A.0, 2018-12-06, p2 | 1 anode, 2 cathode; gap 0.7 mm as suggested |
| 0603WAF1002T5E | UNI-ROYAL thick film V.3, 2019-02-12, pp2-4 | 10k 1% 1/10 W 0603, 1.6×0.8, terminal 0.30±0.20 |
| LM358D | IDCHIP LM358D Ver1.1, pin diagram and table p2 | 1 OUT1, 2 -IN1, 3 +IN1 in unit A; 5 +IN2, 6 -IN2, 7 OUT2 in unit B; 4 -VS and 8 +VS drawn on unit A |
| SS34 | source pin data against its own footprint | pin 1 K on pad 1, the silk bar beside it |
| SK6812MINI-E | OPSCO SK6812MINI-E-012 Rev B/2, 2025-11-22, pp4-5 | 1 GND, 2 DIN, 3 VDD, 4 DOUT; pad positions equal the bottom view (the part is mounted upside down through the cutout). Land 1.7×0.8 against 1.8×0.82 recommended; pad inner edges at ±1.85 against the body edge ±1.6, so that copper keeps 0.1 mm from the source's 3.5×3.1 cutout |
| ESP32-S3-WROOM-1-N16R8 | Espressif ESP32-S3-WROOM-1 datasheet v1.8, Figure 3-1 and Table 3-1, pp10-12 | all 41 pin numbers and names match. EN (type I), RXD0 and TXD0 (I/O/T) carry no type in the source and stay unspecified |

## Snapshots judged and faults corrected

Chooser, last pass of 2026-12-04, scenes `parts-offer`, `parts-waiting`, `parts-imported`, `parts-imported-dark`, `parts-imported-footprint`, `parts-imported-3d`, `parts-search`, `parts-search-dark`, `parts-offline`, `parts-offline-dark`: all opened and judged. (`parts-search` needs the reply for "AMS1117-3.3" in the part cache; without it the snapshot shows the offline state.) Corrected: wrapped text that ran out of the row; a column header and divider with no hits; a footprint hit that still offered the import (number added to footprint keywords); a success toast half under the dialog (now a status row in the dialog); a primary button that said "Import" when it would search or retry.

Editors and KiCad renders. Corrected: silk outside the courtyard; SOIC pin 1 marked only under the body; hidden pin numbers on transistor symbols; unfilled op-amp and connector bodies; value text on top of bottom pins; an unconnected pin that unbalanced pin groups; exposed pad on a side; hidden fields printed on top of each other; a stray dot in chip symbols; fabrication reference over the pads of SOT-23; `℃` drawn as a box; `VCC+`/`VCC-` and FPGA `IO_` pins without a type; `vss` in lowercase; search results that could not be imported.

Renders of 2026-12-04, second pass, corrected: the source's hidden pin 1 speck (a 0.06 mm circle, in all five recorded parts) stood on the fabrication layer and pushed the body's reference text off centre; a source silk label ("GND" of C5149201) stuck out of the courtyard; pin numbers were hidden on a 4-terminal shunt.

design-slop audit of the chooser snapshots: corrected a preview note that described an import while an error showed (now "Nothing was written to the project."), a result list that hid how many parts match, and a footprint description that repeated the footprint name. Kept: the symbol preview is light in the dark theme (the chooser draws it in the schematic colour theme, as before this lane).

## Limits

- The source data can be wrong: C1521698 carries a TI DSP datasheet link. Pins with no type in the source and no certain name stay "unspecified", and the import names them.
- A search whose first 50 listings are all "JLCPCB Assembly" shows no part.
- If the 3D model download fails, the part imports without it and says so; to try again use `kelvin lib import <n> --replace` (the chooser does not offer an import of a part that is present).
- Units of a created part are the spec author's choice; a 199-pin unit is drawn as asked.

## Remaining

- Nothing of the lane's five items is open. The limits above and the three points for the orchestrator that need a decision or another lane (licence of recorded replies, the flagged fixture of `kicad-cli-check`, the preview fit) are what is left.
