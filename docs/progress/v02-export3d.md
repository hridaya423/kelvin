# v0.2 export3d

Scope: section "export3d" of `docs/briefs/v02-lanes.md` (spec 3.2 and 3.3).

## State (2026-12-04)

The lane is complete. The findings of the critic round (`~/kelvin-build/critic/export3d.md`) are fixed, and the orchestrator's marking report after the first merge is worked off. `v02` up to `6b5c3984b` is merged into the lane.

## Decisions

- `kelvin pcb export glb` is a port of KiCad's exporter and stays byte-compatible. The new glTF is opt-in: `kelvin pcb export glb --studio`. `crates/cli/src/main.rs` takes it, and `pcb export pcb3d`, before the ported command tree.
- Procedural parts are stand-in VRML files in the user cache (`kelvin/10.0/3d/synth/`, pruned to 64 MB), appended to a copy of the board that only the 3D view, the preview, the studio render and the exporters see. The board file never changes.
- Installed KiCad 3D libraries are used only by Kelvin's own surfaces (`ModelCache::with_installed_libraries`). The set is empty by default, so the ported commands resolve models as before. In an installed library a missing `.wrl` finds the STEP file of the same name.
- Missing models are filled in (installed libraries, then stand-ins) where the Studio picture shows. The Classic look is KiCad's behaviour until the user turns on "Fill in missing models". A raytraced view counts as Classic, because the look bar says so. "Hide synthesized parts" works in both looks. The choice is in `kelvin.json`, key `missing_models`.
- `kelvin pcb render --studio` fills in missing models; `--no-synth` keeps only the installed-library models. `pcb render` without `--studio`, and the VRML and STEP exports, are KiCad's.
- A plated pad with a drill below 1 um is a pad without a drill. KiCad's parser gives a `thru_hole` pad with no drill token a 1 nm drill; the ported VRML formula then makes about 200,000 vertices for each such pad. The glb, the pcb3d and the stand-ins treat it as a surface pad. `pcb export vrml` is unchanged (KiCad's source has the same formula; not verified with `kicad-cli`).
- `.pcb3d` layer plots come from the board in memory. Its VRML leaves out text boxes, tables, dimensions and hatched footprint shapes, which the ported VRML exporter does not take. A board without a closed outline uses its bounding box.
- Solder paste is off in the glb when parts are exported; `--paste` turns it on. Textures stop at 4096 px on the long side.
- A stand-in height that nothing states is marked: "estimated height" in the inspector, the 3D Models panel and the pill's tooltip, and `height_estimated: true` in the node extras.
- The matcher reads the library, then the footprint name, then the pad geometry. A through-hole R or D is axial only if its body lies between the pads.
- ICs, packages and TO-220 read from their pin 1 or tab, as the real parts do, so a footprint drawn with pin 1 at the upper right prints turned.
- A plain top label (crystal, trimmer, relay, module, generic body) never takes the half turn: it reads upright at footprint 0, or along the long side when the body stands upright.
- The `.pcb3d` pad list writes a pad with a drill below 1 um as `SMD` with drill 0, so the importer solders no hole there.
- Back-side parts stand the same distance from their face as front parts.
- A footprint with no model whose pads are all unpasted surface copper gets no stand-in.
- `.pcb3d` member names are ASCII, because the ported zip writer sets no UTF-8 flag.

## The user's task (design bar section 5)

- Export for rendering or mechanical review: a board designer, a few times per project. Shortest path: the 3D Export dialog, choose GLB or PCB3D, Enter.
- Trusting the 3D view: anyone who opens a board with missing models. Shortest path: the pill says how many parts are synthesized; one press highlights them. Selecting a footprint says in the inspector which package Kelvin built and whether its height is estimated.

## Evidence

Release-profile (`perf`) CLI, load average 20 to 33, memory sampled by `~/kelvin-build/tmp-export3d/fix/watch.py`:

| Export | size | wall | peak memory | before (critic) |
|---|---|---|---|---|
| jetson glb | 12.61 MB | 6.8 s | 624 MB | 28.67 MB |
| jetson glb `--paste` | 25.87 MB | 5.2 s | 655 MB | |
| jetson pcb3d | 19.23 MB | 27.2 s | 970 MB | 63.6 s |
| vme-wren glb | 17.40 MB | 4.8 s | 765 MB | 18.7 s, 2.99 GB |
| vme-wren pcb3d | 23.54 MB | 52.1 s | 1.27 GB | |
| VCU118 pcb3d | 45.47 MB | 152.7 s | 1.43 GB | killed, 75 GB footprint |

