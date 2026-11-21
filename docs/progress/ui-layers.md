# Stream: ui-layers

Branch `t3/ui-layer-visibility`. Build directory `C:/kelvin-build/target-ui-layers`, release profile only (cold build: the
app-wire directory had no `kelvin-app.exe` and a cargo process ran in it). Every cargo command runs alone with `-j 4` and
`TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`; every app run sets `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`.

Brief: `docs/briefs/ui.md`, sections "Rules for these streams" and `ui-layers`.

## Hand-over 2026-11-21 (lane shell to lane views)

The scope `ui-layers` moves from lane shell to lane views (orchestrator decision of round 63). No slice is in flight. Open rows: `grep -n "| ui-layers |" docs/parity/*.md`; most are single actions: net highlight modes, ratsnest display, sketch and zone display modes, `Switch to Inner Layer N`, layer opacity, layer pair presets, Net navigator, View Preset Switcher.

The layer panel code is `crates/app/src/shell/layers_panel*` and `shell/board_strip.rs` (canvas tool bar of the board; hidden while the project manager is in front). Display options live in `s.ui` and the preferences pages. New app tests go into a test file of the scope (rule 25).

## Slices

| Slice | Content | State |
| --- | --- | --- |
| 1 | Objects tab, layer display options (inactive layers, flip board view), high contrast keys, `.kicad_prl` round trip, layer colour edit | done (1b: lane `shell`, 2026-11-18) |
| 2 | Nets tab (net list, filter, ratsnest toggle per net, Show All, Hide Others; done 2026-11-20 10:50). Net classes list with a ratsnest toggle per class (also kept in the file). Open: net colours and the Net Display Options (the renderer has no net colours), layer presets and viewports in `.kicad_pro`. The layer context menu is done (see below) | partial |
| 3 | Net inspector panel | not started |
| 4 | Display modes of the board and footprint views: Sketch Pads, Vias, Tracks (K), Graphic Items, Text Items, Show Pad Numbers, Draw Zone Fills, Outlines, Fracture Borders, Triangulation, Toggle Zone Display | done (lane views, 2026-11-21) |

## Slice 1: what is built

- Panel tabs "Layers" and "Objects" (`shell/layers_panel.rs`). The layer colour cycle moved from the header into "Layer
  Display Options", so that both tabs fit in the 240-point header.
- Objects tab (`shell/layers_panel/objects.rs`): KiCad's `s_objectSettings` table in KiCad's order with its spacers,
  labels and tooltips; a swatch where the board theme has a colour for the object (as `rebuildObjects` leaves the swatch
  out where the theme has none); an opacity slider on Tracks, Vias, Pads, Zones, Filled Shapes and Images; an eye on every
  row except Filled Shapes.
- Object visibility (`shell/layers_panel/appearance.rs`): `onObjectVisibilityChanged`, with Footprint Text dragging
  References and Values along and either of those showing Footprint Text again.
- Opacity: `onObjectOpacitySlider` stores `value / 100.0f` as KiCad does, so `0.45` is written as `0.44999998807907104`.
- Layer Display Options: "Inactive layers" Normal / Dim / Hide with KiCad's tooltips, "Flip board view".
- Keys: `common.Control.highContrastModeCycle` (H, KiCad's key; the hotkey feedback is a toast with KiCad's labels Normal,
  Dimmed, Hidden), `common.Control.highContrastMode` (normal and dimmed, no key as in KiCad), `pcbnew.Control.flipBoard`
  (no key as in KiCad).
- Flip board view mirrors the board scene and the ratsnest about the y axis and mirrors the camera centre, so the view
  shows the same part of the board, as `VIEW::SetMirror` does. The cursor readout shows board coordinates.
- `.kicad_prl`: opening reads the visible objects, opacities and inactive-layer mode through the `layers` query; a save
  writes `board.visible_layers`, `board.visible_items`, `board.active_layer`, `board.opacity` and
  `board.high_contrast_mode` as `PCB_EDIT_FRAME::SaveProjectLocalSettings` does. A project without a `.kicad_prl` gets
  KiCad's default file (`LocalSettings::new_default`) with the panel's values.

