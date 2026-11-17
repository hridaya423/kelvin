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

`cargo xtask sch-scene-compare`, 2026-11-17, after the bitmap and plotter-colour commits: **48 cases, 48 pass**.
Lowest agreement 0.9767 (legacy_sources), largest unmatched region 719 px (QA complex_hierarchy). Ink is pixel
count at 10 px/mm; region is the largest 8-connected unmatched set in pixels.

| case | kelvin ink | kicad ink | IoU | agreement | region px |
| --- | ---: | ---: | ---: | ---: | ---: |
| demos_cm5_minima_CM5_MINIMA_3 | 188648 | 191001 | 0.894 | 1.0000 | 0 |
| demos_complex_hierarchy_complex_hierarchy | 87293 | 90857 | 0.923 | 0.9997 | 8 |
| demos_ecc83_ecc83-pp | 82984 | 86721 | 0.933 | 0.9999 | 6 |
| demos_ecc83_ecc83-pp_v2 | 85062 | 89270 | 0.929 | 0.9996 | 17 |
| demos_interf_u_interf_u | 370758 | 407583 | 0.869 | 0.9999 | 10 |
| demos_jetson-agx-thor-baseboard_jetson-agx-thor-baseboard | 459086 | 457482 | 0.893 | 1.0000 | 0 |
| demos_kit-dev-coldfire-xilinx_5213_kit-dev-coldfire-xilinx_5213 | 352483 | 380490 | 0.878 | 1.0000 | 0 |
| demos_multichannel_multichannel_mixer | 91985 | 94939 | 0.946 | 0.9994 | 8 |
| demos_openair-max_One-Air-Max | 411489 | 440342 | 0.877 | 1.0000 | 0 |
| demos_pic_programmer_pic_programmer | 174007 | 194308 | 0.854 | 0.9989 | 13 |
| demos_royalblue54L_feather_RoyalBlue54L-Feather | 152843 | 151829 | 0.864 | 0.9894 | 86 |
| demos_royalblue54L_feather_nfc_antenna_RoyalBlue54L-NFC-Antenna_RoyalBlue54L-NFC-Antenna | 55935 | 56214 | 0.991 | 1.0000 | 0 |
| demos_simulation_amplifier-ac_amplifier-ac | 86428 | 88819 | 0.959 | 1.0000 | 0 |
| demos_simulation_analog-multiplier_a-multi | 64301 | 65887 | 0.968 | 1.0000 | 0 |
| demos_simulation_class-d_Class-D | 119946 | 126782 | 0.925 | 1.0000 | 0 |
| demos_simulation_gain_control_mult_vca810 | 66006 | 67629 | 0.966 | 1.0000 | 0 |
| demos_simulation_generic_models_generic_opamp_bip | 83124 | 85487 | 0.959 | 1.0000 | 0 |
| demos_simulation_ibis_ibis | 115769 | 117595 | 0.945 | 1.0000 | 0 |
| demos_simulation_laser_driver_laser_driver | 78050 | 80743 | 0.930 | 1.0000 | 0 |
| demos_simulation_power_supplies_LM317_power_supply_power_supply | 78579 | 81487 | 0.942 | 1.0000 | 0 |
| demos_simulation_power_supplies_boost_smps-com | 87635 | 89872 | 0.960 | 1.0000 | 0 |
| demos_simulation_power_supplies_buck_conv_buck_conv | 68466 | 69861 | 0.971 | 1.0000 | 0 |
| demos_simulation_power_supplies_hv_converter_hv_converter | 106421 | 110196 | 0.955 | 1.0000 | 0 |
| demos_simulation_power_supplies_royer_royer1 | 79514 | 81840 | 0.954 | 1.0000 | 0 |
| demos_simulation_q17_Q17ng | 212619 | 226449 | 0.903 | 1.0000 | 1 |
| demos_simulation_rectifier_rectifier | 61705 | 62134 | 0.987 | 1.0000 | 0 |
| demos_simulation_sallen_key_sallen_key | 68477 | 69657 | 0.973 | 1.0000 | 0 |
| demos_simulation_subsheets_mainsheet | 66569 | 68057 | 0.965 | 1.0000 | 1 |
| demos_simulation_up-down-counter_up-down-c | 63723 | 65390 | 0.965 | 0.9999 | 4 |
| demos_simulation_v_i_sources_v_i_sources | 584536 | 597212 | 0.972 | 0.9999 | 7 |
| demos_sonde_xilinx_sonde_xilinx | 141715 | 149814 | 0.921 | 1.0000 | 0 |
| demos_stickhub_StickHub | 288392 | 312791 | 0.892 | 0.9969 | 30 |
| demos_tiny_tapeout_tinytapeout-demo | 1238733 | 1275549 | 0.909 | 0.9999 | 12 |
| demos_video_video | 310390 | 300038 | 0.866 | 1.0000 | 0 |
| demos_vme-wren_vme-wren | 423324 | 425571 | 0.873 | 0.9986 | 12 |
| qa_data_cli_basic_test_basic_test | 129802 | 132265 | 0.969 | 0.9996 | 4 |
| qa_data_cli_variants_variants | 174775 | 195773 | 0.852 | 0.9989 | 13 |
| qa_data_eeschema_ERC_dynamic_power_symbol_test | 58817 | 60197 | 0.922 | 0.9925 | 95 |
| qa_data_eeschema_issue12814 | 61682 | 61939 | 0.983 | 1.0000 | 0 |
| qa_data_eeschema_issue17771_issue1771 | 48210 | 48753 | 0.982 | 1.0000 | 0 |
| qa_data_eeschema_issue19951_issue19951 | 121142 | 123711 | 0.962 | 1.0000 | 0 |
| qa_data_eeschema_issue21980_issue21980 | 82591 | 85425 | 0.908 | 0.9896 | 83 |
| qa_data_eeschema_issue23840_BusAndVectors | 110866 | 111475 | 0.941 | 1.0000 | 0 |
| qa_data_eeschema_issue25223_proj | 55035 | 55634 | 0.983 | 0.9989 | 18 |
| qa_data_eeschema_netlists_issue16439_issue16439 | 67636 | 69712 | 0.965 | 1.0000 | 0 |
| qa_data_eeschema_issue13112 | 70238 | 71366 | 0.968 | 0.9988 | 57 |
| qa_data_eeschema_netlists_complex_hierarchy_complex_hierarchy | 86837 | 87026 | 0.886 | 0.9796 | 719 |
| qa_data_eeschema_spice_netlists_legacy_sources_legacy_sources | 577788 | 603245 | 0.913 | 0.9767 | 122 |

