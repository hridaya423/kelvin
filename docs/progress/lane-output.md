# Lane `output`

Branch `t3/output-lane-port`. Build directory `C:/kelvin-build/target-output`. Brief `docs/briefs/lane-output.md`.

## Round 0: step 0 (lane base)

Merged in the brief's order, each with `git merge --no-ff`:

| Scope | Branch | Head | Conflicts and how they were resolved |
| --- | --- | --- | --- |
| plot-2 | `t3/plot-item-order` | `add5a56` | `sch/netlist/mod.rs`: `with_netlist` calls `with_loaded` (dev), which calls `new_design` (plot-2). WIP commit: progress file only (measurements of the `RESOLVER` tree order); kept as written. |
| board-plot | `t3/board-plot-implementation` | `643b3ea` | `cli/mod.rs`: the plot jobs run after the export jobs and before DRC and the import jobs. |
| fab-export | `t3/implement-fab-exporters` | `73dcfed` | See "Duplicates removed" below. `pcb/mod.rs`, `export/jobs.rs`: both sides kept. |
| barcode | `t3/implement-barcode-export` | `8b99d5f` | The WIP renamed `simplified_text_shape` to `text_inside_poly_set`; the dev-next name stays. The WIP's place and edit commands (`core/pcb_barcode.rs`) and the barcode hit tests, boxes and snap anchors are kept. |
| cli-jobs | `t3/cli-jobs` | `699283c` | `cli/mod.rs`: cli-jobs' `finish` and `run_job`, with the plot jobs in the chain. `xtask/src/main.rs`: both sides kept. |
| font-hinting | `t3/font-hinting` | `8f065a8` | `font/outline.rs`: font-hinting's hinting (the scope that owns the font code and its gate), plus the face, style-flag and embedding-permission accessors that plot-2 added for PDF outline fonts. `xtask/src/main.rs`: both sides kept. |

### Duplicates removed in step 0

- Bounding boxes. board-plot, fab-export and dev each had a port of `FOOTPRINT::GetBoundingBox` and
  `BOARD::ComputeBoundingBox`. Kept: `pcb/footprint_bbox.rs` (board-plot; the complete one, with the `.kicad_prl`
  visibility). `board_bbox.rs` keeps `zone_bbox` and `board_edges_bbox`. The shape, track and via boxes come from
  dev's `shape_geom.rs` and `track_geom.rs`. Barcodes, targets and reference images got their boxes in
  `compute_bounding_box` and `footprint_bbox` (they were `todo!`). `PCB_REFERENCE_IMAGE::GetBoundingBox` is new: the
  PNG size and PPI with `REFERENCE_IMAGE::updatePixelSizeInIU` (25 400 000 nm per inch).
- The inferred board outline (`BuildBoardPolygonOutlines`) calls `compute_bounding_box( false, true )`, as KiCad does.
  `board_polygon_outlines_inferred` and its footprint-box callback are gone; the zone filler calls
  `board_polygon_outlines( board, true )` (one-line edit in `zone_fill/mod.rs`).
- Courtyards: one port, `pcb/footprint_courtyard.rs` (fab-export's, with the outline width), with `courtyard_cache`
  for the board plot.
- `PCB_TEXT::TransformTextToPolySet`: fab-export's second copy in `text_polygons.rs` is gone; its callers pass
  `text.knockout`.
- `is_back_layer`: one copy in `padstack.rs`.
- `Pad::transform_shape_to_polygon` takes the board max error (fab-export: KiCad's `MergePrimitivesAsPolygon` uses
  the board's `GetMaxError()`). Callers in the zone filler, `pcb_snap.rs` and the VRML exporter pass
  `board.design.max_error`.

### Duplicates left for round 1 (same KiCad function, two ports in this lane)

- `pcb/dimension_geom.rs` (fab-export) and `pcb/plot/dimension_shapes.rs` (board-plot): `updateGeometry`. Keep
  `dimension_geom.rs`, with board-plot's all-outlines `segPolyIntersection`.
- `pcb/textbox_geom.rs` (fab-export) and `pcb/plot/brditems_textbox.rs` (board-plot): `GetCornersInSequence`,
  `PCB_TEXTBOX::GetDrawPos`, `GetShownText`.
- `pcb/table_geom.rs` (fab-export) and `pcb/plot/brditems_table.rs` (board-plot): `PCB_TABLE::DrawBorders`.
- `pcb/pad_margins.rs` (fab-export) and the pad mask and paste margins in `pcb/plot/layers.rs` and
  `export/vrml/layer_contours.rs`.
- `pcb/plot/brditems_text.rs::text_to_poly_set` (board-plot, with the render-cache flag) and
  `text_polygons::text_to_poly_set`.

Outside the lane, for the orchestrator: `item_bbox.rs` (board lane) and `drc/geometry.rs` (checks lane) have further
copies of `FOOTPRINT::GetBoundingBox` and `PCB_TEXT::GetBoundingBox`; `connectivity/items.rs` and `drc/geometry.rs`
have copies of `zone_bbox`.

Not merged with the other copy, because it changes zone-fill and DRC output: `PCB_TEXT::TransformTextToPolySet`
draws the render cache when the text has one (`pcb_text.cpp` line 662). Only board-plot's
`plot/brditems_text.rs::text_to_poly_set` does that; `text_polygons::text_to_poly_set`, which zones, DRC, VRML,
IPC-2581 and ODB++ call, always renders fresh glyphs. One port with the cache is the fix; it needs the zone and DRC
gates of the board and checks lanes.

Outside the lane: `export/vrml/layer_contours.rs` (views lane) has a third copy of `PAD::GetSolderMaskExpansion` and
`GetSolderPasteMargin`; `Pad::solder_mask_expansion` and `solder_paste_margin` in `pcb/pad_margins.rs` are the lane's.

## Lane base

Head `12e766a0` (tested code at `4504b787`, the merge of `dev-next` `b9de0b4f`; `12e766a0` adds progress files only).
`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`: 1,075 passed, 0 failed (CLI 17 + 1 + 1,
engine library 1,007, engine integration 12 + 12 + 6 + 3 + 13, xtask 3).

## Now

Round 1, plot-2 and fab-export together: the duplicates of the lane are removed in the working tree (dimension shapes,
text-box corners and draw position, table borders and cell text, pad margins). Their gates run next.

## Next three steps

1. Build release `xtask`; run the plot-2 gates (plot-compare on demos and qa/data/eeschema, netlist-compare,
   sch-roundtrip) and report the plot-2 slice.
2. fab-export gates on the head with the duplicates removed: drill, pos, ipcd356, gencad, stats, ipc2581, odb.
3. board-plot gates (board-plot-compare, fab-compare) and the Gerber slice report.

## Last report

Lane base, 2026-11-18: head `12e766a0`, 1,075 tests passed, 0 failed.
