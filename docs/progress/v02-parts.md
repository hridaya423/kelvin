# v0.2 lane `parts`

State: the findings of the critic review (`~/kelvin-build/critic/parts.md`) are fixed; each outcome is below. Branch `lane/parts`, worktree `kelvin-wt/parts`, builds on the PC through `~/kelvin-build/pc-sh parts`. `v02` is merged three times: aefd9d2d1, 0c2b439a7 after the `ax` merge, and 43ed44d0c after the `ship` merge (conflicts in `crates/cli/src/main.rs`, which now holds both `lib` and `plugin`, and `crates/cli/tests/mcp.rs`; the part writes use `atomic_file::write`, 2afc7e67c).

## For the orchestrator

1. History. `lane/parts` still holds the ten recorded EasyEDA and JLCPCB replies in its history (added in 06c4833b4, deleted in 5c15a6222). The licence decision says that none is in the repository. `lane/parts-clean` has the same tree with those files taken out of every commit since `v02`. Merge that branch, or squash.
2. `cargo test -p kelvin-cli --test mcp` did not pass after the `ax` merge (old tools without `--full-tools`, `structuredContent` gone). Both `v02` and this lane fixed it; the merge keeps this lane's form, which also serves the part test on the default tools.
3. `cargo test -p kelvin-engine --lib -- ax::` on Windows: `a_box_reports_no_dangling_end_that_its_cut_makes` and `a_track_beside_the_box_keeps_the_violation_its_marker_puts_inside` fail with os error 32 when tests run in parallel (they copy the jetson board to one scratch path). With `--test-threads=1` all 16 `ax::` tests pass. The tests belong to `ax` and are not changed.
4. `sh C:/kelvin-build/user-files-check` now prints "user KiCad settings files unchanged: 2026-11-20 01:23:13 2026-11-24 22:24:35". Every `kicad-cli` call of this round went through `C:/kelvin-build/kcli` on copies under `D:/kelvin/build/tmp-v02-parts`: `pcb drc --severity-all`, `pcb render`, `pcb export svg`, `sch erc --severity-all`, `sym upgrade --force`, `fp upgrade --force`.
5. Disk. `pc-sh` refused one build at 12:01 on 2026-12-04 (drive D 24975 MB free of the 25000 MB floor); a minute later 28862 MB were free. This lane holds 5.9 GB in `target-v02-parts` and 0.3 GB of scratch there.

## The user's task (design-bar section 5)

Who: a hobbyist or engineer who picked a part on LCSC or JLCPCB and wants it on the schematic or board now. How often: several times in each new design. Shortest path: open the symbol or footprint chooser (the key they already press to place a part), paste the number, press Enter, press Enter again to place. No new dialog, no new menu. A name instead of a number gets one row "Search LCSC for ..." below the library hits; nothing goes to the network before the user presses it.

## What works

Engine (`crates/engine/src/parts`), CLI (`kelvin lib import`, `lib search`, `lib create-part`), the engine query `part.search` and command `part.import`, and rows in the symbol and footprint choosers (`crates/app/src/shell/chooser_online.rs`).

- Import writes `libs/kelvin-parts.kicad_sym`, `libs/kelvin-parts.pretty`, `libs/kelvin-parts.3dshapes`, and one row in each project library table. Fields LCSC, MPN, Manufacturer, Package, Source (hidden).
- Search lists number, MPN, package, stock, price, the asked part first.
- create-part draws a symbol and an IPC-7351B footprint (chip, SOIC, SOT, QFP, QFN, BGA), with `thermal_vias` for packages with an exposed pad.

## Critic findings

Evidence commands ran on the PC with the CLI of this branch; "repro" is the critic's own case.

