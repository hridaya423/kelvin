# Lane `views`

Brief: `docs/briefs/lane-views.md`. Branch `t3/views-lane-implementation`. Build directory `C:/kelvin-build/target-views`.

## Round

Round 0 (step 0) is done and reported as "lane base". Round 1 is in work: scope `3d-model`.

## Lane base (2026-11-18)

Merged in order: `t3/sch-scene-2` (`c2b09f6`), `t3/gerbview-ui` (`e0519cc`), `t3/drawing-sheet-editor` (`5d18b92`),
`t3/calculator-ui` (`fb25f00`), then `dev-next` (`ad61fa49`, merge `9d7a57a0`).

WIP commits: `t3/sch-scene-2` ended with a WIP commit that held only its progress file (gate "running"); kept, with the
real gate numbers. `t3/drawing-sheet-editor` ended with a WIP commit that held the edit mode (tokens unexpanded) and the
append view; kept, it builds, scenes `ds-keywords` and `ds-append` judged. The other two branches had no WIP commit.

Faults found and fixed on the merged head:

- Build: the keymap scopes of the Gerber viewer and the drawing sheet editor merged into one `Scope` enum and one
  `Keymap::action(ev, tx, scope)`; `El::p` does not exist (`.px().py()`).
- Gerber viewer: a job file and a zip archive loaded only their first file; the D code list panicked (virtual rows
  without growth).
- Calculator: the pick buttons had no help text (the field `title` of `Row::Pick` was never read).
- Gerber layer list test: the expected short name was wrong; KiCad keeps the last 25 characters.
- VRML export: barcodes are exported (`PCB_BARCODE::TransformShapeToPolygon` came with barcode slice 1).
- `dev-next` merge: both sides added a document kind (`DocId::DrawingSheet`, `DocId::SymbolLib`); every match keeps
  both arms.

Tests, before the `dev-next` merge: engine, CLI and xtask (debug) 1,062 passed, 0 failed; app (release) 35 passed,
0 failed. After the `dev-next` merge: 1,210 passed, 0 failed; app 35 passed, 0 failed.

Gate: `cargo xtask sch-scene-compare` on `D:/kelvin/oracle/sch-scene-2`: 48 passed, 0 failed, every row equal to the
run before the merge.

Snapshots judged (D:/kelvin/snaps/): `gerbview-ui/base-default`, `base-gerber-empty`, `base-gerber-export`,
`base-gerber-dcodes`, `base-gerber-highlight`, `base-gerber-measure`; `drawing-sheet-editor/base-ds-item`,
`base-ds-keywords`, `base-ds-append`; `calculator-ui/base-regulators`, `base-transline_microstrip`, `base-via_size`;
`sch-scene-2/lane-ch-highlight-vcc`, `lane-ch-op`, `lane-ch-markers`. Scripts: `D:/kelvin/views/base-snaps.sh`,
`D:/kelvin/views/sch-snaps.sh`.

## Scope in work: 3d-model, slice 3 (footprint models in the VRML export)

Written, not yet registered in `crates/engine/src/pcb/model3d/vrml/mod.rs` (the module does not exist yet):

- `vrml/proc.rs`: `WRLPROC`.
- `vrml/v2.rs`: the VRML 2 node tree, DEF and USE, the node readers.
- `vrml/facet.rs`: `wrlfacet.cpp` (normals with the crease limit, triangle fans).
- `vrml/translate.rs`: `TranslateToSG` of the VRML 2 nodes. `Inline` is read but not translated yet.
- `D:/kelvin/views/wip/sg.rs`: `sg.rs` with links for owned and referenced nodes, colours, lazy names and `graft`.
- `D:/kelvin/views/wip/resolver.rs` and `D:/kelvin/views/wip/model3d.patch`: the file name resolver and the placement
  split (`model_rotation`, `model_offset`).

## Next three steps

1. Put `sg.rs` in place, register the `vrml` module, build, and test the loader on the 8 corpus `.wrl` files.
2. Insert the models in the default VRML export (cache per resolved file, child at first use, reference after), with
   the resolver; then the inline output (copy `.wrl`, gunzip `.wrz`).
3. Gate on the boards with corpus models against `kicad-cli pcb export vrml` with and without `--models-dir`.

## Last report

"lane base", 2026-11-18, head `6c7b9adb` (this file's commit follows it).
