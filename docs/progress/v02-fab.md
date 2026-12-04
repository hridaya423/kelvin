# v0.2 lane `fab`

Branch `lane/fab`, worktree `kelvin-wt/fab`. Builds and runs on the Windows PC through
`~/kelvin-build/pc-sh fab '<command>'` (scratch `D:/kelvin/build/tmp-v02-fab`).

## State

| Item | State |
| --- | --- |
| 1. `kelvin pcb fab` | done |
| 2. `kelvin pcb ibom` | done |
| 3. via stitching | done |
| 4. stackup presets and impedance widths | done |
| 5. fixes from the independent critic (2026-12-04) | done, see "Critic findings" |

## Commands

- `kelvin pcb fab BOARD --preset jlcpcb|pcbway|oshpark [-o DIR] [--no-refill] [--smd-only] [--no-drc]`
  writes `gerbers/`, `<board>-<house>-gerbers.zip`, `-bom.csv`, `-cpl.csv`, `-preflight.png`, `-report.json`.
  Rows read pass, info (a fact, not a check), warn or FAIL; `report.json` counts each under `counts`.
  Exit 0 when no row failed, 5 when the files were written and a row failed.
- `kelvin pcb ibom BOARD [-o FILE.html] [--tracks]` writes one offline HTML file.
- `kelvin pcb stitch BOARD --net NAME [--along edge|zone] [--zone UUID] [--spacing MM] [--offset MM]
  [--via D/d] [-o FILE] [--dry-run]`; engine command `board.stitch_vias`, one undo step.
- `kelvin pcb stackup --list`, `kelvin pcb stackup [BOARD] --preset ID [--planes L,L] [--gap MM] [-o FILE]`;
  engine command `board_stackup.apply_preset`, one undo step.

## Critic findings

| # | Finding | Fix | Test |
| --- | --- | --- | --- |
| 1 | DRC errors only warned, exit 0 | errors FAIL (exit 5), warnings alone warn | `errors_under_the_projects_own_rules_fail_the_preflight` |
| 2 | no edge, hole to hole, pad to track, inner drill checks | figures per house in `Limits`, rules and rows in `fab/house_rules.rs` | `copper_near_the_board_edge_...`, `hole_spacing_tells_vias_from_pads`, `a_pad_beside_a_track_...`, `oshpark_keeps_inner_copper_clear_of_plated_drills` |
| 3 | PCBWay via ring 0.0762 mm | least 0.1016 mm, advised 0.15 mm | `pcbway_rings_follow_its_published_rows` |
| 4 | no limits by layer count and copper weight | `Copper::of` reads the stackup; JLCPCB 1 layer and 2 to 4.5 oz, PCBWay by weight, OSH Park 6 layer drill; row "Copper weight" warns for a weight the house does not offer | `limits_follow_layer_count_and_copper_weight`, `the_rules_split_outer_and_inner_spacing_...` |
| 5 | `pcbway-6` matched no build on the page | 6 layers, 1.6 mm, 1/1 oz, 70 % residual copper: 2116 0.1195 (Dk 4.45), core 0.43 (4.6), 7628 0.175 (4.74), core 0.43, 2116 0.1195; every preset note names its variant | `pcbway_6_is_the_70_percent_residual_copper_variant_of_its_page` |
| 6 | PCBWay and OSH Park BOM and placements differed | the placement file is KiCad's exporter run on the BOM's parts, with the same renamed duplicates | `every_preset_lists_the_same_fitted_parts_in_bom_and_placements` |
| 7 | facts graded pass | level `info`; parts with pads left out of assembly warn | `the_report_counts_facts_apart_from_passes` |
| 8 | stitch overwrote the board in place | `fab::replace_file`: temporary file, sync, rename; used by `pcb stitch` and `pcb stackup` | `saving_replaces_the_board_instead_of_truncating_it` |
| 9 | LCSC fields and grouping drifted from the Toolkit | field list and order of the Toolkit; BOM and iBOM group without regard to case | `part_numbers_are_read_in_the_toolkits_order`, `values_group_without_regard_to_case_but_milli_stays_apart_from_mega` |
| 10 | anode marked as pin 1 | the cathode, or no mark | `a_diode_is_marked_at_its_cathode_or_not_at_all` |
| 11 | two `Staging`, fragile lookahead, iBOM tied to a house | one `fab::Staging`; the matcher checks the lookahead at every position; `plain_gerber_job` | `a_lookahead_may_sit_anywhere_in_a_pattern` |
| 12 | CSV formula injection | a text cell starting `= + - @`, tab or return gets a leading `'`, in the BOM, the JLCPCB placement file and the iBOM export | `a_cell_a_spreadsheet_would_run_is_quoted_as_text`, `a_formula_in_a_value_reaches_the_bom_as_text` |

