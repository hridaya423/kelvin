# Speed scoreboard

- Date: 2026-11-30T01:36:50 (UTC)
- Source: HEAD `7f3d52021`, `dev` `7f3d52021`
- Machine: 13th Gen Intel(R) Core(TM) i9-13900K, 32 logical processors
- Compiler processes at the start: 0 rustc.exe, 0 cargo.exe (the cargo that runs this bench is one of them)
- Runs per job and side: 1, median wall time; timeout 600 s; whole run took 32.5 min
- Command: `TMP=C:/kelvin-build/tmp-bench TEMP=C:/kelvin-build/tmp-bench CARGO_TARGET_DIR=C:/kelvin-build/target-bench sh -c 'cargo build --profile perf -p kelvin-cli -p xtask && cargo xtask bench'`
- Kelvin: `perf` profile. KiCad: 10.0.8 `kicad-cli`, and KiCad's Python for the `phase` rows. Boards: copies on drive C.
- Kind: `process` = whole process (start, load, work, write) on both sides; `phase` = in-process timers on both sides; `derived` = KiCad's time is a difference of process times (see the notes).
- Ratio = Kelvin / KiCad; under 1.0 means Kelvin is faster. Peak memory: peak working set of Kelvin's process.

| Job | Board | Kind | KiCad | Kelvin | Ratio | Kelvin peak memory |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| pcb render | kit-dev-coldfire-xilinx_5213 | process | 1.29 s | 1.04 s | 0.81 | 283 MB |
| phase connectivity | pic_programmer | phase | 0.01 s | 0.01 s | 0.68 | 53 MB |
| phase zone-fill | kit-dev-coldfire-xilinx_5213 | phase | 0.57 s | 0.35 s | 0.61 | 137 MB |
| phase board-load | pic_programmer | phase | 0.07 s | 0.04 s | 0.54 | 53 MB |
| pcb export dxf | video | process | 1.11 s | 0.56 s | 0.50 | 108 MB |
| pcb render | video | process | 2.73 s | 1.30 s | 0.47 | 397 MB |
| phase zone-fill | pic_programmer | phase | 0.31 s | 0.14 s | 0.47 | 53 MB |
| phase board-load | kit-dev-coldfire-xilinx_5213 | phase | 0.16 s | 0.08 s | 0.47 | 137 MB |
| phase zone-fill | video | phase | 1.97 s | 0.86 s | 0.44 | 221 MB |
| sch export pdf | vme-wren | process | 4.94 s | 2.16 s | 0.44 | 196 MB |
| pcb export step | pic_programmer | process | 1.96 s | 0.84 s | 0.43 | 153 MB |
| pcb render | pic_programmer | process | 1.01 s | 0.42 s | 0.42 | 109 MB |
| pcb export pdf | video | process | 1.06 s | 0.43 s | 0.40 | 87 MB |
| phase sch-load | vme-wren | derived | 1.12 s | 0.42 s | 0.37 | 198 MB |
| phase connectivity | video | phase | 0.12 s | 0.04 s | 0.37 | 221 MB |
| phase connectivity | kit-dev-coldfire-xilinx_5213 | phase | 0.05 s | 0.02 s | 0.36 | 137 MB |
| phase zone-fill | jetson-agx-thor-baseboard | phase | 13.28 s | 4.81 s | 0.36 | 959 MB |
| pcb export pdf | kit-dev-coldfire-xilinx_5213 | process | 0.49 s | 0.18 s | 0.36 | 50 MB |
| pcb render | vme-wren | process | 22.69 s | 8.10 s | 0.36 | 1666 MB |
| pcb drc --refill-zones | kit-dev-coldfire-xilinx_5213 | process | 1.73 s | 0.60 s | 0.35 | 128 MB |
| pcb drc --refill-zones | video | process | 4.48 s | 1.55 s | 0.35 | 210 MB |
| pcb export svg | video | process | 0.83 s | 0.29 s | 0.34 | 85 MB |
| pcb export dxf | kit-dev-coldfire-xilinx_5213 | process | 0.65 s | 0.22 s | 0.33 | 62 MB |
| pcb upgrade --force | video | process | 0.91 s | 0.30 s | 0.33 | 74 MB |
| pcb upgrade --force | kit-dev-coldfire-xilinx_5213 | process | 0.38 s | 0.12 s | 0.31 | 40 MB |
| sch export svg | pic_programmer | process | 0.29 s | 0.09 s | 0.31 | 31 MB |
| phase board-load | video | phase | 0.65 s | 0.20 s | 0.31 | 221 MB |
| pcb render | jetson-agx-thor-baseboard | process | 10.70 s | 3.28 s | 0.31 | 1284 MB |
| pcb export svg | kit-dev-coldfire-xilinx_5213 | process | 0.38 s | 0.12 s | 0.31 | 51 MB |
| sch export netlist | vme-wren | process | 3.17 s | 0.87 s | 0.28 | 273 MB |
| pcb export dxf | pic_programmer | process | 0.44 s | 0.12 s | 0.27 | 35 MB |
| pcb drc --refill-zones | pic_programmer | process | 0.97 s | 0.26 s | 0.27 | 59 MB |
| sch export svg | kit-dev-coldfire-xilinx_5213 | process | 0.43 s | 0.12 s | 0.26 | 36 MB |
| sch export bom | vme-wren | process | 3.14 s | 0.82 s | 0.26 | 197 MB |
| pcb export gerbers | video | process | 1.36 s | 0.35 s | 0.26 | 92 MB |
| sch export svg | video | process | 0.74 s | 0.18 s | 0.25 | 50 MB |
| phase connectivity | vme-wren | phase | 0.63 s | 0.15 s | 0.24 | 1279 MB |
| pcb export gerbers | kit-dev-coldfire-xilinx_5213 | process | 0.75 s | 0.18 s | 0.23 | 58 MB |
| pcb export svg | pic_programmer | process | 0.28 s | 0.07 s | 0.23 | 30 MB |
| sch export netlist | jetson-agx-thor-baseboard | process | 1.62 s | 0.37 s | 0.23 | 120 MB |
| sch export netlist | video | process | 0.59 s | 0.14 s | 0.23 | 45 MB |
| pcb upgrade --force | pic_programmer | process | 0.25 s | 0.06 s | 0.23 | 21 MB |
| pcb export gerbers | pic_programmer | process | 0.65 s | 0.15 s | 0.22 | 33 MB |
| pcb export pdf | pic_programmer | process | 0.36 s | 0.08 s | 0.22 | 29 MB |
| sch export netlist | kit-dev-coldfire-xilinx_5213 | process | 0.37 s | 0.08 s | 0.21 | 32 MB |
| sch export bom | jetson-agx-thor-baseboard | process | 1.67 s | 0.35 s | 0.21 | 103 MB |
| sch export svg | complex_hierarchy | process | 0.29 s | 0.06 s | 0.21 | 28 MB |
| sch export pdf | kit-dev-coldfire-xilinx_5213 | process | 0.66 s | 0.14 s | 0.20 | 30 MB |
| sch export bom | video | process | 0.48 s | 0.09 s | 0.20 | 40 MB |
| phase connectivity | jetson-agx-thor-baseboard | phase | 0.54 s | 0.11 s | 0.20 | 959 MB |
| pcb export svg | jetson-agx-thor-baseboard | process | 8.75 s | 1.66 s | 0.19 | 394 MB |
| sch export pdf | complex_hierarchy | process | 0.52 s | 0.10 s | 0.19 | 24 MB |
| pcb export pdf | jetson-agx-thor-baseboard | process | 7.34 s | 1.37 s | 0.19 | 403 MB |
| sch export pdf | pic_programmer | process | 0.59 s | 0.11 s | 0.19 | 25 MB |
| sch export pdf | video | process | 1.45 s | 0.27 s | 0.18 | 43 MB |
| sch export svg | jetson-agx-thor-baseboard | process | 5.14 s | 0.94 s | 0.18 | 274 MB |
| pcb export gerbers | vme-wren | process | 20.44 s | 3.69 s | 0.18 | 465 MB |
| pcb export dxf | jetson-agx-thor-baseboard | process | 8.68 s | 1.56 s | 0.18 | 435 MB |
| sch export bom | kit-dev-coldfire-xilinx_5213 | process | 0.31 s | 0.05 s | 0.17 | 29 MB |
| pcb export odb | video | process | 3.24 s | 0.57 s | 0.17 | 119 MB |
| pcb upgrade --force | jetson-agx-thor-baseboard | process | 11.00 s | 1.91 s | 0.17 | 541 MB |
| pcb export odb | kit-dev-coldfire-xilinx_5213 | process | 1.67 s | 0.29 s | 0.17 | 74 MB |
| sch export svg | vme-wren | process | 5.01 s | 0.79 s | 0.16 | 197 MB |
| sch export netlist | pic_programmer | process | 0.30 s | 0.05 s | 0.15 | 25 MB |
| pcb export odb | jetson-agx-thor-baseboard | process | 39.46 s | 5.94 s | 0.15 | 990 MB |
| sch erc | jetson-agx-thor-baseboard | process | 3.48 s | 0.51 s | 0.15 | 101 MB |
| phase erc | jetson-agx-thor-baseboard | derived | 1.73 s | 0.25 s | 0.14 | 102 MB |
| pcb export step | jetson-agx-thor-baseboard | process | 10.19 s | 1.47 s | 0.14 | 585 MB |
| sch export netlist | complex_hierarchy | process | 0.28 s | 0.04 s | 0.14 | 24 MB |
| pcb upgrade --force | vme-wren | process | 16.01 s | 2.20 s | 0.14 | 460 MB |
| pcb export pos | kit-dev-coldfire-xilinx_5213 | process | 0.40 s | 0.05 s | 0.13 | 20 MB |
| sch export bom | pic_programmer | process | 0.25 s | 0.03 s | 0.13 | 24 MB |
| phase zone-fill | vme-wren | phase | 89.45 s | 11.79 s | 0.13 | 1279 MB |
| sch export bom | complex_hierarchy | process | 0.24 s | 0.03 s | 0.13 | 23 MB |
| pcb export pos | jetson-agx-thor-baseboard | process | 6.79 s | 0.87 s | 0.13 | 301 MB |
| sch erc | vme-wren | process | 8.93 s | 1.08 s | 0.12 | 198 MB |
| pcb export drill | kit-dev-coldfire-xilinx_5213 | process | 0.40 s | 0.05 s | 0.12 | 20 MB |
| pcb export odb | pic_programmer | process | 0.89 s | 0.10 s | 0.12 | 36 MB |
| pcb export step | kit-dev-coldfire-xilinx_5213 | process | 11.05 s | 1.28 s | 0.12 | 251 MB |
| pcb drc --refill-zones | jetson-agx-thor-baseboard | process | 74.31 s | 8.02 s | 0.11 | 985 MB |
| sch upgrade (load only) | kit-dev-coldfire-xilinx_5213 | process | 0.31 s | 0.03 s | 0.11 | 18 MB |
| pcb export drill | pic_programmer | process | 0.34 s | 0.04 s | 0.11 | 13 MB |
| sch erc | video | process | 1.36 s | 0.14 s | 0.11 | 45 MB |
| sch erc | complex_hierarchy | process | 0.41 s | 0.04 s | 0.10 | 23 MB |
| sch upgrade --force | kit-dev-coldfire-xilinx_5213 | process | 0.36 s | 0.04 s | 0.10 | 18 MB |
| phase board-load | jetson-agx-thor-baseboard | phase | 8.57 s | 0.84 s | 0.10 | 959 MB |
| sch upgrade --force | pic_programmer | process | 0.28 s | 0.03 s | 0.10 | 15 MB |
| pcb export pos | pic_programmer | process | 0.29 s | 0.03 s | 0.09 | 13 MB |
| sch upgrade (load only) | pic_programmer | process | 0.27 s | 0.02 s | 0.09 | 15 MB |
| pcb export drill | jetson-agx-thor-baseboard | process | 8.16 s | 0.74 s | 0.09 | 300 MB |
| pcb export odb | vme-wren | process | 33.18 s | 2.95 s | 0.09 | 547 MB |
| pcb export gerbers | jetson-agx-thor-baseboard | process | 20.60 s | 1.79 s | 0.09 | 457 MB |
| sch erc | pic_programmer | process | 0.47 s | 0.04 s | 0.09 | 25 MB |
| pcb export dxf | vme-wren | process | 23.48 s | 2.01 s | 0.09 | 473 MB |
| pcb drc --refill-zones | vme-wren | process | 211.81 s | 18.12 s | 0.09 | 1276 MB |
| phase erc | vme-wren | derived | 5.92 s | 0.50 s | 0.09 | 198 MB |
| sch erc | kit-dev-coldfire-xilinx_5213 | process | 0.88 s | 0.07 s | 0.08 | 31 MB |
| pcb export pos | video | process | 0.97 s | 0.08 s | 0.08 | 30 MB |
| sch upgrade (load only) | complex_hierarchy | process | 0.23 s | 0.02 s | 0.07 | 12 MB |
| sch upgrade --force | complex_hierarchy | process | 0.25 s | 0.02 s | 0.07 | 12 MB |
| pcb export pdf | vme-wren | process | 24.24 s | 1.71 s | 0.07 | 429 MB |
| pcb export ipc2581 | pic_programmer | process | 1.37 s | 0.10 s | 0.07 | 46 MB |
| pcb export drill | video | process | 1.04 s | 0.07 s | 0.07 | 30 MB |
| pcb drc | jetson-agx-thor-baseboard | process | 33.75 s | 2.22 s | 0.07 | 843 MB |
| sch upgrade (load only) | video | process | 0.44 s | 0.03 s | 0.07 | 31 MB |
| phase board-load | vme-wren | phase | 15.40 s | 0.95 s | 0.06 | 1279 MB |
| pcb export svg | vme-wren | process | 22.42 s | 1.28 s | 0.06 | 421 MB |
| sch upgrade --force | video | process | 0.57 s | 0.03 s | 0.05 | 30 MB |
| phase drc | jetson-agx-thor-baseboard | derived | 23.30 s | 1.21 s | 0.05 | 959 MB |
| pcb drc | vme-wren | process | 71.39 s | 3.67 s | 0.05 | 1062 MB |
| pcb export step | vme-wren | process | 54.76 s | 2.56 s | 0.05 | 738 MB |
| pcb export ipc2581 | kit-dev-coldfire-xilinx_5213 | process | 5.13 s | 0.23 s | 0.05 | 112 MB |
| sch upgrade (load only) | vme-wren | process | 3.00 s | 0.13 s | 0.04 | 109 MB |
| pcb export ipc2581 | video | process | 12.38 s | 0.52 s | 0.04 | 198 MB |
| phase erc | video | derived | 0.92 s | 0.04 s | 0.04 | 45 MB |
| pcb drc | kit-dev-coldfire-xilinx_5213 | process | 4.80 s | 0.19 s | 0.04 | 101 MB |
| sch upgrade (load only) | jetson-agx-thor-baseboard | process | 1.75 s | 0.07 s | 0.04 | 101 MB |
| sch upgrade --force | jetson-agx-thor-baseboard | process | 1.68 s | 0.06 s | 0.04 | 101 MB |
| pcb drc | video | process | 12.74 s | 0.46 s | 0.04 | 149 MB |
| phase drc | vme-wren | derived | 54.11 s | 1.93 s | 0.04 | 1279 MB |
| sch export pdf | jetson-agx-thor-baseboard | process | 27.67 s | 0.92 s | 0.03 | 102 MB |
| pcb export ipc2581 | vme-wren | process | 98.14 s | 3.00 s | 0.03 | 1154 MB |
| pcb export drill | vme-wren | process | 20.22 s | 0.60 s | 0.03 | 221 MB |
| phase drc | kit-dev-coldfire-xilinx_5213 | derived | 2.75 s | 0.08 s | 0.03 | 137 MB |
| phase erc | kit-dev-coldfire-xilinx_5213 | derived | 0.57 s | 0.01 s | 0.03 | 31 MB |
| phase erc | pic_programmer | derived | 0.20 s | 0.01 s | 0.03 | 25 MB |
| sch upgrade --force | vme-wren | process | 5.94 s | 0.15 s | 0.03 | 110 MB |
| pcb export pos | vme-wren | process | 20.31 s | 0.51 s | 0.02 | 221 MB |
| phase erc | complex_hierarchy | derived | 0.18 s | 0.00 s | 0.02 | 24 MB |
| pcb drc | pic_programmer | process | 5.89 s | 0.10 s | 0.02 | 52 MB |
| phase drc | video | derived | 10.21 s | 0.16 s | 0.02 | 221 MB |
| start (version) | - | process | 1.88 s | 0.02 s | 0.01 | 9 MB |
| phase drc | pic_programmer | derived | 3.94 s | 0.03 s | 0.01 | 53 MB |
| pcb export ipc2581 | jetson-agx-thor-baseboard | process | timeout | 6.35 s | n/a | 2001 MB |
| pcb export step | video | process | exit 2 | 1.38 s | n/a | 288 MB |
| phase sch-load | complex_hierarchy | derived | 0.00 s | 0.01 s | n/a | 24 MB |
| phase sch-load | jetson-agx-thor-baseboard | derived | 0.00 s | 0.22 s | n/a | 102 MB |
| phase sch-load | kit-dev-coldfire-xilinx_5213 | derived | 0.00 s | 0.03 s | n/a | 31 MB |
| phase sch-load | pic_programmer | derived | 0.00 s | 0.02 s | n/a | 25 MB |
| phase sch-load | video | derived | 0.00 s | 0.06 s | n/a | 45 MB |

