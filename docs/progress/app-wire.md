# Stream: app-wire

Branch `t3/kelvin-app-wire`. Build directory `C:/kelvin-build/target-app-wire`, release profile only, tests too (the orchestrator's rule of 19:08; `D:/kelvin/target-shell` is the old one, kept). Every cargo command runs alone with `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`. Snapshots and scratch data stay on drive D.

Brief: `docs/briefs/app-wire.md`.

`dev` was merged three times on 2026-11-17: properties, plotters, router tuning and fab exporters; then pcb-scene, ERC and the simulation models (merge `19d100e`); then ERC pass 2 (merge `0fde8ce`).

Slice 1 ("Milestone 1: usable editor", the user's change of plan at 17:05) is what the plan table shows as built: open a project, both documents on the canvas with pan, zoom, selection, layers, inspector, search, hierarchy, ERC checks, ratsnest and history. It is on `dev` (`a96c56f`, the orchestrator's merge of `e17e97b`). `dev-next` was merged again for slice 2 (fast-forward to `6b23582`).

Slice 2 (the orchestrator's messages of 19:10 and 19:43): DRC in the checks panel with markers on the canvas; the attach end-to-end check; the hidden footprint fields that the snapshots seemed to show; the toast over the violation detail; the low contrast of the schematic at fit zoom; the frame-time measurement; the open times (profile connectivity and the board scene, fix what is in this stream's paths, record the rest). After the slice 2 report, `ui-checks` owns `shell/checks.rs`; `ui-inspector` owns the inspector's last row ("the last row scrolls into view" is in its brief).

### Slice 2 state

| Item | State |
| --- | --- |
| DRC in the checks panel | built (`0426197`): "Design Rules Checker" (`pcbnew.DRCTool.runDRC`) runs `kicad-cli pcb drc`'s steps on the board in memory (`DrcBoard::new`, a split of `DrcBoard::load` in `engine/pcb/drc/job.rs`), with its options (no parity, no "report all track errors"); the rows come from the engine's JSON report: violations, then unconnected items, errors first; a row travels to the board and frames its items. Checked by eye (`s2-feather-drc-1x.png`, `s2-drc-1x.png`): the feather gives 185 errors, which are KiCad's 183 `drill_out_of_range` and 2 `annular_width` (the oracle `D:/kelvin/oracle/drc/demos/royalblue54L_feather`); `pic_programmer` gives none, where KiCad gives 46 `lib_footprint_issues` warnings. The rest of KiCad's report comes from providers that `engine/pcb/drc/registry.rs` lists with `run: None` on this branch (copper and physical clearance, courtyards, edge clearance, hole to hole, library parity): `drc-engine` stream |
| Markers on the board | built (`0426197`): `PCB_PAINTER::draw( PCB_MARKER* )`: `MarkerShapeCorners` filled on `LAYER_DRC_ERROR` or `LAYER_DRC_WARNING`, stroked on `LAYER_MARKER_SHADOWS`, scale `SCALING_FACTOR / sqrt( zoom )`, drawn again at each repaint zoom step (`shell/pcb.rs`); unconnected items have no marker, as in KiCad. Checked by eye on the feather (`s2-feather-drc-crop.png`, 5x): the tip is on the via and the body goes right and down, as `MARKER_BASE::ShapeToPolygon` places it |
| Markers on the schematic | built in the lane (`4abd6939`, `c087d892`, `3a249493`): `SCH_PAINTER::draw( SCH_MARKER* )`: the marker shape at the fixed scale 0.15 mm, filled on `LAYER_ERC_ERR` or `LAYER_ERC_WARN` (`Sheets::mark`, called by `State::rebuild_sheet`). A marker shows on every sheet of its screen, or only on its own sheet when it is sheet-specific (`SCH_MARKER::ViewGetLayers`), at the marker's position. KiCad's JSON report lists a marker under the sheet of its main item, or under the root when the item has none, so the report's sheet is not the marker's sheet: `erc::report::report_sheets` gives the report's marker order, and the shell pairs each report row with its engine marker. A selection does not dim the markers of either canvas (`Emphasis::Keep`). Checked by eye: `complex_hierarchy-checks-sheet.png` (before the fix, 25 markers on the root, 19 of them from the sub-sheets; after it, the root's 6), `complex_hierarchy-erc-travel.png` (R201, R202, C202 on `ampli_ht_vertical`, tip on the symbol anchor), `pic_programmer-erc-travel.png` (R1 and R2, bright while the selection dims the rest) |
| Schematic contrast at fit | fixed (`c099bb0`, `crates/render`): see Decisions, "Lines thinner than a pixel" |
| Hidden footprint fields | not a fault: see Decisions, "F.Fab text at fit" |
| Toast over the violation detail | fixed by flex layout (`d8ce678`): see Decisions, "The right column". Checked by eye: `strip-s2-erc.png` (the last frame has the list, the U1 detail, and the toast below it, with a gap), `s2-feather-selection-1x.png` (the whole inspector above the checks panel) |
| Inspector cuts its last row | `ui-inspector` owns it |
| Attach end to end | `53082d6`: a headless run listens when `KELVIN_ATTACH_PORT` is set; the check is `D:/kelvin/app-wire/attach_live.py` (the app headless with a key script, `kelvin mcp --attach` on the port, `item_move` on R1 that the scripted mod+Enter accepts). Passed on a private copy of `pic_programmer` (`D:/kelvin/oracle/app-wire/attach/`): the agent saw R1 at (78740000, 43180000), proposed `item_move` dx 2540000, the call returned revision 1 with the symbol in `diff.modified` when the script accepted, and R1 was at (81280000, 43180000). `strip-attach-live.png` and `strip-attach-live-accept.png` (the frame at 12 s: the agent pill "Probe item move", the "Proposal accepted" toast "Move items, by Probe", the history entry, R1 moved off its wire ends). The proposal waited less than one strip interval (3 s), so no frame shows the ghost; `strip-proposal` shows it |
| Frame time | measured on the lane head: frame CPU p50 3.63 ms, p95 5.51 ms at scale 1, under the 8.33 ms target; see Measurements, "Frame time" |
| Open times | profiled, not fixed in slice 2: see Measurements, "Where the board scene time goes"; slice 3 |

## Plan and state