With the fixes reverted and the tests kept, 18 engine tests and the CLI save test fail; with them, all pass.

Suspected items:

- Nearest via blamed for an unrelated violation: real in the code. A violation that names no via now blames
  the nearest via only within one diameter plus 1 mm; a farther one is blamed only when nothing else is in
  that round. No corpus board hit it (all 24 new violations on RoyalBlue named a via).
- Rounds: no bound before. Now 8; if the eighth round still finds a new violation, every via is taken out and
  `gave_up` is true. The corpus needs 1 or 2. A round costs a zone refill and a full DRC: on jetson the
  refill is 20 s and the first round, run beside the baseline DRC, ends at 65 s (debug), so 8 rounds there
  stay near 9 minutes at worst (estimate).
- jetson iBOM back side, opened in headless Chrome on this Mac, light and dark with pin marks, whole board
  and zoomed: mirrored like the preflight's bottom view, silkscreen reads correctly, marks on pad 1, D1's
  mark beside its silkscreen cathode bar. Ready 140 to 240 ms. 520 parts on the back, 441 with a mark.

## Evidence

### Bytes equal kicad-cli

`each_preset_is_a_set_of_kicad_cli_options` (CLI test): the job of every preset equals the job that
`kicad-cli pcb export gerbers|drill` builds from the preset's argument list. The report of each run lists
those arguments under `kicad_cli_equivalent`.

Oracle run on the PC, 2026-12-04, after the critic fixes: `pic_programmer` and `video`, three houses, with
and without `--check-zones`, each against `kicad-cli` through `C:/kelvin-build/kcli` on a fresh copy.
144 of 152 files are byte-equal (masks: CRLF to LF, `10.0.8-kelvin` to `10.0.8`, dates, as
`xtask/src/fab_export.rs`). All Gerber, drill and job files are equal. The other 8 are the PCBWay and OSH
Park placement CSVs, which now leave out footprints excluded from the BOM (pic_programmer JP1 and P101 to
P106, video W1 to W3); `kicad-cli pcb export pos` has no such option. Kelvin's lines are KiCad's lines in
KiCad's order, and against `kicad-cli` on a copy with those footprints marked DNP all 8 are byte-equal.

### House rules read by KiCad

For each case the board (zones filled, local clearances cleared) and the generated rule text went to
`kicad-cli pcb drc --severity-all --all-track-errors` as `<board>.kicad_dru`; violations that name a "fab"
rule were counted per rule and type, with the smallest actual value, and compared with Kelvin's.

| Case | Rules with violations (count, smallest mm) | Result |
| --- | --- | --- |
| video, JLCPCB and PCBWay | board edge 1, 0.0105 | equal |
| video, OSH Park | board edge 3, 0.0105 | equal |
| pic_programmer OSH Park, jetson JLCPCB and PCBWay | none | equal |
| seeded 4 layer board, JLCPCB | spacing 2 (0.08), pad to track 1 (0.095), edge 1 (0.15), via holes 1 (0.1), pad holes 2 (0.1) | equal |
| the same, JLCPCB with 2 oz outer copper | spacing outer 2, spacing inner 1 (0.08), edge 1, via holes 1, pad holes 2 | equal |
| the same, PCBWay | spacing 3, edge 1, via holes 1, pad holes 2 | equal |
| seeded board on the `oshpark-4` stackup, OSH Park | spacing 3, edge 1, via holes 1, pad holes 1, inner drill 1 (0.24) | equal |

The comparison used a temporary test that wrote the board and rule files; it is not in the tree.

### Runs (debug build on the PC)

- `pcb fab` after the critic fixes (rows pass/info/warn/FAIL): pic_programmer JLCPCB 17/1/3/0, PCBWay
  14/1/3/0, OSH Park 15/1/3/0, exit 0, 3.8 to 5.9 s. video JLCPCB 17/1/2/1, exit 5, 16.0 s: one track
  0.0105 mm from the board edge at (91.437, 56.5255), which `kicad-cli` reports too. jetson JLCPCB 13/2/4/3
  in 65 s and PCBWay 11/2/2/3 in 68 s, exit 5: 0.1 mm drills (two rows) and 3 DRC errors of the project.
  Preflight sheets of video and jetson judged by eye.
