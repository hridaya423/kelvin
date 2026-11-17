# Brief: app-wire

Stream name: `app-wire`. Build directory: `D:/kelvin/target-shell` (it holds the warm Rune build; a cold build takes 19 minutes). Set `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` for every cargo command, or rustc fails on the full drive C. Needs `engine-core` and `pcb-scene` on `dev`; the schematic view needs `sch-scene`. No other stream that builds `kelvin-app` runs at the same time.

Load the skills `design-engineering` first, then `emil-design-eng` for motion, `design-taste-frontend` if you change a visual direction, and `design-slop` before you finish. Read `docs/plans/2026-11-16-agent-native-eda.md`, section "Experience design": it is the specification.

## Goal

`kelvin-app <project>` opens a real KiCad project and shows the real board and the real schematic on the GPU canvas, inside the shell. Every panel shows engine data. Every command in the palette is an engine command or a KiCad action. This is release 0.1 of the plan, the viewer, and it must feel faster and calmer than KiCad from the first second: the board is on screen before the user's hand leaves the key.

The shell today reads mock view-models and draws placeholder pictures. After this stream, nothing in the app is a mock.

## What exists on your branch

Read the progress file of each:

- `crates/app/src/shell/`, `crates/app/src/theme/` (`docs/progress/shell.md`): the shell with 15 scenes, the view-models in `shell/model.rs` and the table that says which engine source fills each, the mock (`shell/mock.rs`), the placeholder pictures (`shell/board.rs`, `shell/sheet.rs`, `shell/placeholder/`), its own command list and keymap, the snap script `D:/kelvin/shell-scratch/snap.sh`.
- `crates/render` and `crates/app/src/canvas/` (`docs/progress/canvas.md`): the `Scene` API, the camera, `Canvas` with `slot()`, the compositor, headless PNG, the measurements, and the limits (no layer reorder, 2,796,202 primitives per layer, the Intel GPU numbers).
- `crates/render/src/pcb/` (`docs/progress/pcb-scene.md`) and `crates/render/src/sch/` (`docs/progress/sch-scene.md`): the scene builders for a board and for one schematic sheet, and what they take as input (layer visibility, colours, selection, highlight).
- `crates/engine/src/core/` (`docs/progress/engine-core.md`): `Engine` (open, apply, preview, undo, redo, query, save), `Diff`, the command registry, the queries, the session for `kelvin mcp`.
- `crates/engine/src/action/` (`docs/progress/actions.md`): 893 KiCad actions with labels, tooltips, default keys, and `HotkeyStore` with the user hotkey file.
- `crates/engine/src/settings/` (`docs/progress/settings.md`): colour themes and application settings; `crates/engine/src/project/` (`docs/progress/project-io.md`): `.kicad_prl` with layer visibility, opacity, and the active layer.
- `crates/engine/src/pcb/connectivity/` (`docs/progress/connectivity.md`): nets, the ratsnest, connected items for net highlight.
- Whichever of `properties`, `erc`, `drc-*` is merged: the inspector groups and the checks panel read them. Where one is not merged yet, the panel shows its designed empty state, not mock data.
- Your 30 rows in `docs/parity/14-unassigned.md` and the 43 rows with nearest stream `shell`.

State on `dev` since the engine-core merge (2026-11-17), from the orchestrator's review of the interface:

