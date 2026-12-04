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
  `-swipe-dark`, `-pins-dark`, `compare-schematic-dark`; `compare-board` and `-swipe` also at 1100×760 and
  960×640; `compare-board` on a clean clone ("Nothing changed"). Found and fixed: truncated segment labels,
  the swipe divider missing the framed change, no name for the layer in front or the sheet, truncated
  version pickers in narrow windows, a brought-forward layer left after clearing the focus.
- No change: `kelvin pcb diff ... --exit-code` and `kelvin sch diff ... --exit-code` on a clean clone print
  "No differences between the two versions." and exit 0; the edited copy exits 1. The no-change strip is
  the header and the board.
- `kelvin pcb diff --format markdown` on the edited copy: one table per category, read in full.
- Huge board, `jetson-agx-thor-baseboard` (84 MB) copied to PC scratch, edited through MCP (move, move and
  rotate on the back, flip, value change, footprint deleted, 4 segments deleted on In4.Cu): `pcb diff` text
  2.0 s, exact list of the edits; light strip 5.7 s; reversed dark strip (added instead of removed) 6.5 s.
  Both strips judged: back-side changes drawn with `B.Cu in front`, In4.Cu changes with `In4.Cu in front`.
- Version switch on jetson at 2880×1800 (release, RTX 4070 Ti),
  `KELVIN_SWITCH_BOARDS="a.kicad_pcb;b.kicad_pcb" cargo test --release -q -p kelvin-render switching_between
  -- --ignored --nocapture`:

  ```
  read 284 ms, compare 2343 ms, 7 entries, scenes 1285 ms
  before, whole board: first 2123.8 ms, unmoved 2.8 ms, moved 12.1 ms
  before, 8x: first 819.9 ms, unmoved 2.8 ms, moved 12.8 ms
  after, whole board: first 305.4 ms, unmoved 2.8 ms, moved 11.4 ms
  after, 8x: first 301.5 ms, unmoved 2.7 ms, moved 12.5 ms
  ```

  Switching to a built version is a 3 ms frame with the camera unchanged and 11 to 13 ms after a pan, under
  the 30 ms bar. "first" is the upload, which the app does on the comparison thread for the first sheet.
- `cargo xtask comments`: `0 forbidden in 0 files`.
- After merging `v02` with `lane/studio3d` (db6c9b9b9): release build exit 0; the scenes `compare-board`,
  `compare-board-swipe-dark`, `compare-schematic-focus` and the no-change view exit 0 and were judged again;
  RoyalBlue board strip 10.8 s (judged); jetson `pcb diff` text 2.1 to 2.2 s and board strip 6.2 to 6.8 s in
  three runs with the PC at 77 % CPU load. One earlier run of the jetson strip took 17.8 s; its cause was
  not measured.

## Tests on the final tree

Run on the PC after the last merge of `v02` (3e5c74dca), debug profile:

- `cargo test -q -p kelvin-app`: `1660 passed; 6 failed; 28 ignored; finished in 324.32s`.
- `cargo test -q -p kelvin-render`: `87 passed; 1 failed; 1 ignored`.
- `cargo te -q diff::`: `13 passed; 0 failed; 2874 filtered out`.

All seven failures also happen on `v02` without this lane. Five app tests and the render test were run on
c377fed61 and 703d93ece; `an_exported_picture_...` came with `lane/studio3d` and was run on 3e5c74dca, where
it panics at the same line.

- `project_manager::control_tests::kicad_control_openproject_and_opendemoproject_ask_with_the_right_start_folder`
- `shell::audit_fix_tests::no_view_tab_is_lit_while_the_manager_covers_the_board_and_a_press_on_any_tab_returns_to_it`
- `shell::find_things_tests::the_status_bar_says_which_keys_are_on_and_a_click_switches_them`
- `shell::net_color_tests::while_a_net_is_highlighted_its_ratsnest_is_brighter_and_the_ratsnest_of_every_other_net_has_half_its_opacity`
- `shell::select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`
- `shell::viewer3d::export::tests::an_exported_picture_keeps_kicads_background_while_the_view_shows_the_chrome_ground`
  (`viewer3d/export.rs:241`, `unwrap` on `None`)
- `headless::tests::a_picture_is_the_same_without_a_shader_cache_with_a_kept_one_and_with_a_damaged_one`

## Found outside this lane

- DATA LOSS (engine load and save, reported to the orchestrator 2026-12-04): saving a KiCad 9 project
  through Kelvin deletes its bus aliases. Copy of `jetson-agx-thor-baseboard`, MCP open and save with no
  edit: `m2.kicad_sch` has 12 `(bus_alias` before and 0 after, `.kicad_pro` gains no
  `schematic.bus_aliases`, and `kelvin sch diff` reports "251 added, 235 changed" nets. A clean clone
  reports no differences. `sch/sch_read.rs` keeps the aliases on the screen, the writer leaves them out, and
  nothing moves them into the project as KiCad's `SCHEMATIC::updateProjectBusAliases` does.
- Outline-font board scene builds were slow because `find_font` was not remembered: each text with a
  stored render cache rescanned every installed face under one lock. Fixed in this lane (see "Critic
  round", M11).

## Remaining

Nothing in the lane section is unbuilt. Limits:

- `kelvin ax diff` does not exist: `kelvin ax` belongs to the `ax` lane and was not on `v02` at the last merge.
- No live window was used. Swipe dragging, placing a pin by click and the keys were checked through headless
  scenes and app tests only.
- The 30 ms bar covers switching between two built versions. Building a comparison takes seconds on large
  boards. The jetson bench measured 0.3 s to read, 2.3 s to compare and 1.3 s to build the scenes.
- Visual weak points: front-side ghost silkscreen shows through back-side changes in `Changes` panes, the
  schematic overview ghost is faint at fit zoom, an open pin popover can cover a neighbouring pin.

## Decisions

- Items match by a UUID that the file wrote, then by content (kind, layer, geometry, properties;
  footprints by reference, library id and position; sheet pins by name inside their sheet), then by a
  shared duplicate UUID in file order. Identical content under another UUID is never reported, also for a
  footprint or symbol whose UUID was written. "re-created" is added only when the content differs, other
  UUIDs of the document were kept and both files wrote the UUID. Parsing keeps KiCad's random UUIDs; the
  content match lives in the diff layer only.
- A renamed net (every surviving pad of the old net moved to one new name that gets pads only from it) is
  one entry in "Renamed nets", the first category. Pad, track, via and zone net changes that the rename
  explains fold into its counts.
- A pad's primary drill has no layer span in the file, so the diff does not compare one.
- A `.brd` file with the `PCBNEW-BOARD` header is read with the legacy reader. Any other `.brd` is refused
  at the argument with the way to convert it.
- `vcs.compare` sends each change once, as data. The Markdown form is `kelvin pcb diff --format markdown`.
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
