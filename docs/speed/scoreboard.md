# Speed scoreboard

- Date: 2026-11-30T15:09:51 (UTC)
- Source: HEAD `2ca3da894`, `dev` `2ca3da894`
- Machine: 13th Gen Intel(R) Core(TM) i9-13900K, 32 logical processors
- Compiler processes at the start: 4 rustc.exe, 2 cargo.exe (0 of them runs this bench), 0 kelvin*.exe
- Runs per job and side: 1, median wall time; timeout 300 s; whole run took 52.4 min
- Command: `TMP=C:/kelvin-build/tmp-bench TEMP=C:/kelvin-build/tmp-bench CARGO_TARGET_DIR=C:/kelvin-build/target-bench sh -c 'cargo build --profile perf -p kelvin-cli -p xtask && cargo xtask bench'`
- Kelvin: `perf` profile. KiCad: 10.0.8 `kicad-cli`, and KiCad's Python for the `phase` rows. Boards: copies on drive C.
- Kind: `process` = whole process (start, load, work, write) on both sides; `phase` = in-process timers on both sides; `derived` = KiCad's time is a difference of process times (see the notes).
- Each job and side runs once as a warm-up before the timed runs; the warm-up is not counted. A side whose warm-up times out has no timed runs and is marked as a timeout.
- Ratio = Kelvin / KiCad; under 1.0 means Kelvin is faster. Peak memory: peak working set of each side's process (`phase` rows: KiCad's Python process and Kelvin's xtask). Memory ratio = Kelvin / KiCad, for `process` rows.

