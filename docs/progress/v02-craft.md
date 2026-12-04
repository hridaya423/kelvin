# v0.2 craft lane

Scope: section "craft" of `docs/briefs/v02-lanes.md` (spec 4.2 without split view and stackup editing). Branch `lane/craft`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/craft`, build dir `~/kelvin-build/target-craft`, scratch `~/kelvin-build/tmp-craft` (project copies in `designs/`, `run.sh <scene> <project> [args]`, scripts in `scripts/`, strips in `snap/`).

## The user's tasks (design bar, section 5)

- Moving parts: a board designer lines parts up with neighbours and the outline hundreds of times a day. Shortest path: grab, move, see the line the part will land on, release. No dialog, no align command.
- Navigating: zoom and pan are every second of work. The point under the pointer must stay put; a flick should coast and stop.
- Routing: while drawing a track, the designer needs length, width, layer, impedance and how close the copper is, without looking away from the head.
- Moving symbols: a schematic author rearranges wired symbols constantly; losing the wires on Move is the common mistake. The wires should come along.

## Done

1. Smart guides while moving footprints and board text. Edge, centre and origin alignment to nearby parts and the board outline, equal-spacing marks with a value label, magnet 2 to 6 pt, off with Shift or Cmd; KiCad's anchor snap, angle snap lines and cursor-key nudges win; grid result unchanged when no guide applies.
   - Code: `crates/app/src/canvas/guides.rs` (pure geometry, 9 tests), `crates/app/src/shell/tools/smart_guides.rs` (+ `_tests.rs`, 7 board tests on pic_programmer), `edit.rs` (`guide`).
   - Judged: `snap/r6.png`, `snap/r6-at.png`, `snap/r6-at-crop.png`.
2. Input physics. Zoom already held the pointer (wheel and pinch); pan coast existed but ignored reduced motion and survived zoom, scroll and click. Now any other input stops it, slow releases and paused releases do not coast, reduced motion lands flights at once.
   - Tests: `crates/app/src/canvas/physics_tests.rs` (4).
   - Judged: `snap/flick.png`, `snap/zoom.png`. Frame CPU while animating: flick p50 4.29 / p95 5.25 ms, zoom p50 5.72 / p95 8.76 ms (debug build).
3. Routing HUD and keep-out halos.
   - Engine: `router/router_tool/meter.rs` (read-only: length = fixed segments added minus removed on the route's net plus the live head; pair = mean and skew; copper within `max(2 x clearance, 0.6 mm)` of the head with its keep-out outline), `pcb/impedance.rs` (stackup to ported microstrip/stripline and coupled calculators at 1 GHz; names the model and reference layers, says "default stackup" when the board has none). Tests: `pcb/impedance_tests.rs` (5).
   - App: `shell/tools/route_hud.rs` (+ `_tests.rs`: board test on pic_programmer, placement test). The card's place is chosen by `route_hud/place.rs` (see the critic round); the first-use tool hint moves into the card instead of covering it. Halos: accent ring, stronger when closer; error colour when the head breaks clearance.
   - Judged: `snap/hud2.png`, `snap/route-frame.png`, `snap/route.png` (strip, `scripts/route.py`).
   - Numbers: meter per pointer move p50 0.035 ms, p95 0.34 ms, max 0.44 ms (159 calls, pic_programmer). Frame CPU with the HUD on or off is inside run-to-run noise at load 23 to 27 (p50 4.5 to 8.6 ms both ways).
4. Schematic rubber-band move.
   - Move (M) keeps wires attached by default through KiCad's drag (`item.drag`); M again while carrying restarts as KiCad's plain move; G unchanged; mouse drag still follows KiCad's `input.drag_is_move`. Setting "Move (M) keeps wires attached" in Preferences, Schematic Editor, Editing Options, stored in `kelvin.json` (`preferences/wires.rs`).
   - Fixed: every drag preview was rejected (`end_only: []`) since commit 8531a2c19, so neither G nor mouse drag drew anything until the click. The preview also keeps the selection dimming now.
   - Tests: `shell/tools/rubber_tests.rs` (3, pic_programmer), `preferences/wires.rs` (1). `shell/dialog_tests.rs` row numbers moved by one.
   - Judged: `snap/rubber.png` (strip, `scripts/rubber.py`), `snap/rubber-frame.png`, `snap/pref.png`.

## Critic round (2026-12-04, `~/kelvin-build/critic/craft.md`)

Commits d8eb0a2a9..9ddcbc395. Evidence under `~/kelvin-build/tmp-craft/fix/`.

| # | Finding | Outcome | Proof |
| --- | --- | --- | --- |
| 1 | Card trails the head and slides when it changes side | Fixed. The card is pinned with instant transitions and fixed row heights; `route_hud/place.rs` picks a place that never covers the cursor, the head track, the vias or a floating panel, and keeps off the next target pads. Pads passing under a held card do not move it (they only weigh in when a new place is picked) | `scripts/route.json` trace: critic's trace 234 card rect changes, 419 running card tracks, 267 animating frames; now 48 changes, 0 running card tracks (`route.jsonl`). Side switches in that script: 7 before the held-card change, 1 after, forced by the track (`route-dbg.jsonl`). `route-strip.png`; `route_hud/place_tests.rs` (6) |
| 2 | Card hides under the floating panels | Fixed: panel rects are obstacles | `critic/panel.json` at 760x560: `panel.png`; test `a_floating_panel_is_never_covered_even_in_a_small_window` |
| 3 | Rubber-band move 8x the plain move at p95 | Fixed, M keeps wires by default | numbers below; `rubber-light.png`, `rubber-dark.png` |
| 4 | Pair length and skew count only this route | Fixed: each net's whole length (its copper, plus the route, minus what the router removes), skew = P - N with the longer net named; the width and gap are labelled | `pair.png`, `pair-crop.png`; `route_hud_tests.rs` (3, one continues a pair from its own stubs) |
| 5 | Crossing and lasso zone selection broken on a flipped board | Fixed, and every other mix of screen and board coordinates (list below) | `a_crossing_box_or_lasso_off_centre_takes_a_zone_on_a_flipped_board_as_it_does_unflipped` fails without the mirroring (`zone-before.log`: left (false, false, false), right (true, true, false)) and passes with it |
| 6 | Guides vanish on dense copper and share the crosshair's colour | Fixed: theme tokens `guide` / `guide_ink` (magenta), a ground-colour casing under each line, filled equal-gap bands | `jet-light.png`, `jet-dark.png` (+ `-crop`), `r6-light.png`, `r6-dark-crop.png`; contrast guide/ground 4.86 light, 7.66 dark, label 5.11 and 7.5 (`theme/tests.rs`) |
| s | Flicker from the 32-nearest cut | Fixed: the cut is gone (`NEARBY_POINTS` stays) | test `an_aligned_part_stays_a_candidate_however_many_closer_parts_crowd_the_move` |
| s | Stale targets after a flip or layer toggle mid-move | Fixed: the cache key holds revision, shown layers, footprint visibility and flip | test `flipping_the_view_or_hiding_a_layer_in_a_move_makes_new_targets` |
| s | Magnet pulls parts into courtyard overlap | Fixed: an offer that makes two same-side courtyards touch is rejected | `guides.rs` test and `a_swept_part_never_gains_a_courtyard_clash_from_the_magnet` (KiCad's courtyard conflicts) |
| s | Back-side parts and guides | Other-side parts offer centre alignment only, and only while the moving part lies over them; they never block | test `a_part_of_the_other_side_is_a_target_only_where_it_lies_under_the_move` |
| s | Impedance assumes a plane; off-centre striplines | Fixed: a reference layer needs a netted zone over the head, else the card says "No plane under the head" or "plane assumed"; off-centre striplines use both distances | `pcb/impedance_tests.rs` |
| rule | `route.rs`, `edit.rs`, `board.rs` over 1,000 lines | Split: `route/scenes.rs`, `route/settings_tests.rs`, `edit/wired.rs`, `edit/tests.rs`, `board/areas.rs` (842, 919, 897 lines) | `xtask comments` 0 forbidden |

### Rubber-band move cost

Perf build, pic_programmer, frames 450 ms to end, `cpu_ms` per frame. `scripts/rubber.json` (M, wires follow) against `critic/rubber-plain.json` (M M). Load 16 to 20.

| Run | Wires follow p50 / p95 | Plain p50 / p95 | p95 ratio |
| --- | --- | --- | --- |
| critic, before | 4.3 / 56.4, 55.6 | 4.1 / 6.7, 6.6 | 8.4x |
| after, short script, 2 runs | 3.08 / 5.81, 3.58 / 7.06 | 3.52 / 5.43, 3.12 / 4.57 | 1.07x, 1.54x |
| after, 20 s drag (`rubber-long.json`), 3 runs | 5.14 / 12.80, 4.39 / 8.87, 4.20 / 7.42 | 4.70 / 9.69, 4.42 / 6.64, 3.33 / 4.57 | 1.32x, 1.34x, 1.62x |

Where the time went (`sample`, old code): a full KiCad drag commit with cleanup and teardrops per grid step, a full sheet scene rebuild, and a net-collision query that rebuilt the connectivity graph. Now:

- The preview is KiCad's motion frame (`sch_drag/frame.rs`): move, preview junctions, collision markers. The cleanup runs only at the drop, as in `sch_move_tool.cpp`.
- The collision monitor and its graph are built once per drag.
- Only items that changed are repainted into the standing scene (`render/src/sch/patch.rs`; test `every_item_that_a_drag_does_not_repaint_paints_as_it_did_before`).
- The bounding boxes of unmoved items are kept for the drag. Before this the 20 s drag ran 2.1x to 2.7x at p95: KiCad's overlap search laid out every symbol's text on every step.

### jetson guides

Perf, `critic/jet.json` (guides) against `critic/jet-shift.json` (Shift held, no guides), frames from 900 ms, two runs: p95 5.52 and 5.41 ms against 4.68 and 5.10 ms.

### Flipped board: places that mixed mirrored and board coordinates (all fixed)

Crossing box and lasso zone selection (`board/areas.rs`), selection cells (`board.rs` `cell_at`, `select.rs`), violation marker hit (`tools/mod.rs`), zoom to marker (`checks/run.rs`), Add Corner (`edit_keys`), Pick Point value (`pick.rs`), drill origin, Copy with reference, start placing a footprint, meander snap, break track target, design block placement and ghost, microwave line, courtyard hull (`bounding_boxes.rs`), grid origin, paste, point editor handles, constraint, hit, move and outline, ruler values.

Checked and correct: other area items, `gather_under`, item pick positions, move offsets, smart guides, courtyard shades, inline drag, route cursor and overlay, drawing tools, net under cursor, status bar, hover probe, delete, local ratsnest, tuning, pad tool, cursor, pan and centre.

## Decisions

- Guides: board view only (not footprint editor or schematic). Off for moves that keep connections.
- Move with Reference and Move Individually stay KiCad's plain moves.
- KiCad's drag draws a single diagonal wire when a moved pin sits on a junction or directly on another pin (`getConnectedDragItems` marks that new wire `SELECTED_BY_DRAG`, which skips `orthoLineDrag`). The port is exact, so Kelvin keeps it.
- Guide colour is its own token (magenta), apart from KiCad's snap lines (accent) and crosshair (ink).
- Other-side parts: centre alignment only, only when the moving part lies over them.
- The magnet never makes two same-side courtyards touch.
- The routing meter's lengths exclude via height and pad-to-die length.
- The drag preview shows KiCad's motion frame: no cleanup until the drop.

## Fresh-eyes pass (2026-12-04)

Fixed:

- Guide labels, guide lines, halos and the routing card faded in and out (the UI kit's default for a new element), so a spacing value was unreadable while dragging. All land at once now.
- Preparing guides on jetson stitched the whole board outline. It walks the Edge.Cuts shapes now; a test checks the targets against the stitched outline. Debug build, load 27 to 54: 66 to 92 ms at the start of a move, of which footprint bodies are 7 to 20 ms and the walk over 330,000 footprint lines is the rest.
- Pre-existing, found while rendering the flipped view: on a flipped board a click compared mirrored pointer coordinates with unmirrored board geometry, so parts could not be clicked (78 of 272 sampled clicks on pic_programmer differed from the unflipped view). `board.rs` `gather_under`; test `a_click_on_a_flipped_board_finds_what_the_same_click_finds_unflipped`.
- The differential pair readout overflowed the card; skew and impedance share a line now.
- A pair ringed its own partner net.
- Halos at far zoom were blobs; they hide once the clearance is under one point (violations still show).

Judged: `snap/jet-light.png`, `snap/jet-dark.png` (dense board, guides, equal spacing), `snap/text.png`, `snap/edge.png` (board outline), `snap/r6-flip.png`, `snap/keys.png` (keyboard-only move), `snap/route-dark.png`, `snap/route-far.png`, `snap/route-near.png`, `snap/route-pair-light.png`, `snap/route-highlight-dark.png`, `snap/rubber-dark.png`. Reduced motion: the overlays have no motion left; pan coast and flights are covered by `canvas/physics_tests.rs`.

The dark, flipped and re-zoomed renders used a temporary environment hook in `shell/tools/mod.rs` that is not committed; `craft-guides`, `craft-rubber` and `route-pair` render light and unflipped as committed.

## Remaining

- Pre-existing, found in this round, not fixed (router, outside the lane): `route.fix` in the middle of a differential pair commits the leg and `commit_route` drops the engine's route tool (`core/mod.rs`), but the app still shows routing, so the next pointer move does nothing until the pair is restarted.
- Guides have no persistent off switch; Shift or Cmd turns them off while held.
- Smart guides are board only (not the footprint editor or the schematic).
- Files that were over 1,000 lines before the lane stay so (`shell/mod.rs`, `dialog_tests.rs`, `tools/mod.rs`, `point_edit.rs`, `select.rs`, engine `design.rs` and `core/mod.rs`, render `scene.rs`).
- The dark and jetson renders use temporary environment hooks (`preferences/appearance.rs` `at_start`, `tools/mod.rs` `guides_scene`) that are not committed.

## Design-slop audit (2026-12-04)

Checked: guides, spacing label, routing card, halos, schematic carry, preference row, in both themes on pic_programmer and jetson.

| Finding | Action |
| --- | --- |
| Spacing label, light theme: white on accent, 3.72:1 at 11 pt (floor 4.5:1) | fixed; the guide tokens replaced it in the critic round |
| Pair readout overflowed its card (floor: overflow) | fixed |
| Overlays faded in (motion theatre on a direct-manipulation surface) | fixed |
| Halos use a soft wide stroke (the glow reflex) | kept: the brief asks for it, it encodes the keep-out distance, and it is absent when nothing is near or the clearance is under one point |
| Card repeats the router mode that the status bar shows | kept: it is the existing first-use hint, moved so that it does not cover the track |

Other contrast, measured: card muted text 5.43:1 light and 6.33:1 dark. Guide contrast: see finding 6.

## Frame time, other

- jetson guides solve (debug, before the critic round): p50 0.35 ms, p95 0.52 ms per pointer move; preparation once per move 66 to 92 ms in debug.
- Routing meter per pointer move: p50 0.035 ms, p95 0.34 ms.

## Tests that fail on this Mac and not because of this lane

Full `kelvin-app` binary run after the critic round: 1633 passed, 47 failed, 18 ignored; the failing names are the same 47 as in the run after merging v02. The 40 `shell::checks` tests pass when their fixture paths point at `~/kelvin-ref` (temporary, not committed). Engine `router_tool`, `impedance`, `sch_drag`: 31 passed. Each failure is a fixed `D:/kelvin` path (`shell::checks`) or a name in the earlier Mac failure lists under `~/kelvin-build/*failed*.txt`. Examples:

- `shell::tools::route::action_tests::the_nine_router_actions_have_the_keys_of_kicad` and `preferences::eeschema_tests::the_fast_grid_labels_...`: macOS key symbols against "Alt+...".
- `shell::checks::run::*`, `shell::checks::inspect::*`: fixed `D:/kelvin` paths.
