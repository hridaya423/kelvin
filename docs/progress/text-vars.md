# Stream text-vars

Branch `t3/schematic-text-vars`. Build directory `C:/kelvin-build/target-text-vars`. Oracle data `D:/kelvin/oracle/text-vars/`.
Brief: `docs/briefs/wave6.md`, section `text-vars`.

## Plan

1. Slice 1: the full `@{...}` evaluator (`common/text_eval/`): strings, functions, units, SI prefixes, dates, E-series,
   VCS functions, the error state of `EXPRESSION_EVALUATOR`. Port of `qa/tests/common/text_eval/*.cpp`.
2. Slice 2: the gate `cargo xtask text-vars`: the shown text of every text item against `kicad-cli sch export svg` and
   `pcb export svg`.
3. Slice 3: the missing `${...}` variables of the item resolvers (cross-references, pin functions, net names,
   operating points, the ERC and DRC markers), on the resolvers that exist.

## State

Slice 1 in progress.

## Shared functions

The resolvers that exist before this stream (each a partial port of the same KiCad functions):

- `font::strings::{expand_text_vars, resolve_text_vars}`: `ExpandTextVars`, `ResolveTextVars` (stream font).
- `sch::plot::resolve` (`PlotContext`): `SCH_SYMBOL`, `SCH_SHEET`, `SCHEMATIC`, `SCH_LABEL_BASE`, `SCH_FIELD` resolvers
  for the plotters (streams plot, plot-2 on `t3/plot-item-order`).
- `sch::connectivity::text_vars` (`Design`): the same resolvers for the netlist and ERC (stream sch-connectivity).
- `sch::erc::label_text` (`LabelText`): label resolvers with operating points (stream erc).
- `pcb::text_polygons::shown_text`: `PCB_TEXT`, `FOOTPRINT`, `BOARD` resolvers (stream pcb-scene / fab-export).