| Job | Board | Kind | KiCad | Kelvin | Ratio | KiCad peak memory | Kelvin peak memory | Memory ratio |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| phase board-load | pic_programmer | phase | 0.07 s | 0.04 s | 0.59 | 181 MB | 49 MB | n/a |
| phase zone-fill | kit-dev-coldfire-xilinx_5213 | phase | 0.52 s | 0.28 s | 0.55 | 233 MB | 109 MB | n/a |
| phase zone-fill | pic_programmer | phase | 0.32 s | 0.13 s | 0.40 | 181 MB | 49 MB | n/a |
| pcb export step | pic_programmer | process | 1.51 s | 0.56 s | 0.37 | 141 MB | 139 MB | 0.98 |
| phase board-load | kit-dev-coldfire-xilinx_5213 | phase | 0.15 s | 0.05 s | 0.36 | 233 MB | 109 MB | n/a |
| pcb render | kit-dev-coldfire-xilinx_5213 | process | 1.20 s | 0.43 s | 0.36 | 433 MB | 199 MB | 0.46 |
| sch export pdf | jetson-agx-thor-baseboard | process | 2.38 s | 0.84 s | 0.35 | 677 MB | 102 MB | 0.15 |
| phase connectivity | pic_programmer | phase | 0.01 s | 0.00 s | 0.35 | 181 MB | 49 MB | n/a |
| pcb export pdf | video | process | 1.23 s | 0.43 s | 0.35 | 279 MB | 79 MB | 0.28 |
| pcb render | video | process | 2.00 s | 0.67 s | 0.34 | 572 MB | 322 MB | 0.56 |
| pcb export dxf | video | process | 1.03 s | 0.35 s | 0.33 | 290 MB | 102 MB | 0.35 |
| phase drc | video | derived | 0.54 s | 0.18 s | 0.33 | n/a | 177 MB | n/a |
| pcb drc --refill-zones | video | process | 3.91 s | 1.28 s | 0.33 | 658 MB | 168 MB | 0.26 |
| phase zone-fill | video | phase | 3.06 s | 0.97 s | 0.32 | 301 MB | 177 MB | n/a |
| pcb upgrade --force | video | process | 0.85 s | 0.26 s | 0.31 | 279 MB | 76 MB | 0.27 |
| phase erc | jetson-agx-thor-baseboard | derived | 1.48 s | 0.44 s | 0.30 | n/a | 100 MB | n/a |
| sch export svg | pic_programmer | process | 0.33 s | 0.10 s | 0.29 | 163 MB | 31 MB | 0.19 |
| pcb drc --refill-zones | kit-dev-coldfire-xilinx_5213 | process | 1.61 s | 0.47 s | 0.29 | 543 MB | 105 MB | 0.19 |
| pcb export svg | video | process | 0.95 s | 0.27 s | 0.29 | 277 MB | 76 MB | 0.28 |
| pcb export dxf | kit-dev-coldfire-xilinx_5213 | process | 0.52 s | 0.15 s | 0.28 | 210 MB | 63 MB | 0.30 |
| pcb export pdf | kit-dev-coldfire-xilinx_5213 | process | 0.48 s | 0.13 s | 0.28 | 199 MB | 50 MB | 0.25 |
| pcb export gerbers | video | process | 1.34 s | 0.36 s | 0.27 | 282 MB | 85 MB | 0.30 |
| sch export pdf | vme-wren | process | 5.10 s | 1.38 s | 0.27 | 954 MB | 187 MB | 0.20 |
| phase zone-fill | jetson-agx-thor-baseboard | phase | 15.68 s | 4.15 s | 0.26 | 917 MB | 706 MB | n/a |
| sch export pdf | video | process | 1.43 s | 0.37 s | 0.26 | 252 MB | 41 MB | 0.16 |
| sch export bom | vme-wren | process | 3.52 s | 0.91 s | 0.26 | 927 MB | 188 MB | 0.20 |
| sch export netlist | jetson-agx-thor-baseboard | process | 1.56 s | 0.39 s | 0.25 | 715 MB | 110 MB | 0.15 |
| phase connectivity | kit-dev-coldfire-xilinx_5213 | phase | 0.04 s | 0.01 s | 0.25 | 233 MB | 109 MB | n/a |
| pcb upgrade --force | kit-dev-coldfire-xilinx_5213 | process | 0.37 s | 0.09 s | 0.25 | 102 MB | 45 MB | 0.44 |
| pcb export dxf | pic_programmer | process | 0.35 s | 0.08 s | 0.24 | 167 MB | 36 MB | 0.21 |
| pcb render | pic_programmer | process | 0.85 s | 0.20 s | 0.24 | 330 MB | 89 MB | 0.27 |
| sch export netlist | video | process | 0.55 s | 0.13 s | 0.23 | 263 MB | 44 MB | 0.17 |
| sch export svg | complex_hierarchy | process | 0.32 s | 0.07 s | 0.23 | 159 MB | 29 MB | 0.18 |
| sch export pdf | kit-dev-coldfire-xilinx_5213 | process | 0.58 s | 0.13 s | 0.22 | 196 MB | 30 MB | 0.15 |
| pcb export svg | kit-dev-coldfire-xilinx_5213 | process | 0.48 s | 0.10 s | 0.21 | 198 MB | 50 MB | 0.25 |
| sch export bom | jetson-agx-thor-baseboard | process | 1.61 s | 0.34 s | 0.21 | 682 MB | 100 MB | 0.15 |
| pcb drc --refill-zones | pic_programmer | process | 1.00 s | 0.20 s | 0.21 | 264 MB | 53 MB | 0.20 |
| phase sch-load | video | derived | 0.32 s | 0.06 s | 0.20 | n/a | 43 MB | n/a |
| sch export svg | video | process | 0.86 s | 0.17 s | 0.20 | 254 MB | 51 MB | 0.20 |
| sch export bom | video | process | 0.56 s | 0.11 s | 0.20 | 255 MB | 39 MB | 0.15 |
| pcb drc | video | process | 1.84 s | 0.37 s | 0.20 | 598 MB | 125 MB | 0.21 |
| pcb export gerbers | kit-dev-coldfire-xilinx_5213 | process | 0.72 s | 0.14 s | 0.20 | 212 MB | 56 MB | 0.27 |
| pcb upgrade --force | pic_programmer | process | 0.25 s | 0.05 s | 0.19 | 62 MB | 23 MB | 0.37 |
| pcb export pdf | pic_programmer | process | 0.34 s | 0.06 s | 0.19 | 164 MB | 30 MB | 0.19 |
| sch export netlist | kit-dev-coldfire-xilinx_5213 | process | 0.36 s | 0.07 s | 0.19 | 198 MB | 31 MB | 0.16 |
| pcb export gerbers | pic_programmer | process | 0.53 s | 0.10 s | 0.19 | 177 MB | 33 MB | 0.19 |
| pcb export svg | pic_programmer | process | 0.29 s | 0.06 s | 0.19 | 164 MB | 31 MB | 0.19 |
| pcb export odb | video | process | 4.90 s | 0.88 s | 0.18 | 270 MB | 110 MB | 0.41 |
| phase zone-fill | vme-wren | phase | 112.50 s | 20.14 s | 0.18 | 1153 MB | 1002 MB | n/a |
| sch export netlist | pic_programmer | process | 0.25 s | 0.04 s | 0.18 | 165 MB | 25 MB | 0.15 |
| sch export bom | kit-dev-coldfire-xilinx_5213 | process | 0.37 s | 0.06 s | 0.17 | 196 MB | 28 MB | 0.14 |
| sch export netlist | vme-wren | process | 4.74 s | 0.81 s | 0.17 | 1025 MB | 261 MB | 0.25 |
| phase board-load | video | phase | 1.15 s | 0.19 s | 0.17 | 301 MB | 177 MB | n/a |
| pcb render | jetson-agx-thor-baseboard | process | 10.08 s | 1.71 s | 0.17 | 1144 MB | 909 MB | 0.79 |
| phase sch-load | jetson-agx-thor-baseboard | derived | 1.75 s | 0.28 s | 0.16 | n/a | 100 MB | n/a |
| sch export bom | pic_programmer | process | 0.29 s | 0.05 s | 0.16 | 163 MB | 24 MB | 0.15 |
| sch export svg | kit-dev-coldfire-xilinx_5213 | process | 0.80 s | 0.13 s | 0.16 | 192 MB | 35 MB | 0.18 |
| sch export netlist | complex_hierarchy | process | 0.25 s | 0.04 s | 0.16 | 160 MB | 23 MB | 0.15 |
| sch export pdf | complex_hierarchy | process | 0.44 s | 0.07 s | 0.15 | 160 MB | 24 MB | 0.15 |
| pcb upgrade --force | jetson-agx-thor-baseboard | process | 11.28 s | 1.73 s | 0.15 | 773 MB | 493 MB | 0.64 |
| sch erc | jetson-agx-thor-baseboard | process | 3.38 s | 0.52 s | 0.15 | 680 MB | 100 MB | 0.15 |
| sch export svg | vme-wren | process | 4.81 s | 0.72 s | 0.15 | 918 MB | 194 MB | 0.21 |
| pcb export odb | kit-dev-coldfire-xilinx_5213 | process | 2.18 s | 0.33 s | 0.15 | 222 MB | 74 MB | 0.33 |
| sch export svg | jetson-agx-thor-baseboard | process | 4.55 s | 0.68 s | 0.15 | 672 MB | 272 MB | 0.40 |
| sch export bom | complex_hierarchy | process | 0.30 s | 0.04 s | 0.14 | 158 MB | 23 MB | 0.14 |
| sch export pdf | pic_programmer | process | 0.55 s | 0.08 s | 0.14 | 165 MB | 25 MB | 0.15 |
| phase connectivity | jetson-agx-thor-baseboard | phase | 0.46 s | 0.07 s | 0.14 | 917 MB | 706 MB | n/a |
| pcb export gerbers | vme-wren | process | 25.23 s | 3.43 s | 0.14 | 693 MB | 424 MB | 0.61 |
| phase erc | complex_hierarchy | derived | 0.03 s | 0.00 s | 0.13 | n/a | 23 MB | n/a |
| pcb render | vme-wren | process | 23.88 s | 3.10 s | 0.13 | 1888 MB | 1330 MB | 0.70 |
| pcb export dxf | jetson-agx-thor-baseboard | process | 6.87 s | 0.89 s | 0.13 | 629 MB | 320 MB | 0.51 |
| phase sch-load | kit-dev-coldfire-xilinx_5213 | derived | 0.26 s | 0.03 s | 0.13 | n/a | 31 MB | n/a |
| sch erc | complex_hierarchy | process | 0.40 s | 0.05 s | 0.12 | 182 MB | 23 MB | 0.13 |
| sch upgrade --force | kit-dev-coldfire-xilinx_5213 | process | 0.35 s | 0.04 s | 0.12 | 212 MB | 18 MB | 0.08 |
| pcb drc | kit-dev-coldfire-xilinx_5213 | process | 1.01 s | 0.12 s | 0.12 | 464 MB | 84 MB | 0.18 |
| phase connectivity | vme-wren | phase | 0.74 s | 0.09 s | 0.12 | 1153 MB | 1002 MB | n/a |
| pcb export pdf | jetson-agx-thor-baseboard | process | 6.66 s | 0.80 s | 0.12 | 594 MB | 310 MB | 0.52 |
| phase connectivity | video | phase | 0.19 s | 0.02 s | 0.12 | 301 MB | 177 MB | n/a |
| pcb export odb | jetson-agx-thor-baseboard | process | 51.17 s | 5.86 s | 0.11 | 1166 MB | 874 MB | 0.75 |
| sch erc | video | process | 1.48 s | 0.16 s | 0.11 | 427 MB | 43 MB | 0.10 |
| pcb export odb | pic_programmer | process | 1.08 s | 0.11 s | 0.10 | 188 MB | 38 MB | 0.20 |
| sch erc | pic_programmer | process | 0.52 s | 0.05 s | 0.10 | 204 MB | 25 MB | 0.12 |
| pcb drc | pic_programmer | process | 0.70 s | 0.07 s | 0.10 | 252 MB | 47 MB | 0.18 |
| sch upgrade (load only) | pic_programmer | process | 0.45 s | 0.04 s | 0.10 | 170 MB | 15 MB | 0.09 |
| pcb export step | kit-dev-coldfire-xilinx_5213 | process | 8.71 s | 0.83 s | 0.10 | 269 MB | 220 MB | 0.82 |
| sch upgrade --force | complex_hierarchy | process | 0.27 s | 0.03 s | 0.09 | 162 MB | 12 MB | 0.08 |
| pcb export odb | vme-wren | process | 52.27 s | 4.89 s | 0.09 | 835 MB | 499 MB | 0.60 |
| sch upgrade --force | pic_programmer | process | 0.26 s | 0.02 s | 0.09 | 170 MB | 15 MB | 0.09 |
| pcb export svg | jetson-agx-thor-baseboard | process | 6.44 s | 0.59 s | 0.09 | 595 MB | 302 MB | 0.51 |
| pcb drc --refill-zones | jetson-agx-thor-baseboard | process | 90.78 s | 8.07 s | 0.09 | 1070 MB | 662 MB | 0.62 |
| sch erc | vme-wren | process | 12.44 s | 1.10 s | 0.09 | 954 MB | 187 MB | 0.20 |
| pcb export step | jetson-agx-thor-baseboard | process | 5.90 s | 0.52 s | 0.09 | 608 MB | 307 MB | 0.51 |
| pcb export drill | pic_programmer | process | 0.22 s | 0.02 s | 0.09 | 61 MB | 14 MB | 0.23 |
| sch upgrade (load only) | complex_hierarchy | process | 0.37 s | 0.03 s | 0.09 | 157 MB | 12 MB | 0.08 |
| start (version) | - | process | 0.15 s | 0.01 s | 0.09 | 34 MB | 9 MB | 0.27 |
| pcb export pos | pic_programmer | process | 0.26 s | 0.02 s | 0.08 | 61 MB | 14 MB | 0.23 |
| pcb export pos | kit-dev-coldfire-xilinx_5213 | process | 0.33 s | 0.03 s | 0.08 | 96 MB | 22 MB | 0.23 |
| pcb export gerbers | jetson-agx-thor-baseboard | process | 14.28 s | 1.20 s | 0.08 | 591 MB | 345 MB | 0.58 |
| phase erc | pic_programmer | derived | 0.07 s | 0.01 s | 0.08 | n/a | 25 MB | n/a |
| sch upgrade (load only) | kit-dev-coldfire-xilinx_5213 | process | 0.41 s | 0.03 s | 0.08 | 194 MB | 18 MB | 0.09 |
| phase sch-load | vme-wren | derived | 5.04 s | 0.40 s | 0.08 | n/a | 189 MB | n/a |
| pcb export drill | kit-dev-coldfire-xilinx_5213 | process | 0.30 s | 0.02 s | 0.08 | 97 MB | 22 MB | 0.23 |
| phase sch-load | complex_hierarchy | derived | 0.22 s | 0.02 s | 0.08 | n/a | 23 MB | n/a |
| pcb export dxf | vme-wren | process | 18.89 s | 1.46 s | 0.08 | 734 MB | 417 MB | 0.57 |
| pcb drc --refill-zones | vme-wren | process | 246.07 s | 18.52 s | 0.08 | 1396 MB | 985 MB | 0.71 |
| sch upgrade (load only) | video | process | 0.47 s | 0.03 s | 0.07 | 255 MB | 30 MB | 0.12 |
| phase erc | vme-wren | derived | 7.25 s | 0.50 s | 0.07 | n/a | 189 MB | n/a |
| phase drc | kit-dev-coldfire-xilinx_5213 | derived | 0.71 s | 0.05 s | 0.07 | n/a | 109 MB | n/a |
| pcb export pdf | vme-wren | process | 20.76 s | 1.40 s | 0.07 | 689 MB | 420 MB | 0.61 |
| pcb upgrade --force | vme-wren | process | 25.95 s | 1.73 s | 0.07 | 834 MB | 521 MB | 0.62 |
| phase sch-load | pic_programmer | derived | 0.29 s | 0.02 s | 0.07 | n/a | 25 MB | n/a |
| phase drc | pic_programmer | derived | 0.49 s | 0.03 s | 0.06 | n/a | 49 MB | n/a |
| pcb export svg | vme-wren | process | 16.35 s | 0.93 s | 0.06 | 697 MB | 422 MB | 0.61 |
| phase board-load | vme-wren | phase | 17.62 s | 0.97 s | 0.05 | 1153 MB | 1002 MB | n/a |
| sch upgrade --force | video | process | 0.54 s | 0.03 s | 0.05 | 286 MB | 31 MB | 0.11 |
| phase board-load | jetson-agx-thor-baseboard | phase | 7.14 s | 0.38 s | 0.05 | 917 MB | 706 MB | n/a |
| sch erc | kit-dev-coldfire-xilinx_5213 | process | 1.18 s | 0.06 s | 0.05 | 329 MB | 31 MB | 0.09 |
| pcb export drill | video | process | 0.74 s | 0.04 s | 0.05 | 279 MB | 33 MB | 0.12 |
| pcb export step | vme-wren | process | 38.02 s | 1.83 s | 0.05 | 999 MB | 544 MB | 0.54 |
| pcb export ipc2581 | pic_programmer | process | 1.59 s | 0.07 s | 0.05 | 179 MB | 33 MB | 0.18 |
| pcb export pos | video | process | 0.84 s | 0.04 s | 0.04 | 280 MB | 33 MB | 0.12 |
| phase erc | video | derived | 1.01 s | 0.04 s | 0.04 | n/a | 43 MB | n/a |
| phase drc | vme-wren | derived | 73.92 s | 2.84 s | 0.04 | n/a | 1002 MB | n/a |
| pcb drc | jetson-agx-thor-baseboard | process | 48.76 s | 1.83 s | 0.04 | 1001 MB | 655 MB | 0.65 |
| sch upgrade --force | jetson-agx-thor-baseboard | process | 1.73 s | 0.06 s | 0.04 | 1021 MB | 101 MB | 0.10 |
| sch upgrade (load only) | jetson-agx-thor-baseboard | process | 1.91 s | 0.07 s | 0.04 | 1019 MB | 101 MB | 0.10 |
| pcb export pos | jetson-agx-thor-baseboard | process | 5.32 s | 0.18 s | 0.03 | 588 MB | 241 MB | 0.41 |
| sch upgrade --force | vme-wren | process | 4.43 s | 0.13 s | 0.03 | 1214 MB | 112 MB | 0.09 |
| pcb export drill | jetson-agx-thor-baseboard | process | 5.79 s | 0.17 s | 0.03 | 573 MB | 242 MB | 0.42 |
| pcb export ipc2581 | kit-dev-coldfire-xilinx_5213 | process | 7.29 s | 0.21 s | 0.03 | 254 MB | 61 MB | 0.24 |
| pcb drc | vme-wren | process | 91.70 s | 2.68 s | 0.03 | 1236 MB | 782 MB | 0.63 |
| sch upgrade (load only) | vme-wren | process | 5.20 s | 0.15 s | 0.03 | 1230 MB | 110 MB | 0.09 |
| phase drc | jetson-agx-thor-baseboard | derived | 41.46 s | 1.16 s | 0.03 | n/a | 706 MB | n/a |
| pcb export ipc2581 | vme-wren | process | 120.53 s | 2.88 s | 0.02 | 1308 MB | 482 MB | 0.37 |
| pcb export ipc2581 | video | process | 19.91 s | 0.45 s | 0.02 | 315 MB | 95 MB | 0.30 |
| phase erc | kit-dev-coldfire-xilinx_5213 | derived | 0.77 s | 0.01 s | 0.02 | n/a | 31 MB | n/a |
| pcb export drill | vme-wren | process | 15.41 s | 0.22 s | 0.01 | 697 MB | 222 MB | 0.32 |
| pcb export pos | vme-wren | process | 15.89 s | 0.22 s | 0.01 | 695 MB | 221 MB | 0.32 |
| pcb export ipc2581 | jetson-agx-thor-baseboard | process | timeout | 3.62 s | n/a | n/a | 552 MB | n/a |
| pcb export step | video | process | exit 2 | 1.05 s | n/a | n/a | 247 MB | n/a |

