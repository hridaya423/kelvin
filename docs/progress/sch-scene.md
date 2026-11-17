# Stream sch-scene: schematic painter and scene builder

Branch `t3/schematic-scene-renderer`. Build dir `D:/kelvin/target-sch-scene`, always `-j 4`, one cargo process at a time.
Every cargo, `kicad-cli` and Edge command runs with `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`.

## Done

- `crates/render/src/sch/`:
  - `settings.rs`: `SchematicSettings` (from the project file) and `SchRenderSettings` (editor theme, black-and-white plot).
  - `gal.rs`: the OpenGL GAL calls the painter makes, as scene shapes.
  - `stroke.rs`: `STROKE_PARAMS::Stroke` (dash, dot, dash-dot patterns).
  - `painter.rs`: `getRenderColor`, `getLineWidth`, `GetEffectivePenWidth`, fonts.
  - `context.rs`: `SheetContext` (sheet path, page, title block, text variables, unit selection, references).
  - `inputs.rs`: `Connectivity` (net colours, bus membership, intersheet refs, item states) with KiCad defaults.
  - `dangling.rs`: geometric `UpdateDanglingState` for wires, labels, sheet pins and symbol pins (uses the engine's
    `trigo::test_segment_hit`).
  - `lines.rs`: wires, buses, notes lines, junctions, no-connects, bus entries, dangling ends.
  - `text.rs`: texts, labels (local, global, hierarchical, directive), sheet pins, fields. Symbol field positions go
    through the inverse symbol transform, as `SCH_FIELD::SetPosition` stores them.
  - `icons.rs`: local power icon and alternate pin mode icon.
  - `shapes.rs`: `draw( SCH_SHAPE )` for schematic shapes, library shapes and rule areas; shape bounding box,
    rotate, mirror, move.
  - `pins.rs`: `draw( SCH_PIN )` with all pin shapes, NC cross, number and name placement (`PIN_LAYOUT_CACHE`),
    stacked pin numbers with braces, alternate icon, dangling target.
  - `symbols.rs`: `draw( SCH_SYMBOL )`: orient and mirror the library copy, units, body styles, fields, DNP cross,
    excluded-from-simulation mark, dummy symbol when the library symbol is missing.
  - `sheets.rs`: `draw( SCH_SHEET )`: fields, sheet pins, background, border, excluded-from-simulation mark.
  - `textboxes.rs`: `draw( SCH_TEXTBOX )`, `draw( SCH_TABLE )` with cell borders, spans and text angles.
  - `ds.rs`: drawing sheet.
  - `build.rs`: one scene layer per KiCad view layer and colour, in KiCad order; item to handle map.
- `crates/render/examples/sch_snap.rs`: writes a PNG (or a 1-bit PBM) of one sheet; `--plot-bw` uses the
  black-and-white plot settings, `--view` crops in mm, `--time` prints the build time.
- `xtask/src/sch_scene.rs` and `xtask/src/sch_scene_raster.ps1`: the gate `cargo xtask sch-scene-compare [filter]`.
  - KiCad side: `kicad-cli sch export svg -b --pages 1` on a copy of the project, rasterized by headless Edge at
    10 px/mm (profile `D:/kelvin/tmp/edge-sch-scene`, deleted after each run).
  - Kelvin side: `sch_snap --plot-bw` at the same size.
  - Ink is mean RGB < 128. Agreement = ink pixels that have ink of the other side within 2 px / all ink pixels.
    The largest 8-connected unmatched region is reported. Pass: agreement >= 0.95 and region <= 2000 px.
  - Per case under `D:/kelvin/oracle/sch-scene/cases/<name>/`: `diff.png` (grey both, red Kelvin only, blue KiCad
    only), `kelvin.pbm`, `kicad.pbm`.
  - Cases: every demo root sheet, plus the first QA root sheet that holds each of 26 item kinds.

## Gate numbers

Run of 2026-11-17 (demo root sheets; the QA rows follow when the run ends):

