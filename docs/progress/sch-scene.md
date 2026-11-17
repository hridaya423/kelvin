# Stream sch-scene: schematic painter and scene builder

Branch `t3/schematic-scene-renderer`. Build dir `D:/kelvin/target-sch-scene`, always `-j 4`, one cargo process at a time.

## Done

- `crates/render/src/sch/`:
  - `settings.rs`: `SchematicSettings` (from the project file) and `SchRenderSettings` (editor theme, black-and-white plot).
  - `gal.rs`: the OpenGL GAL calls the painter makes, as scene shapes.
  - `stroke.rs`: `STROKE_PARAMS::Stroke` (dash, dot, dash-dot patterns).
  - `painter.rs`: `getRenderColor`, `getLineWidth`, `GetEffectivePenWidth`, fonts.
  - `context.rs`: `SheetContext` (sheet path, page, title block, text variables, unit selection, references).
  - `inputs.rs`: `Connectivity` (net colours, bus membership, intersheet refs, item states) with KiCad defaults.
  - `dangling.rs`: geometric `UpdateDanglingState` for wires, labels, sheet pins and symbol pins.
  - `lines.rs`: wires, buses, notes lines, junctions, no-connects, bus entries, dangling ends.
  - `text.rs`: texts, labels (local, global, hierarchical, directive), sheet pins, fields.
  - `icons.rs`: local power icon and alternate pin mode icon.
  - `shapes.rs`: `draw( SCH_SHAPE )` for schematic shapes, library shapes and rule areas; shape bounding box,
    rotate, mirror, move.
  - `pins.rs`: `draw( SCH_PIN )` with all pin shapes, NC cross, number and name placement (`PIN_LAYOUT_CACHE`),
    stacked pin numbers with braces, alternate icon, dangling target.
  - `symbols.rs`: `draw( SCH_SYMBOL )`: orient and mirror the library copy, units, body styles, fields, DNP cross,
    excluded-from-simulation mark, dummy symbol when the library symbol is missing.
  - `ds.rs`: drawing sheet.
  - `build.rs`: one scene layer per KiCad view layer and colour, in KiCad order; item to handle map.
- `crates/render/examples/sch_snap.rs`: writes a PNG of one sheet.

## Remaining

See the end of this file; it is updated with each commit.

## Decisions

- KiCad 10's default schematic theme is light; the editor colours come from that theme.
- Within one view layer, primitives are grouped per colour in order of first appearance. KiCad draws in item order
  inside a layer; overlap of different colours inside one layer can differ.
- Overlay-target layers (selection shadows, OP voltages and currents) go on top, as KiCad's overlay target does.
- Not ported, with reason:
  - bitmap text: KiCad uses it only for selected or moving items;
  - OP voltages and currents: need a simulator;
  - hop-over: off by default;
  - net colour highlight, hatch fills, drawing sheet bitmaps, embedded fonts: no corpus case yet;
  - label net tokens (`NET_NAME` etc.) resolve empty: need sch-connectivity;
  - bitmaps: need an image primitive in the renderer.
- Library texts are oriented with the text box of the unexpanded text (KiCad uses the shown text of the temporary
  copy; the difference is only for texts that hold variables).
- A dashed rounded rectangle is stroked along its polygon outline, not along separate arcs.
- `PIN_LAYOUT_CACHE` of the temporary pin copy has no schematic in KiCad, so it uses the default text offset ratio
  (0.15). The port does the same.
