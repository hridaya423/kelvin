# v0.2 export3d

Scope: section "export3d" of `docs/briefs/v02-lanes.md` (spec 3.2 and 3.3).

## Decisions

- `kelvin pcb export glb` is a port of KiCad's exporter and stays byte-compatible. The new glTF is opt-in: `kelvin pcb export glb --studio`. `crates/cli/src/main.rs` takes it, and `pcb export pcb3d`, before the ported command tree.
- Procedural parts are stand-in VRML files in the user cache (`kelvin/10.0/3d/synth/`), appended to a copy of the board that only the 3D view, the preview and the exporters see. The board file never changes.
- Installed KiCad 3D libraries are used only by Kelvin's own surfaces (`ModelCache::with_installed_libraries`). The set is empty by default, so the ported commands resolve models as before. In an installed library a missing `.wrl` finds the STEP file of the same name, because newer libraries ship STEP only.
- Back-side parts stand the same distance from their face as front parts. KiCad places them on the copper, 10 um inside the mask.
- A footprint with no model whose pads are all unpasted surface copper (edge plugs, antennas, edge fingers) gets no stand-in.
- The 3D Export dialog offers "GLB for Blender and web viewers" and "PCB3D for pcb2blender" beside the nine ported formats. Both run on the dialog's output worker thread.
- The synthesized mark: a pill in the 3D view (press to highlight the stand-ins), a row in the board inspector with the same switch, and a line in the 3D Models panel.
- `.pcb3d` member names are ASCII, because the ported zip writer sets no UTF-8 flag.

## The user's task (design bar section 5)

- Export for rendering or mechanical review: a board designer, a few times per project. Shortest path: the 3D Export dialog, choose GLB or PCB3D, Enter. The output name and options have defaults.
- Trusting the 3D view: anyone who opens a board with missing models, every session on such a board. Shortest path: the pill says how many parts are stand-ins; one press highlights them. Selecting a footprint on the board says in the inspector that its model is synthesized and which package Kelvin built; the tooltip names the path that was tried.

## Done

- `crates/render/src/model3d/synth/`: procedural packages, including DIP and ZIF sockets, battery holders, right-angle headers and sockets, and EasyEDA names with `L-W-H` dimensions.
- `crates/engine/src/pcb/model3d/discovery.rs`: installed model libraries (`KICAD*_3DMODEL_DIR`, macOS, Windows, Linux paths).
- `crates/render/src/export/`: studio glTF (`gltf.rs`, `board3d.rs`, `textures.rs`, `components.rs`) and pcb2blender archive (`pcb3d.rs`).
- CLI: `kelvin pcb export glb --studio`, `kelvin pcb export pcb3d`.
- App: stand-in hook in `viewer3d/mod.rs` `build()` (`viewer3d/stand_ins.rs`), the three marks, the two dialog formats (`shell/export_studio.rs`).

## Evidence

Final exports, debug build, Mac under a load average of 15 to 45 from other lanes:

| Board | glb | triangles | parts (model / synthesized) | wall, peak RSS | pcb3d |
|---|---|---|---|---|---|
| pic_programmer | 5.21 MB | 128,370 | 56 / 0 | 14.8 s (6.4 s on a quiet Mac), 0.99 GB | 1.76 MB, 18.3 s |
| pic, model paths broken | 5.65 MB | 123,632 | 0 / 56 | 17.2 s, 0.98 GB | 1.55 MB, 17.3 s |
| video | 15.59 MB | 282,097 | 170 / 14 | 33.1 s (15.4 s quiet), 1.50 GB | 7.57 MB, 66.8 s |
| video, model paths broken | 16.13 MB | 306,737 | 0 / 184 | 12.0 s, 1.49 GB | 7.50 MB, 20.3 s |
| jetson | 28.67 MB | 694,575 | 0 / 894 | 56.3 s (33.7 s quiet), 1.69 GB | 19.23 MB, 51.3 s |
| vme-wren | 29.91 MB | 851,063 | 1,312 / 165 | 78.7 s, 2.9 GB | not run |

