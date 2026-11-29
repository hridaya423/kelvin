# Speed scoreboard

- Date: 2026-11-29T18:14:40 (UTC)
- Source: HEAD `6f631f399`, `dev` `9397b8baf`
- Machine: 13th Gen Intel(R) Core(TM) i9-13900K, 32 logical processors
- Compiler processes at the start: 3 rustc.exe, 2 cargo.exe (the cargo that runs this bench is one of them)
- Runs per job and side: 3, median wall time; timeout 600 s; whole run took 21.8 min
- The `process` rows come from the run of 2026-11-29T17:51:40 (`C:/kelvin-build/bench/full-run-1.json`); this run measured the other rows
- Command: `TMP=C:/kelvin-build/tmp-bench TEMP=C:/kelvin-build/tmp-bench CARGO_TARGET_DIR=C:/kelvin-build/target-bench sh -c 'cargo build --profile perf -p kelvin-cli -p xtask && cargo xtask bench'`
- Kelvin: `perf` profile. KiCad: 10.0.8 `kicad-cli`, and KiCad's Python for the `phase` rows. Boards: copies on drive C.
- Kind: `process` = whole process (start, load, work, write) on both sides; `phase` = in-process timers on both sides; `derived` = KiCad's time is a difference of process times (see the notes).
- Ratio = Kelvin / KiCad; under 1.0 means Kelvin is faster. Peak memory: peak working set of Kelvin's process.

