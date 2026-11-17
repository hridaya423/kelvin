# Stream zones

Branch: `t3/implement-zone-fill`. Build dir: `CARGO_TARGET_DIR=C:/kelvin-build/target-zones` (the orchestrator's order of 2026-11-17 19:08 replaces `D:/kelvin/target-connectivity`; gate binaries run from there too). Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask` (xtask pulls in `kelvin-cli`).

Brief: `docs/briefs/zones.md`.

## Oracle

`cargo xtask zones-oracle [filter]` (`xtask/src/zones.rs`) runs `kicad-cli pcb drc --refill-zones --save-board --format json --severity-all` on a private copy of each corpus board that holds a `(zone`, smallest first (159 boards, 273 MB). Under `D:/kelvin/oracle/zones/<path>`: the saved copy is the oracle board, `<board>.json` the DRC report, `<board>.time` the wall time; `<board>.fail` records a failure. A board with a `.time` or `.fail` file is skipped on the next run. The run log is `D:/kelvin/oracle/zones-oracle.log`. Run the release binary with `KELVIN_REF`, `KELVIN_ORACLE` and `KICAD_CLI` set as `.cargo/config.toml` sets them.

`cargo xtask zones-compare [filter]` fills each board that has an oracle with the port (`fill_board_zones`, with the project files next to the corpus board) and compares every zone's fill per layer: equal outlines, else the area of the symmetric difference and the largest distance from a vertex that one side lacks to the other side. It also compares the island lists and `is_filled`, and prints the fill time against KiCad's.

## Public API

- `kelvin_engine::pcb::zone_fill::fill_all_zones(&mut Board, &FillRules) -> FillReport`: `ZONE_FILLER_TOOL::FillAllZones` without teardrops (yet).
- `fill(&mut Board, &FillRules, zones: &[u32])`: `ZONE_FILLER::Fill` on board zones by index.
- `fill_board_zones(&mut Board, path)`: the rules read next to the board file (`.kicad_pro`, `.kicad_dru`, `.kicad_prl`).
- `FillRules { design, net_settings, project, rules_path, prototype_zone_fill }`, `FillReport { refill_converged, unported_knockouts }`, `higher_priority`, `MAX_REFILL_ITERATIONS`.
- `kelvin pcb drc --refill-zones [--save-board]`: `DrcBoard::refill_zones` before the connectivity rebuild; the board is written after the report ("Saved board").
- Core command `zone.fill` (`crates/engine/src/core/commands.rs`): fills a copy of the board and stages every zone, via and footprint that changed.

## State

- 2026-11-17: reading done (`zone_filler.cpp` all, `zone.cpp` BuildSmoothedPoly and friends, `zone_filler_tool.cpp::FillAllZones`, `pcbnew_jobs_handler.cpp::JobExportDrc`).
- `pcb/zone_fill/` compiles: `mod.rs` (Fill, flashing passes, island removal, iterative refill), `zone_geom.rs` (HigherPriority, GetInteractingZones, BuildSmoothedPoly), `items.rs` (addKnockout, CanFlashLayer), `copper.rs` (fillCopperZone and its helpers, fillNonCopperZone), `spokes.rs` (buildThermalSpokes with custom spoke templates), `connect.rs` (VERTEX_CONNECTOR, connect_nearby_polys), `hatch.rs` (thermal rings, hatch holes, refillZoneFromCache), `tests.rs` (ports of `test_zone_filler.cpp`). `geom/vertex_set.rs` gained KiCad's user data, chained lists and `isEar( aMatchUserData )`.
- Oracle: 132 of 159 boards done (1411 s of KiCad time); the 27 largest remain (resume: `zones-oracle` skips boards with a `.time`).
- Fixes found by the compare, outside `zone_fill/`: `board_outline.rs`/`board_bbox.rs` infer the outline of a board without Edge.Cuts from the footprint boxes too (`board_polygon_outlines_inferred`; the island removal outside the board used an empty outline and deleted every fill); `pcb/net_settings.rs` reads a netclass assignment written as one string, as nlohmann iterates a JSON string once (`issue23339_zone_layer_rules`, a schema 4 file).
- Surprise for the orchestrator: `project/project_file.rs:394` reads `netclass_assignments` with the same array-only rule, so a schema 4 project with string assignments loses them on the schematic side too. Not in this stream's paths; not changed.

## Remaining

1. Slice 1: compile, run `zones-compare` on the small boards, fix differences, commit with numbers.
2. Knockouts not ported: text boxes, tables, targets, barcodes, dimensions (`FillReport::unported_knockouts` counts them).
3. Teardrops (`pcbnew/teardrop/`): `FillAllZones` calls `UpdateTeardrops( forceFullUpdate )` first.
4. Byte comparison of the saved boards, the connectivity check after refill, KiCad's tests, timing on jetson-agx-thor-baseboard and vme-wren.
5. Parity rows of `docs/parity/14-unassigned.md` for stream `zones`.

## Decisions

- KiCad fills on a thread pool by a dependency DAG; the port fills in `HigherPriority` order on one thread. A fill reads only the fills of its higher-priority dependencies, so the result is the same.
- `ADVANCED_CFG` values are constants: `m_ExtraClearance` 0.0005 mm, `m_ZoneFillIterativeRefill` on (the off path is not ported: nothing sets it), `m_TriangulateSimplificationLevel` 50, `m_DebugZoneFiller` off.
- `BOARD_DESIGN_SETTINGS::m_ZoneLayerProperties` is never filled in KiCad, so the hatch offset comes from the zone's own layer properties only.
- The no-progress-reporter path of the CLI: `Fill` reports nothing. The non-convergence warning goes to the reporter as `wxLogWarning` text.

## KiCad behaviour kept

- `SetIsIsland` marks keep the indices they had before later deletions in the same pass; `SetFilledPolysList` does not clear the island marks; the outside-board island deletion does not renumber them.
- `TRACK_KNOCKOUT_KEY` ignores an arc's middle point, so an arc and a segment with the same ends and width deduplicate.