## Five worst ratios

1. phase board-load on pic_programmer: 0.59 (KiCad 0.07 s, Kelvin 0.04 s)
1. phase zone-fill on kit-dev-coldfire-xilinx_5213: 0.55 (KiCad 0.52 s, Kelvin 0.28 s)
1. phase zone-fill on pic_programmer: 0.40 (KiCad 0.32 s, Kelvin 0.13 s)
1. pcb export step on pic_programmer: 0.37 (KiCad 1.51 s, Kelvin 0.56 s)
1. phase board-load on kit-dev-coldfire-xilinx_5213: 0.36 (KiCad 0.15 s, Kelvin 0.05 s)

## Five largest Kelvin times

1. phase zone-fill on vme-wren: 20.14 s (KiCad 112.50 s)
1. pcb drc --refill-zones on vme-wren: 18.52 s (KiCad 246.07 s)
1. pcb drc --refill-zones on jetson-agx-thor-baseboard: 8.07 s (KiCad 90.78 s)
1. pcb export odb on jetson-agx-thor-baseboard: 5.86 s (KiCad 51.17 s)
1. pcb export odb on vme-wren: 4.89 s (KiCad 52.27 s)

## Work checks

Rows where the two sides report different output counts (files, report items, zones, fill outlines):

- pcb export ipc2581 on jetson-agx-thor-baseboard: files: KiCad 0, Kelvin 1

## Notes on derived rows

- phase drc: KiCad: `pcb drc` process time minus `start (version)` minus the Python `LoadBoard` time; `pcbnew.WriteDRCReport` asserts in `Pgm()` outside the GUI
- phase erc: KiCad: `sch erc` minus `sch upgrade` without `--force`; Kelvin: the ERC tests after the connection graph
- phase sch-load: KiCad: `sch upgrade` without `--force` (load and connection graph, no save) minus `start (version)`; Kelvin: load plus connection graph
