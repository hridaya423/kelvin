# v0.2 craft lane

Scope: section "craft" of `docs/briefs/v02-lanes.md` (spec 4.2 without split view and stackup editing). Branch `lane/craft`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/craft`, build dir `~/kelvin-build/target-craft`, scratch `~/kelvin-build/tmp-craft` (project copies in `designs/`, `run.sh <scene> <project> [args]`, scripts in `scripts/`, strips in `snap/`).

## The user's tasks (design bar, section 5)

- Moving parts: a board designer lines parts up with neighbours and the outline hundreds of times a day. Shortest path: grab, move, see the line the part will land on, release. No dialog, no align command.
- Navigating: zoom and pan are every second of work. The point under the pointer must stay put; a flick should coast and stop.
- Routing: while drawing a track, the designer needs length, width, layer, impedance and how close the copper is, without looking away from the head.
- Moving symbols: a schematic author rearranges wired symbols constantly; losing the wires on Move is the common mistake. The wires should come along.

## Done

1. Smart guides while moving footprints and board text. Edge, centre and origin alignment to nearby parts and the board outline, equal-spacing marks with a value label, magnet 2 to 6 pt, off with Shift or Cmd; KiCad's anchor snap, angle snap lines and cursor-key nudges win; grid result unchanged when no guide applies.
   - Code: `crates/app/src/canvas/guides.rs` (pure geometry, 7 tests), `crates/app/src/shell/tools/smart_guides.rs` (+ `_tests.rs`, 2 board tests on pic_programmer), `edit.rs` (`guide`).
   - Judged: `snap/r6.png`, `snap/r6-at.png`, `snap/r6-at-crop.png`.
2. Input physics. Zoom already held the pointer (wheel and pinch); pan coast existed but ignored reduced motion and survived zoom, scroll and click. Now any other input stops it, slow releases and paused releases do not coast, reduced motion lands flights at once.
   - Tests: `crates/app/src/canvas/physics_tests.rs` (4).
   - Judged: `snap/flick.png`, `snap/zoom.png`. Frame CPU while animating: flick p50 4.29 / p95 5.25 ms, zoom p50 5.72 / p95 8.76 ms (debug build).
3. Routing HUD and keep-out halos.
   - Engine: `router/router_tool/meter.rs` (read-only: length = fixed segments added minus removed on the route's net plus the live head; pair = mean and skew; copper within `max(2 x clearance, 0.6 mm)` of the head with its keep-out outline), `pcb/impedance.rs` (stackup to ported microstrip/stripline and coupled calculators at 1 GHz; names the model and reference layers, says "default stackup" when the board has none). Tests: `pcb/impedance_tests.rs` (3).
   - App: `shell/tools/route_hud.rs` (+ `_tests.rs`: board test on pic_programmer, placement test). The card sits across the heading (60 pt look-back, hysteresis) so it covers neither the track behind nor the target ahead; the first-use tool hint moves into the card instead of covering it. Halos: accent ring, stronger when closer; error colour when the head breaks clearance.
   - Judged: `snap/hud2.png`, `snap/route-frame.png`, `snap/route.png` (strip, `scripts/route.py`).
   - Numbers: meter per pointer move p50 0.035 ms, p95 0.34 ms, max 0.44 ms (159 calls, pic_programmer). Frame CPU with the HUD on or off is inside run-to-run noise at load 23 to 27 (p50 4.5 to 8.6 ms both ways).
4. Schematic rubber-band move.
   - Move (M) keeps wires attached by default through KiCad's drag (`item.drag`); M again while carrying restarts as KiCad's plain move; G unchanged; mouse drag still follows KiCad's `input.drag_is_move`. Setting "Move (M) keeps wires attached" in Preferences, Schematic Editor, Editing Options, stored in `kelvin.json` (`preferences/wires.rs`).
   - Fixed: every drag preview was rejected (`end_only: []`) since commit 8531a2c19, so neither G nor mouse drag drew anything until the click. The preview also keeps the selection dimming now.
   - Tests: `shell/tools/rubber_tests.rs` (3, pic_programmer), `preferences/wires.rs` (1). `shell/dialog_tests.rs` row numbers moved by one.
   - Judged: `snap/rubber.png` (strip, `scripts/rubber.py`), `snap/rubber-frame.png`, `snap/pref.png`.

## Decisions

- Guides: board view only (not footprint editor or schematic). Off for moves that keep connections.
- Move with Reference and Move Individually stay KiCad's plain moves.
- KiCad's drag draws a single diagonal wire when a moved pin sits on a junction or directly on another pin (`getConnectedDragItems` marks that new wire `SELECTED_BY_DRAG`, which skips `orthoLineDrag`). The port is exact, so Kelvin keeps it.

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

- Frame numbers in a release or perf build at low load: not measured.
- Schematic drag preview cost (see Measured limits) belongs to KiCad's drag, the sheet scene rebuild and the net-collision query; making it cheaper is frame-time work.
- Guides have no persistent off switch; Shift or Cmd turns them off while held.
- Smart guides are board only (not the footprint editor or the schematic).
- Flipped view: only click picking was fixed and tested. Other places that mix mirrored and board coordinates were not audited.

## Design-slop audit (2026-12-04)

Checked: guides, spacing label, routing card, halos, schematic carry, preference row, in both themes on pic_programmer and jetson.

| Finding | Action |
| --- | --- |
| Spacing label, light theme: white on accent, 3.72:1 at 11 pt (floor 4.5:1) | fixed, primary fill (`snap/jet-label-crop.png`) |
| Pair readout overflowed its card (floor: overflow) | fixed |
| Overlays faded in (motion theatre on a direct-manipulation surface) | fixed |
| Halos use a soft wide stroke (the glow reflex) | kept: the brief asks for it, it encodes the keep-out distance, and it is absent when nothing is near or the clearance is under one point |
| Card repeats the router mode that the status bar shows | kept: it is the existing first-use hint, moved so that it does not cover the track |

Other contrast, measured: card muted text 5.43:1 light and 6.33:1 dark, dark spacing label 10.3:1, guide lines on ground 3.53:1 light and 11.3:1 dark (non-text, floor 3:1).

## Frame time

- jetson, guides: solve p50 0.35 ms, p95 0.52 ms, max 0.69 ms per pointer move (debug, load 24 to 33). Preparation once per move: 66 to 92 ms. In the same moves KiCad's courtyard shades took p50 0.9 ms, p95 18 ms and the move ratsnest p50 1.8 ms, p95 14 ms.
- pic_programmer, frame CPU while animating: flipped move p50 6.0 ms, p95 6.7 ms; dark routing p50 6.8 ms, p95 18 ms (load about 30).
- Not measured: release or perf profile, and a run at low load. The machine stayed between load 14 and 54.

## Measured limits

- The schematic drag preview is KiCad-drag work per grid step (engine apply, full sheet scene rebuild, net-collision query). Debug build on pic_programmer at load 28 to 54: apply p50 120 ms, scene p50 309 ms, collision p50 140 ms. At load 28 to 42 the whole frame was p50 11 ms (steps without a grid change) and p95 219 ms. Before the fix the preview did nothing, so this cost is now visible.

## Tests that fail on this Mac and not because of this lane

Full `kelvin-app` binary run after merging v02: 1620 passed, 47 failed, 18 ignored. Each failure is a fixed `D:/kelvin` path (`shell::checks`) or a name in the earlier Mac failure lists under `~/kelvin-build/*failed*.txt`. Examples:

- `shell::tools::route::action_tests::the_nine_router_actions_have_the_keys_of_kicad` and `preferences::eeschema_tests::the_fast_grid_labels_...`: macOS key symbols against "Alt+...".
- `shell::checks::run::*`, `shell::checks::inspect::*`: fixed `D:/kelvin` paths.
