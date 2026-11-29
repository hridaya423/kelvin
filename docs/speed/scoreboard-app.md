# Scoreboard: the app

Date 2026-11-29. `dev` at `84f15f1a5`, measured from `804f61011`. Profile `perf`. Command:

```
cargo build --profile perf -p kelvin-app --bin kelvin-app -p kelvin-render --example pcb_bench --example sch_snap && cargo xtask bench-app
```

`cargo` and `rustc` processes at the start: 15.

| Measurement | Board | Adapter | n | p50 | p95 | max | Unit | Bar | Result | Note |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| app start to first frame | none | RTX 4070 Ti | 5 | 1074.8 | 1740.9 | 1740.9 | ms |  |  |  |
| open board to first frame | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 7919.8 | 9667.0 | 9667.0 | ms |  |  |  |
| open: engine open (parse and load) | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 3820.0 | 4578.0 | 4578.0 | ms |  |  |  |
| open: connectivity (own thread) | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 2234.0 | 3676.0 | 3676.0 | ms |  |  |  |
| open: schematic scene build | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 74.0 | 77.0 | 77.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 1635.0 | 2152.0 | 2152.0 | ms |  |  |  |
| open: GPU upload | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 195.3 | 383.9 | 383.9 | ms |  |  |  |
| open: first frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 1623.0 | 1763.8 | 1763.8 | ms |  |  |  |
| open: first frame GPU and readback | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 2.4 | 4.1 | 4.1 | ms |  |  |  |
| open: GPU init | jetson-agx-thor-baseboard | RTX 4070 Ti | 5 | 508.6 | 537.4 | 537.4 | ms |  |  |  |
| open board to first frame | vme-wren | RTX 4070 Ti | 5 | 25918.4 | 48658.7 | 48658.7 | ms |  |  |  |
| open: engine open (parse and load) | vme-wren | RTX 4070 Ti | 5 | 14284.0 | 34534.0 | 34534.0 | ms |  |  |  |
| open: connectivity (own thread) | vme-wren | RTX 4070 Ti | 5 | 13965.0 | 19951.0 | 19951.0 | ms |  |  |  |
| open: schematic scene build | vme-wren | RTX 4070 Ti | 5 | 74.0 | 152.0 | 152.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | vme-wren | RTX 4070 Ti | 5 | 2732.0 | 6902.0 | 6902.0 | ms |  |  |  |
| open: GPU upload | vme-wren | RTX 4070 Ti | 5 | 364.0 | 415.3 | 415.3 | ms |  |  |  |
| open: first frame CPU | vme-wren | RTX 4070 Ti | 5 | 6880.4 | 9531.9 | 9531.9 | ms |  |  |  |
| open: first frame GPU and readback | vme-wren | RTX 4070 Ti | 5 | 2.2 | 3.3 | 3.3 | ms |  |  |  |
| open: GPU init | vme-wren | RTX 4070 Ti | 5 | 472.6 | 806.1 | 806.1 | ms |  |  |  |
| open board to first frame | pic_programmer | RTX 4070 Ti | 5 | 1573.4 | 1639.2 | 1639.2 | ms |  |  |  |
| open: engine open (parse and load) | pic_programmer | RTX 4070 Ti | 5 | 118.0 | 139.0 | 139.0 | ms |  |  |  |
| open: connectivity (own thread) | pic_programmer | RTX 4070 Ti | 5 | 92.0 | 93.0 | 93.0 | ms |  |  |  |
| open: schematic scene build | pic_programmer | RTX 4070 Ti | 5 | 57.0 | 64.0 | 64.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | pic_programmer | RTX 4070 Ti | 5 | 36.0 | 44.0 | 44.0 | ms |  |  |  |
| open: GPU upload | pic_programmer | RTX 4070 Ti | 5 | 5.4 | 7.9 | 7.9 | ms |  |  |  |
| open: first frame CPU | pic_programmer | RTX 4070 Ti | 5 | 848.5 | 940.9 | 940.9 | ms |  |  |  |
| open: first frame GPU and readback | pic_programmer | RTX 4070 Ti | 5 | 1.7 | 2.3 | 2.3 | ms |  |  |  |
| open: GPU init | pic_programmer | RTX 4070 Ti | 5 | 362.0 | 416.1 | 416.1 | ms |  |  |  |
| app start to first frame | none | UHD 770 | 5 | 1555.4 | 2773.5 | 2773.5 | ms |  |  |  |
| open board to first frame | jetson-agx-thor-baseboard | UHD 770 | 5 | 11761.5 | 15035.8 | 15035.8 | ms |  |  |  |
| open: engine open (parse and load) | jetson-agx-thor-baseboard | UHD 770 | 5 | 4705.0 | 6071.0 | 6071.0 | ms |  |  |  |
| open: connectivity (own thread) | jetson-agx-thor-baseboard | UHD 770 | 5 | 3036.0 | 3948.0 | 3948.0 | ms |  |  |  |
| open: schematic scene build | jetson-agx-thor-baseboard | UHD 770 | 5 | 75.0 | 116.0 | 116.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | jetson-agx-thor-baseboard | UHD 770 | 5 | 1745.0 | 2144.0 | 2144.0 | ms |  |  |  |
| open: GPU upload | jetson-agx-thor-baseboard | UHD 770 | 5 | 822.8 | 1837.7 | 1837.7 | ms |  |  |  |
| open: first frame CPU | jetson-agx-thor-baseboard | UHD 770 | 5 | 3689.7 | 4582.2 | 4582.2 | ms |  |  |  |
| open: first frame GPU and readback | jetson-agx-thor-baseboard | UHD 770 | 5 | 2.5 | 3.7 | 3.7 | ms |  |  |  |
| open: GPU init | jetson-agx-thor-baseboard | UHD 770 | 5 | 193.8 | 685.6 | 685.6 | ms |  |  |  |
| open board to first frame | vme-wren | UHD 770 | 5 | 18088.9 | 23475.2 | 23475.2 | ms |  |  |  |
| open: engine open (parse and load) | vme-wren | UHD 770 | 5 | 9186.0 | 11601.0 | 11601.0 | ms |  |  |  |
| open: connectivity (own thread) | vme-wren | UHD 770 | 5 | 7111.0 | 12777.0 | 12777.0 | ms |  |  |  |
| open: schematic scene build | vme-wren | UHD 770 | 5 | 65.0 | 75.0 | 75.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | vme-wren | UHD 770 | 5 | 2004.0 | 2844.0 | 2844.0 | ms |  |  |  |
| open: GPU upload | vme-wren | UHD 770 | 5 | 595.0 | 1069.4 | 1069.4 | ms |  |  |  |
| open: first frame CPU | vme-wren | UHD 770 | 5 | 5461.1 | 9007.6 | 9007.6 | ms |  |  |  |
| open: first frame GPU and readback | vme-wren | UHD 770 | 5 | 2.5 | 3.8 | 3.8 | ms |  |  |  |
| open: GPU init | vme-wren | UHD 770 | 5 | 155.6 | 204.1 | 204.1 | ms |  |  |  |
| open board to first frame | pic_programmer | UHD 770 | 5 | 1576.6 | 2637.6 | 2637.6 | ms |  |  |  |
| open: engine open (parse and load) | pic_programmer | UHD 770 | 5 | 116.0 | 126.0 | 126.0 | ms |  |  |  |
| open: connectivity (own thread) | pic_programmer | UHD 770 | 5 | 80.0 | 105.0 | 105.0 | ms |  |  |  |
| open: schematic scene build | pic_programmer | UHD 770 | 5 | 59.0 | 60.0 | 60.0 | ms |  |  |  |
| open: board scene build (Pcb::new) | pic_programmer | UHD 770 | 5 | 32.0 | 55.0 | 55.0 | ms |  |  |  |
| open: GPU upload | pic_programmer | UHD 770 | 5 | 11.0 | 29.6 | 29.6 | ms |  |  |  |
| open: first frame CPU | pic_programmer | UHD 770 | 5 | 1183.5 | 2111.7 | 2111.7 | ms |  |  |  |
| open: first frame GPU and readback | pic_programmer | UHD 770 | 5 | 1.6 | 1.8 | 1.8 | ms |  |  |  |
| open: GPU init | pic_programmer | UHD 770 | 5 | 110.5 | 123.4 | 123.4 | ms |  |  |  |
| scene build (BoardScene::build) | jetson-agx-thor-baseboard | CPU | 6 | 1031.0 | 1271.0 | 1271.0 | ms |  |  |  |
| board parse (file read and parse_board) | jetson-agx-thor-baseboard | CPU | 3 | 1109.0 | 1241.0 | 1241.0 | ms |  |  |  |
| connectivity build | jetson-agx-thor-baseboard | CPU | 3 | 1616.0 | 3675.0 | 3675.0 | ms |  |  |  |
| scene build (BoardScene::build) | vme-wren | CPU | 6 | 2022.0 | 2525.0 | 2525.0 | ms |  |  |  |
| board parse (file read and parse_board) | vme-wren | CPU | 3 | 790.0 | 882.0 | 882.0 | ms |  |  |  |
| connectivity build | vme-wren | CPU | 3 | 7292.0 | 8481.0 | 8481.0 | ms |  |  |  |
| scene build (BoardScene::build) | pic_programmer | CPU | 6 | 21.0 | 27.0 | 27.0 | ms |  |  |  |
| board parse (file read and parse_board) | pic_programmer | CPU | 3 | 10.0 | 11.0 | 11.0 | ms |  |  |  |
| connectivity build | pic_programmer | CPU | 3 | 97.0 | 97.0 | 97.0 | ms |  |  |  |
| schematic scene build (each sheet) | jetson-agx-thor-baseboard | CPU | 42 | 66.3 | 92.4 | 96.9 | ms |  |  | largest sheet: page 3, 69426 primitives |
| pan frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 437 | 10.9 | 14.3 | 22.6 | ms | 8.33 | fail |  |
| pan canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 199 | 5.1 | 9.5 | 53.7 | ms | 8.33 | fail | scene p50 3.30 p95 7.35 max 28.35; ui+composite p50 1.75 p95 2.17 max 25.30; summed per column |
| zoom step frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 577 | 7.4 | 10.0 | 27.8 | ms | 8.33 | fail |  |
| zoom step canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 239 | 4.5 | 5.2 | 50.6 | ms | 8.33 | fail (max) | scene p50 3.02 p95 3.49 max 24.42; ui+composite p50 1.53 p95 1.70 max 26.14; summed per column |
| zoom to fit frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 243 | 7.9 | 11.7 | 38.7 | ms | 8.33 | fail |  |
| zoom to fit canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 279 | 4.3 | 6.0 | 56.2 | ms | 8.33 | fail (max) | scene p50 2.65 p95 3.99 max 30.14; ui+composite p50 1.64 p95 2.04 max 26.03; summed per column |
| click (selection) frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 276 | 8.9 | 18.5 | 46.6 | ms | 8.33 | fail |  |
| click (selection) canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 455 | 9.0 | 13.2 | 51.7 | ms | 8.33 | fail | scene p50 7.14 p95 9.64 max 29.19; ui+composite p50 1.87 p95 3.56 max 22.46; summed per column |
| drag of one footprint frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 301 | 12.9 | 21.5 | 41.4 | ms | 8.33 | fail |  |
| drag of one footprint canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 159 | 2.9 | 10.0 | 12.9 | ms | 8.33 | fail | scene p50 1.99 p95 7.63 max 9.76; ui+composite p50 0.87 p95 2.38 max 3.15; summed per column |
| window resize frame CPU | jetson-agx-thor-baseboard | RTX 4070 Ti | 436 | 7.4 | 11.4 | 22.8 | ms | 8.33 | fail |  |
| window resize canvas GPU (whole run) | jetson-agx-thor-baseboard | RTX 4070 Ti | 223 | 3.6 | 5.0 | 54.0 | ms | 8.33 | fail (max) | scene p50 2.61 p95 3.33 max 28.62; ui+composite p50 1.02 p95 1.65 max 25.36; summed per column |
| pan frame CPU | jetson-agx-thor-baseboard | UHD 770 | 437 | 14.0 | 19.2 | 46.5 | ms | 16.7 | fail |  |
| pan canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 199 | 77.2 | 109.4 | 143.9 | ms | 16.7 | fail | scene p50 49.75 p95 68.75 max 72.88; ui+composite p50 27.49 p95 40.64 max 70.98; summed per column |
| zoom step frame CPU | jetson-agx-thor-baseboard | UHD 770 | 577 | 10.4 | 16.4 | 85.1 | ms | 16.7 | fail (max) |  |
| zoom step canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 239 | 78.7 | 83.1 | 96.7 | ms | 16.7 | fail | scene p50 49.66 p95 51.06 max 57.15; ui+composite p50 29.00 p95 32.06 max 39.55; summed per column |
| zoom to fit frame CPU | jetson-agx-thor-baseboard | UHD 770 | 243 | 11.9 | 21.9 | 33.8 | ms | 16.7 | fail |  |
| zoom to fit canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 279 | 78.7 | 83.3 | 94.9 | ms | 16.7 | fail | scene p50 49.62 p95 50.59 max 57.69; ui+composite p50 29.06 p95 32.75 max 37.21; summed per column |
| click (selection) frame CPU | jetson-agx-thor-baseboard | UHD 770 | 276 | 12.4 | 22.5 | 38.6 | ms | 16.7 | fail |  |
| click (selection) canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 455 | 101.9 | 179.4 | 318.5 | ms | 16.7 | fail | scene p50 67.38 p95 122.82 max 222.86; ui+composite p50 34.54 p95 56.61 max 95.60; summed per column |
| drag of one footprint frame CPU | jetson-agx-thor-baseboard | UHD 770 | 301 | 19.8 | 32.8 | 99.5 | ms | 16.7 | fail |  |
| drag of one footprint canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 159 | 98.5 | 116.2 | 142.9 | ms | 16.7 | fail | scene p50 63.53 p95 79.69 max 88.78; ui+composite p50 34.98 p95 36.51 max 54.15; summed per column |
| window resize frame CPU | jetson-agx-thor-baseboard | UHD 770 | 436 | 13.5 | 20.0 | 83.9 | ms | 16.7 | fail |  |
| window resize canvas GPU (whole run) | jetson-agx-thor-baseboard | UHD 770 | 223 | 77.9 | 148.3 | 165.2 | ms | 16.7 | fail | scene p50 50.13 p95 99.58 max 110.42; ui+composite p50 27.79 p95 48.69 max 54.75; summed per column |
| memory at rest (working set) | jetson-agx-thor-baseboard | RTX 4070 Ti | 3 | 1660.8 | 1670.4 | 1670.4 | MB |  |  |  |
| memory at rest (working set) | vme-wren | RTX 4070 Ti | 3 | 1443.9 | 1466.8 | 1466.8 | MB |  |  |  |
| memory at rest (working set) | pic_programmer | RTX 4070 Ti | 3 | 245.4 | 245.5 | 245.5 | MB |  |  |  |
| memory at rest (working set) | jetson-agx-thor-baseboard | UHD 770 | 3 | 2492.1 | 2492.1 | 2492.1 | MB |  |  |  |
| memory at rest (working set) | vme-wren | UHD 770 | 3 | 2263.4 | 2286.4 | 2286.4 | MB |  |  |  |
| memory at rest (working set) | pic_programmer | UHD 770 | 3 | 446.4 | 446.9 | 446.9 | MB |  |  |  |

GPU rows: the canvas GPU timer over the whole run of the gesture (scene pass plus UI and composite), from the app's `canvas:` summary lines; n is the count of GPU timer readings over the run. Each figure of a GPU row is the sum of that figure of the scene pass and of the UI and composite pass: an approximation of the frame's GPU time, and an upper bound for p95 and max.

Adapters:

- wgpu adapter list of a session-0 process (pcb_bench): Intel(R) UHD Graphics 770; NVIDIA GeForce RTX 4070 Ti
