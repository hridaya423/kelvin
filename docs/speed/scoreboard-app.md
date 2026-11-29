# Scoreboard: the app

Date 2026-11-29. `dev` at `9397b8baf`, measured from `0fd68a764`. Profile `perf`. Command:

```
cargo build --profile perf -p kelvin-app --bin kelvin-app -p kelvin-render --example pcb_bench --example sch_snap && cargo xtask bench-app
```

`cargo` and `rustc` processes at the start: 1.

| Measurement | Board | Adapter | n | p50 | p95 | max | Unit | Bar | Result | Note |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| app start to first frame | none | RTX 4070 Ti | 5 | 573.0 | 720.2 | 720.2 | ms |  |  |  |
| open board to first frame | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 6435.4 | 7110.4 | 7110.4 | ms |  |  |  |
| open: engine open (parse and load) | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 2212.0 | 2365.0 | 2365.0 | ms |  |  |  |
| open: connectivity (own thread) | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 1049.0 | 1149.0 | 1149.0 | ms |  |  |  |
| open: schematic scene build | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 40.0 | 50.0 | 50.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 2755.0 | 3220.0 | 3220.0 | ms |  |  |  |
| open: GPU upload | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 155.2 | 156.9 | 156.9 | ms |  |  |  |
| open: first frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 870.4 | 993.9 | 993.9 | ms |  |  |  |
| open: first frame GPU and readback | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 1.5 | 1.7 | 1.7 | ms |  |  |  |
| open: GPU init | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 312.2 | 350.2 | 350.2 | ms |  |  |  |
| open board to first frame | vme-wren | RTX 4070 Ti | 5 | 13006.8 | 13537.7 | 13537.7 | ms |  |  |  |
| open: engine open (parse and load) | vme-wren | RTX 4070 Ti | 5 | 5475.0 | 5564.0 | 5564.0 | ms |  |  |  |
| open: connectivity (own thread) | vme-wren | RTX 4070 Ti | 5 | 4410.0 | 4578.0 | 4578.0 | ms |  |  |  |
| open: schematic scene build | vme-wren | RTX 4070 Ti | 5 | 47.0 | 54.0 | 54.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | vme-wren | RTX 4070 Ti | 5 | 5726.0 | 5864.0 | 5864.0 | ms |  |  |  |
| open: GPU upload | vme-wren | RTX 4070 Ti | 5 | 210.0 | 217.9 | 217.9 | ms |  |  |  |
| open: first frame CPU | vme-wren | RTX 4070 Ti | 5 | 1200.1 | 1386.3 | 1386.3 | ms |  |  |  |
| open: first frame GPU and readback | vme-wren | RTX 4070 Ti | 5 | 1.5 | 3.1 | 3.1 | ms |  |  |  |
| open: GPU init | vme-wren | RTX 4070 Ti | 5 | 311.3 | 400.6 | 400.6 | ms |  |  |  |
| open board to first frame | pic_programmer | RTX 4070 Ti | 5 | 814.4 | 944.0 | 944.0 | ms |  |  |  |
| open: engine open (parse and load) | pic_programmer | RTX 4070 Ti | 5 | 66.0 | 73.0 | 73.0 | ms |  |  |  |
| open: connectivity (own thread) | pic_programmer | RTX 4070 Ti | 5 | 50.0 | 51.0 | 51.0 | ms |  |  |  |
| open: schematic scene build | pic_programmer | RTX 4070 Ti | 5 | 30.0 | 31.0 | 31.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | pic_programmer | RTX 4070 Ti | 5 | 24.0 | 26.0 | 26.0 | ms |  |  |  |
| open: GPU upload | pic_programmer | RTX 4070 Ti | 5 | 2.7 | 5.4 | 5.4 | ms |  |  |  |
| open: first frame CPU | pic_programmer | RTX 4070 Ti | 5 | 426.6 | 557.5 | 557.5 | ms |  |  |  |
| open: first frame GPU and readback | pic_programmer | RTX 4070 Ti | 5 | 1.0 | 1.2 | 1.2 | ms |  |  |  |
| open: GPU init | pic_programmer | RTX 4070 Ti | 5 | 208.3 | 232.0 | 232.0 | ms |  |  |  |
| app start to first frame | none | UHD 770 | 5 | 469.5 | 946.6 | 946.6 | ms |  |  |  |
| open board to first frame | jetson-agx-thor-baseboard | UHD 770 | 5 | 6784.9 | 7244.5 | 7244.5 | ms |  |  |  |
| open: engine open (parse and load) | jetson-agx-thor-baseboard | UHD 770 | 5 | 2206.0 | 2405.0 | 2405.0 | ms |  |  |  |
| open: connectivity (own thread) | jetson-agx-thor-baseboard | UHD 770 | 5 | 1052.0 | 1395.0 | 1395.0 | ms |  |  |  |
| open: schematic scene build | jetson-agx-thor-baseboard | UHD 770 | 5 | 39.0 | 42.0 | 42.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | jetson-agx-thor-baseboard | UHD 770 | 5 | 2950.0 | 3061.0 | 3061.0 | ms |  |  |  |
| open: GPU upload | jetson-agx-thor-baseboard | UHD 770 | 5 | 160.5 | 199.1 | 199.1 | ms |  |  |  |
| open: first frame CPU | jetson-agx-thor-baseboard | UHD 770 | 5 | 1049.3 | 1126.6 | 1126.6 | ms |  |  |  |
| open: first frame GPU and readback | jetson-agx-thor-baseboard | UHD 770 | 5 | 1.4 | 1.5 | 1.5 | ms |  |  |  |
| open: GPU init | jetson-agx-thor-baseboard | UHD 770 | 5 | 124.6 | 142.6 | 142.6 | ms |  |  |  |
| open board to first frame | vme-wren | UHD 770 | 5 | 13134.0 | 14259.2 | 14259.2 | ms |  |  |  |
| open: engine open (parse and load) | vme-wren | UHD 770 | 5 | 5170.0 | 5835.0 | 5835.0 | ms |  |  |  |
| open: connectivity (own thread) | vme-wren | UHD 770 | 5 | 4384.0 | 4890.0 | 4890.0 | ms |  |  |  |
| open: schematic scene build | vme-wren | UHD 770 | 5 | 50.0 | 57.0 | 57.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | vme-wren | UHD 770 | 5 | 5946.0 | 6432.0 | 6432.0 | ms |  |  |  |
| open: GPU upload | vme-wren | UHD 770 | 5 | 185.6 | 241.5 | 241.5 | ms |  |  |  |
| open: first frame CPU | vme-wren | UHD 770 | 5 | 1248.0 | 1848.2 | 1848.2 | ms |  |  |  |
| open: first frame GPU and readback | vme-wren | UHD 770 | 5 | 1.5 | 1.5 | 1.5 | ms |  |  |  |
| open: GPU init | vme-wren | UHD 770 | 5 | 113.9 | 607.0 | 607.0 | ms |  |  |  |
| open board to first frame | pic_programmer | UHD 770 | 5 | 725.1 | 808.6 | 808.6 | ms |  |  |  |
| open: engine open (parse and load) | pic_programmer | UHD 770 | 5 | 69.0 | 86.0 | 86.0 | ms |  |  |  |
| open: connectivity (own thread) | pic_programmer | UHD 770 | 5 | 53.0 | 62.0 | 62.0 | ms |  |  |  |
| open: schematic scene build | pic_programmer | UHD 770 | 5 | 30.0 | 37.0 | 37.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | pic_programmer | UHD 770 | 5 | 27.0 | 30.0 | 30.0 | ms |  |  |  |
| open: GPU upload | pic_programmer | UHD 770 | 5 | 3.2 | 5.8 | 5.8 | ms |  |  |  |
| open: first frame CPU | pic_programmer | UHD 770 | 5 | 451.6 | 472.7 | 472.7 | ms |  |  |  |
| open: first frame GPU and readback | pic_programmer | UHD 770 | 5 | 1.2 | 1.2 | 1.2 | ms |  |  |  |
| open: GPU init | pic_programmer | UHD 770 | 5 | 79.2 | 84.4 | 84.4 | ms |  |  |  |
| scene build (BoardScene::build) | jetson-agx-thor-baseboard | CPU | 6 | 2797.0 | 2940.0 | 2940.0 | ms |  |  |  |
| board parse (file read and parse_board) | jetson-agx-thor-baseboard | CPU | 3 | 640.0 | 664.0 | 664.0 | ms |  |  |  |
| connectivity build | jetson-agx-thor-baseboard | CPU | 3 | 892.0 | 1193.0 | 1193.0 | ms |  |  |  |
| scene build (BoardScene::build) | vme-wren | CPU | 6 | 5475.0 | 6980.0 | 6980.0 | ms |  |  |  |
| board parse (file read and parse_board) | vme-wren | CPU | 3 | 459.0 | 473.0 | 473.0 | ms |  |  |  |
| connectivity build | vme-wren | CPU | 3 | 3522.0 | 3573.0 | 3573.0 | ms |  |  |  |
| scene build (BoardScene::build) | pic_programmer | CPU | 6 | 19.0 | 23.0 | 23.0 | ms |  |  |  |
| board parse (file read and parse_board) | pic_programmer | CPU | 3 | 7.0 | 8.0 | 8.0 | ms |  |  |  |
| connectivity build | pic_programmer | CPU | 3 | 64.0 | 66.0 | 66.0 | ms |  |  |  |
| schematic scene build (each sheet) | jetson-agx-thor-baseboard | CPU | 42 | 42.1 | 54.3 | 78.2 | ms |  |  | largest sheet: page 3, 69426 primitives |
| pan frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 437 | 10.4 | 13.8 | 25.5 | ms | 8.33 | fail |  |
| pan canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 199 | 4.9 | 6.1 | 53.4 | ms | 8.33 | fail (max) | scene p50 3.17 p95 3.98 max 29.33; ui+composite p50 1.72 p95 2.08 max 24.02; summed per column |
| zoom step frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 577 | 6.4 | 8.3 | 27.0 | ms | 8.33 | fail (max) |  |
| zoom step canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 239 | 4.0 | 4.7 | 52.2 | ms | 8.33 | fail (max) | scene p50 2.70 p95 3.24 max 29.69; ui+composite p50 1.31 p95 1.50 max 22.51; summed per column |
| zoom to fit frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 243 | 6.8 | 8.0 | 10.4 | ms | 8.33 | fail (max) |  |
| zoom to fit canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 279 | 3.9 | 4.9 | 48.6 | ms | 8.33 | fail (max) | scene p50 2.43 p95 3.24 max 27.73; ui+composite p50 1.44 p95 1.64 max 20.87; summed per column |
| click (selection) frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 276 | 7.9 | 14.6 | 780.9 | ms | 8.33 | fail |  |
| click (selection) canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 455 | 5.4 | 12.4 | 47.9 | ms | 8.33 | fail | scene p50 3.51 p95 9.32 max 23.92; ui+composite p50 1.89 p95 3.08 max 23.94; summed per column |
| drag of one footprint frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 301 | 10.1 | 15.3 | 19.9 | ms | 8.33 | fail |  |
| drag of one footprint canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 159 | 4.9 | 6.1 | 6.7 | ms | 8.33 | pass | scene p50 3.22 p95 3.99 max 4.18; ui+composite p50 1.69 p95 2.08 max 2.53; summed per column |
| window resize frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 436 | 7.0 | 8.5 | 10.8 | ms | 8.33 | fail |  |
| window resize canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 223 | 3.7 | 4.8 | 54.4 | ms | 8.33 | fail (max) | scene p50 2.65 p95 3.15 max 28.07; ui+composite p50 1.07 p95 1.61 max 26.28; summed per column |
| pan frame CPU | jetson-agx-thor-baseboard | UHD 770 | 437 | 11.7 | 14.5 | 23.9 | ms | 16.7 | fail (max) |  |
| pan canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 199 | 76.3 | 80.2 | 83.5 | ms | 16.7 | fail | scene p50 49.29 p95 49.62 max 50.76; ui+composite p50 26.99 p95 30.56 max 32.70; summed per column |
| zoom step frame CPU | jetson-agx-thor-baseboard | UHD 770 | 577 | 9.2 | 11.2 | 28.9 | ms | 16.7 | fail (max) |  |
| zoom step canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 239 | 77.9 | 81.6 | 86.1 | ms | 16.7 | fail | scene p50 49.29 p95 50.05 max 52.25; ui+composite p50 28.66 p95 31.58 max 33.90; summed per column |
| zoom to fit frame CPU | jetson-agx-thor-baseboard | UHD 770 | 243 | 9.3 | 11.0 | 11.8 | ms | 16.7 | pass |  |
| zoom to fit canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 279 | 77.4 | 81.6 | 85.4 | ms | 16.7 | fail | scene p50 49.24 p95 49.89 max 50.42; ui+composite p50 28.18 p95 31.75 max 34.94; summed per column |
| click (selection) frame CPU | jetson-agx-thor-baseboard | UHD 770 | 276 | 11.2 | 18.3 | 862.0 | ms | 16.7 | fail |  |
| click (selection) canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 455 | 76.8 | 80.0 | 83.5 | ms | 16.7 | fail | scene p50 49.37 p95 49.60 max 49.97; ui+composite p50 27.46 p95 30.39 max 33.55; summed per column |
| drag of one footprint frame CPU | jetson-agx-thor-baseboard | UHD 770 | 301 | 12.5 | 18.6 | 23.1 | ms | 16.7 | fail |  |
| drag of one footprint canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 159 | 77.1 | 77.5 | 78.4 | ms | 16.7 | fail | scene p50 49.33 p95 49.55 max 49.84; ui+composite p50 27.79 p95 27.98 max 28.57; summed per column |
| window resize frame CPU | jetson-agx-thor-baseboard | UHD 770 | 436 | 8.8 | 11.1 | 20.1 | ms | 16.7 | fail (max) |  |
| window resize canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 223 | 72.5 | 77.5 | 81.0 | ms | 16.7 | fail | scene p50 49.26 p95 49.44 max 50.16; ui+composite p50 23.23 p95 28.04 max 30.80; summed per column |
| memory at rest (working set) | jetson-agx-thor-baseboard | RTX 4070 Ti | 3 | 1172.6 | 1173.2 | 1173.2 | MB |  |  |  |
| memory at rest (working set) | vme-wren | RTX 4070 Ti | 3 | 1089.7 | 1090.7 | 1090.7 | MB |  |  |  |
| memory at rest (working set) | pic_programmer | RTX 4070 Ti | 3 | 238.0 | 238.3 | 238.3 | MB |  |  |  |
| memory at rest (working set) | jetson-agx-thor-baseboard | UHD 770 | 3 | 2114.1 | 2120.8 | 2120.8 | MB |  |  |  |
| memory at rest (working set) | vme-wren | UHD 770 | 3 | 2089.3 | 2103.5 | 2103.5 | MB |  |  |  |
| memory at rest (working set) | pic_programmer | UHD 770 | 3 | 436.7 | 437.6 | 437.6 | MB |  |  |  |

GPU rows: the canvas GPU timer over the whole run of the gesture (scene pass plus UI and composite), from the app's `canvas:` summary lines; n is the count of GPU timer readings over the run. Each figure of a GPU row is the sum of that figure of the scene pass and of the UI and composite pass: an approximation of the frame's GPU time, and an upper bound for p95 and max.

Adapters:

- wgpu adapter list of a session-0 process (pcb_bench): Intel(R) UHD Graphics 770; NVIDIA GeForce RTX 4070 Ti