IoU is low by design: KiCad's SVG strokes are anti-aliased wider than the GPU coverage, so the agreement within
2 px is the measure.

Fixed on the way to 48/48:
- Bitmaps (`SCH_BITMAP`, drawing-sheet bitmaps) were missing: cm5, interf_u, jetson failed. Now drawn.
- The plotter's black-and-white `SetColor` plots every non-white colour black, so DNP symbols plot black, not
  dimmed (RoyalBlue54L-Feather failed).
- `SCH_SHAPE::Plot` keeps a colour fill without outline in black and white (the cm5 logo is such polylines).
- Three older QA files load without a page "1"; the gate now selects the root sheet by path "/".

Surprises, with evidence:
- The engine gives no page number "1" to the root of `qa/data/eeschema/issue13112.kicad_sch` (20211123),
  `netlists/complex_hierarchy` (20200512) and `spice_netlists/legacy_sources` (20220404, root page is in
  `(sheet_instances (path "/" (page "1")))`). `sch_snap <file> 1` says "no sheet 1". Engine owner to check.
- KiCad 10's own plot of `qa/data/eeschema/netlists/complex_hierarchy/complex_hierarchy.kicad_sch` (format
  20200512) omits several wires and junctions, for example the wire at y = 63.5 mm from x = 50.8 mm; Kelvin draws
  them. Diff: `D:/kelvin/oracle/sch-scene/cases/qa_data_eeschema_netlists_complex_hierarchy_complex_hierarchy/diff.png`.

## Eye check

In `D:/kelvin/snaps/sch-scene/`, made by `D:/kelvin/oracle/sch-scene/tools/snaps.sh <name> <demo-relative .kicad_sch> <page>` (with `side.ps1`, `crop.ps1`) and opened and judged one by one. For each
sheet: `<name>_1x.png` (1600x1131), `<name>_2x.png` (3200x2262) and `<name>_side.png` (Kelvin editor rendering
left, KiCad 10.0.8 colour SVG plot at 8 px/mm right). Sheets: pic_programmer, pic_sockets, complex_hierarchy,
ecc83, interf_u, jetson, coldfire, multichannel, openair, royalblue, cm5, class_d, qa_bus_vectors (tables, bus
groups), qa_table, qa_rule_area. Close-ups (`zoom_*_side.png`): pins, sheet_pins, hier_pins, labels_table,
bitmap_logos.

