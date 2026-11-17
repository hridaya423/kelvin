# Stream drc-clearance

Branch: `t3/drc-clearance-providers`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-drc-engine` (the orchestrator's block in `docs/briefs/drc.md`). Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask`; the gate runs through `kelvin-cli`, so `drc-compare` builds it too.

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

| Provider | State |
| --- | --- |
| copper_clearance | written (`copper_clearance.rs`), not yet built |
| physical_clearance | not started |
| edge_clearance | not started |
| hole_to_hole | not started |
| courtyard_clearance | not started |
| silk_clearance | not started |
| solder_mask | not started |
| zone_connections | not started (needs filled zones; the stored fills serve) |

## Shared code touched

- `pcb/text_polygons.rs`: `effective_text_shape` (`EDA_TEXT::GetEffectiveTextShape`), `text_to_poly_set` (`PCB_TEXT::TransformTextToPolySet`), `text_effective_shape` (`PCB_TEXT::GetEffectiveShape`).
- `pcb/drc/geometry.rs`: `ExprBoard::effective_shape` gives the text shape for texts and fields (it gave `SHAPE_NULL`). Text boxes, tables, dimensions and barcodes still give `SHAPE_NULL`.

## Decisions

- Outline-font glyphs: KiCad adds each glyph's triangles to the text's compound shape; the port adds the glyph polygon (outline and holes), which covers the same area.
- Teardrop-to-teardrop pairs: KiCad tests a pair once by heap address order; the port uses the order of `m_DRCCopperZones`. No oracle marker names two teardrops.
- Marker paths (`reportTwoPointGeometry`, `reportTwoShapeGeometry`, `reportTwoItemGeometry`) are not written to the report; the port reports at the marker position and does not compute the shapes for the path.