| Job | Board | Kind | KiCad | Kelvin | Ratio | Kelvin peak memory |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| phase connectivity | vme-wren | phase | 0.63 s | 4.50 s | 7.13 | 1142 MB |
| phase connectivity | pic_programmer | phase | 0.01 s | 0.04 s | 5.58 | 80 MB |
| phase connectivity | video | phase | 0.11 s | 0.39 s | 3.66 | 221 MB |
| phase zone-fill | video | phase | 1.77 s | 6.42 s | 3.63 | 221 MB |
| phase zone-fill | jetson-agx-thor-baseboard | phase | 16.22 s | 50.41 s | 3.11 | 880 MB |
| pcb render | kit-dev-coldfire-xilinx_5213 | process | 1.53 s | 4.63 s | 3.02 | 377 MB |
| phase zone-fill | kit-dev-coldfire-xilinx_5213 | phase | 0.54 s | 1.58 s | 2.95 | 143 MB |
| pcb render | jetson-agx-thor-baseboard | process | 11.41 s | 26.47 s | 2.32 | 14476 MB |
| phase connectivity | kit-dev-coldfire-xilinx_5213 | phase | 0.04 s | 0.09 s | 2.29 | 143 MB |
| pcb render | video | process | 2.52 s | 5.73 s | 2.27 | 836 MB |
| phase connectivity | jetson-agx-thor-baseboard | phase | 0.50 s | 1.03 s | 2.08 | 880 MB |
| pcb drc --refill-zones | video | process | 5.48 s | 8.93 s | 1.63 | 219 MB |
| pcb drc --refill-zones | kit-dev-coldfire-xilinx_5213 | process | 1.57 s | 2.38 s | 1.51 | 141 MB |
| pcb render | pic_programmer | process | 0.92 s | 1.34 s | 1.45 | 186 MB |
| pcb render | vme-wren | process | 27.24 s | 39.48 s | 1.45 | 8068 MB |
| phase zone-fill | vme-wren | phase | 89.76 s | 127.73 s | 1.42 | 1142 MB |
| sch export svg | jetson-agx-thor-baseboard | process | 2.77 s | 3.82 s | 1.38 | 128 MB |
| phase drc | vme-wren | derived | 54.28 s | 65.89 s | 1.21 | 1142 MB |
| phase zone-fill | pic_programmer | phase | 0.26 s | 0.31 s | 1.19 | 80 MB |
| sch export netlist | vme-wren | process | 2.97 s | 3.30 s | 1.11 | 295 MB |
| pcb drc --refill-zones | jetson-agx-thor-baseboard | process | 68.60 s | 76.17 s | 1.11 | 868 MB |
| sch export svg | vme-wren | process | 4.68 s | 5.16 s | 1.10 | 224 MB |
| phase drc | video | derived | 1.32 s | 1.45 s | 1.10 | 221 MB |
| pcb drc | video | process | 2.03 s | 2.21 s | 1.09 | 164 MB |
| pcb drc | vme-wren | process | 70.46 s | 72.56 s | 1.03 | 736 MB |
| pcb drc --refill-zones | vme-wren | process | 408.35 s | 394.54 s | 0.97 | 1133 MB |
| sch export netlist | jetson-agx-thor-baseboard | process | 1.44 s | 1.33 s | 0.93 | 148 MB |
| phase drc | jetson-agx-thor-baseboard | derived | 32.99 s | 28.78 s | 0.87 | 880 MB |
| phase board-load | pic_programmer | phase | 0.06 s | 0.05 s | 0.81 | 80 MB |
| phase drc | kit-dev-coldfire-xilinx_5213 | derived | 0.74 s | 0.59 s | 0.79 | 143 MB |
| pcb export step | pic_programmer | process | 1.42 s | 1.09 s | 0.77 | 141 MB |
| sch export bom | vme-wren | process | 3.58 s | 2.70 s | 0.76 | 223 MB |
| phase board-load | video | phase | 0.58 s | 0.43 s | 0.75 | 221 MB |
| sch export svg | video | process | 0.67 s | 0.50 s | 0.74 | 77 MB |
| phase board-load | kit-dev-coldfire-xilinx_5213 | phase | 0.15 s | 0.11 s | 0.74 | 143 MB |
| pcb export pdf | video | process | 0.85 s | 0.62 s | 0.73 | 105 MB |
| pcb export dxf | video | process | 0.93 s | 0.68 s | 0.73 | 131 MB |
| pcb drc | kit-dev-coldfire-xilinx_5213 | process | 1.03 s | 0.74 s | 0.72 | 120 MB |
| sch export bom | jetson-agx-thor-baseboard | process | 1.49 s | 1.04 s | 0.70 | 123 MB |
| sch export pdf | vme-wren | process | 5.30 s | 3.62 s | 0.68 | 224 MB |
| pcb upgrade --force | video | process | 1.03 s | 0.70 s | 0.68 | 56 MB |
| pcb export svg | video | process | 0.74 s | 0.50 s | 0.67 | 104 MB |
| pcb drc | jetson-agx-thor-baseboard | process | 39.05 s | 25.86 s | 0.66 | 789 MB |
| pcb drc --refill-zones | pic_programmer | process | 0.94 s | 0.60 s | 0.64 | 79 MB |
| phase sch-load | vme-wren | derived | 3.24 s | 2.07 s | 0.64 | 238 MB |
| sch export pdf | jetson-agx-thor-baseboard | process | 2.65 s | 1.61 s | 0.61 | 129 MB |
| pcb export dxf | kit-dev-coldfire-xilinx_5213 | process | 0.42 s | 0.25 s | 0.59 | 96 MB |
| sch export svg | kit-dev-coldfire-xilinx_5213 | process | 0.40 s | 0.23 s | 0.58 | 72 MB |
| pcb export gerbers | video | process | 1.23 s | 0.67 s | 0.55 | 110 MB |
| pcb export pdf | kit-dev-coldfire-xilinx_5213 | process | 0.42 s | 0.23 s | 0.54 | 82 MB |
| pcb export svg | kit-dev-coldfire-xilinx_5213 | process | 0.34 s | 0.17 s | 0.50 | 81 MB |
| sch export svg | pic_programmer | process | 0.30 s | 0.15 s | 0.50 | 68 MB |
| sch export svg | complex_hierarchy | process | 0.27 s | 0.14 s | 0.50 | 65 MB |
| pcb upgrade --force | kit-dev-coldfire-xilinx_5213 | process | 0.39 s | 0.19 s | 0.49 | 34 MB |
| pcb export step | kit-dev-coldfire-xilinx_5213 | process | 6.50 s | 3.07 s | 0.47 | 227 MB |
| phase sch-load | video | derived | 0.30 s | 0.14 s | 0.47 | 82 MB |
| pcb export gerbers | kit-dev-coldfire-xilinx_5213 | process | 0.58 s | 0.27 s | 0.46 | 84 MB |
| sch export netlist | video | process | 0.49 s | 0.22 s | 0.45 | 82 MB |
| phase sch-load | kit-dev-coldfire-xilinx_5213 | derived | 0.16 s | 0.07 s | 0.45 | 70 MB |
| pcb export dxf | pic_programmer | process | 0.30 s | 0.14 s | 0.45 | 72 MB |
| phase sch-load | jetson-agx-thor-baseboard | derived | 1.75 s | 0.78 s | 0.45 | 139 MB |
| pcb export gerbers | vme-wren | process | 15.67 s | 6.95 s | 0.44 | 385 MB |
| phase sch-load | complex_hierarchy | derived | 0.09 s | 0.04 s | 0.41 | 63 MB |
| sch export pdf | video | process | 0.80 s | 0.32 s | 0.40 | 77 MB |
| pcb upgrade --force | jetson-agx-thor-baseboard | process | 9.39 s | 3.72 s | 0.40 | 482 MB |
| phase sch-load | pic_programmer | derived | 0.11 s | 0.04 s | 0.38 | 64 MB |
| pcb drc | pic_programmer | process | 0.73 s | 0.28 s | 0.38 | 76 MB |
| pcb export pdf | pic_programmer | process | 0.28 s | 0.11 s | 0.38 | 64 MB |
| sch export bom | video | process | 0.51 s | 0.19 s | 0.38 | 74 MB |
| pcb export dxf | jetson-agx-thor-baseboard | process | 5.24 s | 1.95 s | 0.37 | 415 MB |
| pcb export svg | pic_programmer | process | 0.26 s | 0.10 s | 0.37 | 64 MB |
| sch erc | vme-wren | process | 9.32 s | 3.45 s | 0.37 | 238 MB |
| phase drc | pic_programmer | derived | 0.53 s | 0.19 s | 0.36 | 80 MB |
| sch erc | jetson-agx-thor-baseboard | process | 3.83 s | 1.37 s | 0.36 | 140 MB |
| sch export netlist | kit-dev-coldfire-xilinx_5213 | process | 0.33 s | 0.12 s | 0.36 | 70 MB |
| pcb export odb | video | process | 2.93 s | 1.04 s | 0.36 | 139 MB |
| pcb export gerbers | pic_programmer | process | 0.43 s | 0.15 s | 0.35 | 66 MB |
| pcb export pdf | jetson-agx-thor-baseboard | process | 5.46 s | 1.88 s | 0.34 | 380 MB |
| pcb export dxf | vme-wren | process | 12.03 s | 3.84 s | 0.32 | 436 MB |
| sch export bom | kit-dev-coldfire-xilinx_5213 | process | 0.35 s | 0.11 s | 0.31 | 66 MB |
| pcb upgrade --force | pic_programmer | process | 0.26 s | 0.08 s | 0.31 | 18 MB |
| pcb export step | jetson-agx-thor-baseboard | process | 5.18 s | 1.57 s | 0.30 | 537 MB |
| sch export bom | pic_programmer | process | 0.29 s | 0.09 s | 0.30 | 62 MB |
| pcb upgrade --force | vme-wren | process | 22.37 s | 6.65 s | 0.30 | 368 MB |
| sch export pdf | kit-dev-coldfire-xilinx_5213 | process | 0.55 s | 0.16 s | 0.29 | 67 MB |
| phase board-load | jetson-agx-thor-baseboard | phase | 5.92 s | 1.72 s | 0.29 | 880 MB |
| sch export netlist | pic_programmer | process | 0.25 s | 0.07 s | 0.29 | 64 MB |
| pcb export svg | jetson-agx-thor-baseboard | process | 5.99 s | 1.64 s | 0.27 | 375 MB |
| pcb export gerbers | jetson-agx-thor-baseboard | process | 13.01 s | 3.53 s | 0.27 | 418 MB |
| pcb export pdf | vme-wren | process | 13.50 s | 3.61 s | 0.27 | 373 MB |
| sch export netlist | complex_hierarchy | process | 0.24 s | 0.06 s | 0.27 | 63 MB |
| pcb export svg | vme-wren | process | 13.53 s | 3.53 s | 0.26 | 366 MB |
| pcb export odb | jetson-agx-thor-baseboard | process | 40.42 s | 9.84 s | 0.24 | 968 MB |
| sch export bom | complex_hierarchy | process | 0.26 s | 0.06 s | 0.24 | 61 MB |
| phase board-load | vme-wren | phase | 16.05 s | 3.60 s | 0.22 | 1142 MB |
| phase erc | jetson-agx-thor-baseboard | derived | 1.94 s | 0.43 s | 0.22 | 139 MB |
| sch export pdf | pic_programmer | process | 0.50 s | 0.10 s | 0.19 | 63 MB |
| pcb export odb | pic_programmer | process | 0.88 s | 0.17 s | 0.19 | 72 MB |
| pcb export odb | vme-wren | process | 41.48 s | 7.76 s | 0.19 | 501 MB |
| sch erc | complex_hierarchy | process | 0.36 s | 0.07 s | 0.19 | 63 MB |
| sch export pdf | complex_hierarchy | process | 0.43 s | 0.08 s | 0.18 | 62 MB |
| sch erc | pic_programmer | process | 0.45 s | 0.08 s | 0.18 | 64 MB |
| pcb export step | vme-wren | process | 32.42 s | 5.80 s | 0.18 | 640 MB |
| sch erc | video | process | 1.41 s | 0.24 s | 0.17 | 82 MB |
| pcb export odb | kit-dev-coldfire-xilinx_5213 | process | 2.34 s | 0.40 s | 0.17 | 105 MB |
| phase erc | vme-wren | derived | 5.94 s | 0.88 s | 0.15 | 238 MB |
| sch erc | kit-dev-coldfire-xilinx_5213 | process | 0.92 s | 0.13 s | 0.14 | 70 MB |
| pcb export drill | jetson-agx-thor-baseboard | process | 4.76 s | 0.62 s | 0.13 | 300 MB |
| pcb export pos | jetson-agx-thor-baseboard | process | 4.49 s | 0.57 s | 0.13 | 301 MB |
| pcb export pos | kit-dev-coldfire-xilinx_5213 | process | 0.29 s | 0.03 s | 0.12 | 20 MB |
| pcb export drill | kit-dev-coldfire-xilinx_5213 | process | 0.29 s | 0.03 s | 0.11 | 20 MB |
| pcb export ipc2581 | pic_programmer | process | 1.38 s | 0.14 s | 0.10 | 82 MB |
| sch upgrade (load only) | kit-dev-coldfire-xilinx_5213 | process | 0.30 s | 0.03 s | 0.10 | 16 MB |
| start (version) | - | process | 0.14 s | 0.01 s | 0.10 | 9 MB |
| sch upgrade --force | kit-dev-coldfire-xilinx_5213 | process | 0.38 s | 0.03 s | 0.09 | 16 MB |
| sch upgrade (load only) | pic_programmer | process | 0.25 s | 0.02 s | 0.09 | 13 MB |
| sch upgrade --force | pic_programmer | process | 0.28 s | 0.02 s | 0.09 | 13 MB |
| pcb export pos | pic_programmer | process | 0.21 s | 0.02 s | 0.09 | 13 MB |
| sch upgrade --force | jetson-agx-thor-baseboard | process | 1.85 s | 0.16 s | 0.09 | 36 MB |
| sch upgrade (load only) | vme-wren | process | 3.38 s | 0.29 s | 0.08 | 59 MB |
| sch upgrade (load only) | video | process | 0.44 s | 0.04 s | 0.08 | 18 MB |
| pcb export drill | pic_programmer | process | 0.25 s | 0.02 s | 0.08 | 13 MB |
| sch upgrade --force | vme-wren | process | 3.53 s | 0.28 s | 0.08 | 58 MB |
| phase erc | complex_hierarchy | derived | 0.13 s | 0.01 s | 0.08 | 63 MB |
| sch upgrade --force | complex_hierarchy | process | 0.24 s | 0.02 s | 0.07 | 11 MB |
| phase erc | video | derived | 0.97 s | 0.07 s | 0.07 | 82 MB |
| pcb export drill | video | process | 0.70 s | 0.05 s | 0.07 | 30 MB |
| sch upgrade (load only) | jetson-agx-thor-baseboard | process | 1.89 s | 0.14 s | 0.07 | 36 MB |
| pcb export pos | video | process | 0.70 s | 0.05 s | 0.07 | 30 MB |
| phase erc | pic_programmer | derived | 0.19 s | 0.01 s | 0.07 | 64 MB |
| sch upgrade (load only) | complex_hierarchy | process | 0.23 s | 0.02 s | 0.07 | 11 MB |
| sch upgrade --force | video | process | 0.59 s | 0.04 s | 0.07 | 18 MB |
| pcb export ipc2581 | kit-dev-coldfire-xilinx_5213 | process | 5.41 s | 0.31 s | 0.06 | 142 MB |
| pcb export ipc2581 | vme-wren | process | 109.02 s | 6.20 s | 0.06 | 1108 MB |
| pcb export ipc2581 | video | process | 18.59 s | 1.00 s | 0.05 | 220 MB |
| phase erc | kit-dev-coldfire-xilinx_5213 | derived | 0.63 s | 0.03 s | 0.05 | 70 MB |
| pcb export drill | vme-wren | process | 12.48 s | 0.49 s | 0.04 | 221 MB |
| pcb export pos | vme-wren | process | 11.11 s | 0.44 s | 0.04 | 221 MB |
| pcb export ipc2581 | jetson-agx-thor-baseboard | process | timeout | 7.83 s | n/a | 1986 MB |
| pcb export step | video | process | exit 2 | 3.00 s | n/a | 261 MB |

