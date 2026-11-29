# Scoreboard: the app

Date 2026-11-29. `dev` at `313a4e22d`, measured from `e91b4687f`. Profile `perf`. Command:

```
cargo build --profile perf -p kelvin-app --bin kelvin-app -p kelvin-render --example pcb_bench --example sch_snap && cargo xtask bench-app
```

`cargo` and `rustc` processes at the start: 1.

| Measurement | Board | Adapter | n | p50 | p95 | max | Unit | Bar | Result | Note |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| app start to first frame | none | RTX 4070 Ti | 5 | 528.7 | 556.6 | 556.6 | ms |  |  |  |
| open board to first frame | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 6072.6 | 6262.3 | 6262.3 | ms |  |  |  |
| open: engine open (parse and load) | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 2120.0 | 2393.0 | 2393.0 | ms |  |  |  |
| open: connectivity (own thread) | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 991.0 | 1040.0 | 1040.0 | ms |  |  |  |
| open: schematic scene build | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 37.0 | 37.0 | 37.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 2495.0 | 2881.0 | 2881.0 | ms |  |  |  |
| open: GPU upload | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 127.9 | 146.5 | 146.5 | ms |  |  |  |
| open: first frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 731.8 | 960.6 | 960.6 | ms |  |  |  |
| open: first frame GPU and readback | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 1.3 | 1.6 | 1.6 | ms |  |  |  |
| open: GPU init | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 289.4 | 334.9 | 334.9 | ms |  |  |  |
| open board to first frame | vme-wren | RTX 4070 Ti | 5 | 11901.2 | 12001.1 | 12001.1 | ms |  |  |  |
| open: engine open (parse and load) | vme-wren | RTX 4070 Ti | 5 | 4773.0 | 4922.0 | 4922.0 | ms |  |  |  |
| open: connectivity (own thread) | vme-wren | RTX 4070 Ti | 5 | 4204.0 | 4491.0 | 4491.0 | ms |  |  |  |
| open: schematic scene build | vme-wren | RTX 4070 Ti | 5 | 52.0 | 53.0 | 53.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | vme-wren | RTX 4070 Ti | 5 | 5470.0 | 5675.0 | 5675.0 | ms |  |  |  |
| open: GPU upload | vme-wren | RTX 4070 Ti | 5 | 169.2 | 174.5 | 174.5 | ms |  |  |  |
| open: first frame CPU | vme-wren | RTX 4070 Ti | 5 | 976.2 | 1022.8 | 1022.8 | ms |  |  |  |
| open: first frame GPU and readback | vme-wren | RTX 4070 Ti | 5 | 1.4 | 1.5 | 1.5 | ms |  |  |  |
| open: GPU init | vme-wren | RTX 4070 Ti | 5 | 289.8 | 333.4 | 333.4 | ms |  |  |  |
| open board to first frame | pic_programmer | RTX 4070 Ti | 5 | 696.7 | 722.4 | 722.4 | ms |  |  |  |
| open: engine open (parse and load) | pic_programmer | RTX 4070 Ti | 5 | 61.0 | 61.0 | 61.0 | ms |  |  |  |
| open: connectivity (own thread) | pic_programmer | RTX 4070 Ti | 5 | 46.0 | 48.0 | 48.0 | ms |  |  |  |
| open: schematic scene build | pic_programmer | RTX 4070 Ti | 5 | 29.0 | 29.0 | 29.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | pic_programmer | RTX 4070 Ti | 5 | 24.0 | 24.0 | 24.0 | ms |  |  |  |
| open: GPU upload | pic_programmer | RTX 4070 Ti | 5 | 2.5 | 2.6 | 2.6 | ms |  |  |  |
| open: first frame CPU | pic_programmer | RTX 4070 Ti | 5 | 360.3 | 375.2 | 375.2 | ms |  |  |  |
| open: first frame GPU and readback | pic_programmer | RTX 4070 Ti | 5 | 1.0 | 1.8 | 1.8 | ms |  |  |  |
| open: GPU init | pic_programmer | RTX 4070 Ti | 5 | 181.8 | 187.5 | 187.5 | ms |  |  |  |
| app start to first frame | none | UHD 770 | 5 | 485.9 | 930.9 | 930.9 | ms |  |  |  |
| open board to first frame | jetson-agx-thor-baseboard | UHD 770 | 5 | 7664.6 | 8193.2 | 8193.2 | ms |  |  |  |
| open: engine open (parse and load) | jetson-agx-thor-baseboard | UHD 770 | 5 | 2160.0 | 2329.0 | 2329.0 | ms |  |  |  |
| open: connectivity (own thread) | jetson-agx-thor-baseboard | UHD 770 | 5 | 1059.0 | 1146.0 | 1146.0 | ms |  |  |  |
| open: schematic scene build | jetson-agx-thor-baseboard | UHD 770 | 5 | 40.0 | 45.0 | 45.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | jetson-agx-thor-baseboard | UHD 770 | 5 | 2812.0 | 3038.0 | 3038.0 | ms |  |  |  |
| open: GPU upload | jetson-agx-thor-baseboard | UHD 770 | 5 | 567.6 | 667.7 | 667.7 | ms |  |  |  |
| open: first frame CPU | jetson-agx-thor-baseboard | UHD 770 | 5 | 2010.4 | 2026.8 | 2026.8 | ms |  |  |  |
| open: first frame GPU and readback | jetson-agx-thor-baseboard | UHD 770 | 5 | 1.5 | 1.6 | 1.6 | ms |  |  |  |
| open: GPU init | jetson-agx-thor-baseboard | UHD 770 | 5 | 119.9 | 144.6 | 144.6 | ms |  |  |  |
| open board to first frame | vme-wren | UHD 770 | 5 | 13704.6 | 14460.4 | 14460.4 | ms |  |  |  |
| open: engine open (parse and load) | vme-wren | UHD 770 | 5 | 5228.0 | 5410.0 | 5410.0 | ms |  |  |  |
| open: connectivity (own thread) | vme-wren | UHD 770 | 5 | 4353.0 | 4567.0 | 4567.0 | ms |  |  |  |
| open: schematic scene build | vme-wren | UHD 770 | 5 | 50.0 | 53.0 | 53.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | vme-wren | UHD 770 | 5 | 5720.0 | 6036.0 | 6036.0 | ms |  |  |  |
| open: GPU upload | vme-wren | UHD 770 | 5 | 670.5 | 700.7 | 700.7 | ms |  |  |  |
| open: first frame CPU | vme-wren | UHD 770 | 5 | 2066.3 | 2139.6 | 2139.6 | ms |  |  |  |
| open: first frame GPU and readback | vme-wren | UHD 770 | 5 | 1.2 | 1.5 | 1.5 | ms |  |  |  |
| open: GPU init | vme-wren | UHD 770 | 5 | 115.5 | 122.9 | 122.9 | ms |  |  |  |
| open board to first frame | pic_programmer | UHD 770 | 5 | 657.7 | 1191.1 | 1191.1 | ms |  |  |  |
| open: engine open (parse and load) | pic_programmer | UHD 770 | 5 | 62.0 | 66.0 | 66.0 | ms |  |  |  |
| open: connectivity (own thread) | pic_programmer | UHD 770 | 5 | 48.0 | 50.0 | 50.0 | ms |  |  |  |
| open: schematic scene build | pic_programmer | UHD 770 | 5 | 29.0 | 32.0 | 32.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | pic_programmer | UHD 770 | 5 | 24.0 | 27.0 | 27.0 | ms |  |  |  |
| open: GPU upload | pic_programmer | UHD 770 | 5 | 3.3 | 3.8 | 3.8 | ms |  |  |  |
| open: first frame CPU | pic_programmer | UHD 770 | 5 | 396.1 | 415.5 | 415.5 | ms |  |  |  |
| open: first frame GPU and readback | pic_programmer | UHD 770 | 5 | 1.0 | 1.1 | 1.1 | ms |  |  |  |
| open: GPU init | pic_programmer | UHD 770 | 5 | 60.5 | 566.6 | 566.6 | ms |  |  |  |
| scene build (BoardScene::build) | jetson-agx-thor-baseboard | CPU | 6 | 2801.0 | 3260.0 | 3260.0 | ms |  |  |  |
| board parse (file read and parse_board) | jetson-agx-thor-baseboard | CPU | 3 | 553.0 | 737.0 | 737.0 | ms |  |  |  |
| connectivity build | jetson-agx-thor-baseboard | CPU | 3 | 896.0 | 1041.0 | 1041.0 | ms |  |  |  |
| scene build (BoardScene::build) | vme-wren | CPU | 6 | 4948.0 | 5497.0 | 5497.0 | ms |  |  |  |
| board parse (file read and parse_board) | vme-wren | CPU | 3 | 413.0 | 417.0 | 417.0 | ms |  |  |  |
| connectivity build | vme-wren | CPU | 3 | 2707.0 | 3022.0 | 3022.0 | ms |  |  |  |
| scene build (BoardScene::build) | pic_programmer | CPU | 6 | 13.0 | 13.0 | 13.0 | ms |  |  |  |
| board parse (file read and parse_board) | pic_programmer | CPU | 3 | 5.0 | 5.0 | 5.0 | ms |  |  |  |
| connectivity build | pic_programmer | CPU | 3 | 42.0 | 42.0 | 42.0 | ms |  |  |  |
| schematic scene build (each sheet) | jetson-agx-thor-baseboard | CPU | 42 | 35.0 | 40.7 | 43.5 | ms |  |  | largest sheet: page 3, 69426 primitives |
| pan frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 437 | 7.3 | 10.0 | 11.8 | ms | 8.33 | fail |  |
| pan canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 199 | 3.5 | 4.2 | 59.8 | ms | 8.33 | fail (max) | scene p50 2.36 p95 2.77 max 36.43; ui+composite p50 1.14 p95 1.42 max 23.37; summed per column |
| zoom step frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 577 | 5.1 | 7.1 | 8.6 | ms | 8.33 | fail (max) |  |
| zoom step canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 239 | 3.1 | 3.6 | 56.2 | ms | 8.33 | fail (max) | scene p50 2.10 p95 2.48 max 34.48; ui+composite p50 0.96 p95 1.08 max 21.68; summed per column |
| zoom to fit frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 243 | 5.1 | 6.7 | 9.4 | ms | 8.33 | fail (max) |  |
| zoom to fit canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 279 | 3.1 | 3.8 | 53.4 | ms | 8.33 | fail (max) | scene p50 2.11 p95 2.52 max 24.80; ui+composite p50 1.00 p95 1.32 max 28.61; summed per column |
| click (selection) frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 276 | 5.4 | 9.5 | 22937.2 | ms | 8.33 | fail |  |
| click (selection) canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 455 | 2.9 | 10.0 | 52.2 | ms | 8.33 | fail | scene p50 1.99 p95 7.52 max 30.97; ui+composite p50 0.88 p95 2.46 max 21.25; summed per column |
| drag of one footprint frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 301 | 8.5 | 12.7 | 16.3 | ms | 8.33 | fail |  |
| drag of one footprint canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 159 | 3.9 | 5.0 | 5.8 | ms | 8.33 | pass | scene p50 2.62 p95 3.25 max 3.71; ui+composite p50 1.27 p95 1.70 max 2.06; summed per column |
| window resize frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 436 | 4.3 | 6.3 | 9.1 | ms | 8.33 | fail (max) |  |
| window resize canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 223 | 2.8 | 3.2 | 53.2 | ms | 8.33 | fail (max) | scene p50 2.04 p95 2.27 max 28.76; ui+composite p50 0.79 p95 0.97 max 24.43; summed per column |
| pan frame CPU | jetson-agx-thor-baseboard | UHD 770 | 437 | 8.8 | 12.1 | 14.2 | ms | 16.7 | pass |  |
| pan canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 199 | 75.9 | 79.4 | 82.4 | ms | 16.7 | fail | scene p50 49.12 p95 49.22 max 50.00; ui+composite p50 26.77 p95 30.15 max 32.38; summed per column |
| zoom step frame CPU | jetson-agx-thor-baseboard | UHD 770 | 577 | 7.3 | 9.7 | 12.0 | ms | 16.7 | pass |  |
| zoom step canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 239 | 77.4 | 80.9 | 84.0 | ms | 16.7 | fail | scene p50 49.14 p95 49.74 max 50.52; ui+composite p50 28.28 p95 31.17 max 33.48; summed per column |
| zoom to fit frame CPU | jetson-agx-thor-baseboard | UHD 770 | 243 | 8.5 | 20.8 | 54.3 | ms | 16.7 | fail |  |
| zoom to fit canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 279 | 77.4 | 82.4 | 87.6 | ms | 16.7 | fail | scene p50 49.16 p95 49.99 max 51.29; ui+composite p50 28.21 p95 32.45 max 36.27; summed per column |
| click (selection) frame CPU | jetson-agx-thor-baseboard | UHD 770 | 276 | 8.6 | 12.3 | 24510.8 | ms | 16.7 | fail (max) |  |
| click (selection) canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 455 | 76.4 | 79.4 | 82.5 | ms | 16.7 | fail | scene p50 49.18 p95 49.30 max 49.55; ui+composite p50 27.21 p95 30.09 max 32.97; summed per column |
| drag of one footprint frame CPU | jetson-agx-thor-baseboard | UHD 770 | 301 | 9.4 | 13.0 | 16.4 | ms | 16.7 | pass |  |
| drag of one footprint canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 159 | 76.7 | 76.9 | 80.4 | ms | 16.7 | fail | scene p50 49.16 p95 49.21 max 49.46; ui+composite p50 27.58 p95 27.69 max 30.99; summed per column |
| window resize frame CPU | jetson-agx-thor-baseboard | UHD 770 | 436 | 7.8 | 9.9 | 12.7 | ms | 16.7 | pass |  |
| window resize canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 223 | 72.4 | 77.2 | 81.0 | ms | 16.7 | fail | scene p50 49.16 p95 49.31 max 50.28; ui+composite p50 23.24 p95 27.89 max 30.74; summed per column |
| memory at rest (working set) | jetson-agx-thor-baseboard | RTX 4070 Ti | 3 | 1352.3 | 1352.8 | 1352.8 | MB |  |  |  |
| memory at rest (working set) | vme-wren | RTX 4070 Ti | 3 | 1256.8 | 1261.3 | 1261.3 | MB |  |  |  |
| memory at rest (working set) | pic_programmer | RTX 4070 Ti | 3 | 236.6 | 236.9 | 236.9 | MB |  |  |  |
| memory at rest (working set) | jetson-agx-thor-baseboard | UHD 770 | 3 | 2111.4 | 2113.6 | 2113.6 | MB |  |  |  |
| memory at rest (working set) | vme-wren | UHD 770 | 3 | 2089.8 | 2093.1 | 2093.1 | MB |  |  |  |
| memory at rest (working set) | pic_programmer | UHD 770 | 3 | 436.3 | 437.2 | 437.2 | MB |  |  |  |

GPU rows: the canvas GPU timer over the whole run of the gesture (scene pass plus UI and composite), from the app's `canvas:` summary lines; n is the count of GPU timer readings over the run. Each figure of a GPU row is the sum of that figure of the scene pass and of the UI and composite pass: an approximation of the frame's GPU time, and an upper bound for p95 and max.

Adapters:

- wgpu adapter list of a session-0 process (pcb_bench): Intel(R) UHD Graphics 770; NVIDIA GeForce RTX 4070 Ti