| Finding | Outcome | Evidence |
| --- | --- | --- |
| B1 model overwrite | Fixed. A model file is `<title>_<8 hex of its SHA-256>.step`; a write never replaces a file with other bytes. | Crafted cache C999001 (the capacitor with the RP2040 model and another package): `C0402_..._0ca13e03.step` sha1 46279e4a0b4989d81d845e6e1c3ccebf03cc4600 is unchanged, `..._f95e764f.step` is ed787099c04125f4a7d238dfa2bac0a8f705e107, each footprint names its own. Test `a_model_never_replaces_another_parts_model`. |
| I1 lead outlines as keep-outs | Fixed. Every rule area on a non-copper layer is dropped. | 12 imported footprints: 0 zones. `kicad-cli pcb drc --severity-all`: no `lib_footprint_mismatch`. |
| I2 pin types, RP2040 ERC | Fixed. A part that KiCad's stock symbols hold takes each pin's type from there; else types are inferred and the note lists every inferred pin. A stock supply pin that is stacked as passive stays a supply input. | RP2040: "57 pin types are taken from KiCad's stock symbol MCU_RaspberryPi:RP2040". ERC with U1 imported (VREG_VOUT 45 to DVDD 23 and 50) beside U2 stock (45 to 23): no message on a DVDD or VREG_VOUT pin of U1. U1 has separate IOVDD pins where the stock symbol stacks them, so each unwired one is listed. |
| I3 orientation | Fixed. Each footprint is turned by quarter turns to KiCad's zero orientation. A through-hole footprint is anchored at pin 1; a surface-mount one keeps the source's origin, moved onto the pad centre when it is within 0.05 mm of it. | Pad 1: SOIC-14 (-2.619, -3.81), SOIC-8 (-2.6, -1.905), SOT-23 (-1.0, -0.95), SOT-25-5 (-1.3, -0.95), LQFP-100 (-7.55, -6.0), LQFN-56 (-3.425, -2.6), 0402/0603 pad 1 left. Top and perspective renders judged: every silk dot and model dot agree. |
| I4 retry for a missing model | Fixed. The next import attaches the model to the footprint that is kept. | Offline import: "3D model none"; online import of the same number: "the 3D model is added to the footprint that is already in the library", the footprint names it. |
| I5 corrupt cache entry | Fixed. A cached reply that does not parse is fetched again (once); offline the error names `--refresh`. The app's "Try again" uses the same fetcher. | Cache cut at 5000 bytes: offline exit 2 "...; run `kelvin lib import C1525 --refresh` to fetch it again"; online import succeeds, the entry is 13482 bytes as before (run before the `ax` merge; a later run met HTTP 403 at this step, kept the cut entry and said so). |
| I6 files left behind, long names | Fixed. Names are cut at 120 bytes with the LCSC number kept, device names are changed, all writes are planned first and applied atomically, and a failure restores what was there. | C999002 (package of 300+ characters with `../../`, model `../../CON`): exit 0, files only in `libs`, `_.._CON_0ca13e03.step`. `fp-lib-table` made a directory: exit 3, tree unchanged ("nothing left behind", run before the `ax` merge). Test `long_and_device_names_make_files_and_a_failed_write_leaves_none` on the final head. |
| I7 search ranking | Fixed. Exact number or MPN first, then prefix, then stock. Listings without a drawing are not counted. `next:` names a part only when it is the asked one. | `lib search STM32F103VET6`: "showing 5 of 5", C8308 first, "next: kelvin lib import C8308". A keyword search says that no part number is exactly the query. |
| I8 agent commands | Fixed. `part.search` and `part.import` are in the engine's registries, so `search`, `query` and `edit` of the merged facade reach them (`part_search`, `part_import` with `--full-tools`). One import per transaction; the files are written when the change is applied, a preview writes nothing, undo does not delete library files. | Default surface: `search` "LCSC part" lists `part.import` and `part.search`; `query part.search`, `edit` with `part.import` C51118, `query library.search`, `edit` `symbol.place` and `save` give no error reply and the symbol is on the sheet. Test `an_agent_imports_a_part_and_the_open_project_sees_it`. |
| I9 recorded replies, logo | Fixed. The recorded replies are deleted; `fixtures/` holds hand-written files for eight invented parts (C900001 to C900008) and `search.json`, with only the fields the parser reads. The source's logo is removed when it is a group of thin solids of its own; a first version missed it because the real STEP files are not UTF-8. | Removed from the models of C529356, C165948, C20917, C51118, C2765186, C5605 (renders judged). Fused into the single body solid, therefore kept: C2040 (RP2040) and C8308 (STM32F103VET6). |
| m1 coordinate noise | Fixed: 5 um grid within 0.6 um, else 0.1 um, trimmed pads too. | pad positions above. |
| m2 paste on exposed pads | Fixed: windows as `create-part` draws them. | RP2040: "the paste of the exposed pad 57 is split into windows". |
| m3 thermal vias | Fixed: `package.thermal_vias: [columns, rows, drill]`, name suffix `_ThermalVias`. | `create-part --help` lists it; test `thermal_vias_join...`. |
| m4 hole clearance | Fixed: SMD pads within 0.25 mm of a hole are shortened, at most 45 %, with a note; what cannot be is named. | C2765186: "pads A1B12, A4B9, B1A12, B4A9 are shortened"; DRC 0 violations. |
| m5 `through_hole` on SMD connectors | Fixed: shield tabs of a mostly-SMD part are mechanical pads, so the attribute is `smd`. | both USB-C footprints: `(attr smd)`. |
| m6 missing folder message | Fixed. | "... does not exist; name a folder that holds a KiCad project (.kicad_pro)", exit 3. |
| m7 JSON size | Fixed: one supply record, one price. | `lib search STM32F103VET6 --json` 3081 bytes (critic: 5675). |
| m8 cut STEP accepted | Fixed: the end marker is required. | test `a_model_that_was_missing_is_added_by_the_next_import` (half a file: note "cut off", no model). |
| m9 empty query | Fixed. | "name what to search for", exit 3. |
| m10 `、` and double "Try again" | Fixed. | snapshots `parts-search`, `parts-offline` judged. |
| m11 model with another pin count | Fixed: a note. | C2765186: "the 3D model is titled for 6 pins and the footprint has 14". |
| m12 files over 1,000 lines | Accepted as the critic did: new code is in `chooser_online.rs`. | |
| Preview fits texts (decision 9) | Fixed: port of `FOOTPRINT::TextOnly`; the margin (0.7) was KiCad's already. A long value text can run out of the well, as in KiCad. | snapshots `parts-imported-footprint`, `parts-imported` judged. |
| `kicad-cli-check` | Fixed: `savecopy-oracle.cmd` sets the stock data folder without naming the program. | "kicad-cli-check: 0 places name the kicad-cli program outside xtask/src/kicad_cli.rs". |