| sheet | kelvin ink | kicad ink | IoU | agreement | region px | result |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| cm5_minima/CM5_MINIMA_3 | 175274 | 191001 | 0.828 | 0.9634 | 4513 | FAIL: drawing-sheet logo bitmap |
| complex_hierarchy | 87293 | 90857 | 0.923 | 0.9997 | 8 | pass |
| ecc83/ecc83-pp | 82984 | 86721 | 0.933 | 0.9999 | 6 | pass |
| ecc83/ecc83-pp_v2 | 85062 | 89270 | 0.929 | 0.9996 | 17 | pass |
| interf_u | 362652 | 407583 | 0.850 | 0.9894 | 6489 | FAIL: schematic bitmap (penguin) |
| jetson-agx-thor-baseboard | 386601 | 457482 | 0.745 | 0.9179 | 8872 | FAIL: schematic bitmaps (logos) |
| kit-dev-coldfire-xilinx_5213 | 352483 | 380490 | 0.878 | 1.0000 | 0 | pass |
| multichannel_mixer | 90908 | 94939 | 0.936 | 0.9994 | 8 | pass |
| pic_programmer | 174007 | 194308 | 0.854 | 0.9989 | 13 | pass |

IoU is low by design: KiCad's SVG strokes are anti-aliased wider than the GPU coverage, so the agreement within
2 px is the measure.

## Remaining

- Bitmaps (`SCH_BITMAP` and drawing-sheet bitmaps). All three failing demo sheets fail only on them. The scene has
  no image primitive: each scene layer is one colour of coverage, composited in order. Plan: an image layer in
  `crates/render` whose composite colour comes from an RGBA texture instead of a flat tone.
- Not ported, with reason:
  - bitmap text: KiCad uses it only for selected or moving items;
  - OP voltages and currents: need a simulator;
  - hop-over: off by default;
  - net colour highlight, hatch fills, embedded fonts: no corpus case yet;
  - sheet DNP cross;
  - label net tokens (`NET_NAME` etc.) resolve empty: need sch-connectivity.
- Snaps of 12 or more sheets at 1x and 2x, close-ups, release timing, `cargo test`.

## Public API (mounted by app-wire)

`kelvin_render::sch`:

- `build_sheet_scene(&SheetContext, &SchRenderSettings, &SchematicSettings, &Connectivity) -> SheetScene`.
- `SheetContext::new(&Schematic, path_index, text_vars)`: the sheet to draw. Set `drawing_sheet` for a project
  drawing sheet. `page_size()`, `page_number()`, `path_human_readable()`.
- `SchRenderSettings::editor(&SchematicSettings)` (theme colours in `layer_colors`, show flags) and
  `SchRenderSettings::black_and_white_plot`. Set `world_per_pixel` from the camera; it sizes selection shadows.
- `SchematicSettings::from_project(&ProjectFile)` or `default()`.
- `Connectivity::defaults(&SchematicSettings)`, then fill:
  - `states: HashMap<Kiid, ItemState { selected, brightened, .. }>`: selection and highlight per item;
  - `nets: HashMap<Kiid, NetStyle>`: net class colour, wire and bus width, line style per wire or label;
  - `on_bus: HashSet<Kiid>`; `intersheet_refs: HashMap<Kiid, String>`.
- `SheetScene { scene, items: Vec<ItemHandles { uuid, handles }>, drawing_sheet: Vec<Handle>, page_size }`.
- `SCH_LAYER_ORDER`, `Dangling`.

## Inputs left open for sch-connectivity

- `NetStyle` per item from net classes (colour, widths, line style).
- `on_bus` for wires that are bus members.
- `intersheet_refs` for global labels.
- Dangling state: `Dangling::compute` is geometric (`UpdateDanglingState`); sch-connectivity may replace it.
- Label net tokens such as `${NET_NAME}`.

## Changes in crates/render outside `src/sch/`

- `src/lib.rs`: `pub mod sch;`.
- `examples/sch_snap.rs`: new.

## Decisions

- KiCad 10's default schematic theme is light; the editor colours come from that theme.
- Within one view layer, primitives are grouped per colour in order of first appearance. KiCad draws in item order
  inside a layer; overlap of different colours inside one layer can differ.
- Overlay-target layers (selection shadows, OP voltages and currents) go on top, as KiCad's overlay target does.
- Library texts are oriented with the text box of the unexpanded text (KiCad uses the shown text of the temporary
  copy; the difference is only for texts that hold variables).
- A dashed rounded rectangle is stroked along its polygon outline, not along separate arcs.
- `PIN_LAYOUT_CACHE` of the temporary pin copy has no schematic in KiCad, so it uses the default text offset ratio
  (0.15). The port does the same.
- The editor marks excluded-from-simulation items (`mark_sim_exclusions` true); plots do not.
- The gate compares against KiCad's black-and-white plot, so painter-only output (selection, page limits,
  simulation marks, colours) is off on the Kelvin side.