Verdict: geometry, text placement, fills, bitmaps, DNP crosses, tables and rule areas match KiCad. The visible
differences come from comparing an editor rendering with a plot, and are expected:
- Kelvin uses the editor background colour and draws the editor-only excluded-from-simulation marks.
- `SCH_LABEL_BASE::Plot` colours a whole label or sheet pin with `LAYER_BUS` on a bus connection and with
  `m_layer` otherwise. The editor painter draws the sheet-pin shape with `LAYER_HIERLABEL` and the text with the
  net class colour (`GetLabelColor`), which needs `Connectivity::nets` from sch-connectivity.
- kicad-cli `sch export svg --pages 2` plots only the root page; `--pages` takes effect only with all pages. The
  pic_sockets reference is from an all-pages export.

## Performance

`build_sheet_scene` time from `sch_snap --time`, release build, this machine (under memory pressure):

| sheet | items | primitives | build |
| --- | ---: | ---: | ---: |
| synthetic: tiny_tapeout root items repeated 8 times | 10806 | 741852 | 136-146 ms (3 runs) |
| `demos/jetson-agx-thor-baseboard/dcdc.kicad_sch` (most items in the corpus) | 1453 | 50167 | 48 ms |
| `demos/tiny_tapeout/tinytapeout-demo.kicad_sch` (most primitives in the corpus) | 1356 | 101943 | 49 ms |

The synthetic sheet repeats, 8 times in place, every top-level block of the tiny_tapeout root that starts with
`\t(symbol|wire|junction|label|global_label|hierarchical_label|text|no_connect|bus|bus_entry|polyline|rectangle|circle|arc|text_box|table`
(no sheets), inserted before the final `)`. Debug build: 515 ms for the synthetic sheet.

## Tests

`cargo test -j 4 -p kelvin-engine -p kelvin-render -p xtask`: 491 passed, 0 failed, no warnings (2026-11-17).

## Remaining

- Not ported, with reason:
  - bitmap text: KiCad uses it only for selected or moving items;
  - OP voltages and currents: need a simulator;
  - hop-over: off by default;
  - net colour highlight, hatch fills, embedded fonts: no corpus case yet;
  - sheet DNP cross;
  - label net tokens (`NET_NAME` etc.) resolve empty: need sch-connectivity.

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

- `NetStyle` per item from net classes (colour, widths, line style). Labels and sheet pins take their text colour
  from it (`GetLabelColor` = effective net class schematic colour); jetson's sheet pins show the difference.
- `on_bus` for wires that are bus members.
- `intersheet_refs` for global labels.
- Dangling state: `Dangling::compute` is geometric (`UpdateDanglingState`); sch-connectivity may replace it.
- Label net tokens such as `${NET_NAME}`.

## Changes in crates/render outside `src/sch/`

- `src/lib.rs`: `pub mod sch;`; exports `Image`.
- `examples/sch_snap.rs`: new.
- Images, for `SCH_BITMAP` and drawing-sheet bitmaps:
  - `src/scene.rs`: `Shape::Image { min, max, image: Arc<Image> }` and `Image { width, height, rgba }` (straight
    alpha, rows from the top). `insert`, `replace` and `remove` keep each layer's image list and an
    `images_dirty` flag. A layer that holds images takes its colour from them, so a caller puts images in a layer
    of their own.
  - `src/encode.rs`: an image encodes as an axis-aligned rect, which gives coverage, a handle and emphasis.
  - `src/renderer.rs` and `src/shaders/image.wgsl`: one texture per image (nearest texel, alpha test 0.01, as
    KiCad's GL bitmap cache), drawn premultiplied into a paint texture array, one slice per visible image layer.
    `Tone` gains `paint: [i32; 4]` (slice or -1).
  - `src/shaders/composite.wgsl`: binding 3 is the paint array; a painted layer blends the paint texel by its
    coverage and opacity instead of a flat tone.
  - `Renderer::new`, `sync`, `upload`, `render_layers` and `composite` keep their signatures, so the app canvas
    needs no change.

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
- Painter-versus-plot differences are turned off on the Kelvin side, not covered by a looser threshold.
  `SchRenderSettings::black_and_white_plot` sets `plotter_black_and_white`, which applies two plotter rules that
  the painter does not have: `PSLIKE_PLOTTER::SetColor` (every colour other than opaque white is black) and the
  `SCH_SHAPE::Plot` rule that keeps an outline-free colour fill. The editor settings leave it off.
- In black and white, bitmaps go through `wxImage::ConvertToGreyscale` (0.299, 0.587, 0.114), as
  `SVG_PLOTTER::PlotImage` does.
