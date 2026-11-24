# finish-py2-extra: pcbnew Python members of the item classes and the zone classes

Branch `t3/pcbnew-python-bindings`. Gate: `python xtask/fixtures/pcbnew/compare.py --calls pyapi2_only.py` (the `cargo xtask pcbnew-compare --pyapi2` flag runs the same script on the four corpus boards). Fixtures: `xtask/fixtures/pcbnew/pyapi2_calls.py` and `pyapi2_pad_calls.py`.

## Closed

- Row `ZONE`, `ZONE_SETTINGS`, `ZONE_FILLER`, `ZONE_LAYER_PROPERTIES` (ledger row set to `done`). Every name of `docs/progress/pcbnew-coverage.md` for these classes exists. The gate is equal on `interf_u` (5049 calls), `pic_programmer` (4503), `StickHub` and `One-Air-Max` (the four StickHub differences are footprint lines, listed below). Zone geometry runs through the generic query (`crates/api/src/pcb/query_zone.rs`, name prefix `zone.`).

## Open

- Row `FOOTPRINT`, `PAD`, `PADSTACK`, `PCB_VIA`, `PCB_TRACK`, `PCB_ARC`, `PCB_BARCODE` stays `not started` in the ledger:
  - `PCB_BARCODE` (46 members) is still a stub class. Nothing of it is written.
  - `FOOTPRINT`, `PAD`, `PADSTACK`, `PCB_VIA`, `PCB_TRACK`, `PCB_ARC`: every name exists, except `SetStartEnd` and `PackNet`/`UnpackNet`, which belong to `BOARD_ITEM` and `BOARD_CONNECTED_ITEM` (the base-class lane).
  - `StickHub`, 4 lines differ: `fp3.mut[..].auto_position` (3 footprints) and `fp3[30b370d6..].8 HitTest(GetBoundingBox(), True)`. Cause: the footprint reaches the query as a proto, which holds an arc as start, mid, end. The center is recomputed from the integer mid and differs by up to 13 nm from the center that KiCad keeps after rotating a back-side footprint by 45 degrees. The engine itself gives the oracle value (checked by a scratch test).
  - Not matchable (oracle returns uninitialised or random values): `PADSTACK` copy `Similarity`, `FOOTPRINT.TransformFPTextToPolySet` (declared in KiCad, never defined), `ZONE.HigherPriority` on a real zone, `ZONE.SetOutline`.
  - `PAD.Recombine(False, ...)` is ported (query `pad.recombine` over `plan_recombine` of `core/footprint_edit/pad_edit.rs`). The corpus has no pad that graphics overlap, so only its dry run and its argument errors are compared. The copy path needs `PCB_SHAPE.SetStart` and the other `EDA_SHAPE` setters (another lane) before a fixture can build an overlapping shape.
- Whole-suite `extra_only.py` on `interf_u` after the merge of `dev`: 7 lines differ, all in other lanes' fixtures (`ei1.shape.*`, `ei1.text.hit`, `nc.nn.q.12`, `bds.ds.*`, `ei2.pad.layermask`). None calls a member of this branch directly; `ei2.pad.layermask` was not shown to be independent of this branch.
