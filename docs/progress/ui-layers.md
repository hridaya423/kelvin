# Stream: ui-layers

Branch `t3/ui-layer-visibility`. Build directory `C:/kelvin-build/target-ui-layers`, release profile only (cold build: the
app-wire directory had no `kelvin-app.exe` and a cargo process ran in it). Every cargo command runs alone with `-j 4` and
`TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`; every app run sets `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`.

Brief: `docs/briefs/ui.md`, sections "Rules for these streams" and `ui-layers`.

## Slices

| Slice | Content | State |
| --- | --- | --- |
| 1 | Objects tab, layer display options (inactive layers, flip board view), high contrast keys, `.kicad_prl` round trip, layer colour edit | in progress |
| 2 | Nets and net classes tab, layer presets and viewports in `.kicad_pro`, the layer context menu | not started |
| 3 | Net inspector panel | not started |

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

Result: not run yet.

## Decisions

- View settings are not design changes: KiCad keeps them out of the undo history. The panel changes them in the app's
  state and writes them at save into the engine's `Project::local_settings`; no `COMMANDS` row exists for them. An agent
  reads them through the `layers` query. A write path for agents needs a command kind outside `Commit` (engine-core).
- The `.kicad_prl` is written at a save when its board keys changed, or when the project had none (KiCad writes it at
  every save; the bytes are the same).
- Grid visibility is stored and saved; the canvas draws no grid yet.

## Remains

- Layer colour edit with the theme written as KiCad writes it.
- Snapshots, strips, the bench, tests on the merged head.
