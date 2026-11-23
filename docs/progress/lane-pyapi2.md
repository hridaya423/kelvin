# Lane `pyapi2`

Stream `py2-extra`. Branch `t3/pcbnew-python-bindings`. Build directory `C:/kelvin-build/target-pyapi2`. Scratch `C:/kelvin-build/tmp-pyapi2`. Gate calls: `xtask/fixtures/pcbnew/pyapi2_calls.py`.

## For the orchestrator

- 2026-11-23 20:10 step 0: hook test gave result B (the call failed with "no such file"). I start KiCad programs only through `cargo xtask`, `C:/kelvin-build/kcli` and `C:/kelvin-build/kpy`.
- I took the gate mechanism (`pyapi*_calls.py` glob in `calls.py`, `compare.py`, `extra_only.py`, `--extra`) from branch `t3/pyapi-lane-implementation` by `git checkout <branch> -- <files>`; the merge of `dev` will find the same content.

## Done

- 2026-11-23 20:20 PADSTACK: native model in `_padstack.py` (unpack/pack of the proto, bound view for PAD and PCB_VIA, standalone class). First compare on interf_u not clean yet: open diffs are `GetBackdrillSize` (int/None), copy constructor, custom-name similarity, extra `UNCONNECTED_LAYER_MODE_*` class attributes.

## Next step

PAD and PCB_VIA members that forward to the padstack (mixin), `PAD.ClonePad`, then FOOTPRINT, ZONE classes.

## Remains

- Row 1: `FOOTPRINT`, `PAD`, `PADSTACK`, `PCB_VIA`, `PCB_TRACK`, `PCB_ARC`, `PCB_BARCODE`
- Row 2: `ZONE`, `ZONE_SETTINGS`, `ZONE_FILLER`, `ZONE_LAYER_PROPERTIES`