- BOM lines and placements: pic_programmer 36 / 56, video 69 / 186, jetson 106 / 870.
- jetson times: plot and preflight without refill and DRC 16.9 s; with refill 43.0 s (kicad-cli gerbers with
  `--check-zones` plus drill: 40.7 s); everything with the DRC beside the plot 58.1 s (74.2 s before).
- Full `pcb fab --no-drc`: pic_programmer 2.2 to 2.8 s, video 4.7 s without refill, 9.3 to 12.1 s with.
- Preflight rings: vias and heat sink pads are held to the via limit, other plated pads to the pad limit; a
  value between the house's least and advised ring warns.

### iBOM

| Board | HTML bytes | Ready after navigation (headless Chrome, this Mac) |
| --- | --- | --- |
| pic_programmer | 73 753 | 38 to 302 ms (302 ms on a cold browser) |
| video | 120 163 | 57 to 124 ms |
| jetson | 694 279 (912 883 with `--tracks`) | 128 to 176 ms |

Generation on the PC (debug): 0.3 s, 1.3 s, 8.7 s. Switching on jetson's fabrication layer: 26 ms.

Search takes references, values, footprints, part numbers and net names; a net name lights the net and
lists the parts on it.

Judged by eye at 1600x1000 and 390x844, light and dark: table, both board views, ref search with
highlight, hover tooltip, row selection, keyboard check marks with progress, net highlight, rotation,
CSV export (content read back in the page). After the critic fixes a value `=HYPERLINK(1)` exports as
`'=HYPERLINK(1)`; the earlier viewer exported it unchanged.

### Via stitching

