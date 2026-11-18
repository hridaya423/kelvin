# Stream drc-clearance

Branch: `t3/drc-clearance-providers`. Build dir: `CARGO_TARGET_DIR=C:/kelvin-build/target-drc-clearance` (orchestrator, 2026-11-17 19:09). Commit before every build. Set `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`. Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask`; the gate runs through `kelvin-cli`, so `drc-compare` builds it too.

Brief: `docs/briefs/drc.md`, part 2.

## Oracle targets

Counts over the 301 oracle JSONs in `D:/kelvin/oracle/drc/` (violations, boards):

| Type | Count | Boards | Provider |
| --- | --- | --- | --- |
| clearance | 4282 | 44 | copper_clearance, physical_clearance |
| hole_clearance | 917 | 15 | copper_clearance, physical_clearance |
| shorting_items | 399 | 10 | copper_clearance, footprint_checks |
| tracks_crossing | 0 | 0 | copper_clearance |
| zones_intersect | 40 | 6 | copper_clearance |
| copper_edge_clearance | 265 | 25 | edge_clearance |
| silk_edge_clearance | 629 | 33 | edge_clearance |
| hole_to_hole | 202 | 4 | hole_to_hole |
| holes_co_located | 218 | 8 | hole_to_hole |
| courtyards_overlap | 188 | 17 | courtyard_clearance |
| malformed_courtyard | 23 | 2 | courtyard_clearance |
| missing_courtyard | 0 | 0 | courtyard_clearance |
| npth_inside_courtyard | 7 | 3 | courtyard_clearance |
| pth_inside_courtyard | 88 | 4 | courtyard_clearance |
| silk_overlap | 1431 | 29 | silk_clearance |
| silk_over_copper | 835 | 31 | silk_clearance, solder_mask |
| solder_mask_bridge | 703 | 21 | solder_mask |
| starved_thermal | 64 | 17 | zone_connections |

`clearance` and `hole_clearance` enter the gate only when both copper_clearance and physical_clearance are ported (`registry::ported_codes`), so the first slice is those two providers.

## State

| Provider | File | State |
| --- | --- | --- |
| copper_clearance | `copper_clearance.rs` | written, built; gate pending |
| physical_clearance | `physical_clearance.rs` | written, built; gate pending |
| edge_clearance | `edge_clearance.rs` | written, built; gate pending |
| hole_to_hole | `hole_to_hole.rs` | written, built; gate pending |
| courtyard_clearance | `courtyard_clearance.rs` | written, built; malformed courtyards not reported (see Remaining) |
| silk_clearance | `silk_clearance.rs` | written, built; gate pending |
| solder_mask | `solder_mask.rs` | written, built; gate pending |
| zone_connections | `zone_connections.rs` | written, built; gate pending |

Gate command (release; one run lasts about 30 minutes):

```
KICAD_CLI=D:/KiCad/bin/kicad-cli.exe TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp CARGO_TARGET_DIR=C:/kelvin-build/target-drc-clearance cargo run -j 4 --release -q -p xtask -- drc-compare --types <types>
```

## Remaining

- `malformed_courtyard`: needs the error handler of `ConvertOutlineToPolygon` (`board_outline.rs`, another stream's file). Malformed courtyards are skipped and not reported.
- `drc_interactive_courtyard_clearance`: not started; no gate reaches it.
- Effective shapes of text boxes, tables, dimensions and barcodes: still `SHAPE_NULL`.
- `solder_mask`: `GetSolderMaskExpansion` with custom `solder_mask_expansion` rules is evaluated for the clearance terms, but track effective shapes on mask layers still use the expansion without rules.
- copper_clearance time on `demos/jetson-agx-thor-baseboard` in release: not measured yet.
- KiCad tests that reach these providers (drc-engine.md, "Need part 2"): not ported yet.

## Shared code touched

- `pcb/text_polygons.rs`: `effective_text_shape` (`EDA_TEXT::GetEffectiveTextShape`), `text_to_poly_set` (`PCB_TEXT::TransformTextToPolySet`), `text_effective_shape` (`PCB_TEXT::GetEffectiveShape`).
- `pcb/text_polygons.rs`: `text_to_poly_set` takes the clearance and the error location.
- `pcb/drc/item_props.rs`: `has_hole`.
- `properties/acc_pcb.rs`: the getter of ZONE's `Layer` property (`ZONE::GetLayer`: the layer of a one-layer zone, else `UNDEFINED_LAYER`). It was missing, so `A.Layer`/`B.Layer` of a zone was undefined in rule conditions, and the jetson rule `(A.Layer == B.Layer)` never matched (357 missing clearance markers). The setter (`ZONE::SetLayer`) is not ported: it needs `Zone::set_layer_set`, which is private.
- `pcb/drc/cache.rs`: `DrcCaches::zone_bbox`, the zone boxes computed once (`BOARD::m_ZoneBBoxCache`).
- `xtask/src/drc.rs`: a type that KiCad reports from its thread pool (copper clearance, solder mask, zone connections) and that both reports hold at its error limit is compared by count: KiCad's thread order chose which markers fill the limit. The summary line counts these types. `qa/data/pcbnew/vme-wren` is such a board (499 clearance, 199 hole clearance).
- `xtask/src/drc.rs`: a report that is not JSON is an error line, not a panic; each process writes its own report file (`report-<pid>.json`). The drc-misc stream's gate and this one wrote the same `report.json` before.
- `pcb/drc/geometry.rs`: `ExprBoard::effective_shape` gives the text shape for texts and fields (it gave `SHAPE_NULL`). Text boxes, tables, dimensions and barcodes still give `SHAPE_NULL`.

## Decisions

- Outline-font glyphs: KiCad adds each glyph's triangles to the text's compound shape; the port adds the glyph polygon (outline and holes), which covers the same area.
- Teardrop-to-teardrop pairs: KiCad tests a pair once by heap address order; the port uses the order of `m_DRCCopperZones`. No oracle marker names two teardrops.
- Marker paths (`reportTwoPointGeometry`, `reportTwoShapeGeometry`, `reportTwoItemGeometry`) are not written to the report; the port reports at the marker position and does not compute the shapes for the path.
- Solder mask: KiCad assigns an aperture its first net from thread order; the port visits the items in board order. The deferred report pass lists every item of the aperture, so the reported set depends little on that order.
- Solder mask: the full mask polygon is built only when the minimum web width is positive, the only case that reads it.
- Zone connections: `GetConnectedItems( pad, EXCLUDE_ZONES )` is a walk over the built connectivity (same net, no zones); the connectivity API's version needs a mutable board.
- Zone-to-zone clearance: KiCad scans every segment pair of two fills on its thread pool and stops at the first pair under the clearance. The port asks an R-tree of the second fill's segments for the segments within the clearance of each reference segment and tests them in KiCad's order. A segment outside that box cannot stop the scan, so the result is the same.
- Machine memory: on 2026-11-17 near 20:45 the gate died with "memory allocation of 1048576 bytes failed" on vme-wren while other programs (a text-to-CAD app, a 33-process Python pool) held about 61 GB of commit. A rerun of vme-wren alone peaked at 654 MB.
