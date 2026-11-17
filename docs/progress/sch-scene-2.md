# Stream sch-scene-2: the schematic canvas items that sch-scene left out

Branch `t3/sch-scene-2`. Build directory `C:/kelvin-build/target-sch-scene-2`, always `-j 4`, one cargo process at a
time. Oracle output `D:/kelvin/oracle/sch-scene-2/`, pictures `D:/kelvin/snaps/sch-scene-2/`. Brief: `docs/briefs/wave6.md`,
section `sch-scene-2`.

## State

Slice 1 in progress: every item below is written and committed; the build, the tests, the gate and the pictures are not
yet run on it.

## Done (code)

- Hatch fills (`shapes.rs`, `hatch_lines`): `EDA_SHAPE::UpdateHatching` for schematic shapes, rule areas and library
  shapes. `SCH_SHAPE::GetHatchLineWidth` is half the effective width, the spacing 40 hatch widths, at most 100 lines
  across the major axis. Drawn on the background layer in the fill colour, also in black and white.
- Net colour highlight (`lines.rs`, `build.rs`): `LAYER_NET_COLOR_HIGHLIGHT` for wires, buses and bus entries with
  `highlight_netclass_colors`: the wire draws in the layer colour, and a line 15 mils wider in the net class colour at
  alpha 0.6 draws under every other layer (the layer is outside `SCH_LAYER_ORDER`, so its rendering order is its layer
  number, deeper than all ordered layers). Junctions take the layer colour.
- Net highlight (`highlight.rs`, `net_highlight`, `NetHighlight::apply`): `SCH_EDITOR_CONTROL::UpdateNetHighlighting`:
  the highlighted net, its bus members when asked, and the buses that carry it on any sheet; brightens items, symbol
  pins, sheet pins, and the visible reference and value of a power symbol (`Connectivity::field_states`).
- Operating points (`op.rs`): `getOperatingPointTextSize` and `knockoutText` for wires (`LAYER_OP_VOLTAGES`) and pins
  (`LAYER_OP_CURRENTS`) from `Connectivity::operating_points` (by line or pin uuid). The simulator supplies the values.
- Hop-overs: `SCH_LINE::ShouldHopOver` and `BuildWireWithHopShape` are ported once, in the engine
  (`crates/engine/src/sch/hop_over.rs`), for the painter and the plotters. plot-2 lists hop-overs as not ported in plot
  and painter (its progress file, "Remains"), so this stream ported them; plot-2 can call
  `sch::hop_over::build_wire_with_hop_shape`. The painter draws segments with the line style and the arcs solid.
- Sheet DNP cross (`sheets.rs`), with the engine's `sheet_body_bbox` and `sheet_bbox`.
- Intersheet references (`nets.rs`): `RecomputeIntersheetRefs` per sheet of the hierarchy and the `INTERSHEET_REFS`
  case of `SCH_GLOBALLABEL::ResolveTextVar`, into `Connectivity::intersheet_refs`; the field shows when
  `intersheets_ref_show` is set, as `RecomputeIntersheetRefs` sets its visibility.
- Label net tokens (`context.rs`, `nets.rs`): `NET_NAME`, `SHORT_NET_NAME`, `NET_CLASS` and `OP` of
  `SCH_LABEL_BASE::ResolveTextVar` from `Connectivity::label_nets`, which `sheet_nets` fills.
- ERC markers (`markers.rs`): `draw( SCH_MARKER )` from `Connectivity::markers`, with the show flags for errors,
  warnings and exclusions (`show_erc_*`, the layer visibility of KiCad's toggles).
- Show hidden fields (`text.rs`): a hidden field draws in `LAYER_HIDDEN` when `show_hidden_fields` is set.
- Selection shadows: a text box's shadow border is its pen width, as `getLineWidth` adds the shadow width only for
  `g_ScaledSelectionTypes`.
- `crates/render/examples/sch_snap.rs`: flags `--nets --hop --netclass-highlight --highlight --select --brighten --op
  --marker --hidden-fields --hidden-pins --intersheet-refs`.
- `xtask/src/sch_scene.rs`: the oracle directory comes from `SCH_SCENE_ORACLE` (default `D:/kelvin/oracle/sch-scene`).

## Decisions

- Hop-over candidates are visited in screen order; KiCad visits the R-tree. Only three or more wires crossing at one
  point depend on that order.
- `knockoutText` draws the subtracted polygon with its holes instead of fracturing it; the pixels are the same.
- Label net tokens are resolved in the painter's resolver (`context.rs`). The text-vars stream ports the engine
  resolvers; when it merges, the painter can move to the shared resolver.
- Intersheet reference format: without a project value each setting takes the value-initialised
  `EESCHEMA_SETTINGS::m_Drawing` member: own page false, short false, empty prefix and suffix.

## Remains

- Build, tests, gate before and after, pictures.

## Gate numbers

Before (merged head 2dbc8fa, `D:/kelvin/oracle/sch-scene-2/gate-before.txt`): running.
