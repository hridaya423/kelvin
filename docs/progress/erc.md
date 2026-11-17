# Stream erc: electrical rules check

Branch `t3/erc-export-compare-gate`. Build directory `D:/kelvin/target-erc`. Every cargo command uses `-j 4` and builds `-p kelvin-engine -p kelvin-cli -p xtask`. `kicad-cli` runs on private copies under `D:/kelvin/oracle/erc-work/` (not under `D:/kelvin/oracle/erc/`, which holds the oracle JSON files that the gate walks).

## Done

- `crates/cli/src/cli/sch_jobs.rs`: the `sch export netlist` and `sch export python-bom` arms of `cli::run` (`JobExportNetlist`, `JobExportPythonBom`). `cli::run` now takes the `Outcome` and returns the exit code.
  - The default output file is the root schematic's name with the format's extension (`net`, `frp`, `xml`, `asc`, `txt`), or `<name>-bom.xml`, relative to the working directory, as `kicad-cli` writes it (checked: run from another directory, `kicad-cli` writes `pic_programmer.net` into the working directory).
  - Messages: python-bom prints `Wrote bill of materials to '<path>'.` on stdout; a load failure prints `Failed to load schematic` on stderr and exits 3.

## Remaining

- The two warnings of both export jobs (`CheckAnnotation`, `TestDuplicateSheetNames`) need the ERC annotation code.
- Everything of the ERC brief.

## Oracle store notes

- `D:/kelvin/oracle/erc/demos/jetson-agx-thor-baseboard/dcdc.json` is truncated (it ends inside a uuid string); it has to be re-made.
