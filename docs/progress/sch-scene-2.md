# Stream sch-scene-2: the schematic canvas items that sch-scene left out

Branch `t3/sch-scene-2`. Build directory `C:/kelvin-build/target-sch-scene-2`, always `-j 4`, one cargo process at a
time. Oracle output `D:/kelvin/oracle/sch-scene-2/`, pictures `D:/kelvin/snaps/sch-scene-2/`. Brief: `docs/briefs/wave6.md`,
section `sch-scene-2`.

## State

Slice 1: every item below is written, built and committed; tests, gate and pictures are below.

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
- Intersheet references draw in the global label colour: `RENDER_SETTINGS::GetLayerColor` maps
  `LAYER_INTERSHEET_REFS` to `LAYER_GLOBLABEL` (no theme has a colour for it). Before, a reference on a net without a
  class colour drew white.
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

- Hop-overs are a painter-only look: `SCH_LINE::Plot` never calls `BuildWireWithHopShape`, so `kicad-cli sch export
  svg` shows plain crossings and the image gate cannot see hops. The pictures are judged against the painter code
  (`sch_painter.cpp` 1915-1960). The painter's index walk over the wire shape also draws one zero-length segment at
  each hop start; its round cap lies under the wire, so the port leaves it out.
- Low contrast at fit zoom: no painter change. KiCad's painter widths are world widths; the 1-pixel floor is GAL's
  `SetMinLineWidth`, which app-wire put into the line pipeline (commit c099bb0 on `t3/kelvin-app-wire`). The painter's
  `line_width` and `shadow_width` were checked against `getLineWidth` and `getShadowWidth`.
- `SchRenderSettings::layer_color` still falls back to white for a layer without a colour, where KiCad gives
  `COLOR4D::UNSPECIFIED` for an unthemed schematic layer and black for others. Changing it changes the black and white
  gate for unthemed layers, so it waits for a case that shows it.

## Remains

- Group boxes: `draw( SCH_GROUP )` on `LAYER_SCHEMATIC_ANCHOR` needs the bounding box of every member item outside
  `PlotContext`; it is a selection affordance, so it waits for the selection tools of the app.
- Label net tokens and `INTERSHEET_REFS`: move to the engine resolvers when text-vars merges.
- Label tokens that need more than the graph gives now: the rule-area tokens of directive labels and the
  cross-reference tokens (`${REF:FIELD}` through a label).
- Hop-over order: KiCad visits candidate lines in R-tree order; this port uses screen order.

## Gate numbers

`SCH_SCENE_ORACLE=D:/kelvin/oracle/sch-scene-2 cargo xtask sch-scene-compare` (debug):

- Before (merged head 2dbc8fa, `D:/kelvin/oracle/sch-scene-2/gate-before.txt`): passed 48, failed 0.
- Lane `views` base (2026-11-18, `D:/kelvin/oracle/sch-scene-2/gate-lane-base.txt`): passed 48, failed 0. Every row
  equals the before run.
- The stream's own after-run (`gate-after.txt`) showed 6 cases with "no raster (kelvin false)": the Kelvin raster of the
  last six sheets was not written. The lane base run writes all 48, so that was a failed tool run, not a scene fault.

The stream branch ended with one WIP commit that held only this progress file; the lane kept it and wrote the numbers
above.