- VCU118 glb, debug build, final exporter: 20.74 MB, 743,766 triangles, 1884 synthesized, 45.3 s, 860 MB.
- VCU118 pcb3d, debug build, final exporter: 45.18 MB, 186 component files, 1884 synthesized, 10375 pads, 256.3 s, 1.44 GB. The perf row above was measured before drill-less pads became surface pads in the stand-ins.
- The first glb run of VCU118 panicked in `synth/mesh.rs` on a power inductor with a 0.5 mm courtyard. Fixed, with two tests.
- Khronos validator: 0 errors, 0 warnings on jetson (both), vme-wren and VCU118.
- The 55 boards that pcb3d refused in the critic's sweep (and could read) all export now (debug build).
- Corpus synthesis sweep: 710 parts, 247 footprints without a body, no panic, no non-finite vertex, 334 with an estimated height, one stray (StickHub C38, a can that lies off the board edge).
- Still guessed from geometry, by class: generic body 113, chip capacitor 6, radial electrolytic 6, SMD diode 5, ball grid array 5, chip resistor 4, disc capacitor 4, pin header 3, power inductor 3, gull-wing 2, leadless 2, axial diode 2, axial resistor 2, trimmer 2, SMD electrolytic 1, chip LED 1.

### Stand-in heights against KiCad's stock models

43 stock footprints, model top above the board in mm; difference with the name kept / with the name removed. Boards in `~/kelvin-build/tmp-export3d/fix/syn/`, table by `python3 ~/kelvin-build/tmp-export3d/critic/dims.py <three glbs>`.

| Footprint | stock | kept / removed | Footprint | stock | kept / removed |
|---|---|---|---|---|---|
| BGA-100 | 1.43 | -.01 / -.01 | LQFP-48 | 1.53 | +.11 / +1.26 |
| Buzzer_12x9.5 | 9.56 | -.02 / +2.47 | L_Bourns_SRN6045 | 4.23 | +.31 / +.01 |
| CP_Elec_6.3x7.7 | 7.73 | +.01 / +.56 | MSOP-10 | 1.13 | +.01 / +.46 |
| CP_Radial_D8.0 | 8.03 | +3.50 / +3.50 | PinHeader_1x04 | 8.57 | 0 / 0 |
| C_0402 | 0.53 | 0 / 0 | PinHeader_2x05 | 8.57 | 0 / 0 |
| C_0603 | 0.83 | 0 / 0 | Pulse_P0926NL | 4.00 | 0 / 0 |
| C_0805 | 1.28 | 0 / 0 | QFN-32 | 0.80 | +.12 / +2.24 |
| C_1206 | 1.63 | 0 / 0 | R_0402 | 0.38 | 0 / 0 |
| Artesyn ATA | 8.28 | +.01 / -.24 | R_0603 | 0.48 | 0 / 0 |
| HC49-4H | 4.13 | +.01 / +.56 | R_0805 | 0.48 | +.05 / +.05 |
| Crystal_SMD_3225 | 0.67 | +.33 / +.87 | R_Axial_DIN0207 | 2.53 | +.12 / +.12 |
| DFN-8 | 0.92 | 0 / 0 | Relay RYII | 12.33 | +.01 / -2.19 |
| DIP-8 | 3.71 | +.18 / +2.68 | SOIC-16W | 2.78 | +.01 / +.01 |
| D_SMA | 2.25 | +.04 / -.11 | SOIC-8 | 1.78 | +.01 / +.01 |
| D_SOD-123 | 1.29 | 0 / +.01 | SOT-223 | 1.73 | +.11 / +.06 |
| Fuse_1206 | 0.58 | +.46 / +.46 | SOT-23 | 1.23 | +.01 / +.01 |
| JST_PH_B4B | 6.03 | 0 / -1.08 | SOT-23-5 | 1.58 | +.01 / +.01 |
| LED_0603 | 1.13 | 0 / -.44 | SOT-89 | 1.55 | +.04 / -.01 |
| LED_D5.0mm | 11.63 | 0 / 0 | SW PTS645Sx43 | 4.33 | 0 / -.69 |
| TO-220-3 | 18.81 | +.02 / +.02 | TO-252 | 2.35 | +.04 / +1.59 |
| TSSOP-20 | 1.23 | +.01 / +.56 | TO-92 | 7.33 | 0 / -3.06 |
| USB_C GCT | 3.34 | +.04 / +1.11 | | | |