Candidates lie on the board outline or zone outline moved inward, evenly spaced. A geometric prefilter drops
places without room (two or more layers of the net's pours, clearances, holes, via keepouts, board edge). The
board with the vias is then refilled and checked with the full ported DRC with every error reported; a via
behind a violation that was not there before is removed and the check repeats until none is new.

Runs on copies of KiCad demos, 2026-12-04, checked a second time by `kicad-cli pcb drc --refill-zones
--severity-all` on the board before and after:

| Board, net GND | Places | No room | Removed by DRC | Placed | Kelvin DRC before/after | kicad-cli before/after |
| --- | --- | --- | --- | --- | --- | --- |
| StickHub | 54 | 34 | 0 | 20 (0.5/0.3) | 0 / 0 | 0 / 0 |
| RoyalBlue54L-Feather | 76 | 60 | 3 | 13 (0.8/0.4) | 305 / 305 | 305 / 305 |
| jetson-agx-thor-baseboard | 276 | 124 | 0 | 152 (0.45/0.1) | 1148 / 1148 | 222 / 222 (also with `--all-track-errors`) |

jetson takes 64 to 90 s in the debug build across three runs on the shared PC (two zone refills and two full
DRC runs); StickHub 1.1 to 2 s, RoyalBlue 12 to 24 s. The counts did not change with the critic fixes. The stitched StickHub was plotted with `pcb fab` and its preflight sheet judged by eye: vias inside
both long edges, none on pads or slots.

On jetson `kicad-cli` stops `lib_footprint_issues` at its limit of 199 (the private settings folder has no
library table); no other type is near a limit. The 0.1 mm drill is the board's own GND class.

Tests (`core/stitch_vias.rs`): a two-layer board with a foreign track along one edge; vias keep clear of it,
no violation is added, one undo restores the board byte for byte. A net poured on one layer is refused.

### Stackup presets

`jlcpcb-2`, `jlcpcb-4-7628`, `jlcpcb-4-3313`, `jlcpcb-6-3313`, `jlcpcb-6-7628`, `pcbway-4`, `pcbway-6`,
`oshpark-2`, `oshpark-4`; data and source URLs in `fab/stackup/mod.rs`. Widths come from the ported KiCad
calculators at 1 GHz: microstrip and coupled microstrip synthesis for outer layers, stripline synthesis for
inner ones. Pair widths on inner layers solve for the target with the coupled stripline model on each side
and combine the two as KiCad does for an asymmetric single stripline; the table marks off-centre layers.
The microstrip models leave the solder mask out, so house calculators give slightly narrower outer tracks.
Each of `jlcpcb-4-7628`, `oshpark-4` and `pcbway-6` applied to a copy of `pic_programmer` and exported by
`kicad-cli` gives a job file with the preset's layer count, thicknesses and materials.

OSH Park's page gives one Dk (3.61 at 1 GHz) for FR408HR, used for core and prepreg; its changelog of
2026-01-28 mentions a temporary alternate stackup on some 4 layer orders.

## Limits and the rows they come from

| House, page | Row |
| --- | --- |
| JLCPCB capabilities | "Copper clearance from routed board edges: ≧0.2 mm"; "Via Hole-to-Hole Spacing 0.2mm"; "Pad Hole-to-Hole Spacing 0.45mm"; "Pad to track clearance (1oz) 0.1mm ... Min. 0.09 mm locally for BGA pads" (advised 0.1, least 0.09) |
| JLCPCB capabilities | track and space 2 oz: "2-layer: 0.16; Multilayer: 0.15"; 2.5 / 3.5 / 4.5 oz: 0.2 / 0.25 / 0.3; PTH ring "2 oz: 0.254 mm or above"; "1-layer (NPTH only): 0.3 mm hole size / 0.5 mm via diameter"; "FR4(1-layer): 606 × 510 mm" |
| PCBWay capabilities | "Min Width of Annular Ring 0.15mm(6mil)" (via advised); advanced table #17 outer weld ring, via at 35 um ">=5mil / >=4mil" (least 4 mil, the medium column), via and component at 70 and 105 um; #19 line to board edge, CNC 0.25 / 0.20; #10 hole to hole; #15 outer width and spacing 5/5, 6/7, 8/10 mil |
| OSH Park 2, 4, 6 layer | "Board Edge Keepout 15mil (0.381)"; "5 mil (0.127mm) clearance is recommended between holes" (warn only) |
| OSH Park 4, 6 layer | "Plated Drill to Internal Layer Copper Clearance 10mil (0.254mm)" |
| OSH Park 6 layer | "Minimum Drill Size 8mil (0.2032mm)" |

Fabrication Toolkit, commit 7f627b6be76081b962161b9eb9fe3a326a18c915: `plugins/process.py` lines 469 to 481
(`_get_mpn_from_footprint`: `LCSC` then `JLCPCB`, each with `Part #`, `Part`, `PN`, `P/N`, `Part No.`,
`Part Number`; then `LCSC`, `JLC`, `MPN`, `Mpn`, `mpn`; the first that is not empty), lines 279 to 285
(grouping on footprint, `Value.upper()`, number), `plugins/utils.py` line 48.

## Requirement pages (read 2026-12-03; capabilities and OSH Park pages again 2026-12-04)

JLCPCB
- https://jlcpcb.com/help/article/how-to-generate-gerber-and-drill-files-in-kicad-9 (RS-274X with Protel
  extensions, 4.6, X2, netlist attributes, zone refill; Excellon mm, absolute, decimal, alternate oval
  mode, separate PTH and NPTH; one zip)
- https://jlcpcb.com/help/article/bill-of-materials-for-pcb-assembly
- https://jlcpcb.com/help/article/how-to-generate-the-bom-and-centroid-file-from-kicad (columns `Comment,
  Designator, Footprint, LCSC Part #`; CPL `Designator, Mid X, Mid Y, Layer, Rotation`)
- https://jlcpcb.com/help/article/pick-place-file-for-pcb-assembly
- https://jlcpcb.com/capabilities/pcb-capabilities (limits in `fab/house.rs`)
- https://jlcpcb.com/impedance (stackups)

PCBWay
- https://www.pcbway.com/helpcenter/generate_gerber/How_to_Export_Gerber__BOM__and_Pick_and_Place_Files_in_KiCad_9_0.html
- https://www.pcbway.com/assembly-file-requirements.html
- https://www.pcbway.com/capabilities.html
- https://www.pcbway.com/multi-layer-laminated-structure.html (stackups)

OSH Park
- https://docs.oshpark.com/design-tools/kicad/generating-kicad-gerbers/
- http://docs.oshpark.com/troubleshooting/naming-pattern/
- https://docs.oshpark.com/services/two-layer/ and https://docs.oshpark.com/services/four-layer/ (stackups;
  four layer read again 2026-12-04), https://docs.oshpark.com/services/six-layer/

