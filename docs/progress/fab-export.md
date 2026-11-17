# Stream fab-export

Board exporters that need no plotter: `kelvin pcb export drill | pos | ipcd356 | ipc2581 | odb | gencad | stats`.
Branch `t3/implement-fab-exporters`. Build directory `D:/kelvin/target-fab-export`.

## How to run the gate

```
CARGO_TARGET_DIR=D:/kelvin/target-fab-export cargo build -j 4 -p kelvin-engine -p kelvin-cli -p xtask
sh <scratch>/oracle.sh drill pos ipcd356 gencad stats     # kicad-cli outputs, once; see below
CARGO_TARGET_DIR=D:/kelvin/target-fab-export cargo run -j 4 -q -p xtask -- fab-export-compare [command] [board filter]
```

- `fab-export-oracle [command] [filter]` runs kicad-cli for every case on a private copy of each board under
  `D:/kelvin/oracle/fab-export/work/<board>/`. Output goes to `D:/kelvin/oracle/fab-export/<board>/<command>-<case>/`.
  A `.done` file there holds the exit code, stdout and stderr; a case with a `.done` file is not run again.
  The drill cases `merged`, `separate` and `gerber` reuse `D:/kelvin/oracle/fab/<board>/drill-*` when present.
- The xtask binary needs `KELVIN_REF`, `KELVIN_ORACLE` and `KICAD_CLI` in the environment when it runs outside
  cargo. The oracle script exports them and copies the binary to `D:/kelvin/fab-export/xtask-oracle.exe`, so that
  cargo can rebuild while the oracle runs.
- `fab-export-compare` runs Kelvin in process (`kelvin_cli::cli::execute`) into `D:/kelvin/fab-export/kelvin/...`
  and compares each output tree file by file after normalization. Drill trees also get `fab::compare` hole by hole.
- Boards: the 19 demo boards and 25 QA boards (`QA_BOARDS` in `xtask/src/fab_export.rs`).

## Decisions

- Line ends: KiCad on Windows opens its text files in mode `wt` and writes CRLF. Kelvin writes LF. The gate
  converts CRLF to LF before it compares.
- `GetBuildVersion()` is `BUILD_VERSION = "10.0.8-kelvin"`. The gate masks versions, dates and absolute paths.
- Dates are UTC with offset `+00:00`: the engine has no time-zone database.
- Output paths are not expanded for `${VAR}` text variables (that needs the project); the job uses the path as given.
- The Gerber drill files use a small Gerber writer in `export/plotter_gerber.rs` (apertures, flashes, X2
  attributes). The `plot` stream owns the full plotter; when it lands, replace this subset.
- The default stackup (`board_stackup.rs`) is built when the file has none, as KiCad's loader does.
- Nets come from the board file. KiCad uses `CONNECTIVITY_DATA` in none of drill, pos and IPC-D-356.

## Done

- Drill (Excellon and Gerber X2): tool tables, hole classes, blind and buried pairs, backdrills, origin, units,
  zeros, mirror, minimal header, merged and separate PTH/NPTH, oval route mode, IPC-4761 protection files,
  report file. Files: `export/gendrill_writer_base.rs`, `gendrill_excellon_writer.rs`, `gendrill_gerber_writer.rs`.
- Position files, ASCII and CSV: `export/place_file_exporter.rs` and `JobExportPos` in `export/jobs.rs`.
- IPC-D-356: `export/export_d356.rs` and `JobExportIpcD356`.
- Board helpers added: `pcb/board_stackup.rs` (default stackup, layer distance), `pcb/footprint_query.rs`
  (reference, value, variant DNP/BOM/pos flags, variant field values). `Via::drill_value` and `Via::layer_pair`
  are public.

## Gate numbers

| Command | Cases × boards | Equal | Different | KiCad failed | Cause of differences |
| --- | --- | --- | --- | --- | --- |
| drill | 7 × 44 | 308 | 0 | 0 | |
| pos | 6 × 44 | 176 | 88 | 0 | all 88 are the Gerber X3 format (`pos-gerber-*`): not ported, Kelvin exits 70 |
| ipcd356 | 1 × 44 | 44 | 0 | 0 | |

## Remaining

- Pos in Gerber X3 format (`gerber_placefile_writer.cpp`): needs courtyard polygons and board-edge plotting.
- GenCAD, stats, IPC-2581, ODB++: all four need the board outline (`convert_shape_list_to_polygon.cpp`,
  `BOARD::GetBoardPolygonOutlines`) and item polygons (`TransformShapeToPolygon` for pads, tracks, shapes, text,
  zones). GenCAD also needs `FOOTPRINT::Flip` for every footprint item, `PAD::Compare`, `hash_fp_item` and text
  boxes from font metrics. The `pcb-connectivity-port` branch has effective shapes for pads, shapes and tracks
  (`pad_geom.rs`, `shape_geom.rs`, `track_geom.rs`); reuse them after that branch merges, do not copy them.
- Gate: compare zip and tgz contents (IPC-2581 compress, ODB++), and cases for wrong options and missing files.

## Gate log
