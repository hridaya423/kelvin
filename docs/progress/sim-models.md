# Stream sim-models: simulation models, SPICE libraries, SPICE netlists

Branch `t3/sim-models-netlist-compare`. Build directory `D:/kelvin/target-sim-models`. Every cargo command uses `-j 4`,
`TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`, and builds `-p kelvin-engine -p xtask` only.

## Status

Started 2026-11-17. Work in progress; see "Remaining".

## Done

(none yet)

## Remaining

- Everything in `docs/briefs/sim-models.md`.

## Decisions

- The SPICE exporter visits the symbols of a screen in `EE_RTREE` order (`Items().OfType( SCH_SYMBOL_T )`). That order is
  ported on the plot branch (`t3/implement-schematic-plotters`, c4bb3df: `sch/tree.rs`), not on this branch. This stream
  uses `Netlist::sheet_symbols`, which that branch changes to follow the tree order.
</content>
</invoke>
