# router-board progress

Lane `board` since 2026-11-18 (branch `t3/board-lane-port`, build directory `C:/kelvin-build/target-board`, lane index `docs/progress/lane-board.md`). Slice 1 was done on `t3/route-board-track`. Brief `docs/briefs/router-board.md`.

## Slice 1: one routed track on a real board

Done:

- The board adapter uses the real DRC engine. `pns_kicad_iface/drc_engine.rs`, `net_settings.rs`, `pad_shapes.rs` and `eda_shape.rs` are deleted.
  - `pns_kicad_iface/rules.rs` (`BoardRules`): one `DrcEngine` per board state, built with `DrcEngine::new(&ExprBoard, rules_path)` on a copy of the board, with the project's `BoardDesignSettings`, `NetSettings` (composite and regex net classes come with it) and component classes. The connectivity is built only when a pad or via removes unconnected layers, because only `FlashLayer` reads it.
  - KiCad's rule resolver evaluates router items without a board parent on six persistent dummy items (`m_dummyTracks[2]`, `m_dummyArcs[2]`, `m_dummyVias[2]`). The port appends six dummy tracks, arcs and vias to the board copy and keeps the `ExprBoard`'s owned state (`ExprState`, a small split in `pcb/expr/mod.rs`: `into_state` and `with_state`) between queries. A query writes the dummy's layer, net, ends and width into its slot and rebinds the state. The dummies keep their last values, as KiCad's do.
  - `pns_kicad_iface/rule_resolver.rs` (`PcbnewRuleResolver`): full port of `Clearance` (per-layer loop, the owned-item cache and the temporary cache, the epsilon), `QueryConstraint` (the host type map, the dummies, the line-segment evaluation when the rules are geometry-dependent, ignored severity, the time-domain option), `IsKeepout`, `IsInNetTie`, `IsNetTieExclusion`, `IsDrilledHole`, `IsNonPlatedSlot`, the differential-pair net rules through `match_dp_suffix`, `HasUserDefinedPhysicalConstraint`, the cache clears, and the hull cache (owned items only).
  - `pns_kicad_iface/sync.rs`: `SyncWorld` and every `sync*` function on the real geometry (`Pad::build_effective_shapes`, `pad_effective_polygon`, `EdaShape::make_effective_shapes`, `text_to_polygon`, `zone_outline_poly_set` with triangulation, `ConnectivityData::flash_layer`). The worst clearance is `max_clearance_value` of the engine.
  - `pns_kicad_iface/commit.rs`: `AddItem` (`createBoardItem`), `RemoveItem`, `UpdateItem` (`modifyBoardItem`) and `Commit` record `BoardChange`s (add with the group or generator of the source item, remove, modify, footprint move from the pad offsets). The caller applies them inside its own `Commit`.
  - `ImportSizes` reads the default net class of the real `NetSettings`, `use_connected_track_width` is the project's local setting `board.auto_track_width` (KiCad's `LoadProjectSettings`; true without a project), and a custom width follows `UseCustomTrackViaSize` plus `m_TempOverrideTrackWidth` (`KicadIface::set_custom_track_width`).
  - Lifted: every `KicadIfaceError::Unsupported` except dimensions, tables and barcodes on copper layers (KiCad syncs them as graphics; not written yet).
- `router/pns_tool_base.rs`: `pickSingleItem` and `snapToItem` for a caller without a view.
- `router/router_tool.rs`: `getStartLayer`, `prepareInteractive`, `updateEndItem`, and the click and commit steps of `performRouting`, without the event loop (`route_between`).
- `core/pcb_route.rs`: the command `board.route` (`from`, `to`, `net`, `layer` default F.Cu, `width`, `mode` walkaround, shove or mark_obstacles). One transaction, so one undo entry.
- `xtask/src/router.rs`: `cargo xtask route-oracle [seed] [count]`.

Decisions:

- Command name `board.route`, following the pcb-edit stream's `board.` names for board commands (`board.add_track`). The session commands will be `route.start` and so on, as the brief names them.
- Result channel: the diff of `Applied` holds the new track items (added), the shoved items (removed and added, or modified). A route that does not reach `to` is refused (`CommandError::Refused`) with the router's reason, the point where the trace stops, and the uuid of the blocking item (the line's blocking obstacle when the router records one, else the first item that a straight segment from the trace end to the end point hits). The violation delta waits for the check streams, as `docs/briefs/router-board.md` says of `Applied`.
- A route counts only when the trace ends at the end snap point. KiCad's `FixRoute` commits a trace that stops short when the user clicks on the end pad; the one-call command refuses it instead, because an agent cannot see the head.
- No grid: a point that no item takes stays where it is. `pickSingleItem` queries with slop 0 only (KiCad adds a second query with the grid size as slop). `snapToItem` on the middle of a track returns the point (KiCad's `GRID_HELPER::AlignToSegment` and `AlignToArc` are not ported).
- The agent's view shows every layer: `IsAnyLayerVisible` is true. Only tool code calls it; the router core does not.
- `net` on `board.route` is `pickSingleItem`'s `aNet` for the start item: only an item of that net starts the route. KiCad's interactive tool passes no net.
- `Commit::project()` and `Commit::new(design, project)` are the same hunk as on `t3/pcb-edit-commands`, and `core/args.rs` is that branch's file, so the merge has no conflict there. `core/commands.rs` gets one `use` name and one row; it conflicts with pcb-edit's rows in a trivial way.
- The route oracle runs `kicad-cli pcb drc --refill-zones` on both the original and the re-routed board: the router does not refill zones, and a new path through the stale fill of another net would show as a clearance violation that a zone refill removes.
- The route oracle starts each board from `kicad-cli pcb upgrade --force` of a private copy of the demo, not from the demo file. Surprise, with evidence: KiCad's upgrade of a board in an older format is not a fixed point of a second upgrade. `ecc83/ecc83-pp.kicad_pcb` (format 20241229) upgraded once and then again differs in 304 lines from line 5354; a third upgrade equals the second. The old format numbers nets in a net table; version 10 writes net names, KiCad numbers the names by first use when it reads them, and `PCB_TRACK::cmp_tracks` sorts tracks by net code, so the second save reorders the tracks of nets whose code changed. Kelvin keeps the codes of the net table, as KiCad's first load does, so a Kelvin save of an old-format demo equals the first upgrade, and a second KiCad upgrade reorders it in the same way.
- The upgrade comparison reads `\r\n` as `\n`, as `cargo xtask pcb-roundtrip` does: KiCad on Windows writes `\r\n`, Kelvin writes `\n`.
- The router's time limits are wall-clock time (`time_limit.rs`, as KiCad), so a debug build can give other routes than a release build. The oracle runs in release.

Gate numbers: see "Gates" below.

API for the generators and app-tools streams (slice 1):

- Board adapter: `BoardRules::new(&board, project_file, rules_path)` (the DRC engine on a copy of the board; `rules_path` is the board's `.kicad_dru` when it exists), then `KicadIface::new(&board, &rules, project_file, use_connected_track_width)`. `KicadIface::set_custom_track_width(Option<i32>)` sets a custom width.
- Router over it: `Router::new(&iface)`, `router.sync_world()`, `router.load_settings(RoutingSettings)` (mode via `RoutingSettings::set_mode`).
- A route: `router.start_routing(p, start_item, pns_layer)`, `router.move_to(p, end_item)`, `router.fix_route(p, end_item, force_finish, force_commit)`, `router.commit_routing()`, `router.stop_routing()`. The tool steps around them: `pns_tool_base::pick_single_item` and `snap_to_item`. `router_tool::route_between(&mut router, &iface, from, to, net, layer)` does one click-to-click route with KiCad's `prepareInteractive` and `updateEndItem`.
- Commit: `iface.take_commits()` returns the `BoardChange`s of each `Commit` (add with group, remove, modify, footprint move). `core::pcb_route::apply` stages them in a `core::Commit`, so one command is one transaction and one undo entry.
- Command: `board.route { from, to, net, layer, width, mode }`.
- Slice 2 replaced `router_tool::route_between` by `RouterTool` (below).

## Gates

Slice 1. The route oracle ran on head `fd95163` (dev-next merged at `e1fa265`), release build in `C:/kelvin-build/target-router-board`. The tests ran on the merge of dev-next at `04b0ab1`.

- `cargo xtask route-oracle 1 1` (one trial per board, seed 1, shove mode, DRC with `--refill-zones`), boards: `ecc83/ecc83-pp`, `sonde xilinx/sonde xilinx`, `video/video`, `pic_programmer/pic_programmer`, `interf_u/interf_u`, `multichannel/multichannel_mixer`, `stickhub/StickHub`, `openair-max/One-Air-Max`, `cm5_minima/CM5_MINIMA_3`, `kit-dev-coldfire-xilinx_5213/kit-dev-coldfire-xilinx_5213`. Each trial: undo gives the unrouted bytes, redo the routed bytes, and `kicad-cli pcb upgrade --force` of the saved file reproduces it.
  - Attempted 9, completed 7, failed 0, broken 2. Not run: `kit-dev-coldfire-xilinx_5213`; the orchestrator asked for the report at 21:54, and the run was stopped during that board's DRC.
  - Completed (route time in release): `ecc83-pp` `Net-(P4-P1)` 7 ms, `sonde xilinx` `/CLK-D1` 448 ms, `video` `Net-(BUS1-PRSNT2#)` 873 ms, `pic_programmer` `Net-(D1-A)` 64 ms, `interf_u` `/BIT1` 51 ms, `multichannel_mixer` `Net-(R11-Pad1)` 45 ms, `StickHub` `/LED2` 39 ms.
  - Added violations: 0 on every board that DRC checked.
  - Broken: `CM5_MINIMA_3` net `Net-(U701-ILIM)` (7 items removed). The route was committed, undo and redo were exact, and the upgrade reproduced the file; then `kicad-cli pcb drc --refill-zones` on the saved board ended without a report and left its lock file (`~CM5_MINIMA_3.kicad_pro.lck`) after about 7 minutes. That is not the 30-minute timeout. The same command on the base board had passed in 5 minutes. Other streams ran four `kicad-cli` processes at the same time. The DRC is to be run again alone.
  - Broken: `One-Air-Max` net `/RX_CE` (17 items removed). DRC: 0 added violations, 1 added unconnected item: two fill islands of the `GND` zone on F.Cu, B.Cu and GND. Both pads are on B.Cu. The original route went to F.Cu through two vias; the router's single-click route stays on B.Cu (16 segments, x 97 to 112 mm) and its path cuts the refilled `GND` pour on B.Cu in two. The route itself is clean; KiCad's router does not look at zone connectivity either. A route with vias needs the session's `route.place_via` (slice 2).
- `cargo xtask pns-regressions`: 2 of 4 pass (`simple_shove1`, `backspace1`); `simple_drag_shove1` and `via_drag_walkaround1` fail, with the same results as before the board adapter changed. Their cause is not studied yet.

Slice 2. Release build of `249b540` in `C:/kelvin-build/target-board`, on 2026-11-18 at 21:14.

- `cargo xtask pns-regressions`: 2 of 4 (`simple_shove1`, `backspace1`), strict check 0 of 4. Same events, statuses and first differences as slice 1.
- `cargo xtask route-oracle 1 1`, the same 10 boards and nets: attempted 10, completed 9, failed 0, broken 1.
  - Completed (route time in release): `ecc83-pp` 5 ms, `sonde xilinx` 76 ms, `video` 106 ms, `pic_programmer` 56 ms, `interf_u` 15 ms, `multichannel_mixer` 18 ms, `StickHub` 24 ms, `CM5_MINIMA_3` 79 ms, `kit-dev-coldfire-xilinx_5213` `Net-(U203-R2OUT)` 53 ms. Each: undo and redo exact, `kicad-cli pcb upgrade --force` keeps the saved file, 0 added violations and 0 added unconnected items in `kicad-cli pcb drc --refill-zones`.
  - `CM5_MINIMA_3` passes now: its DRC ran to the end alone, as slice 1 asked. The whole run took 75 s.
  - Broken: `One-Air-Max` `/RX_CE`, the zone split of slice 1 (added unconnected +1). `board.route` still makes a one-click route on B.Cu. The session steps can now place the vias of the original route (`route.place_via`); the one-call command does not.
- Tests: `core/route_tests.rs` 7 of 7. Whole suite (debug) after the merge of `dev-next` `ad61fa4`: 1,220 run, 1,219 passed; the one failure is a file race in a schematic test (`docs/progress/lane-board.md`, last report).

## Slice 2: the routing session

Done (2026-11-18, lane `board`):

- `router/router_tool.rs` is `ROUTER_TOOL` without its event loop. `RouterTool` owns a copy of the board, its `BoardRules`, its `KicadIface` and its `Router` in two `self_cell` levels (crate `self_cell` 1.2, Apache-2.0): the router borrows the interface, which borrows the board and the rules. One method per event: `start` (`updateStartItem`, then `performRouting` up to the loop, with a via armed before the click), `move_to`, `fix`, `finish`, `cancel`, `attempt_finish` (`routerAttemptFinish`, `ROUTER::Finish`), `continue_from_end`, `undo_segment`, `flip_posture`, `set_corner_mode` (`handlePnSCornerModeChange`), `layer_event` (`onLayerCommand`, `onViaCommand`, `handleLayerSwitch` with `layerNext`, `layerPrev`, `layerToggle`, the direct layers and the six via commands; without a route, the idle handling of `MainLoop`), `change_sizes` (the size menu or `CustomTrackWidthDialog`, then `onTrackViaSizeChanged`), `route_to` (a move and a click, for the one-call command), `status`, `take_changes`.
- `KicadIface` holds a `SizeChoice` (`pns_kicad_iface/sizes.rs`). It has the size lists of `BOARD_DESIGN_SETTINGS` from the project, the chosen indices, the custom track, via and differential-pair sizes, `m_UseConnectedTrackWidth` and `m_TempOverrideTrackWidth`. Its methods are `UseNetClassTrack`, `UseNetClassVia`, `UseNetClassDiffPair`, `GetCurrentTrackWidth`, `GetCurrentViaSize`, `GetCurrentViaDrill`, `GetCurrentDiffPair*`, `SetTrackWidthIndex`, `SetViaSizeIndex` and the menu actions. `ImportSizes` now follows KiCad exactly. The inherited width needs `!m_TempOverrideTrackWidth`. The net-class width needs `UseNetClassTrack`, and the net-class via needs `UseNetClassVia`. The differential pair reads `UseNetClassDiffPair`, else the current pair sizes. Slice 1 had approximated the custom width with a gate on the inherited width.
- `BoardRules::eval_tool` with `ToolItem` ports the local `dummyTrack`, `dummyTrackB` and `dummyVia` of `updateSizesAfterRouterEvent` and `handleLayerSwitch`. They are three fresh slots after the six resolver dummies.
- `ROUTER_TRANSIENT`: KiCad's rule functions `intersectsCourtyard`, `intersectsArea`, `intersectsKeepout` and `enclosedByArea` neither read nor write their caches for a router dummy. The port cached them by `ItemId`, so a dummy that moved could get an old result. Now `ExprBoard::set_transient_tracks_from` marks the dummy slots, and the four functions skip their caches for them, as KiCad does. This fixes slice 1.
- `core/route_steps.rs` holds the table `ROUTE_STEPS`: `route.start`, `route.move`, `route.fix`, `route.finish`, `route.cancel`, `route.attempt_finish`, `route.continue_from_end`, `route.undo_segment`, `route.flip_posture`, `route.corner_mode`, `route.switch_layer`, `route.place_via` and `route.set_sizes`. `Engine::route_step(name, args) -> RouteStep` runs them. `RouteStep` holds `applied` (when the step committed a route), `routing`, `layer`, `start`, `end` and `note`. `kelvin mcp` lists each step as a tool (`route_start` and so on).
- `board.route` runs on `RouterTool`: start, then the custom width as KiCad's dialog sets it during the route, then `route_to`.
- Tests in `core/route_tests.rs` (7):
  - a route that a fix on the end pad commits as one undo entry labelled "Routing";
  - a through via placed toward the unrouted pad on B.Cu;
  - a cancel that commits the fixed part;
  - an undone segment, then a cancel that commits nothing;
  - an edit during a route that first commits the fixed part;
  - a custom width;
  - the step table.

Decisions:

- The session lives in `Engine` (`route: RouteSession`), beside the undo log. It is not design state: it is not in `Design`, not in an undo entry, and not saved. The first step makes the tool. Every change of the design drops it: a committed route, `apply`, `undo` and `redo`. The next step makes a new one. This is KiCad's behaviour: `BOARD_COMMIT::Push` posts `TA_MODEL_CHANGE`, and `MainLoop` calls `SyncWorld` on it. The size choice outlives the tool, as `BOARD_DESIGN_SETTINGS` outlives KiCad's router.
- KiCad commits to the board once per route, not once per fix. `LINE_PLACER::FixRoute` adds to the router's node only, and `performRouting` calls `CommitRouting` once after its loop. So a `route.fix` short of the end changes only the session. Each of these makes the one transaction: the fix that ends the route, `route.finish`, `route.cancel`, and a `route.attempt_finish` that reaches the end. The brief said one transaction per fix; the port follows KiCad.
- A change of the design while a route is in progress first ends the route as `route.cancel` does. The fixed part is committed as its own undo entry, and then the change runs. KiCad ends the routing loop on `IsActivate` and commits. `undo` and `redo` act the same way. KiCad blocks undo and redo during a route (`UndoRedoBlock`) and maps the undo key to `routerUndoLastSegment`; here that is `route.undo_segment`.
- `route.start` with `width`, `via_diameter` or `via_drill` acts as `CustomTrackWidthDialog` during the route. `prepareInteractive` clears `m_TempOverrideTrackWidth`, so a custom size chosen before the click loses to the inherited width when the automatic width is on; the dialog during the route wins. An agent that names a width wants that width.
- The router-local actions of `router_tool.cpp` are not in `action::table`: the actions stream parsed eight files, and `router_tool.cpp` was not one of them. The 13 missing names are `pcbnew.InteractiveRouter.PlaceVia`, `PlaceBlindVia`, `PlaceMicroVia`, `SelLayerAndPlaceVia`, `SelLayerAndPlaceBlindVia`, `SelLayerAndPlaceMicroVia`, `CustomTrackViaSize`, `SwitchPosture`, `SwitchRoundingToNext`, `SwitchRounding45`, `SwitchRounding90`, `SwitchRoundingArc45` and `SwitchRoundingArc90`. The steps name them anyway. The table needs these 13 rows; they belong to lane `shell`, scope `actions`.

## Remaining

1. Drag (`performDragging`, `InlineDrag`, `COMPONENT_DRAGGER`), differential-pair and tuning sessions.
2. `route` without `to` (follow the rat line, `ROUTER::Finish`), `route.diff_pair`, `tune.length`, `drag`.
3. The rest of `router_tool.cpp`, `pns_tool_base.cpp` and `length_tuner_tool.cpp`: `breakTrack`, `RouteSelected`, `GRID_HELPER` snapping, the router settings dialog.
4. Tuning pattern generator (`pcb/generators/`).
5. Preview data for app-tools: the head, the shoved items and the collision markers as shapes.
6. QA cases, world sync check on 19 boards, core-fuzz with the one-call commands, speed on jetson-agx-thor-baseboard, parity rows of `docs/parity/14-unassigned.md`.
7. Dimensions, tables and barcodes on copper layers in `SyncWorld`.
8. `length.rs` still takes a pad's flashed layers as its padstack layer set and its polygon from F.Cu only (unchanged from router-tuning).

## App tool (lane board, 2026-11-19)

The routing tool of the app runs on the engine's routing steps; it adds no router logic to the app.

- Engine: `KicadIface` records `PNS_KICAD_IFACE::DisplayItem`, `HideItem` and `EraseView` (`pns_kicad_iface/preview.rs`): the items of the head and of the shoved result (`PreviewItem`: a chain with its width, or a via with its largest diameter and drill; its board layer; the clearance that `ShowClearance` shows, from the default `SHOW_WITH_VIA_WHILE_ROUTING`; `head` for `PNS_HEAD_TRACE`; `collision` for `MK_VIOLATION`) and the uuids of the board items that the router hides. `Commit` erases the view, as `PNS_KICAD_IFACE::Commit` does. `Engine::route_preview()` gives them while a routing tool exists. Test: `the_preview_holds_the_head_and_its_via_and_ends_with_the_route`. Solids (violation markers, hover items) are not recorded yet.
- Action table: the 13 router-local actions of `router_tool.cpp` are rows now (`action/table.rs`), so the keymap and the menus name them.
- App, `crates/app/src/shell/tools/route.rs`, one `Active::Route` on the shell's tool stack:
  - Key X (`SingleTrack`) pushes the tool and starts a route at the pointer, as the event of a hotkey carries a position. A click starts a route when none runs, fixes the head when one runs; the second click of a double click ends it (`route.finish`); Escape ends a route with the fixed part, else leaves the tool.
  - The cursor is the grid helper's snapped point (`grid::best_snap`); the active layer of the board is the route's layer, and the layer that a step reports becomes the active layer again.
  - Keys: V places a through via (Alt+Shift+V blind, Ctrl+V micro); `/` switches the posture; Ctrl+/ and Ctrl+W, Ctrl+Alt+W, Ctrl+Shift+W, Alt+W set the corner mode; Backspace undoes the last segment; F attempts the finish; Ctrl+E continues from the other end; End finishes; +, -, PgUp, PgDn and the layer toggle switch the route layer while a route runs. V without a running route sets `m_startWithVia` and toggles the layer, as `MainLoop` does for `ACT_PlaceThroughVia`; `ACTION_MANAGER::RunHotKey` gives the context action of the tool on the stack the key.
  - The preview is the engine's: the head in the colour of its layer at 0.8, its clearance around it at 0.2, vias as discs with their drill; an item in collision draws in the error colour of the theme (KiCad draws it green; the design bar allows no colour literal outside the theme).
- Gate 4 (`D:/kelvin/snaps/board/`, scripts in `D:/kelvin/board-ui/scripts/`): `route-head` (X on the pad of P1, then two moves: the head follows), `route-zoom` (the same at 324 %: width, clearance halo, 45 degree posture), `route-fixed` (a click fixes, Escape ends: toast "Routing, 2 items changed", one history entry, status "Edited").
- Hidden items: `Emphasis::Hidden` (code 4 in `coverage.wgsl`) and `Pcb::hide` make the scene skip the board items that a preview replaces (`PreviewItem.hidden`); the route tool applies it after every step. Compiled, not yet judged on a shoved route: the snapshot script cannot send Shift+R, so no shove snapshot exists.
- Router mode: step `route.set_mode` (walkaround, shove, mark_obstacles; test `a_mode_change_applies_to_the_route_in_progress`); the actions `RouteModeShove`, `RouteModeWalkaround`, `RouteModeHighlight` and `RouteModeCycle` (Shift+R, KiCad's order mark obstacles, shove, walkaround) set `Tools::router_mode`, which the next `route.start` takes; a route in progress gets the step at once.
- Open: `CustomTrackViaSize` and the size menu, `SelectLayerPair`, the `SelLayerAndPlaceVia` actions, differential pairs (the engine has no diff-pair step), `RouteSelected`, inline drag, break track, the settings dialog, the right-click menu.

### UX decisions of the routing tool (written after the first pass; rule of 2026-11-19 18:05)

- Who and how often: a board designer who routes hundreds of tracks per hour and keeps a hand on the keyboard. The shortest path is X over a pad, one click per corner, one click on the end pad. Nothing else may sit in that path: no dialog, no confirm, no mode picker.
- The mode (walk around, shove, highlight collisions) decides what a click does to other copper, so it must always be visible: the status strip names the tool and the mode ("Route Single Track · Shove"). Before the first click the strip also says what to click.
- States drawn, with snapshots in `D:/kelvin/snaps/board/`: tool pushed and waiting (`route-tool`), head following the pointer (`route-head`), fixed segments and commit with undo toast (`route-commit`), shove mode (`route-shove`), highlight-collisions mode (`route-collision`), a via (`route_via`), close zoom (`route-zoom`), mouse drag of a track (`drag_track`, status "Drag 45 Degree Mode"), the drop with its undo toast and history row (`drag-drop`). Refusals are toasts with the router's own reason ("Not routed").
- Keyboard: X, V, Alt+Shift+V, Ctrl+V, `/`, Ctrl+/, the corner-mode keys, Backspace, F, Ctrl+E, End, Escape, Shift+R (cycle mode), D and G (drag). Mouse drag on a track drags it; a drag on a zone body does not start (`zoneFilledAreaFilter`).
- Scenes reach each state without keys: `route-tool`, `route-shove`, `route-highlight` set the mode and the tool (the snapshot script cannot send Shift+R).
- design-slop audit of the snapshots: no decorative layers, no cards, no new colours (the tool draws in layer colours and the theme's error colour). Faults found and corrected: the mode was invisible (now in the status strip); the tool gave no hint before the first click (now in the strip). Faults left, with the reason: the collision colour and the hiding of shoved items have no snapshot yet, because no script scenario forces a real collision on this board; the old track's clearance hole in the GND zone stays after a drag until the zone is filled again, as in KiCad.
- Drag engine: `RouterTool::start_drag` and `fix_drag`, steps `route.drag` and `route.drag_fix` (test `a_dragged_segment_follows_the_pointer_and_commits_on_the_drop`). Dragging footprints with the router (pads as solids) is open.

### Net highlight, marked solids, zone refill, scenes (2026-11-19, after the checkpoint)

- Net highlight (`TOOL_BASE::highlightNets`): the port lacked it. `RouterTool::highlight` and the field `RouteStep.nets` give the net of the start item from the start of a route or drag to its end (`prepare_interactive`, `start_drag`; cleared by `commit_and_finish` and `abort`; test `the_net_of_the_start_item_is_highlighted_until_the_route_ends`). The app sets the board's highlighted net (`State::net`) and, as KiCad does, brings the earlier highlight back only when it was the routed net. Snapshot: `route-highlight` shows the routed net bright and the rest dimmed.
- Marked solids: `display_violation` hides the obstacle and displays a marked copy of it. The preview had no solids; it has `PreviewShape::Solid` now (outlines from the solid's shape), drawn in the collision colour. The collision colour is the theme's warning colour, not its error colour: the top copper layer is red, and a red collision could not be told from a head on the top layer (the first snapshot showed that). Snapshot: `route-highlight`, the pad that the head ends on is a warning-coloured disc.
- Hidden items: the preview hides the items that the router removes, which includes the old copper that a head over same-net copper replaces (`removeLoops`). The scene `route-shove` looks for a head that also pushes a track away.
- Zone refill after a commit: KiCad refills the zones after a commit only when `m_AutoRefillZones` is on (`BOARD_COMMIT::Push`), and its default is off, so the old track keeps a clearance hole in the stale fill until the user fills the zones. Kelvin has no such setting and behaves as the default does. The black stripe in `drag-drop` is that hole.
- Scenes (plain `--snap --scene`, no script): `route-tool-idle`, `route-tool` (head), `route-shove`, `route-highlight` (collision), `route-drag`, `route-drag-free`, `footprint-edit-library` (Edit Library Footprint: U1 opens DIP-8_W7.62mm_Socket_LongPads in the footprint editor). Each scene starts the route or drag on the engine at board coordinates, so it does not depend on the window layout.
- Footprint scenes in a release build: `footprint-menu-file` 10 of 10 and `footprint-edited` 10 of 10 wrote their PNG within the 120 s limit (8 s to 22 s each; runs one at a time). A first loop, in which two loops ran at once on a machine that other lanes' builds loaded, gave 8 of 10 for `footprint-menu-file` (one run reached the limit). I found no cause of a hang: the clean loop shows none in release, and I did not read the library load for a lock. I did not reproduce the debug-build hang, because the debug profile is out of use (disk floor); the cause stays unknown, and the scene `footprint-menu-file` differs from `footprint-menu` only in its query (`/export` against `/place`).

### Size keys (2026-11-19, after the drawing tools)

- Who and how often: a designer who changes the width several times per board, for power nets, with a hand on the keyboard and a route in progress. The shortest path is W (next width) and Shift+W (previous), quote and backslash for the via size, with no dialog; the head changes at once.
- Port: `BOARD_EDITOR_CONTROL::TrackWidthInc`, `TrackWidthDec`, `ViaSizeInc`, `ViaSizeDec`, the branch with a tool on the stack. `SizeChoice::step_track_width` (the first press while a track is routed from a connected width only sets `m_TempOverrideTrackWidth`; then the index moves and wraps), `SizeChoice::step_via_size`, `RouterTool::step_sizes` (`onTrackViaSizeChanged`), and the choices `track_width_next`, `track_width_prev`, `via_size_next`, `via_size_prev` of `route.set_sizes`.
- Feedback: the step answers with what the choice is now, and the app shows it as a toast: "Track 0.4 mm, via net class via". Snapshot `route-width` (script `route_width.json`: X over a pad, W twice) judged: the toast reads, and the head follows the new width.
- Fault left: "net class via" reads badly next to "Track 0.4 mm"; the wording should say "net class via size". Not changed in this pass.
- Open: the branch with an empty tool stack and a track or via selection (the keys then widen the selected items by the next list entry), the differential pair list (no diff pair step in the engine), the custom size dialog and the size menu.

### Break Track, finish and continue tests (2026-11-19, after the comment rule)

- Port: `ROUTER_TOOL::breakTrack` and `InlineBreakTrack` over `ROUTER::BreakSegmentOrArc` (already ported in `pns_router`). `RouterTool::break_track(at, item)` finds the segment or arc in the router world, snaps the point to the item (`snapToItem`), splits the item, and the router commits the new node; the step `route.break_track` returns a note when the point lies at an end of the segment, where the split changes nothing. Test: `a_break_splits_a_segment_at_the_pointer_and_undoes_in_one_step`.
- App: action `BreakTrack` has no key in KiCad, so it has none here (palette and menus). It is enabled when one track segment or arc is selected, and it breaks at the pointer, as the hotkey path of `InlineBreakTrack` does. The context-menu path of KiCad (`GetMenuCursorPos`) needs the tool right-click menu, which is open.
- Open: the confirmation of KiCad for a locked track, a snapshot of the split, the context menu entry.
- Tests added for rows that stood at "no test yet": `an_attempt_finish_follows_the_ratsnest_to_the_other_pad_and_commits` (AttemptFinish) and `a_continue_from_the_other_end_commits_the_fixed_part_and_keeps_routing` (ContinueFromEnd). Both rows are done in the ledger.

### Size card: the size menu and the custom size dialog (2026-11-20)

- Who and how often: a board designer who needs a width or a via that the project list lacks, a few times per board. W and the via keys cover the list; this covers the rest. The shortest path is Q (KiCad's hotkey for `CustomTrackViaSize`), with the track width selected, a value, Enter: three key presses. The card opens with the pointer where it was, so a route in progress keeps its head.
- Engine: step `route.set_sizes` checks the custom values as `DIALOG_TRACK_VIA_SIZE::TransferDataFromWindow` does (a size of at least 0.01 mm, the hole smaller than the diameter, the message of `PCB_VIA::ValidateViaParameters`) and returns the description of the choice in its note, for every choice. `Engine::route_sizes` returns the choice of the tool, of the last tool, or of the project. Test `custom_sizes_are_checked_and_stay_after_the_route_ends`.
- App, `tools/size_card.rs`: one card under the tool strip with the `TRACK_WIDTH_MENU` rows (starting width, net class values, the track width list, the via size list, each with the check that `update` gives it) and the three custom fields. A row applies at once and closes the card; Enter in a field applies the custom values; Escape closes. An invalid value stays in the card with the engine's message under the field. A custom choice shows "Custom values (in use)".
- Judged snapshots: `route-sizes` (the card on the pic_programmer project), `route-sizes-error` (a drill larger than the diameter), `route-sizes-custom-open` (Q, 4, Enter, Q: the toast says "Track 4 mm, via 0.5 / 0.3 mm" and the card shows the custom choice in use). Faults found: the first key press typed after the cursor, not over the text (the width is selected on open now); the wording "net class via" (now "net class via size").
- Open: the layer pair dialog (`SelectLayerPair`), the right-click menu that carries the same list, the differential pair sizes, the card at a window narrower than 900 px (not looked at).

### Layer pair (2026-11-20)

- Who and how often: a designer of a board with inner layers who routes between two layers other than F.Cu and B.Cu, for example In1.Cu and In2.Cu; a few times per session, so the shortest path is the palette entry Set Layer Pair, one click on a preset or one click on each list, and Done. Shift+V cycles the presets without a card.
- Engine: `project/layer_pairs.rs` ports `layer_pairs.cpp` (the manual pair, the duplicate rule, the enabled list with the index of the current pair) and reads the `board.layer_pairs` list of the project file. The tool holds the settings in place of the fixed `route_layer_top` and `route_layer_bottom`, and the session keeps them when the tool ends, as it keeps the sizes. The frame of KiCad calls `SetCurrentLayerPair( F_Cu, B_Cu )` after it loads the presets, so the default pair shows as the "Manual" entry when the project has no presets; the card shows that as KiCad's list does.
- App: `tools/pair_card.rs`, built on the menu row of the size card. A preset row applies and closes; a click in a list applies and keeps the card open for the second list; the warning "Top and bottom layers are the same." shows under the lists. Escape and Done close.
- Judged snapshots, on the CM5 demo (four inner layers, a private copy in `D:/kelvin/board-ui/cm5`): `cm5-route-pair` (the default pair as the Manual entry) and `cm5-route-pair-inner` (In1.Cu / B.Cu). Faults found: none that needed a change.
- Open: add, remove, rename and enable presets and save them in the project file; the hotkey popup that shows the preset names after Shift+V; a test with a project that holds presets.

### Select Layer and Place Via (2026-11-20)

- Who and how often: a designer who routes on a board with inner layers and needs a via to a layer other than the opposite outer layer; a few times per board. The shortest path is the key (Shift+Comma, KiCad's `<`) while the route runs, then one click on the layer.
- Engine: nothing new; `route.place_via` takes `layer` and the tool's `LayerEvent::Via { select_layer }` was ported with `handleLayerSwitch`.
- App, `tools/via_card.rs`: a card with the copper layers; the current layer is left out for a blind or micro via (`not_allowed_ly.set( currentLayer )`), kept for a through via; a pick closes the card and runs the step through `route::place_via_on`. It opens only while a route runs (`currentLayer == UNDEFINED_LAYER` returns in KiCad); the palette disables the three actions otherwise ("Start the routing tool first."). Opening the size card or the layer pair card closes it.
- Judged: `route-via-layer` (scene), `route-via-layer-live` (key while routing), `route-via-layer-done` (after the click on the second layer; the head ends in a via as after V). The script `D:/kelvin/board-ui/scripts/route_via_layer.json` uses the key name `,` with Shift.
- Open: KiCad shows the list at the end point of the track; the card sits under the tool strip with the other router cards.