| Step | State |
| --- | --- |
| 1. Open off the UI thread, shell at once, canvas fades in | built: the board scene builds on the open thread, connectivity on its own thread beside it; the open's commit asks Rune for motion, so the canvas and panels fade in; release numbers under Measurements |
| 2. Canvas in the shell; delete the mock and the placeholders | built: `shell/board.rs`, `shell/sheet.rs`, `shell/mock.rs`, `shell/placeholder/` deleted |
| 3. Layers panel on the board layer table and `.kicad_prl` | built: rows drive `BoardScene` visibility, active layer (drawn on top) and palette; opacity keys step the layer alpha as `PCB_CONTROL::LayerAlphaInc` does (`shell/pcb.rs`) |
| 4. Palette and keys from `COMMANDS` and `engine::action` | built (`shell/keymap.rs`) |
| 5. Selection, hover, inspector | built: click and window select on both canvases, dimming, inspector on `kelvin_engine::properties` for both views; net highlight (`pcbnew.EditorControl.highlightNet`, backquote) instead of a hover, see Decisions |
| 6. Search: nets, parts, violations; travel | built: `#` nets highlight and frame the net on the board, `@` parts cross-probe, `!` violations travel to their sheet |
| 7. Schematic view, hierarchy navigation, cross-probe | built (`shell/sheets.rs`, `shell/hierarchy.rs`); a selection made in one view cross-probes in the other when it shows (`ZoomFitCrossProbeBBox`, both editors' tables) |
| 8. Checks panel | ERC built (`shell/checks.rs`, "Electrical Rules Checker" command): errors first, a virtual list, at least five rows below a tall inspector; DRC is slice 2 |
| 12. Ratsnest | KiCad's static ratsnest (`RATSNEST_VIEW_ITEM::ViewDraw`) from `ConnectivityData::build` on the connectivity thread; per-net and net-class colours not drawn |
| 9. History: author and label, history query, scrubber | built (`shell/history.rs`) |
| 10. `kelvin mcp --attach`, proposals with a ghost | built (`shell/attach.rs`, `cli/src/session.rs`); both halves checked, see Decisions; the live link with a window is slice 2 |
| 11. Status strip | built: live cursor, grid, zoom |

## Measurements

### Open

Release build, RTX 4070 Ti (`WGPU_ADAPTER_NAME=NVIDIA`), headless `--snap` at 1440x900, commit `cbe3a84`. "Engine" is `Engine::open` (parse and load) plus the view-models; the board scene and connectivity run in parallel on two threads after it.

| Board | Engine | First sheet scene | Board scene | Connectivity | First full frame (headless) |
| --- | --- | --- | --- | --- | --- |
| `pic_programmer` | 24 ms | 42 ms | 15 ms | 59 ms | 900 ms (GPU init 309 ms) |
| `jetson-agx-thor-baseboard` | 1,712 ms | 51 ms | 3,929 ms | 5,990 ms | 9,287 ms |
| `vme-wren` | 2,994 ms | 68 ms | 7,425 ms | 23,919 ms | 26,358 ms |

A headless run waits for connectivity before its first frame, so that snaps are reproducible; a window draws the board as soon as the scene is ready and adds the ratsnest later. In a window the first board frame comes after engine + sheet scene + board scene + the first upload (about 1.1 s on jetson, measured before the split): about 6.8 s on jetson and 11.5 s on vme-wren.

Before the split (commit `a2e9908`), connectivity ran inside the board scene step: jetson board scene 8.7 to 10.6 s and first full frame 12.1 to 14.2 s; vme-wren board scene 26.0 to 29.1 s.

Where the time goes, against the plan's 500 ms target for the largest board:

- Connectivity: 6.0 s on jetson and 23.9 s on vme-wren, in `ConnectivityData::build` (engine, `connectivity` stream). `docs/progress/connectivity.md` shows that the zone fills cost most of it: `qa/data/pcbnew/vme-wren` without fills takes 0.37 s.
- The board scene: 3.9 s on jetson (2.5 M primitives in 99 scene layers, `BoardScene::build`, `pcb-scene` stream), 7.4 s on vme-wren, both slower while connectivity runs beside them.
- Parse: 1.7 s on jetson, 3.0 s on vme-wren (`pcb-io` reported 1.2 to 2.3 s and 0.7 to 0.9 s for the board file alone).
- GPU init and the first upload: about 0.3 to 1 s for init, about 1 s to upload jetson's scene.

The small board meets the target except for GPU init: 81 ms of engine and scenes.

Release build of `655697f` (after the `dev` merge), second run of each board, while a `cargo test` build ran beside it: `pic_programmer` engine 23 ms, sheet scene 37 ms, board scene 14 ms, connectivity 55 ms, first full frame 757 ms; jetson 1,582 / 41 / 3,974 / 6,118 ms, first full frame 8,947 ms; vme-wren 3,773 / 64 / 7,215 / 24,386 ms, first full frame 26,828 ms.

After the Windows restart at 16:27 the first opens read from a cold disk cache: `Engine::open` took 1,610 ms on `pic_programmer` and 12,088 ms on `royalblue54L_feather` (it reads KiCad's stock library folders through `KICAD_CLI`), against 21 to 24 ms and 51 ms on the next runs.

### Timing on this machine

The processor is an i9-13900K: logical processors 0 to 15 are the 8 performance cores, 16 to 31 the 16 efficiency cores. With about 40 agent streams running, an unpinned process often runs on the efficiency cores, and the same work takes 7 to 9 times as long. Evidence (2026-11-17 21:40, processor load 21 %): simplify and earcut over jetson's zone fills took 0.13 s and 1.3 to 1.6 s on runs that the scheduler placed well, or with affinity `0xFFFF`. They took 1.0 to 1.4 s and 7 to 11 s on other unpinned runs, with the same outline checksum. Every open time above includes this noise. Measure with the affinity set (`$p.ProcessorAffinity = [IntPtr]0xFFFF` in PowerShell) and report the minimum of several runs.

### Where the board scene time goes

`BoardScene::update_item` on every item of jetson (2,501,538 primitives), unpinned, from the scratch profiler `D:/kelvin/app-wire/profile/scene_profile.rs`. Copy it to `crates/render/examples/` to run it. Shares of 20.7 s:

| Kind | Items | Share |
| --- | --- | --- |
| Zone | 125 | 58 % (96 ms each) |
| Footprint field | 11,258 | 14 % |
| Footprint text | 3,411 | 10 % |
| Footprint shape | 330,081 | 7 % |
| Track | 25,386 | 4 % |
| Pad | 4,862 | 4 % |
| Board text | 115 | 2 % |

Temporary timing (removed) located the zone cost in `Scene::insert`. Painting a zone takes under 10 ms in total. Almost all of the insert time is the encode of `Shape::Polygon` (`encode.rs` `polygon`: `simplify`, then `earcut`). Allocation costs no more than 155 ms. Zone 103 has four layers of fill, each one outline of about 82,000 points, and it takes most of the time. `D:/kelvin/app-wire/profile/zone_profile.rs` runs the same stages on the 120 fill outlines (523,351 points, 495,386 triangles): earcut is 90 % of them.

For slice 3 (`crates/render`, `pcb-scene` and `canvas` streams): KiCad triangulates each fill once (`SHAPE_POLY_SET::CacheTriangulation`, with `partitionPolyIntoRegularCellGrid` for large outlines). Connectivity and the painter both use that one result. Kelvin triangulates twice: the engine for connectivity, the render crate for the scene. Two options: pass the engine's triangulation to the scene, or triangulate the zones on worker threads in item order. Connectivity: zone triangulation in `ConnectivityData::build` (`connectivity` stream); see the earlier bullet.

### Tests

`cargo test -p kelvin-engine -p kelvin-render -p kelvin-cli -j 4` on `655697f` (log `D:/kelvin/app-wire/test.log`): 740 passed, 0 failed, 0 ignored. `kelvin-engine` 722 (lib 701, `font_expand_text_vars` 12, `font_kicad_tests` 6, `font_oracle` 3 in 323 s), `kelvin-cli` 16 (lib 14, main 1, `tests/mcp.rs` 1), `kelvin-render` 2.

### Frame time

Lane `shell`, 2026-11-18, release build of `3a249493`, `scripts/bench.json` on `jetson-agx-thor-baseboard` (a private copy), 1,100 frames at 120 fps, 1440x900 at scale 1, `WGPU_ADAPTER_NAME=NVIDIA` (RTX 4070 Ti), every panel open (log `D:/kelvin/shell/bench-scale1.log`): frame CPU p50 3.63 ms, p95 5.51 ms; at-rest forced p50 3.53 ms, p95 4.80 ms; animating frames p50 3.79 ms, p95 120.5 ms (the frames that take the click's point hit, 369 ms, and the ERC result); 392 layout nodes. Scene GPU p50 1.78 ms, p95 7.61 ms; UI and composite GPU p50 0.43 ms, p95 1.89 ms. The open: engine 2,743 ms, board scene 4,235 ms, connectivity 1,250 ms, first full frame 8,836 ms. The point hit of the selection tool is the app-tools scope's.

Earlier run:

Not measured to the gate yet. A first headless run of `scripts/bench.json` on jetson (click, ERC from the palette, pans and 40 wheel steps, 1,100 frames at 120 fps, `--scale 0.5`, commit `2191f75` before the virtual checks list) gave frame CPU p50 24.7 ms and p95 34.5 ms with 18,392 layout nodes: the checks panel built a row for every one of jetson's ERC violations each frame. The list is now virtual (`392b40e`). The same run gave scene GPU p50 11.5 ms and p95 20.6 ms at half scale: every visible layer of the 99 has a full-window coverage slice and draws all its primitives and fill triangles (`kelvin_render::Renderer::render_layers`), which is render work for the `canvas` and `pcb-scene` streams. The run at scale 1 after the fix was stopped by the change of plan; it is slice 2.

## Directory map for UI streams

All paths are under `crates/app/src/`. Everything sits in one module, `shell/`, as one file per area. A stream that needs more files for its area adds submodules in a directory of the same name beside its file (`shell/inspector.rs` with `shell/inspector/*.rs`), so it does not move files that other streams import.

The shared state is `shell::State` (`shell/mod.rs`). Every view reads it; every handler mutates it. Its parts:

- `State::ui: Ui` (`shell/mod.rs`): panel open flags, the view (board or schematic), the palette query and index, hover rows (`List`), toasts, the marquee, the pointer, grids.
- `State::doc: Document` (`shell/model.rs`): the view-models that the panels show: `layers: Vec<LayerRow>`, `active_layer`, `selection: Option<Selection>` (inspector groups), `violations`, `components`, `nets`, `agent`, `cursor`. History reads the engine's `history` query.
- `State::engine: Option<Engine>`: the design and the command core. `State::sheets` and `State::pcb` adapt it to the two canvases; `State::selected` and `State::net` hold the selection and the highlighted net.
- `State::run(Action)` (`shell/mod.rs`) is the one dispatch for keys, palette rows and buttons.

| Area | Owns | Reads from `State` |
| --- | --- | --- |
| Inspector | `shell/inspector.rs` (view), `shell/props.rs` (engine properties to `PropertyGroup`) | `doc.selection`, which `State::describe_selection` (`shell/stage.rs`) fills on each selection change; `ui.inspector_open`; `ui.hover` for `List::Inspector` |
| Layers panel | `shell/layers_panel.rs` | `doc.layers`, `doc.active_layer`, `ui.layers_open`, `ui.technical_open`, `ui.layer_colors`; layer colours through `State::layer_color`; changes go through `Action`s to `State::show_layers` |
| Checks panel | `shell/checks.rs`: `Checker` (`Electrical`, `Design`; `name`, `done`), `CheckRun` (the receiver of one run), `spawn_erc(LoadedSchematic, waker)` and `spawn_drc(PathBuf, Board, waker)` (one thread per run), `erc_input(&Engine)`, `run_erc` and `run_drc` (the steps of `kicad-cli sch erc` and `pcb drc` on the model in memory, through the engine's JSON report), `row_of`, `view`, `severity_mark`, `row_key`. Rows are `model::Violation` (`id`, `severity: Severity`, `rule`, `message`, `items`, `ids: Vec<Kiid>`, `place: Place`, `at: V2`); `Place::Sheet(path)` or `Place::Board { marker }` | `doc.violations`, `ui.selected_violation`, `ui.checks_open`, `check: Option<(Checker, CheckRun)>`, `checked: Option<Checker>`. In `shell/mod.rs`: `Action::RunErc` and `Action::RunDrc` call `State::run_erc` and `run_drc`, `poll` calls `take_check` (rows in, toast, `mark_board`), `travel_to_violation(id)` goes to the sheet or the board. Markers: `Pcb::mark(&mut Scene, Vec<(V2, Severity)>)` in `shell/pcb.rs` draws KiCad's marker shape on `LAYER_DRC_ERROR`, `LAYER_DRC_WARNING` and `LAYER_MARKER_SHADOWS` and redraws at each zoom step. `Sheets::mark(&mut Scene, &[(V2, Severity)], &colors)` in `shell/sheets.rs` draws the ERC markers of the current sheet (`SCH_PAINTER::draw( SCH_MARKER* )`, fixed scale 0.15 mm, `LAYER_ERC_ERR` and `LAYER_ERC_WARN`); `State::rebuild_sheet` calls it, so a sheet change or an edit keeps them |
| Palette and keymap | `shell/palette.rs` (search, rows, footer), `shell/keymap.rs` (`Action`, `COMMANDS` rows with KiCad names and keys, presets) | `ui.query`, `ui.palette_index`, `ui.palette_open`, `doc.components`, `doc.nets`, `doc.violations`, `keymap` |
| Canvas host and overlays | `canvas/` (camera, inertia, `CanvasCompositor` that drives a `kelvin_render::Renderer` per canvas), `shell/stage.rs` (canvas slots, click and window selection, the marquee overlay, fit, cross-probe, panel insets), `shell/pcb.rs` (board scene, emphasis, connectivity, ratsnest), `shell/sheets.rs` (sheet scenes, hierarchy state), `shell/probe.rs` | `canvases`, `pcb`, `sheets`, `selected`, `net`, `ui.view`, `ui.marquee`, `ui.pointer`; panel widths from `layers_panel::WIDTH`, `hierarchy::WIDTH`, `inspector::WIDTH` |

Other areas, not split out: `shell/hierarchy.rs` (Sheets panel), `shell/history.rs`, `shell/hud.rs` (identity, search trigger, status strip), `shell/toasts.rs` (toasts, the lane the right column leaves free), `shell/agent.rs` and `shell/attach.rs` (agent presence, proposals, the attach server), `shell/open.rs` (the open and connectivity threads).

Where a UI stream must not edit:

- Another stream's files in the table above.
- `shell/mod.rs`, `shell/model.rs`, `shell/chrome.rs` (shared widgets: `surface`, `face`, `glide`, `icon_button`, `caps`, `collapsed`) and `theme/`: these are shared. A stream that needs a field, an `Action` or a dispatch arm makes the smallest edit: one field, one enum variant, one `run` arm, appended, never reordered.
- `shell/keymap.rs` belongs to the palette stream. Another stream that needs a command appends one `Action` variant and one `COMMANDS` row with KiCad's action name and key, and changes nothing else there.
- `canvas/` belongs to the canvas stream. Fit and cross-probe frame with the insets that `State::panel_insets` (`shell/stage.rs`) reads; a panel that changes its width changes its `WIDTH` constant only.
- The layout of the right column (`right` in `shell/mod.rs`) shares its height between the inspector and the checks panel; a change there needs both streams.

## Engine and render additions

- `core::Author`, `core::Transaction`, `Engine::apply(Transaction)`; `apply_batch` is a human transaction labelled with the command titles. Each undo entry keeps its label and author.
- `Engine::preview_batch_with(calls, look)` runs a closure on the proposed design; `preview_batch` uses it. `core::describe(calls)` is public.
- Queries in `QUERIES`: `nets`, `components`, `layers`, `history` (`core/listing.rs`). The `item` query also returns `label`, `x` and `y`.
- `Scene::hit_test` and `Scene::bounds` (`render/src/hit.rs`): exact tests on the primitives of visible layers.
- `Scene::add_layer` marks the layer's images dirty, so a renderer that draws a new scene drops the images of the old one.
- `kelvin_render::sch::{sheet_nets, SheetNets}` (`render/src/sch/nets.rs`): per hierarchy sheet, the effective net-class style (`NET_SETTINGS::makeEffectiveNetclass`: colour, wire and bus width, line style) and the bus state (bus junctions, bus labels and sheet pins) of every connected item, from `sch::connectivity`. The app and the CLI `render` tool fill `Connectivity.nets` and `on_bus` from it. `intersheet_refs` stays empty: the sheet painter does not draw intersheet references yet, and `intersheet_refs_show` defaults to false as in KiCad.
- `Engine::open` loads the schematic through `sch::eeschema_helpers::load_schematic` (KiCad's post-load fix-ups), as the brief asks. `save` still writes only the documents that an edit changed. The three QA files of the brief show the right root page through it (`D:/kelvin/app-wire/pages.sh`, `summary` query): `issue13112` page 1; `netlists/complex_hierarchy` pages 1, 2, 3 (root, then the two `ampli_ht` instances); `spice_netlists/legacy_sources` page 1.
- Engine bug fixed (`properties/acc_sch.rs`): the `SYMBOL` properties Show Pin Number, Show Pin Name, Pin Name Position Offset, Pin numbers, and Pin names had getters for `LIB_SYMBOL` only, so a placed `SCH_SYMBOL` panicked in `wrong_item`. A placed symbol reads them from its library symbol in KiCad, which `ItemRef::SchSymbol` does not hold; the getters now return `SetterIncomplete`, and the inspector shows them as unavailable. Their setters still do nothing for a placed symbol. For `properties-2`.

## Decisions

- Lines thinner than a pixel (slice 2): KiCad's GAL draws every line at least `m_minLineWidth` (1.0) pixels wide at full colour: `kicad_vert.glsl` rounds the width to whole pixels and clamps it to `u_minLinePixelWidth`, and `kicad_frag.glsl` keeps the colour. `kelvin-render`'s coverage shader drew such a line one pixel wide but faded its alpha by its true width, so a 6-mil wire at 70 % (0.75 px) drew at 75 % alpha. `thin()` in `coverage.wgsl` now keeps full alpha; the hairline flag went with it, because a hairline and a sub-pixel line now draw alike (`c099bb0`, a render-crate edit for the `canvas` stream to know). In a crop of `pic_programmer` at fit the mean brightness of drawn pixels went from 98.7 to 111.9 (`D:/kelvin/snaps/app-wire/s2-minline-compare.png`, old left, new right); the jetson board at fit looks as before (`s2-minline-board-jetson-fit.png`). The Kelvin schematic colours stay: the body colour (OKLCH 0.74) has about 8:1 contrast on the ground.
- F.Fab text at fit (slice 2): the texts that looked like hidden fields are visible. On jetson, "License: Apache-2.0" and "Author: Antmicro" are `fp_text user` items on F.Fab (1,125 of them), and the six bars are the `Datasheet` and `Description` properties of the four spacers, the Mini-Fit connector and the SFP cage: 71 to 127 characters at 0.7 mm, rotated 90°, without `(hide yes)`. On the feather, `USB_C_Receptacle_USB2.0_16P` and `Conn_01x04_MountingPin` are `Value` fields on F.Fab without `hide`. Neither project has a `.kicad_prl` and neither board marks a layer hidden, so KiCad shows every layer (`PROJECT_LOCAL_SETTINGS` default `LSET::AllLayersMask()`; `files.cpp` moves only a board's legacy hidden layers). The painter skips a hidden field as `PCB_PAINTER::draw( PCB_FIELD* )` does (`paint/text.rs`, `text.base.visible`), and the parser reads `(hide yes)`. Oracle: `kicad-cli pcb export svg --layers F.Fab` of a private copy of the feather plots both values (`<desc>` in `D:/kelvin/oracle/app-wire/fab/feather/ffab.svg`); the jetson export did not finish in 600 s on the loaded machine. Hiding F.Fab by default for a project without local settings would be a Kelvin choice, not KiCad's; it is the orchestrator's to make.
- The right column (slice 2): the inspector and the checks panel sized each other through `layout_size` reads (the inspector read the checks height, the checks panel read the inspector height). Rune re-runs a view at most two more passes per commit when a read moves, so the cycle did not settle and the toast covered the violation detail. Now the column has `max_h` (window minus the toast lane), each panel, its face and its list `shrink`, and each list scrolls with a `min_h` of whole rows (inspector 3, checks 5); rune-taffy gives a scroll viewport's wrapper an automatic minimum of zero, so the panels shrink to those rows in one layout pass. `checks::floor` and the reads went.
- Headless GPU: since the restart at 19:20 a headless run without `WGPU_ADAPTER_NAME` takes the Intel UHD 770 ("lowest power"); measurements set `WGPU_ADAPTER_NAME=NVIDIA`.
- The board scene builder on branch `t3/pcb-scene-builder` adds `Scene::set_layer_order`. That is the layer reorder of step 3, so this stream does not add a second one.
- One `Renderer` per canvas (board and schematic), because `Renderer::sync` uploads only the dirty ranges of the scene it drew last.
- A headless `--snap` or `--tree` without `--script` or `--strip` opens the project in `init`, so every scene shows real data. A window, a script or a strip opens it on a thread; a headless run waits for that thread at virtual time 0.3 s, so strips are reproducible.
- Selection shows as scene emphasis (bright selected items, dim rest), not as KiCad's selection shadows, so a selection change does not rebuild the scene. The sheet scene sizes KiCad's selection shadows for a page that fills a 1400-pixel canvas.
- Cross-probe: a symbol and the footprint whose `path` equals the symbol's sheet path without the top-level sheet, then the symbol uuid, are one component; selecting one selects both.
- Delete runs `item.delete` on the selected items that the current view shows, as KiCad deletes only the symbol in the schematic editor.
- The inspector follows `PROPERTIES_PANEL::rebuildProperties` for a design editor: the properties common to every selected item's class, without those hidden from the properties manager or from design editors, grouped in the group display order of the first class, with an empty group named "Basic Properties". Values use the text of KiCad's property-grid classes (`StringFromValue` for distances and areas in the user's units, `%g°` for angles, `%g` for ratios, enum labels, `rgb(...)` for colours). Items with different values show "Mixed"; a property whose getter is not ported shows "Unavailable". The item lookup for a schematic sheet mirrors `properties::walk::walk_screen`'s context, because the walk needs a mutable screen and the engine is borrowed read-only.
- The tool strip is gone until `app-tools` gives the tools handlers. Commands without a handler are not in the keymap: route, place, move, rotate, flip, lock, property edit, the design rules check, next and previous violation, high contrast.
- Checks: "Electrical Rules Checker" (`eeschema.InspectionTool.runERC`) runs `sch::erc::run` on a thread, on the schematic as `EESCHEMA_HELPERS::LoadSchematic` leaves it, and reads the violations back from `report::json_report` (errors and warnings, mm), the same report `kicad-cli sch erc` writes. A row names the first item and the rule title (`ErcCode::title`); the detail under the list shows the rule, the message and every item. A row travels to the violation's sheet, selects its items and frames them.
- Surprise: `KICAD_CLI` is not set on this machine, neither for the user nor for the machine, although `AGENTS.md` says it is. The engine finds KiCad's stock symbol and footprint folders only through that variable (`project::env_vars::stock_data_dir`). The ERC of `pic_programmer` depends on it: `kelvin sch erc` and the app's checks panel both give 61 `footprint_link_issues` without `KICAD_CLI` and 44 with it, while `kicad-cli sch erc` gives 49 (`D:/kelvin/oracle/erc/demos/pic_programmer/pic_programmer.json`; the kelvin reports are in `D:/kelvin/oracle/app-wire/erc/`). The app reproduces the engine's command exactly; the difference from KiCad is in the engine's footprint library resolution, for the `erc` stream. The snap scripts set `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`.
- The board scene builds before connectivity is known (`Inputs::default()`); `kelvin-connectivity` builds it on a copy of the board from the moment the engine has opened. `Pcb::connect` then paints the pads and vias whose copper connectivity removes from a layer again and draws the ratsnest. Until then those pads and vias show their copper on every layer, as a board with no connectivity paints them. A board rebuild after an edit starts the thread again.
- Zoom-to-fit and cross-probe frame the box in the part of the canvas that the open panels leave free (`Canvas::framing` with `Insets`), as the accepted shell snapshots place the board between the panels.
- An agent proposal that changes schematic items switches to the schematic view, because the ghost draws on the sheet canvas only. A proposal that changes only board items shows the card but no ghost: see Remains.
- Net highlight replaces a net hover. `Scene::hit_test` is linear over all primitives, so a hover test on every pointer move of jetson is too slow for 8.33 ms; KiCad also has no net hover, only `highlightNet` on a key. Backquote highlights the net under the pointer and dims the rest; shift+backquote clears it.
- A selection made on one canvas (click, window, palette travel) makes the other view cross-probe it when it shows next: the schematic view first shows a sheet that holds a selected symbol, then both views centre and zoom as `ZoomFitCrossProbeBBox` does. KiCad's other editor follows the selection at once; a view that is not shown has nothing to follow until it shows, and a view switch with an unchanged selection keeps the view where the user left it.
- The checks list follows `SHEETLIST_ERC_ITEMS_PROVIDER::SetSeverities`: a stable sort puts errors before warnings. It is a Rune `virtual_rows` list, so a frame builds only the rows in the mounted window: jetson's ERC gives thousands of rows, and building all of them cost about 20 ms per frame.
- Attach end to end: the app half (listener, one JSON line per call, the proposal flow, accept and reject as the agent's transaction) is the three tests in `shell/attach.rs`. The CLI half runs against a stand-in for the app (`D:/kelvin/app-wire/attach_e2e.py`): `kelvin mcp --attach PORT` sends the hello with `KELVIN_AGENT_NAME`, forwards `summary` and `item_move`, lists 16 tools without `open` and `render`, names the proposal in the edit tools' descriptions, and returns the user's rejection as a tool error. The live link of the two needs a window, which this session cannot open.
- ERC pass 2 gave `ConnectionGraph::recalculate` the item order of each screen (`SCH_SCREEN::Items()`, the screen's R-tree at load), which `Netlist::new` takes from `screen_load_trees`. `kelvin_render::sch::sheet_nets` passes the file order instead, as the graph used before the parameter existed: the load trees need a plot session per call. The order sets net codes and which of two equal drivers names a net; the painter reads only the net class and the bus state. For the `erc` or `sch-scene` stream if a sheet ever shows a different net-class colour from KiCad.
- Grids are KiCad's default grid lists (`default_grid_size_list`) with KiCad's default index: 50 mil in the schematic, 0.5 mm on the board.
- `render` MCP tool (`cli/src/render.rs`): `view` is `schematic` (one sheet by page number) or `board`; a region in mm and a zoom in pixels per mm; a PNG in KiCad's default colours. The board draws with every layer visible, F.Cu active and no ratsnest, framed on the board outline. An attached session (`kelvin mcp --attach`) does not offer it yet, because the app holds the design and the attach protocol carries JSON only.
- Camera: zoom-to-fit and zoom-to-selection fly on `motion::SLOW`, as the brief says; keyboard zoom in and out flies on `MODERATE` because it repeats often.
- Travel to a part (palette search, cross-probe) centres the selection and zooms as `SCH_SELECTION_TOOL::ZoomFitCrossProbeBBox` does (`shell/probe.rs`, with KiCad's default cross-probe settings: centre on items, zoom to fit). Zoom-to-selection (`zoomFitSelection`) frames the selection.
- A headless run gives both canvases the `--size` viewport in `init`, because the canvas fills the window; scene setup then frames with the real viewport, and the zoom readout is right on the first frame. `snap.sh` takes each picture at `--at 0.5`, after the open fade.
- A named scene other than `default` opens the project in `init`, so a `--script` strip can start from a scene's state (a pending proposal, a selection).
- Attach: the app listens on 127.0.0.1, port `KELVIN_ATTACH_PORT` or 47913, one JSON line per call. `kelvin mcp --attach [port]` serves the engine's MCP tools over stdio and forwards each call. Queries, `preview_batch`, undo, redo and save answer at once; an edit becomes the one pending proposal, shows as a ghost (the proposed sheet with its changed items bright and the rest dim), and the call returns when the user accepts (the engine applies it as the agent's transaction) or rejects it. Selection is off while a proposal waits.

## Snapshots

All under `D:/kelvin/snaps/app-wire/`, release build, RTX 4070 Ti, 1440 by 900 points. Scripts: `D:/kelvin/app-wire/{snap,gate,strip,board}.sh`, `scripts/*.json`.

Shell scenes, `demos/royalblue54L_feather`, each at 1x and 2x (`feather-<scene>-1x.png`, `feather-<scene>-2x.png`), at 0.5 s. The project opens on the board, because it has one.

| Scene | Shows |
| --- | --- |
| `default` | the board at fit, framed between the panels; Layers panel from the board's layer table and `.kicad_prl`; Checks empty state; status strip with grid, zoom and active layer |
| `selection` | H4 selected by travel: the board cross-probe zoom, H4 bright and the rest dim, the inspector with the footprint's property groups from `kelvin_engine::properties` |
| `proposal` | an agent's `item.move` on a symbol waits: the view switches to the schematic and travels to the ghost; the proposal card; the agent presence pill |
| `palette` | part search `r1`: parts with value and footprint, matched letters bright |
| `palette-empty` | suggested commands with their keys |
| `palette-commands` | `>sheet`: sheet commands under KiCad's names with KiCad's keys |
| `kicad-keys` | the KiCad key preset: `>zoom` shows Home, F1, F2 |
| `kicad-colors`, `kicad-classic` | the board in KiCad's two built-in colour themes, with the "Layer colours" toast; the shell keeps its colours |
| `collapsed` | the Layers panel as a pill |
| `checks` | the ERC run: 5 errors and 199 warnings in rows of rule and reference, 12 rows and a scroll |
| `bare` | all panels hidden |
| `board` | the same as `default` now that the board opens first |
| `technical` | the Layers panel with the technical layers open: the list scrolls above the status strip |

Board gate (`gate.sh`): `gate-<board>-<palette>-z<level>.png` for `pic_programmer`, `video`, `jetson-agx-thor-baseboard` and `vme-wren`, palettes `kelvin`, `kicad`, `classic`, at fit (`z0`) and after 3, 6 and 9 wheel steps of x1.49 about the canvas centre (`z1` to `z3`): 48 pictures.

Palette review (`board.sh`): `board-<board>-{before,after}-{fit,closeup}.png` for `pic_programmer`, `jetson-agx-thor-baseboard` and `vme-wren` (debug build, before the free-area fit).

Slice 1 (release build of `655697f`, after the `dev` merge): `board-<board>-slice1-{fit,closeup}.png` for `pic_programmer`, `jetson-agx-thor-baseboard` and `vme-wren`; `schematic-pic_programmer-1x.png` and `schematic-royalblue54L_feather-1x.png` (mod+2, root sheet at fit); every `feather-<scene>-{1x,2x}.png` above; `strip-open.png` (a frame every 0.067 s: the opening notice to 0.27 s, then the canvas fades in: board-region red mean 12, 64, 99, 106 at 0.27, 0.33, 0.40, 0.47 s) and `strip-erc.png`.

Slice 2 (release build of `04c8e03`, after the `dev-next` merge):

| File | Shows |
| --- | --- |
| `s2m-feather-drc-1x.png` | the `drc` scene: 185 errors in the checks panel, a marker at each via and pad, and the "Design rules checked" toast |
| `s2-feather-drc-crop.png` | the markers at 5x: the tip on the item, the body to the right and below (from the build of `c94de37`) |
| `s2m-pic-drc-1x.png` | `pic_programmer`: "No violations" (KiCad's 46 warnings are library parity, not ported) |
| `s2m-feather-checks-1x.png` | ERC: 5 errors and 199 warnings, 12 rows, the toast below the panel |
| `s2m-feather-selection-1x.png` | H4 selected: the whole inspector above the checks panel, nothing cut |
| `s2m-feather-default-1x.png` | the board at fit with the panels |
| `s2m-schematic-pic_programmer-1x.png`, `s2m-schematic-royalblue54L_feather-1x.png` | the root sheet at fit, scale 2: every line at least one pixel wide |
| `strip-s2m-erc.png` | ERC from the palette, `!` travels to a violation; the last frame has the detail above the toast with a gap |
| `strip-attach-live.png`, `strip-attach-live-accept.png` | `kelvin mcp --attach` against the headless app: the accepted move, the toast and the history entry (build of `53082d6`) |

Strips (`strip.sh`, frames every 0.4 s unless noted, 4 per row):

| Strip | Project | Shows |
| --- | --- | --- |
| `strip-open` | feather | open and fade-in, a frame every 0.2 s |
| `strip-pan_zoom` | feather | middle-button pan with inertia, wheel zoom about the cursor |
| `strip-board_layers` | pic_programmer | F.Cu hidden and shown from its eye, B.Cu made active and drawn on top, then the KiCad and KiCad Classic palettes |
| `strip-select_zoom` | pic_programmer | click on U3, selection bright and the rest dim, zoom to selection, zoom to fit |
| `strip-box_select` | pic_programmer | window selection, zoom to selection, Escape, fit |
| `strip-net_highlight` | pic_programmer | backquote highlights the net under the pointer, shift+backquote clears it, `#gnd` in the palette highlights GND and frames it |
| `strip-palette_travel` | feather | `u1` in the palette, Enter travels to the part |
| `strip-view_switch` | pic_programmer | U3 selected on the board, mod+2 shows it selected on the schematic, mod+1 back |
| `strip-sheet_nav` | feather | mod+2, double-click enters nPM1300, alt+Left goes back |
| `strip-erc` | pic_programmer | "Electrical Rules Checker" from the palette, the checks panel fills, `!` in the palette travels to a violation |
| `strip-proposal` | feather | the ghost of a waiting proposal, mod+Enter accepts it, the toast and the history entry |

## Kelvin palette review (orchestrator, 2026-11-17)

Judged on jetson, pic_programmer and vme-wren, whole board and close-up (`board.sh`, `board-<name>-{before,after}-{fit,closeup}.png`).

- Fab layers too loud: F.Fab `oklch(0.66, 0.012, 258)` opaque and B.Fab `oklch(0.58, 0.045, 270)` opaque drew the 1,000 "License: Apache-2.0" and "Author: Antmicro" fab texts of jetson brighter than copper. Now F.Fab `oklcha(0.52, 0.012, 258, 0.5)`, B.Fab `oklcha(0.47, 0.035, 270, 0.45)`; courtyards and the user drawing layers drop to alpha 0.55 to 0.6 the same way.
- Brown field: the ground is not warm. `ground()` is `oklch(0.16, 0.013, 258)`, sRGB (10, 13, 19), and the zone fill mixes into it (`Color4d::mix`, 72 % ground). The brown (69, 51, 32) at whole-board zoom on jetson and vme-wren is In1.Cu's zone fill: In1 took hue 65, a dark orange, and a ground plane on In1 covers the board. The front zone mixes to a dark red, which reads as intended. The inner hue order is now 180, 305, 145, 215, 340, 105, so no inner layer takes the orange or yellow hues; the 0.28 fill strength stays.
- Text dust: the painter's text LOD is KiCad's (no size threshold). In the Kelvin palette, text shorter on screen than 5 points now draws at 0.35 of its layer alpha. The painter marks such text `faint` and records the zoom where that flips in the primitive's LOD range, so a zoom across it repaints only that text. KiCad's palettes ignore the mark, and nothing is hidden.
- After (commit `ac40a04`): on all three boards the copper and the silkscreen read first at whole-board zoom. The jetson field under F.Cu is now the dark teal of the In1.Cu ground plane, and the fab text no longer covers the board in grey. In the close-ups the large fab text stays legible and quiet.

## Design-slop audit of the 1x scenes

Audit mode of `design-slop` on every `feather-*-1x.png` and on the strips, judged against the accepted shell snapshots in `D:/kelvin/snaps/shell/`. Each finding names the scene, the element and the rule.

Quality defects, all fixed:

| Scene | Finding | Fix |
| --- | --- | --- |
| `checks` | The "Electrical rules checked" toast covered the lower rows of a checks list that ran the full height of the window. | The list shows at most 12 rows and scrolls, as the shell design shows (`69ad61f`). |
| `checks` | Every row showed the same truncated message ("Symbol … has a footprint …"), so no two rows could be told apart. | A row shows the rule title and the component reference; the detail under the list shows the message and the items (`69ad61f`). |
| `checks` | The 5 errors sat below 199 warnings, out of view. | Errors come first, as in KiCad's ERC dialog (`392b40e`). |
| `default`, `selection` | Fit and cross-probe framed the board under the Layers and Checks panels. | Framing uses the part of the canvas that the open panels leave free (`cbe3a84`). |
| `strip-net_highlight` | A highlighted GND net turned the copper pour into a pale grey slab that hid the tracks on it. | The zones of a highlighted net keep their colour (`1bcb167`). |
| `palette-commands` | After the switch to open on the board, `>sheet` found nothing, and the hint said "Type … > for commands" to a user who had typed `>`. | The scene shows the schematic view; a command query that finds nothing names the view it searched (`392b40e`). |
| `proposal` | A proposal on a symbol showed no ghost while the board view was up. | The view switches to the schematic, where the ghost draws (`cbe3a84`). |
| `strip-view_switch` | U3 selected on the board showed selected on the schematic, but the schematic stayed at fit, where U3 is a few pixels wide. | The view that shows next cross-probes the selection (`392b40e`). |
| `strip-open` | The board was there in the first frame, so the fade-in never showed. | A headless run takes the open at 0.3 s exactly (`392b40e`). |
| board views | The orchestrator's palette faults: fab text louder than copper, a brown field, text dust at fit. | See "Kelvin palette review" (`ac40a04`). |

Reflex checks with no finding: no gradient washes, glows, blobs, glass or decorative shadows; panels are flat surfaces with one hairline. One filled action per view (Accept on the proposal card). Monospace only where the text is literal syntax: the palette's prefix hint and the proposal's call. The agent pill carries live state (who, what, elapsed time), not decoration. One outline icon set.

Accepted, with the reason:

- `collapsed`: the board stays where the open Layers panel framed it, so the canvas left of the board is empty. A panel toggle does not move the view; KiCad keeps the view when a panel hides too.
- `technical`: the last layer row is cut at the panel's lower edge. The cut shows that the list scrolls.
- The overlapping text above and below the feather board ("Conn_01x04…", "Conn_01x05_MountingPin") is the board's own fab and silkscreen text.

## Parity rows

The 30 rows of `docs/parity/14-unassigned.md` with nearest stream `app-wire`:

| Rows | State |
| --- | --- |
| Switch to Schematic Editor, Switch to PCB Editor | built: `ViewSchematic` (mod+2), `ViewBoard` (mod+1), under KiCad's action names |
| `pcbnew` and `eeschema` SyncSelection, Select on Schematic, Select on PCB | built: one selection holds a symbol and its footprint (`State::set_selection`), so no separate command exists; a footprint selected on the board shows its symbol selected on the schematic and the other way round (`strip-view_switch`) |
| SyncSelectionWithNets, Select Sheet, Items in Same Hierarchical Sheet | not built: they need net-driven selection of tracks and footprints, and the brief does not name them; `#net` in the palette highlights a net on the board instead |
| Cross-probing core (`cross-probing.cpp`) | built: shared selection and `ZoomFitCrossProbeBBox` on both canvases (`shell/probe.rs`, `Stage::probe_to`) |
| Search (Ctrl+G), Find (Ctrl+F) | built: the palette; Find opens it in search mode |
| Find and Replace, Find Next, Find Previous, Replace and Find Next, Replace All | not built: replace edits text, which is `app-tools` work; Find Next and Find Previous need KiCad's `EDA_SEARCH_DATA` match state over canvas items, which the palette does not keep |
| Find Next Marker | not built: ERC violations are rows in the checks panel and `!` results in the palette, not canvas markers; DRC is not on `dev` |
| Change Sheet, Enter Sheet, Leave Sheet, Navigate Up, Back, Forward, Previous Sheet, Next Sheet, Hierarchy Navigator | built (`shell/hierarchy.rs`, `shell/sheets.rs`) |
| Net Inspector, Net Navigator, net navigator core | not built: the brief names no net panel; nets are in the palette search (`#`) |

The rows with nearest or assigned stream `shell` (52 in `14-unassigned.md`, 23 in the action tables):

| Rows | State |
| --- | --- |
| Appearance (`showLayersManager`), Properties (`showProperties`), Switch units (`toggleUnits`) | built: `ToggleLayers`, `ToggleInspector`, `ToggleUnits` |
| Inches, Mils, Millimeters, `updateUnits` | not built: the status strip has two units, millimetres and mils, and the toggle switches them; inches waits for a unit setting |
| Quit, Show Context Menu, Expand All, Collapse All, Polar Coordinates, `updatePreferences` | not built: the shell has no menus, no context menu, no tree panel and no preferences |
| Switch to Project Manager, Symbol Library Browser, Footprint Library Browser, Preferences, editor launchers (`kicad.Control.*`) | not built: Kelvin has one window; library browsers and editors belong to `editors` |
| Background jobs, settings manager, application settings JSON, kiway architecture | not built: the open runs on one thread (`shell/open.rs`); settings stay KiCad's project files |
| Drag-and-drop import, text editor integration, generic dialogs, help and about, internal events, Show Datasheet, plugin manager, preference and appearance panels | not built: dialogs and preferences are GUI parity that this brief does not ask for |

## Remains

Slice 2 is done in lane `shell` (2026-11-18): DRC and ERC results reach the shell with markers on both canvases; the four faults of slice 1 are fixed or answered (hidden footprint fields: not a fault; the toast over the violation detail: fixed; the inspector's cut last row: fixed by ui-inspector; the schematic contrast at fit: fixed); the frame time is under the target; the functions and types that a checks panel uses are in "Directory map for UI streams", row "Checks panel". `ui-checks` (lane `checks`) owns `shell/checks.rs` from now on.

Slice 3, each item with its reason:

- The comparison with `kicad-cli pcb export svg` on ten boards (`D:/kelvin/app-wire/svgcompare.py`, written, not run): pic_programmer, video, vme-wren, jetson, CM5_MINIMA_3, ecc83-pp, interf_u, kit-dev-coldfire-xilinx_5213, StickHub, RoyalBlue54L-Feather. `cargo xtask pcb-scene-compare` (pcb-scene stream) already compares the geometry layer by layer.
- The ratsnest on `demos/multichannel/multichannel_mixer-unrouted` by eye; the routed demo boards have none.
- The gate snaps of jetson, vme-wren, pic_programmer and video in three palettes at four zooms (`gate.sh`).
- A proposal that changes only board items shows the card but no ghost: the ghost draws on the sheet canvas only (`Engine::preview_batch_with` gives the proposed design; the board needs a second `BoardScene` built from it, which costs seconds on a large board).
- No net hover: net highlight on a key replaces it (Decisions). The app-tools grid index (`crates/render/src/hit.rs`) makes a hover test possible; the selection tool's point hit still takes 369 ms on jetson (see Frame time), so a hover waits for that measurement to come down.
- The open: connectivity (engine, `connectivity` stream) and the board scene build (`pcb-scene` stream, zone triangulation) set the first full frame on large boards; see Measurements.
- A window opened with a named scene other than `default` opens the project in `init`, so connectivity has no waker there and applies on the next event.