Rotation corrections: https://github.com/bennymeg/Fabrication-Toolkit `plugins/transformations.csv`,
commit 038cd1ddbe36c1e013aa3b4f284b0326cc4bdb77, Apache-2.0, vendored as `fab/jlc_rotations.csv`.
Origin, offset, bottom-side rotation and the footprint field overrides follow its `process.py`.

## Decisions

- Houses get the engine's ported Gerber and drill jobs; a preset is only a set of job options.
- Absolute origin everywhere. PCBWay's article ticks the auxiliary origin for Gerbers and placement but
  leaves drill absolute, which would misalign a board that sets an auxiliary origin.
- PCBWay: no Protel extensions, no X2, one drill file, routed slots (their article). OSH Park: files renamed
  to their naming pattern, `.gbrjob` left out of the zip because it lists the old names.
- Zones are refilled in memory before plotting and checking (JLCPCB and OSH Park ask for it); `--no-refill`
  turns it off. The board file is not written.
- JLCPCB: BOM and placement list the same parts: not DNP, not excluded from the BOM or from position files,
  with pads. PCBWay and OSH Park: the BOM lists every part with pads that is neither DNP nor excluded from
  the BOM; the placement file is KiCad's exporter run on those parts, so it holds no part the BOM lacks.
  Parts excluded only from position files stay in the BOM and get an info row. A value `DNP` or a `dnp`
  field also counts as DNP, as in Fabrication-Toolkit.
- Part number fields come from the footprint, with the schematic beside the board as a fallback.
- BOM CSV files start with a UTF-8 mark so that `µ` survives Excel; the PCBWay and OSH Park placement CSV is
  KiCad's own and does not.
- The preflight sheet is drawn from the zip's bytes with the engine's ported Gerber reader, so it shows
  what the house receives.
- House rows come from one DRC run with the generated rule text, without the project file and with local pad
  and footprint clearances cleared, so that no project severity, exclusion or override hides a house limit.
  "Design rules" is a second run under the project's own rules, severities and exclusions.
- A plated hole pair counts as via spacing unless both are pads that are not heat sink (thermal via) pads.
- PCBWay publishes no non-plated hole minimum, so it has no row (0.15 mm before had no source).
- Copper weight matches a published weight within 0.25 oz.
- BOM grouping uppercases every letter except `m`, so `1mR` and `1MR` stay two lines (the Toolkit merges
  them).
- The Toolkit's `MPN` fallback applies to the JLCPCB BOM only. jetson has no LCSC fields, so its LCSC column
  now holds maker part numbers and the preflight warns "not of the form C1234".
- The CSV guard also turns a value such as `+5V` into `'+5V`; plain numbers such as `-12.5` stay. The PCBWay
  and OSH Park placement CSV is KiCad's writer and is not guarded.
- iBOM pin 1: KiCad's `Device:D` symbol numbers the cathode 1 (pin 1 "K", pin 2 "A", read from
  `Device.kicad_sym`), so the pin-1 mark of a diode is its cathode. Footprints numbered by letter follow it:
  pad `K` is marked; of exactly `A` and `C`, `C`; `A` beside several cathodes (`K1`, `RK`) gets no mark;
  otherwise `1`, `A1`, `P1`, `PAD1`, then `A`.
- iBOM: own viewer (Canvas2D, gzip data, no library), pin 1 marked on the lit parts, on every part as an
  option.

- Stitching gives up after 8 rounds and places nothing.
- Stitching refuses a net whose zones cover fewer than two copper layers and a spacing under the via
  diameter; no via goes in a pad, of any net. Along the edge it follows the outer outline, not cutouts.
- The DRC engine has an opt-in switch that lifts KiCad's per-code error limits; only stitching uses it.

## Not covered

- No order was placed with a house; their order pages have not seen the files.
- The preflight does not check: JLCPCB's inner via hole to copper, plated hole to copper and via hole to
  track figures, pad to pad spacing, PCBWay's inner isolation ring table, slot widths, hole spacing of slots
  (KiCad checks round drills) or silkscreen line widths. The project's own DRC runs beside it.
- Stitching uses the full DRC; the `ax` lane's region DRC was not in `v02` when this lane ended.
- The stackup widths were not compared with the houses' impedance calculators.

## For the orchestrator

- `C:/kelvin-build/user-files-check` fails on the write time of the user's `kicad_common.json`
  (2026-11-24 22:24:35 against a baseline of 2026-11-21 14:45:02). It predates this lane's first
  `kicad-cli` call and did not move during its runs.
