# router-board progress

Branch `t3/route-board-track`. Build directory `C:/kelvin-build/target-router-board` (orchestrator, 19:08 on 2026-11-17; the old one, `D:/kelvin/target-router-tuning`, stays for the orchestrator to remove). Brief `docs/briefs/router-board.md`. The branch merges `dev-next`.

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

## Gates

Slice 1, on head `fd95163` (dev-next merged at `e1fa265`), release build in `C:/kelvin-build/target-router-board`:

- `cargo xtask route-oracle 1 1` (one trial per board, seed 1, shove mode, DRC with `--refill-zones`), boards: `ecc83/ecc83-pp`, `sonde xilinx/sonde xilinx`, `video/video`, `pic_programmer/pic_programmer`, `interf_u/interf_u`, `multichannel/multichannel_mixer`, `stickhub/StickHub`, `openair-max/One-Air-Max`, `cm5_minima/CM5_MINIMA_3`, `kit-dev-coldfire-xilinx_5213/kit-dev-coldfire-xilinx_5213`. Each trial: undo gives the unrouted bytes, redo the routed bytes, and `kicad-cli pcb upgrade --force` of the saved file reproduces it.
  - ORACLE_RESULTS
  - Broken: `One-Air-Max` net `/RX_CE` (17 items removed). DRC: 0 added violations, 1 added unconnected item: two fill islands of the `GND` zone on F.Cu, B.Cu and GND. Both pads are on B.Cu. The original route went to F.Cu through two vias; the router's single-click route stays on B.Cu (16 segments, x 97 to 112 mm) and its path cuts the refilled `GND` pour on B.Cu in two. The route itself is clean; KiCad's router does not look at zone connectivity either. A route with vias needs the session's `route.place_via` (slice 2).
- `cargo xtask pns-regressions`: 2 of 4 pass (`simple_shove1`, `backspace1`); `simple_drag_shove1` and `via_drag_walkaround1` fail, with the same results as before the board adapter changed. Their cause is not studied yet.

## Slice 2 plan: the routing session

Decided from KiCad 10.0.8 `router_tool.cpp`, `pns_tool_base.cpp`, `pns_router.cpp` and `pns_line_placer.cpp`, and `docs/progress/engine-core.md`:

- A session lives in `Engine`, beside the undo log, as `Option<RouteSession>`. It is not design state: it is not in `Design`, not in an undo entry, and not saved. `Commit` cannot reach it, so the session steps are a third table next to `COMMANDS` and `QUERIES` (`ROUTE_STEPS`, run by `Engine::route_step`); `kelvin mcp` lists it as it lists the other two.
- The session owns its board copy, its `BoardRules`, its `KicadIface` and its `Router`. The router borrows the interface and the interface borrows the board and the rules, so the session is self-referential. Plan: the `self_cell` crate (Apache-2.0, no dependencies), in two levels (board and rules → interface; interface cell → router). The standard library has no safe way to do this in a few lines.
- KiCad keeps one router per board and calls `SyncWorld` again after an undo, a redo or a model change (`TA_UNDO_REDO_POST`, `TA_MODEL_CHANGE`). Kelvin: `apply_batch`, `undo` and `redo` drop the session's world; the next session step syncs a new one. A change while a route is live ends the route first, as KiCad's `IsActivate` ends it.
- Surprise, with evidence: the brief says that `route.fix` and `route.finish` make one transaction each. KiCad 10 commits to the board once per route, not per fix: `LINE_PLACER::FixRoute` adds the fixed segments to the router's node only (`pns_line_placer.cpp` 1664-1760), and `ROUTER_TOOL::performRouting` calls `m_router->CommitRouting()` once after its event loop (`router_tool.cpp` 1695). The port follows KiCad: `route.fix` that does not reach the end changes only the session; the fix that reaches the end, `route.finish`, and `route.cancel` make the one transaction. A cancel commits the fixed part and drops the head, as KiCad's escape key does (the loop breaks, then `CommitRouting`).
- Draft: `crates/engine/src/router/router_tool_session.rs` (`RouterTool`: `start`, `move_to`, `fix`, `finish`, `cancel`, `undo_segment`, `flip_posture`, `layer_event` with `handleLayerSwitch`, `route_between` on top of them). It is not in the module tree yet. To finish it: `BoardRules::eval_tool` with three fresh rule items after the six dummies (KiCad's local `PCB_TRACK dummyTrack`, `dummyTrackB` and `PCB_VIA dummyVia`, reset to the constructor's values at each query: width 0.2 mm, via `Via::new()` with the type and layer pair); `KicadIface::uses_net_class_track` and `uses_net_class_via` (no custom width: `m_trackWidthIndex` 0 and `m_useCustomTrackVia` false); `current_via_size` and `current_via_drill` (`GetCurrentViaSize`: with a custom width, the custom via of `BOARD_DESIGN_SETTINGS`' constructor, 0.5 mm and 0.3 mm, `DEFAULT_VIASMINSIZE` and `DEFAULT_MINTHROUGHDRILL`; else the default net class); then move it over `router_tool.rs` and make `board.route` use it.
- `AddItem` gives the router item its new board parent (KiCad's `aItem->SetParent( boardItem )`), so that a later shove in the same session removes the board item. `RouterIface::add_item` returns the new board item reference and `commit_routing` writes it into the world item. A router item whose parent is not in the session's board copy evaluates its rules on a dummy item, as an item without a parent does.

## Remaining

1. Session commands (`route.start`, `route.move`, `route.fix`, `route.switch_layer`, `route.undo_segment`, `route.finish`, `route.cancel`) as planned above, then drag, differential pair, tuning.
2. `route` without `to` (follow the rat line, `ROUTER::Finish`), `route.diff_pair`, `tune.length`, `drag`.
3. The rest of `router_tool.cpp`, `pns_tool_base.cpp`, `length_tuner_tool.cpp` (layer switch with vias, `breakTrack`, `InlineDrag`, `RouteSelected`, posture and corner modes, `GRID_HELPER` snapping).
4. Tuning pattern generator (`pcb/generators/`).
5. Preview data for app-tools.
6. QA cases, world sync check on 19 boards, core-fuzz with the one-call commands, speed on jetson-agx-thor-baseboard, parity rows of `docs/parity/14-unassigned.md`.
7. Dimensions, tables and barcodes on copper layers in `SyncWorld`.
8. `length.rs` still takes a pad's flashed layers as its padstack layer set and its polygon from F.Cu only (unchanged from router-tuning).
9. A custom width changes only the track width; KiCad's dialog sets the custom via size too.
10. The `pcb-edit` stream's `board.add_track` calls `pns_kicad_iface::get_effective_net_class`, which this branch deletes; its replacement is `pcb::net_settings::NetSettings::effective_net_class`.
