# v0.2 lane `fab`

Branch `lane/fab`, worktree `kelvin-wt/fab`. Builds and runs on the Windows PC through
`~/kelvin-build/pc-sh fab '<command>'` (scratch `D:/kelvin/build/tmp-v02-fab`).

## State

| Item | State |
| --- | --- |
| 1. `kelvin pcb fab` | done |
| 2. `kelvin pcb ibom` | done |
| 3. via stitching | not started |
| 4. stackup presets and impedance widths | not started |

## Commands

- `kelvin pcb fab BOARD --preset jlcpcb|pcbway|oshpark [-o DIR] [--no-refill] [--smd-only] [--no-drc]`
  writes `gerbers/`, `<board>-<house>-gerbers.zip`, `-bom.csv`, `-cpl.csv`, `-preflight.png`, `-report.json`.
  Exit 0 when no check failed, 5 when the files were written and a check failed.
- `kelvin pcb ibom BOARD [-o FILE.html] [--tracks]` writes one offline HTML file.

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

### Runs (debug build on the PC)

- `pic_programmer`, JLCPCB: 12 files in the zip, 36 BOM lines, 56 placements, all checks pass but the
  missing LCSC numbers. Preflight sheet judged by eye: both composite views and all layer tiles correct.
- `jetson-agx-thor-baseboard`, JLCPCB: 10 layers, 20 files, 106 BOM lines, 870 placements. Fails on
  0.1 mm via drills (JLCPCB minimum 0.15 mm), which is a real property of the board. Preflight judged by eye.
- jetson times: plot and preflight without refill and DRC 16.9 s; with refill 43.0 s (kicad-cli gerbers with
  `--check-zones` plus drill: 40.7 s); everything 74.2 s before the DRC ran beside the plot.

### iBOM

| Board | HTML bytes | Ready after navigation (headless Chrome, this Mac) |
| --- | --- | --- |
| pic_programmer | 73 157 | 38 ms |
| video | 119 567 | 57 to 124 ms |
| jetson | 693 683 (912 287 with `--tracks`) | 128 to 176 ms |

Generation on the PC (debug): 0.6 s, 1.1 s, 8.3 s. Switching on jetson's fabrication layer: 26 ms.

Judged by eye at 1600x1000 and 390x844, light and dark: table, both board views, ref search with
highlight, hover tooltip, row selection, keyboard check marks with progress, net highlight, rotation,
CSV export (content read back in the page).

## Requirement pages (read 2026-12-03)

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
- https://docs.oshpark.com/services/two-layer/ and https://docs.oshpark.com/services/four-layer/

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
- BOM and placement list the same parts: not DNP, not excluded from the BOM or from position files, with pads.
  A value `DNP` or a `dnp` field also counts as DNP, as in Fabrication-Toolkit.
- Part number fields come from the footprint, with the schematic beside the board as a fallback.
- BOM CSV files start with a UTF-8 mark so that `µ` survives Excel; the PCBWay and OSH Park placement CSV is
  KiCad's own and does not.
- The preflight sheet is drawn from the zip's bytes with the engine's ported Gerber reader, so it shows
  what the house receives.
- Preflight spacing check: the full DRC with one custom clearance rule at the house minimum.
- iBOM: own viewer (Canvas2D, gzip data, no library), pin 1 marked on the lit parts, on every part as an
  option.

## Remaining

Items 3 and 4.
