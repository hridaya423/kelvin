# v02-ax-place: placing and routing in fewer agent calls

Branch `t3/ax-place-near-footprint-routing`, from `v02` at bbf1ce788.

## Done

- `board.place_footprint` takes `near` in place of `at`: a pad ("U2.14" or "U2:14"), a part ("U2") or [x, y] in mm
  (numbers above 10000 are read as nanometres, so `mm(x)` works too). Code: `crates/engine/src/core/pcb_place_near.rs`.
  - Scans a 0.25 mm grid (anchored at the grid origin) up to 30 mm. A spot has no courtyard overlap (footprints
    without a courtyard count by their body box), no hole in a courtyard, pads clear of other nets by the DRC
    clearance rules, inside the board outline with the copper edge clearance, outside footprint and pad keepouts.
    Zone fills are ignored (they are refilled).
  - Spots rank by the summed pad-to-pad distance to the part's pads of the same nets; among spots within 4 mm of
    extra length, one whose silkscreen misses other pads wins.
  - The side is the part's side unless `side` is given. Without `orientation`, a footprint that shares two nets with
    the part is turned by quarter turns to face them. The result is one that Place Footprint gives with the same
    position, side and orientation (tested).
  - The command output is {placed, at_mm, orientation, side}.
- `board.route` and `board.route_diff_pair` refusals: positions in mm, the blocking item by name ("pad U2.13 (net
  GND) at [..] mm", "track of net X on Y", "rule area", "the board edge"), and for `board.route` a next step: another
  layer, swapped ends or shove mode that was tried and routes; else move the part, with the nearest free point. Code:
  `crates/engine/src/core/pcb_route_why.rs`. Router behaviour is unchanged. The interactive route steps keep their old
  text.
- `board.route` `from`/`to` are anchors: the docs say "a pad name such as C50.1, or [x, y]", and pad names now work
  through `plan` and `edit` too, not only in scripts.

## Evidence (PC, 2026-12-08, MCP stdio server on a copy of demos/pic_programmer)

- Before (bbf1ce788): guessed coordinates, `do` fails with "The routing start point violates DRC.: the route stops at
  [112550000, 108500000]", nothing changes.
- After: one `do` places C50 `near:"U2.14"` at (116.75, 109.25) mm, routes C50.1-U2.14 and C50.2-U2.13, saves. DRC
  errors 0 to 0; `kicad-cli pcb drc` on the saved board: 0 violations, 0 unconnected. User KiCad files unchanged.
- Calls for the task: `open` + 1 `do`. The brief's benchmark measured 2 to 6 extra calls; no agent run was repeated
  in this lane.
- `side:"back"` variant: places and routes, but the new bottom tracks cut the GND pour off from U2.10, so DRC reports
  one unconnected item and `save` is refused. Correct DRC, not handled by placement.

## Left

- `near` is not in the server notes of `crates/ax/src/do_tool.rs` (lane ax-eff rewrote them). The line to use:
  `- board.place_footprint {footprint:"Lib:Name", near:"U2.14" (picks a free spot) or at:[x,y], reference, value,
  nets:{"1":"VCC"}, side:"front"|"back", orientation}`
- A next step for `board.route_diff_pair` is text only; no alternative is tried for pairs.
