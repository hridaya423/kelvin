# v0.2 export3d

Scope: section "export3d" of `docs/briefs/v02-lanes.md`.

## Decisions

- `kelvin pcb export glb` is already a port of KiCad's exporter and stays byte-compatible. The new glTF is opt-in: `kelvin pcb export glb --studio`. `crates/cli/src/main.rs` takes it before the ported command tree.
- Procedural parts are written as stand-in VRML files in the user cache (`kelvin/10.0/3d/synth/`) and appended to a copy of the board that only the 3D view sees. The board file never changes.
- Installed KiCad 3D libraries are used only by Kelvin's own surfaces (`ModelCache::with_installed_libraries`). The ported commands resolve models as before.
- Back-side parts stand the same distance from their face as front parts. KiCad places them on the copper, 10 um inside the mask.

## Done

- `crates/render/src/model3d/synth/`: procedural packages.
- `crates/engine/src/pcb/model3d/discovery.rs`: installed model libraries.
- `crates/render/src/export/`: studio glTF.
- `kelvin pcb export glb --studio`.

## Remaining

- `kelvin pcb export pcb3d` (pcb2blender archive).
- Hook in the 3D view (`crates/app/src/viewer3d/mod.rs`, `synth::with_stand_ins`) and the "synthesized" mark in the inspector.
- Fresh-eyes pass: odd outlines, cutouts, back side, rotation, huge boards.
- Final measurements.

## How to check

```
~/kelvin-build/lane-cargo export3d test -p kelvin-render --lib -- export:: synth
~/kelvin-build/lane-cargo export3d build -p kelvin-cli
```

Corpus copies are in `~/kelvin-build/tmp-export3d/proj/`. Validator: `node ~/kelvin-build/tmp-export3d/validator/validate.js <file>`. Blender render: `~/kelvin-build/tmp-export3d/render_many.sh <glb> <png> <view> [reference zoom]` with `render.py` beside it (CPU Cycles; the Metal compiler stalls in this session).