## Five worst ratios

1. phase connectivity on vme-wren: 7.13 (KiCad 0.63 s, Kelvin 4.50 s)
1. phase connectivity on pic_programmer: 5.58 (KiCad 0.01 s, Kelvin 0.04 s)
1. phase connectivity on video: 3.66 (KiCad 0.11 s, Kelvin 0.39 s)
1. phase zone-fill on video: 3.63 (KiCad 1.77 s, Kelvin 6.42 s)
1. phase zone-fill on jetson-agx-thor-baseboard: 3.11 (KiCad 16.22 s, Kelvin 50.41 s)

## Five largest Kelvin times

1. pcb drc --refill-zones on vme-wren: 394.54 s (KiCad 408.35 s)
1. phase zone-fill on vme-wren: 127.73 s (KiCad 89.76 s)
1. pcb drc --refill-zones on jetson-agx-thor-baseboard: 76.17 s (KiCad 68.60 s)
1. pcb drc on vme-wren: 72.56 s (KiCad 70.46 s)
1. phase drc on vme-wren: 65.89 s (KiCad 54.28 s)

## Work checks

Rows where the two sides report different output counts (files, report items, zones, fill outlines):

- pcb export ipc2581 on jetson-agx-thor-baseboard: files: KiCad 0, Kelvin 1

## Notes on derived rows

- phase drc: KiCad: `pcb drc` process time minus `start (version)` minus the Python `LoadBoard` time; `pcbnew.WriteDRCReport` asserts in `Pgm()` outside the GUI
- phase sch-load: KiCad: `sch upgrade` without `--force` (load and connection graph, no save) minus `start (version)`; Kelvin: load plus connection graph
- phase erc: KiCad: `sch erc` minus `sch upgrade` without `--force`; Kelvin: the ERC tests after the connection graph