## Decisions

- Orientation by class. Two pads: pin 1 left. Dual and quad: pin 1 top-left. BGA: A1 top-left. Four-pad crystal: pin 1 bottom-left. Pin headers (a `J` part of a header category): pin 1 top, vertical. Other connectors and switches keep the source's orientation: KiCad draws those part by part. No rule found for a footprint is a note.
- The 3D placement turns and moves with the footprint.
- A stock symbol matches by exact name, KiCad's `x` and `(C-D-E)` patterns, or an ordering suffix of at most 6 characters. It is not used when more than 30 % of the pins contradict it.
- Pin numbers, pad numbers and names come from the source; only types come from the stock symbol.
- The source can state a wrong type (RP2040 SWCLK as output): the stock type now replaces it.

## Evidence

All on the PC, on 2afc7e67c (after the third merge).

| Command | Result |
| --- | --- |
| `cargo check --workspace --all-targets` | exit 0 |
| `cargo test -p kelvin-engine --lib -- parts::` | 26 passed, 0 failed (network forbidden) |
| `cargo test -p kelvin-engine --lib -- ax:: --test-threads=1` | 16 passed, 0 failed |
| `cargo test -p kelvin-cli` | library 34, binary 1, `mcp` 2 passed |
| `cargo test -p kelvin-render --lib -- library` | 2 passed |
| `cargo test -p kelvin-app chooser` | 21 passed, 0 failed, 2 ignored |
| `cargo xtask comments` | 0 forbidden in 0 files |
| `cargo xtask kicad-cli-check` | 0 places name the program |

The network, KiCad and picture runs below were made on the tree before the third merge.

Real network, `KELVIN_OFFLINE` unset, empty cache: C25804, C529356, C165948, C20917, C2286, C51118, C1525, C2040, C2765186, C5605, C7426, C8308 import with 0 symbol-checker and 0 footprint-checker messages, all with a 3D model; an offline re-import exits 0. The 12 placed on a board: `kicad-cli pcb drc --severity-all` 0 violations, 0 unconnected items, 0 footprint errors; Kelvin's DRC 0. `sym upgrade --force` and `fp upgrade --force`: 0 differing lines after line ends. Times were not measured again.

ERC (`--severity-all`) on the RP2040 pair: 103 `pin_not_connected`, 15 `power_pin_not_driven`, 8 `pin_not_driven`, 1 `footprint_link_issues`; apart from U1's five unwired IOVDD pins, U1 and U2 report the same pin numbers; names differ in spelling (SWD and SWDIO, VREG_IN and VREG_VIN, GPIO26_ADC0 and GPIO26/ADC0, QSPI_SS and ~{QSPI_SS}).

Datasheet checks (round 1; this round changes types, orientation and drawings, no pin or pad number):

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

## Snapshots and renders judged

Chooser, 2026-12-04, PC, headless: `parts-offer`, `parts-waiting`, `parts-imported`, `parts-imported-dark`, `parts-imported-footprint`, `parts-imported-3d`, a temporary 3D scene of C529356, `parts-search`, `parts-search-dark`, `parts-offline`, `parts-offline-dark`: all opened and judged (`~/kelvin-build/tmp-parts/shots6`). Corrected after them: the logo note named a solid count that means nothing to a user, and a count of one read "1 pin types are" (the pictures show the old wording; they were not taken again).

`kicad-cli pcb render`, top and perspective, 12 imported parts (`~/kelvin-build/tmp-parts/shots5`): every model sits on its pads. The parts that were imported for round 1 only (BGA, module, cutout LED, shunt and others) were not imported again with this round's drawing rules: `easyeda.com` answered HTTP 403 to all eleven new requests at the end of this round's verification, after a day of runs, and they were not sent again. The ball grid rule is pinned by a unit test (`a_ball_grid_drawn_upside_down_gets_a1_top_left`). `C2683482` (LM358D, two units) and `C7950` from the round 1 cache import offline with 0 checker messages; a board with both has 0 DRC violations in `kicad-cli`.

## Limits

- The source data can be wrong: C1521698 carries a TI DSP datasheet link.
- Connectors other than pin headers, and switches, keep the source's zero orientation.
- Two of the twelve models keep a fused logo (RP2040, STM32F103VET6).
- A search whose first 50 listings are all without a drawing shows no part.
- `easyeda.com` can refuse a client after many requests (HTTP 403 on 2026-12-04, after some dozens of imports in three hours). The import says so, writes nothing and keeps the cache; it does not retry by itself.
- `undo` after `part.import` does not delete the library files.

## Remaining

- Nothing of the critic's findings is open. Points 1 to 3 of "For the orchestrator" need the orchestrator or the `ax` lane. The round 1 parts that are not cached wait for the source to answer again.
