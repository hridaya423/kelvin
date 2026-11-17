# Stream gerber

Status: parser and rasterizer written and compiling. fab-oracle generation runs. fab-parse, fab-compare, and fab-mutate are not written yet. No gate numbers yet.

## Decisions

- The image unit is 10 nm (KiCad GerbView `GERB_IU_PER_MM = 1e5`), kept so that rounding matches KiCad. The API exposes `IU_PER_MM` and `NM_PER_IU`.
- The rasterizer samples at pixel centres and computes exact spans per row for discs, capsules, arcs, and polygons.

## Remaining

- fab-parse, fab-compare, fab-mutate in `xtask/src/fab.rs`.
- Verification runs and timing.
