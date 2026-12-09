# Lane weird: boards KiCad's corpus does not hold

Branch `t3/weird`. Brief: orchestrator thread 51be4910-d1a1-4111-ac00-0935b89705cd (test sub-agent; goal in the user's words: "make a unseen corpus of extremely weird boards that could lead to errors to improve the reliability of kelvin").

## How to run

- Generated cases: `python3 tools/weird/generate.py <out>` (99 cases, seeded).
- Real projects: `python3 tools/weird/fetch.py <out>` (pinned list `tools/weird/projects.tsv`, no scripts run, `.git` removed).
- Compare: `cargo xtask weird <corpus> <work> [filter] [--jobs a,b] [--per-group n] [--resume] [--threads 2,1] [--report]`.
- PC: corpus `C:/kelvin-build/weird/{gen,net}`, work `D:/kelvin/weird-work`, program copies `D:/kelvin/weird-bin`, launcher `C:/kelvin-build/weird/weird-run.sh`; 4 GB job object `C:/kelvin-build/weird/{limit4g.ps1,mem-run.sh}`.

## Generated corpus, first run (before any fix; KiCad 10.0.8 against Kelvin, jobs counted)

| category | equal | differs | crash | hang | refuses | kicad-refuses | kicad-crash |
| --- | --- | --- | --- | --- | --- | --- | --- |
| degenerate | 399 | 10 | 8 | 0 | 0 | 0 | 1 |
| limits | 45 | 1 | 28 | 0 | 0 | 0 | 1 |
| malformed | 361 | 1 | 0 | 0 | 1 | 7 | 27 |
| recursion | 14 | 14 | 7 | 0 | 0 | 0 | 1 |
| total | 819 | 26 | 43 | 0 | 1 | 7 | 30 |

## Fixed

| commit | bug | test |
| --- | --- | --- |
| 444fb7833 | recursive sheet: missing from netlist, ERC and upgrade; drawn in plots | `crates/engine/tests/weird_sheets.rs` |
| 3d70c3a7a | quoted string over a line end accepted; KiCad refuses the file | `crates/engine/tests/weird.rs` |
| 2e76ee14b | via with drill 0: drill file, D-356, plots, fill used 0 | `crates/engine/tests/weird.rs` |
| 44a9c9a58 | gerber job file wrote 0.2 clearance for an old board's net classes (1BitSy) | `crates/engine/tests/weird.rs` |
| 7889a7b3e | nearly straight arc: DRC text gave the wrong length | `crates/engine/tests/weird.rs` |
| d0f4e0294 | bus alias that reaches itself: stack overflow (deviation decided by the orchestrator) | `crates/engine/tests/weird_bus_alias.rs` |
| 3295826a7 | nearly straight arc track: render overflow | render lib tests |
| 9e74bc965 | rules file naming a layer by the board's own name refused | `tests/weird.rs` |
| 35fc741df | board PDF link targets kept their variables | `tests/weird.rs` |
| 7fa45f8e2 | board plot ignored an old board's stored layer visibility | `tests/weird.rs` |
| 2730bf87b | sheet file name that names no file | `tests/weird_sheets.rs` |
| 02a8a04ec, 4e689b5c8 | symbol `extends` cycle stays a root | `tests/weird.rs`, `core/symbol_edit/tests.rs` |
| 650097f10 | plot order after a removed recursive sheet | `tests/weird_sheets.rs` |
| 55594de78 | edge clearance missed with a very wide edge arc | `pcb/drc/tests_clearance.rs` |
| 65a98cba9 | non-UTF-8 byte in a board (deviation) | `jobs/upgrade.rs` |
| 0b88a5b7c | `embedded_fonts` boards saved without the font files | richio and upgrade tests |
| ba282b91e | old project net class lists lost their nets | `tests/weird.rs` |
| a09ba17ef | hatched zone fill: default offset and `zone_defaults` | `tests/weird.rs` |
| 82d7f2a71, then this head | netlist root `Sheetfile` without a project file is relative to the working directory (`MakeRelativeTo` an empty project path); the first fix broke 35 corpus netlists | `tests/weird_sheets.rs`, `xtask netlist-compare` |
| 05f12daf0 | integer overflow panics near the coordinate limits | `tests/weird.rs` |
| a545f242e | old project mask and paste margins not taken into the board | `jobs/upgrade.rs` |
| 2167c2dbe | `pcb upgrade` overwrote board properties with project variables | `jobs/upgrade.rs` |
| 0a06e6f28 | `gr_rect` wider than int32: KiCad's wrapping normalise | `tests/weird.rs` |
| 2ae9a5cab | NPTH pad with no copper took a numbered net | `tests/weird.rs` |
| 2ae9a5cab | `(mirror y)` or `(at)` after a symbol's fields did not turn them | `tests/weird.rs` |
| 2ae9a5cab | Gerber `ProjectId` and job file revision not expanded | `tests/weird.rs` |
| 2ae9a5cab | custom edge-clearance rules saw the edge with its line width (2 errors missed on Twonkie) | `pcb/drc/tests_clearance.rs` |
| 2ae9a5cab | drawing sheet `pngdata` bitmap used the PNG's resolution; KiCad keeps 300 | `drawing_sheet/tests.rs` |
| 2ae9a5cab | library footprint save wrote the stored outline-font cache; KiCad draws it again | `tests/weird.rs` |
| 2ae9a5cab | ERC exclusions are marker items on the screen in KiCad; without them schematic plots, netlists and ERC visited items in another order | `tests/weird.rs` |
| 2ae9a5cab | ERC ignored exclusions written in the old form without sheet paths; KiCad migrates them | `tests/weird.rs` |
| 638608f1d | ERC report: an excluded marker restored at load wins over the newly found one, a text-field exclusion is restored from its child, `CURRENT_DATE`, `CURRENT_TIME_*` and `VCS*` expand | `tests/weird_sheets.rs` |
| b4283c54a | DRC parity netlist repaired duplicate page numbers; KiCad's reader there does not (yellow, Cobra-XP) | `tests/weird_sheets.rs` |
| b2c272b6b | zero-length track on another track: `tracks_crossing` missed (Zynq-SoM) | `pcb/drc/tests_clearance.rs` |
| 1860e7669 | board DRC and plots used a file's stored outline-font glyphs on texts, fields and dimensions; KiCad's loader drops them (project-quiver silk to edge, OpenESC mask bridges with a missing font) | `tests/weird.rs` |
| 521eb7ae6 | schematic plots drew wires and other items in another order: KiCad sorts the ERC exclusion markers with them (synth-modules, LibreVNA, oresat, polarfire, artix, jetson, beaglebone, launch, Neotron) | `tests/weird_sheets.rs` |
| 341339bcf | intersheet references shown: KiCad re-appends the root sheet's global labels in the item tree, and places a missing reference field beside its label (LibreVNA and others drew symbols in another order) | `tests/weird_sheets.rs` |
| ba770ca0c | a global label's reference field is sized with `?` while the sheet loads (page map still empty), and the re-append uses the first top-level screen, not the first page (LibreVNA, plots of sub-sheets) | `tests/weird_sheets.rs` |
| c182773d1 | Windows: plots of sheets named with `:` went into NTFS streams of an empty file (oresat-c3; deviation) | `tests/weird_sheets.rs` |
| 5403ed6e6 | `${CURRENT_DATE}` and the current times stayed literal while a sheet loads, so items drew in another order (Zynq-SoM) | `tests/weird_sheets.rs` |
| 4922b3755 | the current date and time came from UTC; KiCad uses the local clock (found by reading `TITLE_BLOCK::GetCurrentDate`) | `tests/weird_sheets.rs` |
| bbdd01c26 | a tab in mirrored text (circuit_collection, SVG export) and an `Edge.Cuts` shape across the whole coordinate range (DRC) panicked on int overflow; both outputs equal KiCad's | `tests/weird.rs` |

## Results after the fixes

- Limit and degenerate boards (12), against kicad-cli: 109 jobs equal, 5 differ, 0 Kelvin crash, 0 hang, 5 where KiCad crashes or hits the time limit.
- Real projects, first run: 502 cases; 5005 jobs equal, 219 differ, 2 crash, 1 hang (KiCad hits the limit too), 58 KiCad crash, 1 KiCad refuses.
- Real projects, rerun of the 127 differing cases (programs of a545f242e): 980 jobs equal, 103 differ (upgrade 17, fill 4, gerbers 4, ipcd356 2, drc 14, erc 14, pdf 29, svg 19), 0 crash, 0 hang, 34 KiCad crash, 1 KiCad refuses.
- Real projects, same 127 cases with the programs of 4922b3755: 1036 jobs equal, 47 differ, 0 crash, 0 hang, 34 KiCad crash, 1 KiCad refuses (the differences are listed under Open and Judged).
- Real projects, same 127 cases with the programs of 2ae9a5cab: 1005 jobs equal, 78 differ (upgrade 8, fill 1, gerbers 1, drc 11, erc 15, pdf 27, svg 15), 0 crash, 0 hang, 34 KiCad crash, 1 KiCad refuses. 28 differences gone. The 3 that are new (ESP32-PoE and lpddr4 ERC, ButterStick upgrade) differ between two KiCad runs too.

## Thread-count pass (`--threads 2,1`, programs of 4922b3755)

- Real projects, 1221 cases: 22223 jobs equal, 709 differ, 6 crash, 9 hang, 58 KiCad crash, 1 KiCad refuses. Generated corpus: 1635 equal, 64 differ, 4 crash, 7 hang. These totals count the default jobs and the 1 and 2 thread repeats together.
- No difference was traced to the thread count.
  - DRC: SofleKeyboard v1, ButterStick r0.2, LNA915 and GreatFET lily give a different report on each of 4 runs at the default count and at 1 thread; KiCad does the same on all 4 boards. The other boards in the DRC rows were not repeated.
  - PDF (7 rows at each count): the links name the run folder. Upgrade (4 rows): items with random ids. ERC (IWR): differs between runs.
  - Snapshots: the tab title shows the run folder's name (lily). Cobra-XP: runs `threads0` (default count) and `threads1` are pixel-identical; the first run differs from them by at most 19 levels, 150 pixels over 4, not visible side by side. Cause not found. The other snapshot rows were not repeated.
- Crash rows: the two overflow panics are fixed (bbdd01c26). GreatFET wiggler is not a crash: its `wiggler.sch` is a 34-byte stub, and Kelvin refuses it. The Cobra-XP snapshot panic came from an older `kelvin-app.exe`; the current one draws the board.
- Hang rows: `bus_vector_huge`, Cobra-XP DRC (255.8 s by default), Condenser-Soundcard panel and the chip-on-board mezzanine reach the 300 s limit near or at the default count too. Djinn Rev1 and Rev2a DRC pass it only at 1 thread (68 and 75 s by default). Run alone, Rev2a ends at 1 thread after 380.5 s with the same report counts as the default run (911 violations, 38 unconnected, 199 parity); that is 5.7 times the default time, the ratio of ButterStick (9.5 s and 53 s). A debug build that scales with the cores, not a hang.

## Judged: not a Kelvin fault

- ERC (Cobra-XP, PS2-Portable, ESP32-PoE, IWR-AOP, lpddr4, oasis, polarfire) and DRC (1bitsy-rr hole clearance, echoplayer, freedeck, OpenESC mask bridges, chip-on-board panel, 1.5V_switcher_test): KiCad differs between its own runs on the same files, or the entries are one or two on such a file. The ERC group is not proven entry by entry.
- LuxDMX pin order: KiCad creates missing pins from a `std::set<SCH_PIN*>`, so the order is by memory address.
- marzipan, Djinn Rev1 and Rev2a, uCM4, Ghoul, ButterStick, Lily58, iCE40 upgrades: same lines in another order; items with random ids.
- launch PDFs: the datasheet links name the run folder, which differs between the two programs.
- rmap plots after midnight: the harness reuses KiCad's earlier output, so its `CURRENT_DATE` is older.
- oresat-c3 sheets named `OSD3358: ...` on Windows: the deviation of `docs/deviations.md`.

## Open

- IDE-Flex: one TrueType glyph curve of the render cache differs by up to 0.2 um (Comic Sans MS bold italic); fill, gerbers, PDF and SVG show the same glyph.
- Zynq-SoM root sheet (SVG, PDF): its two images draw in the other order. The reduced case that `${CURRENT_DATE}` caused is fixed; the whole sheet still differs.
- Neotron-Pico IO Expander (SVG, PDF): items draw in another order; every item type is shuffled, so one item's box or re-append differs. Not reduced yet.
- oresat-adcs PDF: one intersheet reference link box is narrower than KiCad's.
- ESP32-PoE schematic PDF: outline (bookmark) objects differ in 4 places.
- 1BitSy, ESP32-PoE and marzipan board PDF: the bookmark box of a footprint leaves out the value text where the old board's visibility hides values; KiCad serves a box cached before it applies that setting.
- KiTherm schematic PDF: `/Ascent` of an embedded font, 777.832 against 778.809.
- `limits/bus_vector_huge`: both programs hit the 300 s limit.
- 4 GB job-object runs on the heavy boards (jetson, vme-wren, lpddr4, artix, polarfire): not run; the orchestrator asked for the final head after the thread pass.
- Cobra-XP snapshot: the first run differs faintly from the repeats (see the thread-count section); cause not found.

## KiCad fails where Kelvin does not (no change)

Most malformed boards on `pcb upgrade` end KiCad with an access violation (Kelvin refuses with exit 3); deeply nested project JSON overflows KiCad's stack; a zone with hatch gap 0 hangs KiCad; DRC of the 1BitSy and ESP32-PoE boards ends KiCad.

## Real projects (source, pinned commit, licence)

No file from a project is a test fixture; every fixture is written by hand.

| name | url | commit | licence |
| --- | --- | --- | --- |
| LibreVNA | https://github.com/jankae/LibreVNA | e21e2fe218b7cc61dca85f3897a945711118389d | GPL-3.0 |
| launch | https://github.com/system76/launch | 04dc963adad49b6c8c81e77382fb644e48d4f98b | GPL-3.0 |
| keyboards | https://github.com/tzarc/keyboards | 21dd586153f70b0247c3c38f8a8070891e49041d | CERN-OHL-S-2.0 |
| yellow | https://github.com/NabuCasa/yellow | c3d51b80e40ea01e34ef65c7d0aecc16a37980d4 | unclassified |
| Twonkie | https://github.com/dojoe/Twonkie | 64a9e85c5df983bccf23925ed278b657612f3767 | none |
| echoplayer | https://github.com/amachronic/echoplayer | 50f31a141c4c171ea014890c1445da6ae1125143 | CERN-OHL-S-2.0 |
| OpenESC-20x20 | https://github.com/OpenDrone-hw/OpenESC-20x20 | 2fa6e936d45ab49b9333e130092d8dda491d3a0e | CERN-OHL-S-2.0 |
| reDIP-SID | https://github.com/daglem/reDIP-SID | 56608673b3a4e4f637afc026dca07ebdbf7d0769 | unclassified |
| OpenHT-hw | https://github.com/M17-Project/OpenHT-hw | fc64f27dc01f68e112504706f0b8fdf833a6c469 | unclassified |
| sdi-mipi-bridge-hw | https://github.com/antmicro/sdi-mipi-bridge-hw | 0d08a865eba70ac02bfe16601bbf6d719d5c9d41 | Apache-2.0 |
| polarfire-som | https://github.com/antmicro/polarfire-som | 1c787f6b8bb91cfc65c87a11866b2d13cb3f11a0 | Apache-2.0 |
| jetson-orin-baseboard | https://github.com/antmicro/jetson-orin-baseboard | 34f0e7f5fbca441191e20ed55d93cf8614e12bed | Apache-2.0 |
| lpddr4-test-board | https://github.com/antmicro/lpddr4-test-board | 5c8b5d3c27d6f3e802dc2d9022a1b1e87b725e5b | Apache-2.0 |
| artix-dc-scm | https://github.com/antmicro/artix-dc-scm | b9856f78179fce0739a4955dd4ed5f912619efe6 | Apache-2.0 |
| jetson-nano-baseboard | https://github.com/antmicro/jetson-nano-baseboard | d8d0b2d71ab4cc4bcdb204a09f78be40d4c8cda3 | Apache-2.0 |
| beaglebone-ai | https://github.com/beagleboard/beaglebone-ai | 819b6268c33ed85f1030205eea24a68261d30681 | CC-BY-4.0 |
| beagleplay | https://github.com/beagleboard/beagleplay | 7a59a98ae27dc4fd9e2bd8975ff90cdb44a366ea | CC-BY-4.0 |
| hackrf | https://github.com/greatscottgadgets/hackrf | 6166455ade2685559d2472e8ec8e178f5279bd14 | GPL-2.0 |
| cynthion-hardware | https://github.com/greatscottgadgets/cynthion-hardware | babfb2332e1cb94ea850381e27483d200ad8a1c9 | CERN-OHL-P-2.0 |
| greatfet-hardware | https://github.com/greatscottgadgets/greatfet-hardware | ecd3ca18efa2ec5a096f27ce671451b87aceff6e | BSD-3-Clause |
| ubertooth | https://github.com/greatscottgadgets/ubertooth | d6d7cc60526bd7e1109a8aa725369d5c74d16507 | GPL-2.0 |
| glasgow | https://github.com/GlasgowEmbedded/glasgow | f18dfa285658c4acc26cb5654ca1e2015a45a857 | 0BSD |
| orangecrab-hardware | https://github.com/orangecrab-fpga/orangecrab-hardware | c511d569fe2af39467041f888bc231020f40c6ac | unclassified |
| ulx3s | https://github.com/emard/ulx3s | 6a92cec6b177191c5b0f80e260013a1f8ec147dd | unclassified |
| ESP32-POE | https://github.com/OLIMEX/ESP32-POE | deb38a377d50eadb04ddc7118a17a5ae58b1ee53 | Apache-2.0 |
| iCE40HX8K-EVB | https://github.com/OLIMEX/iCE40HX8K-EVB | dba688dedb3ae08d05e81a0f56a847f155622d21 | Apache-2.0 |
| oresat-c3-hardware | https://github.com/oresat/oresat-c3-hardware | 738a430a2270f489b3ff0aad043578f60fcf075e | unclassified |
| oresat-gps-hardware | https://github.com/oresat/oresat-gps-hardware | 83b3ee21bde482f4e08fe5f95b72553dfa3021bf | CERN-OHL-S-2.0 |
| oresat-adcs-hardware | https://github.com/oresat/oresat-adcs-hardware | 07febe977d3965adc3d9214d350480048879b9fa | GPL-2.0 |
| eps-re-hardware | https://github.com/spacelab-ufsc/eps-re-hardware | be3ac02ad92a16b257f2bf8079e313b671dcccfb | CERN-OHL-S-2.0 |
| crkbd | https://github.com/foostan/crkbd | 1747b2623b018a7b5acc6d1f7e316debad96a727 | CC-BY-4.0 |
| SofleKeyboard | https://github.com/josefadamcik/SofleKeyboard | fb294f7c58d0f91c379a9ef339159d4d056643e9 | unclassified |
| Sweep | https://github.com/davidphilipbarr/Sweep | 8ba72a256d627567660ecc0b6f51bb18fa8badb5 | unclassified |
| Lily58 | https://github.com/kata0510/Lily58 | 58c649797c185b7b32b9928d4546665153cfacfd | unclassified |
| atlas | https://github.com/mwlaboratories/atlas | 6aa9c463074bd0ca386232e9fecb6f93631d1d14 | none |
| splinter-keyboard | https://github.com/andornaut/splinter-keyboard | ed42bc8026a508ba2f77dcd636febf489f11cb12 | MIT |
| Cobra-XP | https://github.com/ceteras/Cobra-XP | 12c035e9556cd1ba115d8ad2b77deb7ec17b5f12 | MIT |
| Xbox-Portable | https://github.com/Redherring32/Xbox-Portable | 98fa648cd3920bcb86cc607012d769bcadd6878e | unclassified |
| PS2-Portable | https://github.com/tschicki/PS2-Portable | 2a43d60faa2718243f318f83670b3f73d956d99d | MIT |
| fly2040 | https://github.com/floxcap/fly2040 | efd34028a29b96322d9d85ffb3281dea2220937e | MIT |
| OpenBikeComputer | https://github.com/timohueser/OpenBikeComputer | 07b548f9984846d9e3b8c7b977bf49966701798b | GPL-3.0 |
| KiLeidoscope | https://github.com/nvrooijen/KiLeidoscope | 782ae2cb80f754dbcc898e8588fcdee7e2bd7773 | GPL-3.0 |
| circuit_collection | https://github.com/Spargel125/circuit_collection | d4510492151c22da6e2356dea3282a0556f2da25 | GPL-3.0 |
| Artemis_2024 | https://github.com/MUNAKATA-EPC/Artemis_2024 | 2aebddd6a499289fb7b0fd54dc66cea481268355 | none |
| comfospot50 | https://github.com/cornim/comfospot50 | ae34a0c6021febff3f7f6e433f2081b364ce96c7 | GPL-3.0 |
| LED-LIGHT-USB | https://github.com/TheBadZhang/LED-LIGHT-USB | 80b1d8b577241889bf8717adbeb0899dba477d69 | none |
| N32_Project | https://github.com/BrookDawn/N32_Project | ffef9cc69c5f5b5b62d863427942b7db98a0e18f | none |
| hex-single-motor-mini-drive | https://github.com/csiz/hex-single-motor-mini-drive | 410e29b26036e0d8fe1850fe24d4fac6e610774f | MIT |
| OpenDeck | https://github.com/shanteacontrols/OpenDeck | 4708651d53f77460529ac940f876c2de02a58dc1 | Apache-2.0 |
| Kawaii | https://github.com/mackieks/Kawaii | 41c68e6e6c1b366b2f056d4b9bfcda0eac79d4dd | unclassified |
| flipper-addons | https://github.com/ElectronicCats/flipper-addons | b103a9dc110896738db0bbc5e89c400c44f24d10 | unclassified |
| rmap | https://github.com/r-map/rmap | f360b3adecf942d8c430dc774b4da7737b200ae0 | none |
| Poseidon | https://github.com/CIDCO-dev/Poseidon | 8b498a2d071368641efeb5cc724b7fef30304263 | MIT |
| fpga_samples | https://github.com/ciniml/fpga_samples | da5515120f5c03275499cce9913432a4f840bd87 | BSL-1.0 |
| Smartphone-GNSS-Booster | https://github.com/taroz/Smartphone-GNSS-Booster | ec9da30ba198a847f7cb373c9e489bc4fc7350b3 | MIT |
| chip-on-board-wire-bonded-pcbs | https://github.com/wafer-space/chip-on-board-wire-bonded-pcbs | 8572b309f1fed3c847581968b0dd383083680082 | Apache-2.0 |
| fridge-temp-monitor | https://github.com/shunakiyama/fridge-temp-monitor | 63aee1e09a6d6ee65cef4a38553361dd2ba08ebb | none |
| Hyperdrift | https://github.com/combs/Hyperdrift | 965434e9b51224ca1ae87ba8ce5f71a359fe478a | none |
| freedeck-hardware | https://github.com/FreeYourStream/freedeck-hardware | 9386cc6932c9bebc178921429c305d5c61b9d8db | unclassified |
| project-quiver | https://github.com/Arrow-air/project-quiver | 7b36f70cf047da7300f0f821584ecedf1129a14e | CERN-OHL-S-2.0 |
| synth-modules | https://github.com/stash-s/synth-modules | 1cb9ee8a83b085471935c4dc5b12b25c83f0567f | CC0-1.0 |
| Condenser-Soundcard | https://github.com/t0mka14/Condenser-Soundcard | 428945cd84f223fe91501e9be02063179501d75e | none |
| Zynq-SoM | https://github.com/pinguz97/Zynq-SoM | ad96951a225fbf9f263b555ef070a536b09ff710 | CERN-OHL-S-2.0 |
| ucm4 | https://github.com/v3l0c1r4pt0r/ucm4 | 89e54ad828bee31be3e238a52130e9f1f85247aa | CC-BY-4.0 |
| hawk | https://github.com/Ryzee119/hawk | 5ab6f63b280425edd9ee121f5b5520dd8e891990 | MIT |
| firestarter | https://github.com/hstarmans/firestarter | 5e89fabaec5cd0ea9dbd3316e65c0c6672ef5409 | unclassified |
| IWR-AOP-MODULE | https://github.com/l3wi/IWR-AOP-MODULE | 3f1320a41ed3c4f1ecab95f34f904d517462044c | MIT |
| KiTherm | https://github.com/samerps/KiTherm | f8fff659f1d5be57b2fb1baffb87300517454b33 | GPL-3.0 |
| qsbc | https://github.com/qfreiman/qsbc | f59a2f51c3891f7e22a0ab411c635137707db707 | GPL-3.0 |
| minuet | https://github.com/brown-studios/minuet | a09795d386b48df0faeb5b62d259e38b73e0ec7a | MIT |
| oasis | https://github.com/justbuchanan/oasis | 1e580d4aa1d3c2369c3068c8b63fa98c7c0cd96a | Apache-2.0 |
| Clavier | https://github.com/lsartory/Clavier | dbef00bbb8a9bff171d2a72315ee102eec42e3fd | unclassified |
| LuxDMX | https://github.com/tombueng/LuxDMX | d6652677aaad9d3580e8f2d581b799927b68566b | Apache-2.0 |
| DCDC | https://github.com/Rootthecause/DCDC | 2b7c0f10aae6355a32ebf0392665351eb6bd5704 | CERN-OHL-W-2.0 |
| caw-bms | https://github.com/noxrick91/caw-bms | 0f6823ae5684f26098fb5b3a03b6b773b12299c3 | GPL-3.0 |
| 8088_bios | https://github.com/skiselev/8088_bios | ce2ac99f7622853ade69ae26fdf27fe3c27a9a5d | GPL-3.0 |
| 1BitSy | https://github.com/esden/1BitSy | cdca358e96ad920550477bebc7b803fdda79059b | none |
| butterstick-hardware | https://github.com/butterstick-fpga/butterstick-hardware | 0694ddfa9824a07f0c6c6981186e45f80187659c | unclassified |
| ice40-playground | https://github.com/smunaut/ice40-playground | d2fa0050129c14a7fc42f64f115366f6f2a51669 | unclassified |
| SparkFun_RTK_EVK | https://github.com/sparkfun/SparkFun_RTK_EVK | 5704e26d9ca373bed4e0504b0571e29be5153b1c | unclassified |
| Neotron-Pico | https://github.com/Neotron-Compute/Neotron-Pico | f078d9977104968c83bb603bdcde0fd8731324a7 | none |
| basic-ecp5-pcb | https://github.com/mattvenn/basic-ecp5-pcb | f5ee05d1fba1e30c2f734951bcccd744ad7db93e | CC0-1.0 |
| mnt-reform | https://source.mnt.re/reform/reform | 73c561875a542665881ee8266c7242f327388084 | CERN-OHL-S-2.0 |
| cosmic-pi | https://gitlab.com/ohwr/project/cosmic-pi | b9774caa3ab5f4056659115719d766a9f4874a43 | unclassified |
| timex3 | https://gitlab.com/ohwr/project/timex3 | 68878a4c8d9e2e524951a895af9826fd761d8888 | unclassified |
| acubesat-eps | https://gitlab.com/acubesat/eps/eps-pcb | dd1bc993b2d9abb8264fcb0800796b8034ef7575 | unclassified |
| kicad-templates | https://gitlab.com/kicad/libraries/kicad-templates | 3ed4538b0f965d821df63a5fffc4441e723cfe7f | CC-BY-SA-4.0 |
| ki76 | https://gitlab.com/spectaire/ki76 | 2c61a5bddfedfc9de316ec383b2203e898d8db67 | unclassified |