- Synthesis cost on jetson, same load: 61.7 s with `--no-synth`, 70.1 s with stand-ins.
- Khronos validator 2.0.0-dev.3.10: 0 errors, 0 warnings on the five boards above, vme-wren, StickHub, openair-max, CM5 Minima, RoyalBlue54L (board and NFC antenna) and a synthetic board with a round outline and cutouts.
- pcb2blender's reader (`PCB3D.from_file`) loads the five archives with no errors or warnings; component instances 56, 56, 184, 184, 894 all resolve. The importer itself ran in Blender 5.0.0 on pic (`FINISHED`, 295 meshes, 238 solder joints; its manifest asks for Blender 5.1).
- Blender 5.0.0 imports measured: pic 160.02 x 99.06 x 1.6 mm, video 312.04 x 106.68 x 1.6 mm, jetson 180 x 100 x 1.711 mm, centred at the origin. Renders opened and judged: pic with real models and synthesized, video both ways, jetson, StickHub and openair top and underside, the synthetic board top and underside.
- Corpus sweep (`every_corpus_footprint_synthesizes_a_finite_part_near_its_footprint`, ignored by default): 709 distinct footprints get a part, 248 get none by rule, no panic, no non-finite vertex. One part sits outside its footprint: StickHub C38, a can that lies off the board edge and is synthesized upright (it has a real model in the project).
- App snapshots judged (in `~/kelvin-build/tmp-export3d/out/app/`): `pic_programmer-3d.png`, `pic_programmer_nomodels-3d.png`, `inspect-footprint.png`, `footprint-3d-models.png`, `dialog.png`, `dialog-glb.png`, `dialog-pcb3d.png`; and `out/final/jetson-app.png`.
- Both dialog formats wrote their files from a headless dialog run: GLB 5.21 MB (validator 0 errors), pcb3d 1.76 MB.
- Checks after the last `git merge v02` (7bc7f2839): `check --workspace --all-targets` finished; `test -p kelvin-render --lib` 107 passed, 1 ignored; `test -p kelvin-app -- export inspector stand_ins viewer3d` 113 passed, 1 ignored; `xtask comments` 0 forbidden. Before that merge, `test -p kelvin-engine --lib -- model3d` 64 passed.
- The command line build of that head, load average 32 to 38: pic 12.0 s, openair-max 15.3 s, jetson 73.3 s (1.71 GB); the three GLB files validate with 0 errors, 0 warnings. openair-max rendered from above and below in Blender and judged.

## Design audit (`design-slop`, audit mode, on the snapshots above)

No floor findings. Corrected: the 3D exports blocked the interface thread (now on the output worker); the inspector switch beside "Synthesized 3D" read as an off switch for synthesis (now its own line, "Highlight in the 3D view"); a heading-side label truncated the package name.

Open, minor:

- The pill counts stand-ins on parts marked DNP, which the view hides by default (jetson: 1002 in the pill, 894 in the export). The older "3D models not found" count does the same.
- The pill is a toggle but looks like a status pill until hovered; its tooltip says what a press does.
- The dialog's shared worker path has no cancel, and its result line repeats the file name ("Wrote x.glb into /path/x.glb"). Both are older than this lane and apply to every output job.

## Fixed in the fresh-eyes pass

- Panic on EasyEDA footprints whose Fab layer holds only a pin-1 dot (openair-max, CM5 Minima).
- DIP sockets drawn as chips on sockets; the textool ZIF socket drawn as an oversized DIP.
- Socket and coax faces capped over their holes, with z-fighting caps.
- Axial can stripes z-fighting (28 sides over 32).
- `100µF` printed as `100F`.
- A 1x01 right-angle pin header pointing sideways; right-angle pin sockets standing upright beside their pads.
- EasyEDA parts with a missing model and no outline getting no body.
- A metal USB receptacle over a USB plug etched into the board edge.
- An 18650 holder drawn as a flat slab.
- A glTF material left unused when a board has no plated hole walls.

## Not done, with reasons

- `kelvin.export.*` in Code Mode (spec 3.2): Code Mode is not on this branch; it belongs to the `ax` lane. The two calls are `kelvin_render::export::glb` and `kelvin_render::export::pcb3d`.
- On-demand download of stock models (spec 3.3, first bullet after discovery): not in the lane section; part import belongs to `plugins`.
- `pcb render --studio` of the `studio3d` lane does not use stand-ins yet. It needs `ModelCache::with_installed_libraries()` and `synth::with_stand_ins`.
- Release-build timings: not measured, the shared disk was near its floor.
- Ported behaviour: no parser or writer changed, and `ModelCache` without installed libraries resolves as before. No oracle gate was run on the PC.

## Merge notes

`lane/studio3d` edits `viewer3d/mod.rs` `build()` next to the stand-in hook. Its `StudioScene::new` call must stay after `load_3d_models`; it then sees the stand-ins. `crates/cli/src/main.rs` and `crates/render/src/model3d/mod.rs` can conflict in a few lines.

## How to check

```
~/kelvin-build/lane-cargo export3d test -p kelvin-render --lib
~/kelvin-build/lane-cargo export3d test -p kelvin-render --lib -- --ignored --nocapture every_corpus
~/kelvin-build/lane-cargo export3d build -p kelvin-cli
```

Large outputs and the Blender add-on dependencies were deleted from the scratch folder; the commands below recreate the outputs. Corpus copies are in `~/kelvin-build/tmp-export3d/proj/`; `make_odd.py` there writes the synthetic board. Validator: `node ~/kelvin-build/tmp-export3d/validator/validate.js <files>`. Blender render: `~/kelvin-build/tmp-export3d/render_many.sh <glb> <png> <view>` with `render.py` beside it (CPU Cycles; the Metal compiler stalls in an agent session).