## Five worst ratios

1. pcb render on kit-dev-coldfire-xilinx_5213: 0.81 (KiCad 1.29 s, Kelvin 1.04 s)
1. phase connectivity on pic_programmer: 0.68 (KiCad 0.01 s, Kelvin 0.01 s)
1. phase zone-fill on kit-dev-coldfire-xilinx_5213: 0.61 (KiCad 0.57 s, Kelvin 0.35 s)
1. phase board-load on pic_programmer: 0.54 (KiCad 0.07 s, Kelvin 0.04 s)
1. pcb export dxf on video: 0.50 (KiCad 1.11 s, Kelvin 0.56 s)

## Five largest Kelvin times

1. pcb drc --refill-zones on vme-wren: 18.12 s (KiCad 211.81 s)
1. phase zone-fill on vme-wren: 11.79 s (KiCad 89.45 s)
1. pcb render on vme-wren: 8.10 s (KiCad 22.69 s)
1. pcb drc --refill-zones on jetson-agx-thor-baseboard: 8.02 s (KiCad 74.31 s)
1. pcb export ipc2581 on jetson-agx-thor-baseboard: 6.35 s (KiCad timeout)

## Work checks

Rows where the two sides report different output counts (files, report items, zones, fill outlines):

- pcb export ipc2581 on jetson-agx-thor-baseboard: files: KiCad 0, Kelvin 1

## Notes on derived rows

- phase sch-load: KiCad: `sch upgrade` without `--force` (load and connection graph, no save) minus `start (version)`; Kelvin: load plus connection graph
- phase erc: KiCad: `sch erc` minus `sch upgrade` without `--force`; Kelvin: the ERC tests after the connection graph
- phase drc: KiCad: `pcb drc` process time minus `start (version)` minus the Python `LoadBoard` time; `pcbnew.WriteDRCReport` asserts in `Pgm()` outside the GUI
