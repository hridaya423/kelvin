# Lane `pyapi3`

Brief: `docs/briefs/lane-pyapi3.md`. Stream `py3-extra`. Build directory `C:/kelvin-build/target-pyapi3`. Scratch `C:/kelvin-build/tmp-pyapi3`. Work until 05:00 on 2026-11-24.

## For the orchestrator

- 2026-11-23 20:05 step 0: the test call of the hook failed with "No such file or directory" (result B). The hook loaded at the next call and refused a command that named the KiCad program. KiCad programs start only through `cargo xtask`, `kcli` and `kpy`.

## Done

- Nothing yet.

## Remains

- Row 1: missing members of `BOARD`, `BOARD_ITEM`, `BOARD_CONNECTED_ITEM`, `EDA_ITEM`, `BOARD_DESIGN_SETTINGS`, `NETINFO_ITEM`, `NETINFO_LIST`, `NET_SETTINGS`, `NETCLASS`, `TITLE_BLOCK`, `UNITS_PROVIDER`, `SETTINGS_MANAGER`.
- Row 2: missing members of `EDA_SHAPE`, `EDA_TEXT`, `PCB_SHAPE`, `PCB_TEXT`, `PCB_TEXTBOX`, `PCB_FIELD`, dimension classes, `PCB_GROUP`, `PCB_REFERENCE_IMAGE`, `TEXT_ATTRIBUTES`, `DRAWINGS`, `TRACKS`, `PADS`.