- `kelvin_engine::core`: `Engine::{open, apply_batch, preview_batch, undo, redo, query, save, design, revision, can_undo, can_redo, modified, load_errors}`, `COMMANDS`, `QUERIES`, `args::schema`. `docs/progress/engine-core.md` has the types. The MCP server is `crates/cli/src/session.rs`; it serves one tool per command and per query plus `open`, `save`, `undo`, `redo`, `apply_batch`, `preview_batch`.
- Yours to add in `crates/engine/src/core/`, each as the smallest edit: (1) an author and a label on a transaction (the plan's `Author { Human, Agent { name } }`), stored in the undo entry and returned by a history query, because the history scrubber and the proposal card show them; (2) a history query (the entries with description, author, revision); (3) `ItemChange` carries `document` and `id` as strings today; if the scene update needs typed values, give it `DocId` and `Kiid` fields and keep the JSON form.
- Not there yet, and yours: `kelvin mcp --attach`, and a `render` tool that returns a PNG of a region, a layer set, and a zoom (it needs the scene builders; put it in `crates/cli` on `kelvin-render`).
- Queries so far: `summary`, `items`, `item`. Add the queries that the panels need (nets, components, layers, hit test) as rows of `QUERIES`, so that an agent gets them too.

State on `dev` since the connectivity merge (2026-11-17):

- `docs/progress/connectivity.md` has the public API: `connectivity::build_connectivity(&mut Board)`, `ConnectivityData` with KiCad's queries and the incremental `add`, `remove`, `update`, `move_by`, the ratsnest and the local ratsnest, `FromToCache`, `topo_match`, and the item geometry (`pad_geom.rs`, `track_geom.rs`, `shape_geom.rs`: effective shapes, polygons, boxes, hit tests, `flash_layer`). Use them; do not port item geometry again.
- Gates on its branch: unconnected items equal the DRC oracle on 300 boards, and pad and via nets equal `kicad-cli pcb export ipcd356` on 303 boards. `cargo xtask connectivity-compare` and `ipc356-compare` are regression gates for you.
- An item is named by `ItemRef`, an index into the board's lists. A full build takes 14.2 s on `jetson-agx-thor-baseboard` in release (zone triangulation takes most of it); KiCad triangulates on a thread pool.
- Build connectivity off the UI thread at open: it takes seconds on a large board. The ratsnest lines come from `ConnectivityData::unconnected_edges`; drawing them is yours (`ratsnest_view_item.cpp` is the KiCad source).

State on `dev` since the sch-scene merge (2026-11-17). **You start before pcb-scene is merged.** Order of work for that reason: steps that need no board scene first (project open, the schematic view of step 7, the panels on engine data, the palette), then the board canvas. The board scene builder is on branch `t3/pcb-scene-builder` (`git show t3/pcb-scene-builder:docs/progress/pcb-scene.md` has its state; its API section is not written yet). The orchestrator sends you a message when it is on `dev`; then merge `dev` and mount the board. Do not copy code from that branch.

- The schematic scene: `kelvin_render::sch::build_sheet_scene(&SheetContext, &SchRenderSettings, &SchematicSettings, &Connectivity) -> SheetScene` (`docs/progress/sch-scene.md` has the details).
  - `SheetContext::new(&schematic, path_index, text_vars)`; set `drawing_sheet` when the project names one.
  - `SchRenderSettings::editor(&SchematicSettings)` holds the theme in `layer_colors`; set `world_per_pixel` from the camera, because it sizes the selection shadows.
  - Selection: `Connectivity.states[uuid] = ItemState { selected, brightened }`.
  - Net colours: `Connectivity.nets[uuid] = NetStyle`. With the defaults, label text uses the layer colour where KiCad uses the net-class colour. Yours: fill `nets`, `on_bus`, and `intersheet_refs` from the connection graph on `dev` (`engine::sch::connectivity`; `docs/progress/sch-connectivity.md`).
  - Output: `SheetScene { scene, items: Vec<ItemHandles { uuid, handles }>, drawing_sheet, page_size }`. `items` maps a uuid to its primitives: use it for hit results and for a change of one item.
- Speed in release: the largest real sheets (1,453 and 1,356 items) build in 48 to 49 ms; a synthetic sheet of 10,806 items in 136 to 146 ms. So rebuild the whole sheet scene after an edit; write no incremental path for schematics.
- The renderer has an image layer for bitmaps; `Renderer`'s public signatures did not change.
- Load the schematic with `engine::sch::eeschema_helpers::load_schematic`, which runs KiCad's post-load fix-ups. Three older QA files (`issue13112`, `netlists/complex_hierarchy`, `spice_netlists/legacy_sources`) load without a page number "1" through the plain reader; check that they show the right root page through that loader, and report it if they do not.
- Not drawn yet (a later stream `sch-scene-2`): hatch fills, net highlight, operating-point values, hop-overs, the sheet DNP cross, net-name tokens in labels. Leave room for net highlight in your selection model; do not port these.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/app/` (all of it)
- `docs/progress/app-wire.md`
- You may add a query or a scene-builder option in `crates/engine/src/core/` or `crates/render/src/` when the app needs it; make the smallest edit and name it in the progress file.

## Work

1. **Open.** `kelvin-app <path>` takes a project, a board, or a schematic. Parse off the UI thread, show the shell at once, and fade the canvas in when the scene is ready. Record the time from process start to the first full frame for `demos/jetson-agx-thor-baseboard` and for a small board. The plan's target for the largest board is 500 ms to open; state the real number and where the time goes.
2. **Canvas in the shell.** Mount `Canvas::slot()` where the placeholder draws, with the scene from the pcb-scene builder. Delete `shell/board.rs`, `shell/sheet.rs`, `shell/placeholder/`, and `shell/mock.rs`. Zoom holds the cursor point, pan has inertia, zoom-to-fit and zoom-to-selection travel on `SLOW`. Camera handlers stay `live_only`.
3. **Layers.** The layers panel reads the board's layer table and the `.kicad_prl` state. Visibility, opacity, the active layer, and the three palettes change the scene without a rebuild of the geometry where the scene API allows it. The active layer draws on top; this needs the layer reorder that `docs/progress/canvas.md` lists as missing, so add it in `crates/render`. Judge the zone fill strength of the Kelvin palette on real boards: on the placeholder, the F.Cu fill made the board a salmon slab, which works against the cold look.
4. **Commands and keys from one source.** Replace the shell's own command list and keymap with the engine-core command registry and `engine::action`. The palette lists every command and every action that has a handler, each with its key. The KiCad keymap preset is `HotkeyStore` with KiCad's defaults and the user's hotkey file. A command without a handler yet does not appear; nothing pretends to work.
5. **Selection, hover, inspect.** Click and box select through the engine's hit-test query (use the pcb-edit selection query if it is merged; otherwise the simplest correct hit test on item shapes, replaced later). Selected items get the bright outline and the rest dims. Hover on a pad or a track lights its whole net. The inspector shows the selected item's properties from the property manager, grouped as KiCad groups them, read-only until an edit command exists for the property.
6. **Search.** The palette finds nets, components, and violations in the open design, and the canvas travels to the result.
7. **Schematic view.** With sch-scene merged: the sheet on the canvas, hierarchy navigation (enter and leave a sheet, back and forward), and cross-probe: a selection in one view selects the same component in the other view in the same frame, because both views read one engine.
8. **Checks panel.** Violations from the merged check streams, with the marker on the canvas, the explained error (rule, the two objects, measured and required), and travel to the marker.
9. **History.** Undo, redo, and the history scrubber read the engine's transaction log.
10. **Agent session.** `kelvin mcp --attach` drives the engine that the app holds: a local socket in the app, the session protocol of engine-core. An agent transaction arrives as a proposal: `Engine::preview_batch` gives the diff, the canvas draws it as a ghost, and accept or reject applies or drops it. The agent status and the proposal card read the real session.
11. **Status strip.** Cursor position in the project units, the grid, the zoom of the active view.

Interactive edit tools (move with a live preview, draw, route) belong to the `app-tools` stream. Leave the tool rail's edit tools out of the palette until then.

## Gate

The eye gate decides. Open every PNG yourself and judge it against the plan's "Experience design" section and the accepted shell snapshots in `D:/kelvin/snaps/shell/`.

- `kelvin-app --snap` for each shell scene on real data, at 1x and 2x, into `D:/kelvin/snaps/app-wire/`: `demos/royalblue54L_feather` for the scenes that the shell stream designed, plus the board view of `jetson-agx-thor-baseboard`, `vme-wren`, `pic_programmer`, and `video` at fit and at three zoom levels, in all three palettes.
- `--script` strips for: open and fade-in, layer toggle, active-layer switch, selection with dimming, net hover, zoom-to-selection, palette search and travel, view switch with cross-probe, proposal ghost and accept.
- Compare the board picture with `kicad-cli pcb export svg` of the same board by eye on ten corpus boards (the Phase 1 exit gate of the plan). The pcb-scene stream has the tool for this; report what differs.
- Frame time: the `KELVIN_BENCH_SECONDS` autopilot on `jetson-agx-thor-baseboard` inside the shell, with every panel open. Report p50 and p95 on the RTX 4070 Ti against the 8.33 ms budget.
- `--tree` output for the default scene has no element that reads mock data: `shell/mock.rs` is gone and the app builds.
- `cargo test -p kelvin-app -j 4` passes. Add no test suite; the gates above are the verification.
- The audit of `design-slop` on every 1x scene, with what it found and what you fixed, in the progress file.