With names kept no stand-in is more than 0.02 mm low. With names removed 40 of the 43 are marked estimated; the other three (both headers, TO-220) are within 0.02 mm. The 8 mm radial can stays tall on purpose (common cans are 11.5 mm) and is marked.

### Checks

- `test -p kelvin-render --lib`: 122 passed, 2 ignored.
- `test -p kelvin-app -- export inspector stand_ins viewer3d parts models_panel dialog checks studio`: 432 passed, 0 failed, 2 ignored.
- `xtask comments`: 0 forbidden.
- `check --workspace --all-targets`: finished.
- The corpus synthesis sweep passed after the marking fix: 710 parts, no panic, the one stray named above.
- The render and app tests ran with `v02` at `6b5c3984b`; the type check and the comment check ran again at `cd20b586c`. The command line test (`test -p kelvin-cli --lib -- studio`, 1 passed) and the perf rows above are older than both merges.
- App tests need `crates/app/D:/kelvin/ref -> ~/kelvin-ref` in the worktree (listed in `.git/info/exclude`).

### Snapshots judged (`~/kelvin-build/tmp-export3d/out/app/`)

`studio.png`, `hidden.png`, `cfilled.png`, `classic.png`, `raytraced.png`, `inspect.png`, `models.png`, `glb.png`, `pcb3d-run.png`. `kelvin pcb render --studio`, with `--no-synth`, and without `--studio` on pic_programmer with broken model paths were rendered and judged.

Corrected from snapshots: axial electrolytic values were printed black on a blue sleeve.

## Markings (report of 2026-12-04)

- No marking is mirrored. C1 and RV1 of `studio.png` read correctly when the crop is turned 180 degrees: both footprints stand at 180 degrees, and the "upright u" was an upside-down micro sign. Crops: `~/kelvin-build/tmp-export3d/mirror/c1.png`, `rv1.png`.
- 27 marked stand-in samples, each at 0, 90, 180 and 270 degrees on both sides (216 boards, `mirror/` and `mirror2/`): the eight pictures of a sample read the same way and unmirrored (top faces with the footprint angle taken out, side faces seen from the front of the part). Sheets `mirror/s1.png` to `s4.png`, `mirror2/s5.png` (SMD crystal, crystal can, ball grid array, radio module, charger module), side faces `mirror/side-full.png` and `side-to92.png`.
- One real fault: a plain top label took the pin-1 turn of ICs, so a trimmer with pin 1 on the right was upside down on an unturned footprint. In the corpus 15 footprints did this, and one IC (`openair-max` U14), which stays. After the fix only U14 is left. Before and after: `mirror/before-after.png`.

## pcb2blender reader

`PCB3D.from_file` of the add-on's `pcb3d.py` (`pcb3dcheck/check.py`), on files exported with the debug build:

| File | size | export | peak | reader |
|---|---|---|---|---|
| jetson | 19.23 MB | 76.8 s | 1.08 GB | no errors or warnings, 4862 pads, 894 instances, 0 missing files, 327 MB |
| VCU118 | 45.17 MB | 274.7 s | 1.44 GB | no errors or warnings, 10375 pads, 1884 instances, 0 missing files, 815 MB |

The VCU118 pad sizes are 1 um in the file's pad list because every pad of that board has a negative size, and KiCad's parser turns such a size into 1 um. 10155 of its pads have no drill and are listed as `SMD`; 220 are drilled. The reader run is not a Blender import.

## Open

- The synthesized-parts pill is a toggle and looks like a status pill until hovered.
- `kelvin.export.*` in Code Mode (spec 3.2) is not part of this lane. The calls are `kelvin_render::export::glb` and `kelvin_render::export::pcb3d`.
- On-demand download of stock models (spec 3.3) is not in the lane section.
- `pcb export vrml` of a board with drill-less `thru_hole` pads (Allegro imports) is expected to need the memory that KiCad needs.
- No oracle gate was run on the PC. No parser or writer of a KiCad file changed.

## How to check

```
~/kelvin-build/lane-cargo export3d test -p kelvin-render --lib
~/kelvin-build/lane-cargo export3d test -p kelvin-render --lib -- --ignored --nocapture every_corpus
~/kelvin-build/lane-cargo export3d build -p kelvin-cli
```

Never export a board over 20 MB without a memory cap: `~/kelvin-build/tmp-export3d/fix/watch.py 6000 <command>`. Validator: `node ~/kelvin-build/tmp-export3d/validator/validate.js <files>`. Blender render: `~/kelvin-build/tmp-export3d/render_many.sh <glb> <png> <view>`.
