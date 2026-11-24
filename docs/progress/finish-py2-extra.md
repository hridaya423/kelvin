# finish-py2-extra: pcbnew Python members of the item classes and the zone classes

Branch `t3/pcbnew-python-bindings`. Gate: `python xtask/fixtures/pcbnew/compare.py --calls pyapi2_only.py` (the `cargo xtask pcbnew-compare --pyapi2` flag runs the same script on the four corpus boards). Fixtures: `xtask/fixtures/pcbnew/pyapi2_calls.py`, `pyapi2_pad_calls.py` and `pyapi2_barcode_calls.py`. KiCad's own Python is the oracle.

## Closed

- Row `ZONE`, `ZONE_SETTINGS`, `ZONE_FILLER`, `ZONE_LAYER_PROPERTIES`: ledger row is `done`. Zone geometry runs through the generic query (`crates/api/src/pcb/query_zone.rs`, name prefix `zone.`).
- Row `FOOTPRINT`, `PAD`, `PADSTACK`, `PCB_VIA`, `PCB_TRACK`, `PCB_ARC`, `PCB_BARCODE`: ledger row is `done`.
  - `PCB_BARCODE` (`crates/api/python/pcbnew/_barcode.py`) asks the engine for the symbol, the text polygon, the bounding box and the hull (`crates/api/src/pcb/query_barcode.rs`, name prefix `barcode.`). The cache of the polygons follows `AssembleBarcode` like KiCad: a new item has an empty cache, an item that a file holds is assembled on first use.
  - `FOOTPRINT` arcs keep the centre that KiCad stores: the Python side sends the stored centres with each footprint query, and the engine adopts a stored centre only if the mid point that it gives equals the mid point of the proto (`adopt_arc_center`). This closed the four `StickHub` differences.
  - `SetStartEnd`, `PackNet`, `UnpackNet` of the base classes exist.
  - `PAD.Recombine(False, ...)` runs with overlapping rectangle, circle, segment and polygon shapes (fixture `recombine_overlap`). For that run, `FOOTPRINT.Add` and `FOOTPRINT.Remove` now write the child into the footprint proto (they changed only the Python lists before, so a flush dropped the child), and `EDA_SHAPE.Move` and `EDA_SHAPE.Rotate` work on a shape that has no board (they recursed or raised before).
  - `LSET` static masks (`AllCuMask` and the others) return a copy. `PAD.PTHMask()` changed the shared mask, so each later `AllCuMask()` held the two mask layers.

## Gate numbers (all equal, 0 different, 0 missing)

| Run | Board | Calls |
| --- | --- | --- |
| `pyapi2_only.py` | `interf_u` | 5508 |
| `pyapi2_only.py` | `pic_programmer` | 4962 |
| `pyapi2_only.py` | `One-Air-Max` | 6454 |
| `pyapi2_only.py` | `StickHub` | 6048 |
| `pyapi2_only.py` | `api_kitchen_sink` (barcodes) | 4315 |
| `pyapi2_only.py`, `KELVIN_PYAPI2_LANES=pyapi2_barcode_calls` | `issue24525` (barcodes, no pads and no zones) | 509 |
| `extra_only.py` (all lanes) | `interf_u` | 10583 |
| `extra_only.py` | `pic_programmer` | 9951 |
| `extra_only.py` | `One-Air-Max` | 11565 |
| `extra_only.py` | `StickHub` | 11123 |

`api_kitchen_sink` and `issue24525` are not in the default board list: pass the path as the board argument (`D:/kelvin/ref/kicad/qa/data/pcbnew/api_kitchen_sink.kicad_pcb`). `issue24525` has no pad and no zone, so run only the barcode file there. `cargo check --workspace --all-targets` passes and `cargo xtask comments` reports 0 comments.

## Not matchable (the oracle returns uninitialised or random values; the fixtures skip them)

- `PADSTACK` copy `Similarity`, `FOOTPRINT.TransformFPTextToPolySet` (declared in KiCad, never defined), `ZONE.HigherPriority` on a real zone, `ZONE.SetOutline`.
- The oracle `Clone()` returns an `EDA_ITEM` wrapper, so fixtures do not call a member on a clone.

## Found, not mine

- Per-arc `GetBoundingBox()` of a footprint child arc returns a degenerate box in Kelvin. No fixture reaches it.
- `PAD.Recombine` of a pad with holes in its outline raises `NotImplementedError` (needs `SHAPE_POLY_SET.Fracture`); `EDA_SHAPE.Rotate` of a rounded rectangle by a non-right angle raises too. The corpus holds neither case.
