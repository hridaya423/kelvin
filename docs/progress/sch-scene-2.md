# Stream sch-scene-2: the schematic canvas items that sch-scene left out

Branch `t3/sch-scene-2`. Build directory `C:/kelvin-build/target-sch-scene-2`, always `-j 4`, one cargo process at a
time. Oracle output `D:/kelvin/oracle/sch-scene-2/`, pictures `D:/kelvin/snaps/sch-scene-2/`. Brief: `docs/briefs/wave6.md`,
section `sch-scene-2`.

## State

Slice 1 (the painter items) and slice 2 (the app: view toggles, ERC markers on the sheet, net cross-probe) are done,
gated and judged. Slice 3 (group boxes in the app) is done. The rule-area tokens of directive labels are done (2026-11-20: the painter's
label resolver calls the engine's `directive_in_rule_area`; render test
`a_directive_label_inside_a_rule_area_shows_the_attributes_of_the_area`; `kicad-cli sch export svg` of the same sheet gives the
same texts). Open: the symbol editor's two toggles (below, "Remains").

## Slice 2: the painter's settings in the app (lane views, 2026-11-19)

- The seven appearance toggles of the schematic editor, `SCH_EDITOR_CONTROL::ToggleHiddenPins`, `ToggleHiddenFields`,
  `ToggleDirectiveLabels`, `ToggleERCWarnings`, `ToggleERCErrors`, `ToggleERCExclusions` and `TogglePinAltIcons`: actions
  in the command search under KiCad's names (no default keys, as in KiCad), group View, scope Schematic. Each flips its
  setting of `EESCHEMA_SETTINGS` (`State::ui.eeschema`, KiCad's defaults) and draws the sheet again. The command search
  shows each toggle's state ("View · On"), as KiCad's menu shows a check mark (`setupUIConditions`).
- `SchRenderSettings::apply_appearance` (render `settings.rs`): the settings that the painter reads through `eeconfig()`
  and that `SCH_EDIT_FRAME` copies to the render settings and the marker layers.
- ERC markers on the sheet: the app's check keeps the markers of `erc::run` as `ScreenMarker` (render `markers.rs`:
  `GetColorLayer`, and `ViewGetLayers` for an ignored code and for a marker specific to another sheet). The shown sheet
  draws the markers of its screen. The markers stay until the next check, also across edits, as KiCad's markers do.
- Net highlight in the app: `PCB_EDIT_FRAME::SendCrossProbeNetName` and the `$NET:` command of
  `SCH_EDIT_FRAME::ExecuteRemoteCommand`. A net highlight on the board (backquote, `#net` in the search) sets the
  schematic's highlighted connection (`cross_probe_connection`: `FindFirstSubgraphByName`, the driver connection), and
  `UpdateNetHighlighting` runs on every sheet (`net_highlights`). An edit runs it again on the new design.
  Clearing the board highlight clears it.

Snapshots judged (`D:/kelvin/snaps/sch-scene-2/`, script `D:/kelvin/views/sch2-snaps.sh` and the commands in this
section; project copies under `D:/kelvin/views/sch2/`):

| Snapshot | Shows |
| --- | --- |
| `app-ch-sheet-markers` | complex_hierarchy after the check: 25 warnings; the six warning markers of the root sheet at C101 to C105 and U102 |
| `app-ch-sheet-markers-errors` | the same with Show ERC Warnings off: the six markers are gone (109 pixels differ, all at the markers) |
| `app-ch-sheet-hidden` | Show Hidden Pins and Show Hidden Fields: the `#PWR` references and the hidden pins in the hidden colour |
| `app-ch-sheet-net-probe` | the board's GND net highlighted, then the schematic: the GND pins of U101 and U102 and the wires to C102 and C103 brightened |
| `app-ch-sheet-view-palette` | `>show`: the seven toggles with their state |
| `app-pinnc-markers`, `app-pinnc-errors-hidden` | erc_pin_not_connected_basic: two error markers at R1's pins, gone with Show ERC Errors off; the warning stays |
| `app-i22371-markers`, `app-i22371-exclusions`, `app-i22371-errors-hidden` | issue22371: the excluded violations draw only with Show ERC Exclusions on |
| `app-cm5-alt-icons`, `app-cm5-alt-icons-off` | cm5_minima IO sheet: the alternate icons at SDO, SDI and SPC of the LIS3DH, gone with the toggle off |
| `app-jetson-directive`, `app-jetson-directive-hidden` | the first jetson sheet with directive labels: the net class flags, gone with Show Directive Labels off |
| `app-dirlabel-markers` | erc_directive_label_not_connected after the check: the error markers at the directive labels |

Gate on the slice 2 head (`SCH_SCENE_ORACLE=D:/kelvin/oracle/sch-scene-2 cargo xtask sch-scene-compare`, debug,
`D:/kelvin/oracle/sch-scene-2/gate-slice2.txt`): passed 48, failed 0; every case row equals the lane base run.

Decisions of slice 2:

- The toggles keep KiCad's settings for the session and start from KiCad's defaults. Kelvin has no settings file yet,
  and the lane rules forbid writing KiCad's `eeschema.json`.
- The cross-probe always runs: `cross_probing.auto_highlight` is true by default and the engine has no setting for it.
- The schematic's own `highlightNet` tool (`SCH_SELECTION_TOOL::GetNode`: the connectable item under the cursor at four
  thresholds) belongs to the `highlightNet` row of lane shell (scope ui-layers); the sheet draws its result through
  `Sheets::highlight` once that tool exists. Not written here, so that it is not written twice.
- The snapshot scenes `sheet-directive` and `sheet-alt-icons` open the first sheet that has a directive label, or a
  symbol whose library pins have alternates.

