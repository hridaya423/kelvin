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

## Commands

- `kelvin pcb fab BOARD --preset jlcpcb|pcbway|oshpark [-o DIR] [--no-refill] [--smd-only] [--no-drc]`
  writes `gerbers/`, `<board>-<house>-gerbers.zip`, `-bom.csv`, `-cpl.csv`, `-preflight.png`, `-report.json`.
  Exit 0 when no check failed, 5 when the files were written and a check failed.
- `kelvin pcb ibom BOARD [-o FILE.html] [--tracks]` writes one offline HTML file.
- `kelvin pcb stitch BOARD --net NAME [--along edge|zone] [--zone UUID] [--spacing MM] [--offset MM]
  [--via D/d] [-o FILE] [--dry-run]`; engine command `board.stitch_vias`, one undo step.
- `kelvin pcb stackup --list`, `kelvin pcb stackup [BOARD] --preset ID [--planes L,L] [--gap MM] [-o FILE]`;
  engine command `board_stackup.apply_preset`, one undo step.

## Evidence

### Bytes equal kicad-cli

`each_preset_is_a_set_of_kicad_cli_options` (CLI test): the job of every preset equals the job that
`kicad-cli pcb export gerbers|drill` builds from the preset's argument list. The report of each run lists
those arguments under `kicad_cli_equivalent`.

Oracle run on the PC, 2026-12-04: `pic_programmer` and `video` demos, three houses, with and without
`--check-zones`, each against `kicad-cli` through `C:/kelvin-build/kcli` on a fresh copy. 152 of 152 files
equal (Gerbers, drill files, job files, and the PCBWay and OSH Park position CSV against
`pcb export pos --format csv --units mm --side both --exclude-dnp`). Masked: CRLF to LF, the version
string `10.0.8-kelvin` to `10.0.8`, and dates, the same masks as `xtask/src/fab_export.rs`.
Repeated after items 3 and 4 and the ring limit change: 152 of 152 equal.

### Runs (debug build on the PC)

- `pic_programmer`, JLCPCB: 12 files in the zip, 36 BOM lines, 56 placements, all checks pass but the
  missing LCSC numbers. Preflight sheet judged by eye: both composite views and all layer tiles correct.
- `jetson-agx-thor-baseboard`, JLCPCB: 10 layers, 20 files, 106 BOM lines, 870 placements. Fails on
  0.1 mm via drills (JLCPCB minimum 0.15 mm), which is a real property of the board. Preflight judged by eye.
- jetson times: plot and preflight without refill and DRC 16.9 s; with refill 43.0 s (kicad-cli gerbers with
  `--check-zones` plus drill: 40.7 s); everything with the DRC beside the plot 58.1 s (74.2 s before).
- Full `pcb fab --no-drc`: pic_programmer 2.2 to 2.8 s, video 4.7 s without refill, 9.3 to 12.1 s with.
- Preflight rings: vias and heat sink pads are held to the via limit, other plated pads to the pad limit; a
  value between the house's least and advised ring warns. jetson fails on its 0.1 mm drills only.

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
CSV export (content read back in the page).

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

jetson takes 64 s in the debug build (two zone refills and two full DRC runs); StickHub 1.1 s, RoyalBlue
12.5 s. The stitched StickHub was plotted with `pcb fab` and its preflight sheet judged by eye: vias inside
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

## Requirement pages (read 2026-12-03; JLCPCB and PCBWay capabilities again 2026-12-04)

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
  four layer read again 2026-12-04)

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
  with pads. PCBWay and OSH Park: the placement file is KiCad's own; the BOM lists every part with pads that is
  neither DNP nor excluded from the BOM. A value `DNP` or a `dnp` field also counts as DNP, as in
  Fabrication-Toolkit.
- Part number fields come from the footprint, with the schematic beside the board as a fallback.
- BOM CSV files start with a UTF-8 mark so that `µ` survives Excel; the PCBWay and OSH Park placement CSV is
  KiCad's own and does not.
- The preflight sheet is drawn from the zip's bytes with the engine's ported Gerber reader, so it shows
  what the house receives.
- Preflight spacing check: the full DRC with one custom clearance rule at the house minimum.
- iBOM: own viewer (Canvas2D, gzip data, no library), pin 1 marked on the lit parts, on every part as an
  option.

- Stitching refuses a net whose zones cover fewer than two copper layers and a spacing under the via
  diameter; no via goes in a pad, of any net. Along the edge it follows the outer outline, not cutouts.
- The DRC engine has an opt-in switch that lifts KiCad's per-code error limits; only stitching uses it.

## Not covered

- No order was placed with a house; their order pages have not seen the files.
- The preflight does not check the houses' hole to hole and hole to copper distances, slot widths or
  silkscreen line widths. The project's own DRC runs beside it.
- Stitching uses the full DRC; the `ax` lane's region DRC was not in `v02` when this lane ended.
- The stackup widths were not compared with the houses' impedance calculators.

## For the orchestrator

- `C:/kelvin-build/user-files-check` fails on the write time of the user's `kicad_common.json`
  (2026-11-24 22:24:35 against a baseline of 2026-11-21 14:45:02). It predates this lane's first
  `kicad-cli` call and did not move during its runs.