## Engine and render additions (smallest edits in shared code)

- `kelvin_render::pcb::ViewOptions::opacity` and `BoardScene::set_opacity` (`crates/render/src/pcb/mod.rs`): the
  per-type opacities of `PCB_DISPLAY_OPTIONS`; they change only layer styles.
- `shell/pcb.rs` (app-wire's file): `Pcb::appear` (hidden objects through `Visibility::hidden_elements`, opacity,
  inactive-layer mode) and `Pcb::flip` (mirrored scene and ratsnest); `Pcb` keeps the ratsnest edges so a flip redraws
  them without a new connectivity run.
- `engine::project::local_settings`: `visible_user_layers` and `visible_items_names` (the `board.visible_items` lambdas
  of `PROJECT_LOCAL_SETTINGS`), `LocalSettings::new_default`.
- `layers` query: `visible_items`.
- Shared shell files: `State::appearance` (one field), `Action::{HighContrastToggle, HighContrastCycle, FlipBoard}` with
  their `ROWS` entries, three `run` arms; `install` reads the appearance, `rebuild_board` builds with it, `save` writes the
  `.kicad_prl`, the cursor readout un-mirrors x.

## Gate

The corpus has no `.kicad_prl` (KiCad's repository ignores them), so KiCad 10 wrote the oracle files:
`D:/kelvin/ui-layers/oracle.py` runs in KiCad's Python on private copies in `D:/kelvin/oracle/ui-layers/<project>`. Stage
`before` loads and saves the board (KiCad writes its default `.kicad_prl`, kept as `out-<project>/before.kicad_prl`),
then edits the JSON keys that Python cannot set (opacities as float values, high-contrast mode, active layer). Stage
`after` loads the project, hides layers and objects through `BOARD::SetVisibleLayers` and `SetElementVisibility`, and
saves; KiCad writes the whole file (`out-<project>/after.kicad_prl`). A load and save without a change writes nothing,
which is why the visibility change comes last.

`D:/kelvin/ui-layers/prl_gate.sh` sets the same values through the panel (`scripts/prl-<project>.json`: clicks on the
eyes, rows, tabs, the inactive-layer choice, drags on the sliders, then mod+S) on pic_programmer, video and ecc83-pp,
starting once from KiCad's default `.kicad_prl` and once without one, and compares both files byte for byte.

Result: 12 equal, 0 different (3 projects × 2 starts × `.kicad_prl` and `.kicad_pro`), on the slice head and again on
the merged `dev-next` head `4970fc8`.

## Snapshots

All in `D:/kelvin/snaps/ui-layers/`, judged by eye. Scripts in `D:/kelvin/ui-layers/scripts/`, runners `shot.sh` and
`strip.sh`, `slice1.sh` for the whole set.

- `layers-default`, `objects` (Objects tab, defaults), `objects-mixed` (objects hidden, opacities changed, Footprint
  Text meta rule), `objects-narrow` (1024×600: the list scrolls), `objects-2x` (scale 2).
- `options-none`, `options-dim`, `options-hide` (inactive layers with B.Cu active), `flip` (flipped board).
- `strip-objects`, `strip-options` (royalblue54L-feather copy): slider drags, eyes, dim, hide, H back to Normal with the
  toast, flip and flip back.
- `gate-*` (the panel state at each gate save), `bench-jetson`.

## Bench

`scripts/bench.json` (app-wire's) on jetson-agx-thor-baseboard, 300 frames at 30 fps, scale 1, slice head: frame CPU
p50 67.2 ms, p95 1,970.6 ms. Drive D was saturated by other streams in this run: the engine took 22.4 s to open, the
board scene 23.7 s and the slowest frame 85 s, so the p95 measures the load stalls. app-wire's earlier run on an idle
machine gave p50 24.7 ms and p95 34.5 ms. The panel builds at most its 25 object rows or the layer rows;
the board scene changes only when a panel control changes an appearance value, and then restyles once.

## Decisions

- View settings are not design changes: KiCad keeps them out of the undo history. The panel changes them in the app's
  state and writes them at save into the engine's `Project::local_settings`; no `COMMANDS` row exists for them. An agent
  reads them through the `layers` query. A write path for agents needs a command kind outside `Commit` (engine-core).
- The `.kicad_prl` is written at a save when its board keys changed, or when the project had none (KiCad writes it at
  every save; the bytes are the same).
- Grid visibility is stored and saved; the canvas draws no grid yet.

## Lane base (2026-11-18, lane `shell`)

The last commit of the stream branch (`03e22ba`, WIP) held `layers_panel/colors.rs` (the colour picker and the theme
write of slice 1b) and this file. The lane keeps `colors.rs` in the tree without a `mod` line; slice 1b wires it in.

## Slice 1b: layer colour edit (lane `shell`)

- `layers_panel/colors.rs` keeps the theme logic of the WIP: `New Theme...` (`PANEL_COLOR_SETTINGS::OnThemeChanged` with
  `m_validLayers`), `OnColorSwatchChanged` (the colour is set and the theme's board section is saved), and
  `onReadOnlySwatch` for a built-in palette.
- The swatch of a layer row and of an object row opens the colour picker on a double click or a middle click, as
  `COLOR_SWATCH::setupEvents` binds it outside a dialog. A single press activates the layer, as the re-posted left-down
  reaches `onLayerLeftClick`. KiCad's tooltips, less the context menu part.
- The picker is the inspector's port of `DIALOG_COLOR_PICKER` (`inspector/color.rs`), now with a host: the inspector
  row or a layer. With a theme default the reset button reads "Reset to Default" and takes the default, as KiCad
  labels it. The WIP's own slider picker is deleted. OK always sends the change, as `GetNewSwatchColor` does.
- The picker opens beside the panel, level with the row whose swatch opened it, and closes on Escape or a press outside.
- The user's theme (`colors/user.json`) is read at start and after each write. The layer colours cycle through Kelvin,
  KiCad, KiCad Classic, and User when the file exists.
- Engine fix (`project/json.rs`): a dotted settings path follows nlohmann's `json_pointer`. The key "0" on a missing
  node starts an array, and a number indexes an array. KiCad writes `gerbview.layers` of a theme as an array; the engine
  wrote an object keyed "0" to "63". Test `a_numbered_path_builds_an_array_as_json_pointer_does`.

### Decisions

- The User palette draws with KiCad's painter rules (`LayerPalette::User` gives `Palette::KiCad`), as KiCad draws any
  theme file. The schematic keeps KiCad's default colours under User.
- `New Theme...` sits in Layer Display Options, because Kelvin has no Preferences colour page. It creates the theme
  "user", named "User", as `GetMigratedColorSettings` names it, and it shows only while that file does not exist, so it
  never writes over a theme of the user. KiCad asks for a name.
- The read-only message points to Layer Display Options instead of Preferences, for the same reason.

### Gate

`D:/kelvin/shell/theme_gate.sh` (this lane's copy of `D:/kelvin/ui-layers/theme_gate.sh`, with the lane's binary, a
private project copy, and `KICAD_CONFIG_HOME` and `KICAD_DOCUMENTS_HOME` under `D:/kelvin/shell/theme`). It compares
the `user.json` that the panel writes with the one that KiCad 10 writes: after `New Theme...` from the KiCad palette
(oracle: `GetMigratedColorSettings`), and after a colour edit (oracle: KiCad loads the edited file as version 4,
migrates it, and writes it).

Result on head b7ab34db: "new theme: equal" and "edited theme: equal". The edit changed one line of the theme, F.Cu
from `rgb(200, 52, 52)` to `rgb(221, 133, 0)`.

### Snapshots (judged)

`D:/kelvin/snaps/ui-layers/`: `theme-readonly.png` (double click on a built-in palette: the read-only toast; Layer
Display Options with "New Theme..."), `theme-new.png` (the User palette after New Theme), `theme-picker.png` (the picker
beside the F.Cu row, a defined colour chosen), `theme-middle.png` (middle click on the Ratsnest swatch in the Objects
tab), `theme-edit.png` (F.Cu orange on the board and in the panel after OK).

## Nets tab (2026-11-20, 10:50, task note before the code)

- Who: the designer who checks one net on a dense board and wants the ratsnest of the other nets out of the way. How often: many times on a routing session. Shortest path: open the Nets tab, press a net name (the view jumps to it and highlights it), press Hide Others.
- States: no nets (sentence), no match (sentence), nets hidden (eye off, name muted), net highlighted (washed row).
- Done: `layers_panel/nets.rs` (virtual list, filter field, eye per net, Show All, Hide Others), `Appearance.hidden_nets` read from and written to `.kicad_prl` (`board.hidden_nets`), `Pcb::hide_nets` redraws the ratsnest without the hidden nets (the ratsnest shapes keep their handles now). Scenes `nets`, `nets-filtered`; judged `D:/kelvin/snaps/nets/n-nets.png`, `n-nets-filtered.png`. Test `the_nets_tab_lists_the_nets_hides_the_ratsnest_of_one_and_keeps_it_in_the_project_file`.
- Not done, on purpose: the net swatches and the Net colors radios (All, Ratsnest, None) are left out because the renderer has no net colours (`docs/progress/pcb-scene.md`): a radio that nothing reads would be a dead control. The right-click menus of a net and a net class (Set Net Color, Select Tracks and Vias) are open. The class list shows the classes of the nets (`Default`, `POWER` on the demo board) with their counts; Show All also clears the hidden classes. The demo board has no unconnected ratsnest line, so the picture does not show the ratsnest change: the redraw is not covered by a test.

## Remains

- Slices 2 and 3.

## Layer context menu (2026-11-20)

- A right press in the Layers tab opens the menu of `rebuildLayerContextMenu`: Show/Hide All Copper Layers, Hide All Layers But Active, Show/Hide All Non Copper Layers, Show/Hide All Layers, Show Only Front Assembly, Front, Inner (only on a board with inner copper), Back and Back Assembly Layers. The presets are `Lset` masks; the edge layer stays on in each "only" preset, as in KiCad.
- A pick sets the visibility of the layers through `layers_panel/layer_menu.rs::pick`; when the active layer would be hidden, the active layer moves to a visible one.
- Test: `the_layer_menu_shows_and_hides_the_layers_of_its_presets_as_kicad_does` (by layer id, because the user can rename layers). Judged: `D:/kelvin/snaps/layermenu/lm-layer-menu.png` (scene `layer-menu`; the scene puts the menu at a fixed point, a real press opens it at the pointer).
- Open: the named layer presets of the preset list (Ctrl+Tab) and the viewports.

## Slice 4: display modes (2026-11-21, lane views)

- Who: the layout engineer who checks a pad, a track or a zone by its outline. How often: many times in a routing session. Shortest path: the key K or the menu View, Drawing Mode.
- Before this slice the renderer had the options (`DisplayOptions`) but the app never passed them: the Display Options page of the preferences changed nothing on the board. Now `board_display_options()` builds them from `pcbnew.json` (`pcb_display.*`) and `rebuild_board`, `open` and the footprint editor pass them; a change of the page rebuilds the scene (`apply_board_display`).
- Actions (`shell/board_display.rs`, keymap rows `Scope::Board`): `padDisplayMode`, `viaDisplayMode`, `trackDisplayMode` (K), `graphicOutlines`, `textOutlines`, `showPadNumbers`, `zoneDisplayEnable`, `zoneDisplayDisable`, `zoneDisplayOutlines`, `zoneDisplayTesselation`, `zoneDisplayToggle`. KiCad keeps the pad, graphic, text and pad number modes in the viewer settings (`pcb_display.*` of `pcbnew.json` in the board editor, `footprint_editor.json` in the footprint editor) and the zone mode in the session options. The footprint editor has no track, via or zone mode.
- Tests: `shell/board_display_tests.rs`. Snapshots judged: `s4-board-sketch-all.png` (pads, vias, tracks, graphics, text as outlines; zones as outlines), `s4-board-sketch-none.png`, `s4-board-zone-fractured.png`, `s4-board-zone-triangulated.png` (triangle edges drawn).