## Slice 3: group boxes in the app (lane views, 2026-11-19)

The user's task, written before the code (design bar section 5, step 2):

- Who: an engineer who has put part of a sheet into a group (a power section, a connector block, a sub-circuit) so that
  the part moves, copies and deletes as one object, and who sometimes edits the parts inside it.
- How often: a group is made rarely and clicked often, as often as a symbol is clicked. Entering a group is rare: a few
  times per session on a sheet that has groups.
- Shortest path: one click on any member selects the group, and its frame appears with the name. A double click enters
  it: its members become the selection and only they can be picked. Esc, or a click outside the group, leaves it.
  Nothing else is needed for the common case, which is moving the group.
- KiCad is the function list: `draw( SCH_GROUP )` (frame and name tab), `TopLevelGroup` and `WithinScope`,
  `FilterCollectorForHierarchy`, `EnterGroup`, `ExitGroup`, and the actions `groupEnter` and `groupLeave`. KiCad's keymap
  gives these two actions no key, so the command search is the keyboard path ("Enter Group", "Leave Group", which show
  as disabled with a reason when they do not apply).
- States: no group on the sheet (nothing changes); a group that is not selected (no frame, as in KiCad, so a sheet with
  many groups stays clean); selected (frame in the anchor colour, members bright, the rest dim); entered (frame stays,
  members selected, status strip says "Inside group NAME · Esc leaves it"); unnamed group (frame without tab, status
  strip "Inside an unnamed group"); name wider than the frame (KiCad omits the tab; the name stays in the inspector
  and the status strip); nested groups (a click takes the outermost group that is not the entered one); empty group
  (the frame is the 10 mil margin only); large group (the frame bounds the members' real boxes).
- Decision: members of a selected group draw bright. KiCad selects only the group and leaves its members as they are,
  but Kelvin dims everything that is not selected, so without this the group's own members would dim under its frame.

Done in this slice:

- Engine: `core::sch_edit::group_boxes` gives `SCH_GROUP::GetBoundingBox` of each group of a screen (the member boxes of
  `Work::bbox`, nested groups included, plus 10 mil).
- Render (`crates/render/src/sch/groups.rs`): `draw( SCH_GROUP )` on `LAYER_SCHEMATIC_ANCHOR`: the frame at twice the
  outline width, and the name tab with the italic name when `PrintableCharCount * textSize` is under the width. The
  painter draws the frame of every group that has a box in `Connectivity::group_boxes`; the app decides which frame is
  shown. The text size reads `world_per_pixel`, which the app fixes at a page that fills the canvas, so the tab does not
  follow the zoom as KiCad's does (KiCad scales by zoom "a bit"; the difference is at most a third of the size).
- App: `shell/groups.rs` (the group maps of a sheet, `promote`, enter and leave), the two actions, `Sheets::emphasize`
  (frames hidden unless selected or entered), `tools/sheet.rs` (promotion of hits and of area selections, frames are not
  hit targets, the move preview carries the members), `tools/select.rs` (double click enters, a click outside leaves),
  Esc (selection first, then the group, then the net highlight, as `SCH_SELECTION_TOOL` orders them).

Snapshots judged (`D:/kelvin/snaps/sch-scene-2/`, script `D:/kelvin/views/sch2-groups-snaps.sh` and the interaction
scripts in `D:/kelvin/views/groups/scripts/`; project copies under `D:/kelvin/views/groups/`, from `groups_load_save` and
`nested_groups`):

| Snapshot | Shows |
| --- | --- |
| `app-groups-none` | the sheet with two groups and nothing selected: no frame, the members as they are |
| `app-groups-click-member` | one click on the edge of a member: the whole group is selected, frame and name tab show, the inspector names the group |
| `app-groups-selected` | the same group framed: members bright, frame in the anchor colour, name tab "GroupName" |
| `app-groups-double-click` | a double click: the group is entered, both members are the selection, the status strip says "Inside group GroupName · Esc leaves it" |
| `app-groups-entered` | the entered group framed with its tab clear of the toolbar |
| `app-groups-leave-by-click`, `app-groups-leave-by-escape` | a click outside the group, and Esc twice: the group is left, no frame, nothing selected |
| `app-groups-enter-by-search` | the command search "enter group": the row "Enter Group" is enabled for a selected group |
| `app-groups-nested-outer`, `app-groups-nested-inner`, `app-groups-nested-entered` | nested groups: a click takes OUTER; INNER selected alone; OUTER entered with INNER and R3 selected |

Faults found against the design bar and what was done:

- Entering a group framed only its members, so the name tab ran under the floating toolbar. Corrected: the selection
  bounds of an entered group include its frame (`Sheets::bounds`).
- In `app-groups-nested-entered` the tab of INNER sits inside the tab band of OUTER and the two names overlap. Not
  corrected: both tabs follow KiCad's geometry, and moving either breaks the parity of the frame.
- The frame is one pixel wide at fit zoom, as KiCad's is (twice the outline width, one world unit). It reads at the
  page zoom of `app-groups-click-member`; no change.
- No gradient, glow, glass, pill, emoji, card or invented data is in the slice; every colour is the theme's anchor colour
  (the `design-slop` audit found nothing else of its kinds in the nine snapshots).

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

- Show Hidden Pins and Show Hidden Fields of the symbol editor (`eeschema.SymbolLibraryControl.*`): the painter takes
  both settings; the symbol editor's view is lane schematic's scope `symbol-editor`, and its toggles go with that view.
- Group boxes: done in slice 3. Open: the tab text size follows a fixed page zoom, not the zoom of the canvas as KiCad's
  does; the box of a group whose members use a text variable that differs between instances of the sheet is computed for
  the first instance of the screen.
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
