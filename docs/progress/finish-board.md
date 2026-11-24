# Finish board (lanes board and pcbdlg)

Branch `t3/footprint-editor-tools`. Evidence is in the ledger rows and the commit messages.

## Rows closed (2026-11-24)

- Legacy symbol library writer (`sch/legacy_lib/plugin.rs`): 5 tests pass; 27 of 63 loadable corpus libraries read again as written, 0 different.
- Legacy schematic writer (`import/kicad_legacy/schematic_write.rs`): exact-text test; 28 of 28 corpus files read again as written; `kicad-cli sch export svg` reads all 28 written files. KiCad writes no legacy file, so there is no output to compare. The 23 pages that differ in the SVG differ where the KiCad writer and reader do not undo each other (symbol transform `y1`, `y2`, field `y`).
- X3D loader: 6 tests pass; `cargo xtask model3d-compare vrml-nodes` 1 equal, 1 byte-identical, 0 failed.
- gEDA footprint library delete: 3 tests pass.
- Delete Items: Markers choice and tuning patterns without members; 2 tests pass.
- Dialog rows with an `unverified: ` note (Reannotation, Set Track and Via, Repeat Layout, Pad Properties, Produce pcb, Tuning Pattern, Rule area placement, Display html text, Reorderable list, Image editor): each closed with its evidence or a polish line. The Image editor greyscale matches `wx.Image.ConvertToGreyscale` on all 16,777,216 colours.

## Rows left open

None.
