# v0.2 lane `diff`: visual diff and review

Branch `lane/diff`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/diff`. Builds run on the Windows PC:
`~/kelvin-build/pc-sh diff '<cmd>'`. The lane's PC build, checkout and scratch folders (with the `rb` copy and
the critic fixtures named below) were deleted after `kelvin ax diff`. Edit drivers and plans for the two edit
sets, and the last strips, are in `~/kelvin-build/tmp-diff/axdiff/`.

## What is built

| Part | Where |
| --- | --- |
| Item-level comparison of boards and schematics, review pins | `crates/engine/src/vcs/{diff,review.rs}`, `core/compare.rs` (`vcs.compare`, `vcs.review`, `vcs.pin_add`, `vcs.pin_resolve`, `vcs.pin_remove`) |
| Overlay and PR strip | `crates/render/src/diff/` |
| `kelvin pcb diff`, `kelvin sch diff` | `crates/cli/src/diff.rs` |
| `kelvin ax diff` | `crates/engine/src/ax/diff.rs`, `crates/cli/src/ax/diff.rs` |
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
  1.6 to 2.2 s; board strip with 5 crops on RoyalBlue 1.7 s (10.8 s before the font search was
  remembered; the picture is byte-identical).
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

## Critic round (`~/kelvin-build/critic/diff.md`: 2 blockers, 4 important, 11 minor)

Fixtures: `D:/kelvin/build/tmp-v02-diff/critic` (`pack`, `jet`, `pm`). Debug builds on the PC unless noted.

| Finding | Outcome | Evidence |
| --- | --- | --- |
| B1 UUID-less items give false changes | fixed: content match in `vcs/diff/identity.rs` | `every_corpus_file_equals_itself` (ignored test, release): `.kicad_pcb` 125/125 current and 179/179 older, `.kicad_sch` 246/246 and 177/177, legacy `.brd` 10/10, legacy `.sch` 27/27, 764 files, 0 with differences. Not loaded: 21 `.brd`, 41 `.sch`, 3 `.kicad_pcb`, 2 `.kicad_sch`. `ZoneFill-4.0.7` and the legacy `.sch` copies print "No differences". |
| B2 `.brd` accepted, then a parse error | fixed: `PCBNEW-BOARD` files load through the legacy reader; others are refused with the conversion | legacy `.brd` pair prints "No differences"; test `a_brd_file_that_is_not_a_kicad_board_is_refused_with_the_way_to_convert_it` |
| I1 net rename floods the report | fixed: one entry, ranked first; pad, track, via and zone changes fold into it | `Renamed nets (1) ~ VCC → VCC_5V renamed · 12 pads, 40 track segments`, nothing else |
| I2 "footprint data" | fixed: `vcs/diff/pad.rs` names every pad property with old and new value | `U6 pad 1 corner ratio 15.6 % → 25 %`, `R11 pad 1 clearance inherited → 0.5 mm`. A pad's own drill has no layer span in the file, so a flip reports only the flip |
| I3 Before/After crops unmarked | fixed: status-colour frame in both crops | jetson strips, both themes, judged |
| I4 `vcs.compare` sends changes twice | fixed: no `markdown` field; no `area_mm` for net and rename entries | `kelvin mcp` on jetson: `vcs_compare {}` line 4227 B (about 1056 tok) to 3459 B (about 864 tok), text 1954 to 1579 B; `limit: 3` text 1083 to 967 B with the `more` hint |
| M1 truncation without recovery | fixed | reply carries `"more":"vcs.compare limit=7 lists all 7 changes"`; Markdown says `--limit` |
| M2 wrong error for an unknown pin file | fixed: `ReviewError::NoFile` lists the project's boards and sheets; paths outside the project refused | `../../../../Windows/win.ini` and `nope.kicad_pcb` both answer with the list |
| M3 pin file not locked or synced | fixed: lock file around load, change and save; `sync_all` before the rename; a held lock names itself | test `pins_placed_at_the_same_moment_are_all_kept` |
| M4 pins scene writes into the project | fixed: the scene builds its pins in a scratch project | after 10 scene runs: 0 sidecars in `jet` and `pm`, every file's md5 unchanged |
| M5 focused row repeats its headline | fixed | `compare-board-focus`, `compare-schematic-focus`, judged |
| M6 refill prints equal numbers | fixed | `Zone GND refilled, copper area +0.03 mm² on bottom_layer` |
| M7 panel too wide in small windows | fixed: 216 pt rail below 1100 pt | `compare-board` at 960×640 and 1100×760, `compare-board-swipe-dark` at 960×640, judged |
| M8 two entries named `+1V8` | fixed: named after the nearest pad | `+1V8 near C163.2`, `+1V8 near R273.2` |
| M9 pin card covers the change | fixed: the card takes the side with the least marker overlap | `compare-board-pins` light and dark, judged |
| M10 `vcs/mod.rs` over 1,000 lines | fixed: tree menu in `vcs/tree_menu.rs` | 936 lines |
| M11 strip speed | fixed at the cause (below) | RoyalBlue strip 10.8 s to 1.7 s, release, `cmp` equal PNG |

Speed (M11): timers showed 145 `find_font` calls taking 18.3 s of thread time under the font database
lock, one for every outline text with a stored render cache; board scene build 9.3 s. `find_font` now
remembers each search until a new font file loads (`engine/src/font/fontconfig.rs`, test
`a_font_file_loaded_later_replaces_the_remembered_search`). Build 0.12 s; painting all the text takes
about 6 ms of that. Reusing the before scene's text shapes in the after scene, as decided for the round,
could save only part of those 6 ms, so it was not built.

Found while judging: a renamed net drew nothing, so the strip and the app showed an unchanged board. Its
pads, tracks and vias are now in the changed colour (strip and `compare-board`, `-focus`, `-dark` on `pm`,
judged). The counter said "1 places".

Merge with `v02`: the `ax` lane's `Headless` renderer and the strip's own did the same job; one `Headless`
remains, keeps 3 renderers (a crop row has 3 scenes), and a missing GPU is an error from `pcb diff -o`.

`kelvin ax diff` was left out of this round on the orchestrator's order and built after it (next section).

## `kelvin ax diff` (spec 4.3)

`kelvin ax diff [REV[..REV]] [FILE] [--view board|schematic] [--limit N] [--out PNG] [--theme light|dark]
[--crops N] [--project PATH] [--json]`. Facade: `crates/engine/src/ax/diff.rs`; shell: `crates/cli/src/ax/diff.rs`;
the version grammar is that of `kelvin pcb diff`. No new MCP tool: `tools/list` is 12 tools, 9,915 B.

Reply: `compared`, `differences`, one `documents` row per document with `added`, `removed`, `moved`, `changed`,
one `status,category,name,change[,sheet]` table per changed document, `pictures`. `differences: 0` carries the
summary "No differences between the two versions." and draws nothing. A cut table says `board_showing: 3 of 11`
and `next` repeats the call with the same flags and `--limit 11`.

End to end on the PC, debug build, after merging `v02` at dab129ee4 (tokens are bytes/4):

| Run | Result | Reply | Time |
| --- | --- | --- | --- |
| RoyalBlue, unedited clone | `differences: 0`, exit 0 | | |
| RoyalBlue edit set, both documents | schematic 7 and board 11 entries, exactly the edits; 2 strips | 1,429 B, about 357 tok | 6.4 s |
| same, `--view board --limit 3` | 3 of 11 and the recovery call; the call with `--limit 11` lists all | 604 B, about 151 tok | |
| jetson 7-edit set, both documents | board 7 entries, exactly the edits; schematic 0; 1 strip | 705 B, about 176 tok | 27.1 s |
| same, `--view board --json` | | 947 B, about 237 tok | 25.4 s |
| unknown revision; unknown flag | `bad_argument` with the commit hint, exit 1; usage, exit 2 | | |

Strips opened and judged: RoyalBlue board and schematic in light and dark, jetson board in light.

The jetson copy of the critic round held sheets that Kelvin had saved without the bus alias fix (`lane/parity`,
not on `v02` at dab129ee4). On it `ax diff` listed 486 schematic differences (251 added nets, 235 changed),
cut to 50 with the recovery call: 5,072 B, about 1,268 tok. That is the loss on disk. For the table above the
sheets were restored from the index, which leaves the 7 board edits.

Tests after the merge: `cargo check --workspace --all-targets` exit 0; `cargo te vcs::diff` 23 passed, 1
ignored; `cargo te ax::` 23 passed; `cargo test -p kelvin-cli --lib` 36 passed; `cargo xtask comments`
`0 forbidden in 0 files`. The app and render suites were not run again: `crates/app` and `crates/render` did not
change.

Decisions:

- `ax diff` compares both documents of a project; one that neither version holds is left out, one that only one
  version holds is named in `<view>_one_sided` and counts as one difference.
- It draws by default, as `ax render` does: `kelvin-diff.png`, or `-schematic` and `-board` names when two
  documents are compared. A failed drawing keeps the list, adds `picture_error` and exits 1; no run on a machine
  without a GPU tested that path.
- Exit code 0 also when versions differ; `kelvin pcb diff --exit-code` stays the CI check, and
  `--format markdown` there stays the pull request comment.

## Tests on the final tree of the critic round

Run on the PC, debug profile, after the last merge of `v02` (d3e1139b6), at b256f7567:

- `cargo test -q -p kelvin-app`: `1724 passed; 4 failed; 28 ignored; finished in 476.92s`.
- `cargo test -q -p kelvin-render --lib`: `122 passed; 1 failed; 3 ignored`.
- `cargo te -q diff::`: `21 passed; 0 failed; 1 ignored` (the ignored one is the corpus self-comparison, run in
  release, above).
- `cargo xtask comments`: `0 forbidden in 0 files`.

The five failures:

- `shell::stack_tests::state_stays_small_...`: `State is 34160 bytes`. `v02` d3e1139b6 without this lane
  gives the same 34160.
- `shell::tools::sheet_draw::tests::move_carries_the_selected_symbol_alone_and_undo_puts_it_back`: also fails
  on `v02` d3e1139b6 without this lane.
- `shell::plugins::watch::tests::an_edit_reaches_the_app_within_fifty_milliseconds`: a time limit; passes on
  `v02` without this lane and on this lane when run with few tests.
- `shell::board_display_tests::the_board_draws_the_drawing_sheet_that_the_project_names_...`: its assertions
  pass; `remove_dir_all` at the end got "file in use" (os error 32). Passes alone, 3 of 3 runs.
- `headless::tests::a_picture_is_the_same_without_a_shader_cache_...`: fails on `v02` as before.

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

- No live window was used. Swipe dragging, placing a pin by click and the keys were checked through headless
  scenes and app tests only.
- The 30 ms bar covers switching between two built versions. Building a comparison takes seconds on large
  boards. The jetson bench measured 0.3 s to read, 2.3 s to compare and 1.3 s to build the scenes.
- Visual weak points: front-side ghost silkscreen shows through back-side changes in `Changes` panes, the
  schematic overview ghost is faint at fit zoom, an open pin popover can cover a neighbouring pin. A renamed
  net that exists only as a zone fill has no coloured copper.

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
- The diff and the pins are engine commands (`vcs.*`). On the default MCP surface `search` finds them and
  `query {name: vcs.compare}` returns the change list (probed on the edited RoyalBlue copy); the strip comes
  from `kelvin ax diff` in a shell.
- The compare view takes over the window and is read-only: editing keys and actions do nothing while it is
  open. Dialogs (quit, save) still show over it.
- The compare view reads the saved files for "Working copy" and says so when the document has unsaved edits.
- Below 1280 pt the Board/Schematic switch moves into the change panel; below 1080 pt "Add pin" leaves the
  header (it stays in the Pins tab and on P).
