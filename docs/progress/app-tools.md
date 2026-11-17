# Stream: app-tools

Branch `t3/implement-app-tools`. Build directory `C:/kelvin-build/target-app-tools` (a copy of `target-app-wire` without its incremental caches, because drive C had 61.7 GB free), release profile only, tests too. Every cargo command runs alone with `-j 4`, `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`, and `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`. Snapshots go to `D:/kelvin/snaps/app-tools/`, scripts to `D:/kelvin/app-tools/`.

Brief: `docs/briefs/ui.md`, section `app-tools`.

## Plan

| Slice | Content | Needs | State |
| --- | --- | --- | --- |
| 1 | Tool framework, selection tool on both canvases, grid and snap with the snap indicator, measure tool | nothing | in progress |
| 2 | Board tools on pcb-edit's commands | `t3/pcb-edit-commands` on `dev-next` | waits |
| 3 | Schematic tools on sch-edit's commands | `t3/schematic-edit-commands` on `dev-next` | waits |
| 4 | Router tools on router-board | `t3/route-board-track` on `dev-next` | waits |

## Measurements

Hit test on `jetson-agx-thor-baseboard`: see the section once it is measured.
