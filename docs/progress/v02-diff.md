# v0.2 lane `diff`: visual diff and review

Branch `lane/diff`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/diff`. Builds run on the Windows PC:
`~/kelvin-build/pc-sh diff '<cmd>'`. PC scratch: `D:/kelvin/build/tmp-v02-diff` (`rb/` is a copy of the corpus
board `royalblue54L_feather` with a `base` commit and edits in the working tree). Edit drivers and plans:
`~/kelvin-build/tmp-diff/{edit_board,edit_sch}.py`, `plan.json`, `plan_sch.json`.

## What is built

| Part | Where |
| --- | --- |
| Item-level comparison of boards and schematics, review pins | `crates/engine/src/vcs/{diff,review.rs}`, `core/compare.rs` (`vcs.compare`, `vcs.review`, `vcs.pin_add`, `vcs.pin_resolve`, `vcs.pin_remove`) |
| Overlay and PR strip | `crates/render/src/diff/` |
| `kelvin pcb diff`, `kelvin sch diff` | `crates/cli/src/diff.rs` |
| Compare view in the app ("Review changes") | `crates/app/src/vcs/compare/` |

## Evidence

- `cargo te -q diff::`: `13 passed; 0 failed; 2839 filtered out`.
- Corpus board saved by Kelvin with no edit (KiCad 9 file upgraded to 10): `kelvin pcb diff` and
  `kelvin sch diff` both print "No differences between the two versions."
- `kelvin pcb diff RoyalBlue54L-Feather.kicad_pcb` on the edited copy (all edits are the ones made):

  ```
  6 removed, 3 moved, 2 changed
  Parts: − D1, − R6, → TP5 flipped to front, → U3 moved 1.2 mm, rotated 90°, → U4 moved 1.5 mm,
         ~ R7 value 10kR → 4k7
  Nets: − Net-(D1-K) connected D1.1, R6.1
  Routing: − /Connectors/ANALOG.A3 2 and 1 segments on In2.Cu, − Net-(D1-K) 1 segment on F.Cu
  Zones: ~ Teardrops 51 removed, 42 added, redrawn from the copper around them
  ```
- `kelvin sch diff RoyalBlue54L-Feather.kicad_sch` on the edited copy: `3 removed, 1 moved, 3 changed`:
  R4 removed; C1 moved 5.08 mm; C2 value 10uF → 22uF; Net-(U2-VSET2) removed; GND disconnects C1.2, R4.2,
  U2.2; VDD disconnects C1.1; 1 wire removed.
- Strips in both themes judged: overview with numbered areas, one Before/After/Changes row per area,
  inner-layer areas drawn with `In2.Cu in front`, the flipped part's Before pane with `B.Cu in front`.
  Schematic strip judged in both themes.
- Times (release build, RTX 4070 Ti): `pcb diff` text 0.2 s; `sch diff` text 0.72 s; schematic strip
  1.6 to 2.2 s; board strip with 5 crops 10.8 s light, 10.4 s dark (63 to 106 s before the crops stopped
  rebuilding scenes).
- Where the board strip time goes: the same two boards with the 72 `(face "Ubuntu Sans")` lines removed
  give the strip in 1.7 s. Painting outline-font text (the face is substituted on the PC) is about 85 % of
  the board scene build. The engine's text painting is outside this lane.
- App scenes, release build, each PNG opened and judged: `compare-board`, `-focus`, `-swipe`, `-before`,
  `-buried`, `-menu`, `-pins`, `-draft`, `compare-schematic`, `-focus`, `compare-board-dark`,
  `-swipe-dark`, `-pins-dark`, `compare-schematic-dark`. Found and fixed: truncated segment labels, the
  swipe divider missing the framed change, no name for the layer in front or the sheet, truncated version
  pickers at 1100 pt (fix not yet re-snapshotted).
- `cargo xtask comments`: `0 forbidden in 0 files`.

## Remaining

- Re-snapshot the narrow header (1100 and 960 pt) and the moved swipe handle.
- `cargo test -p kelvin-app` (full) and `cargo test -p kelvin-render` after merging `v02` at f9e25de6e.
- Version switch time on jetson: `KELVIN_SWITCH_BOARDS="<older>;<newer>" cargo test --release -p kelvin-render
  switching_between -- --ignored --nocapture`.
- Harsh pass: jetson (huge board) diff text, strip and time; no changes; deleted net; both themes.
- Blocked since 2026-12-04: the PC's drive C has under 1 GB free and `pc-sh` refuses to build (exit 75).
  The orchestrator has been told.

## Decisions

- Items match by UUID. A footprint or symbol that was deleted and placed again with the same reference is one
  "changed" item, noted "re-created". Wires and tracks re-created with identical geometry are not reported.
- Nets compare by name on boards. Schematic nets compare by their pin sets; a renamed automatic net
  (`Net-(...)`) with the same pins is not a change.
- Teardrops are redrawn by KiCad and Kelvin with new UUIDs: identical shapes cancel, the rest is one entry
  with no area. Outline-font render caches are derived data and are not compared.
- Crops of changes behind the board bring that copper layer forward by restyling the layers. The editor's
  layer switch repaints text and tracks (5 to 7 s per side on RoyalBlue), which the crops do not need.
- A flipped part shows each side from the face it was on.
- Review pins live in `<project>.kelvin-review.json`. The file is removed when the last pin is removed. KiCad
  does not read it and no KiCad file changes.
- Agents reach the diff and the pins through the engine registry (`vcs.*`), so the MCP server exposes them
  without a change in `crates/cli`. `kelvin ax` belongs to the `ax` lane.
- The compare view takes over the window and is read-only: editing keys and actions do nothing while it is
  open. Dialogs (quit, save) still show over it.
- The compare view reads the saved files for "Working copy" and says so when the document has unsaved edits.
- Below 1280 pt the Board/Schematic switch moves into the change panel; below 1080 pt "Add pin" leaves the
  header (it stays in the Pins tab and on P).
