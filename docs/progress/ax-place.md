# ax-place: placing and routing in fewer agent calls

Branch `t3/ax-place-near-footprint-routing`.

## Done

### board.autoroute pairs:true (Kelvin's own router, not a KiCad port)

- Code: `crates/engine/src/core/pcb_route_couple.rs`, with `Bias` in `pcb_route_field.rs`.
- A pair is first tried leg by leg as one fat track. Else each net is routed alone, on a 25 um field, pulled beside
  its partner's copper. The two connections of a leg are routed together: when the second finds no room, the first
  is ripped up and routed again with the reported neck kept free. Up to 8 orders (leader net, leg order, via cost);
  the first with 65 % coupled share wins, else the best.
- The shorter net then gets a meander from the ported tuner. Skew limit: `skew` arg (nm), else the board's skew
  rule, else 150000.
- Output `pairs[]`: pair, length_nm, skew_nm, skew_limit_nm, vias, coupled_share (and skew_unmet).
- `board.autoroute` (with or without pairs) fills the filled zones again when it adds copper. Without that the
  new copper breaks clearance against the old fills and `save` is refused. The app's background autoroute
  (`merge_autorouted`) does not refill.
- Call sheet (`crates/ax/src/do_tool.rs`) shows the pair form.

### board.place_footprint near:

- `near` in place of `at`: a pad ("U2.14" or "U2:14"), a part ("U2") or [x, y] in mm (numbers above 10000 are read
  as nanometres). Code: `crates/engine/src/core/pcb_place_near.rs`.
- Scans a 0.25 mm grid up to 30 mm. A spot has no courtyard overlap, no hole in a courtyard, pads clear of other
  nets by the DRC clearance rules, inside the board outline, outside keepouts. Zone fills are ignored.
- Spots rank by the summed pad-to-pad distance to the part's pads of the same nets; within 4 mm of extra length,
  one whose silkscreen misses other pads wins. The side is the part's side unless `side` is given.
- Without `orientation`, the footprint is turned by quarter turns. The pad on the anchor pad's net faces the anchor
  (no other pad is nearer to it), then the summed distance decides.

### Refusals and arguments

- `board.route` and `board.route_diff_pair` refusals give mm, the blocking item by name and, for `board.route`, a next
  step that was tried (`pcb_route_why.rs`). `board.route` from/to are anchors ("C50.1" or [x, y]).
- `board.add_via` takes `net` on a point with no copper; the via is then free, so it keeps the net. A track, pad,
  graphic or single zone with another net still refuses.
- A via DRC refusal names the item, its net and layer, the distance, the clearance and the shortfall in mm
  (`pcb_via_drc.rs`; the check itself is unchanged).

## Evidence

Bench task 6, PC, 2026-12-08, release build, MCP stdio server, one `do` with
`board.autoroute {nets:['/D+','/D-'], pairs:true}` and `save: true`:

- 4 of 4 connections, engine time 2.2 s (the whole call was 3.2 s in the run before the zone refill was added).
- /D+ 18.204 mm, /D- 18.155 mm, difference 0.050 mm; coupled share 0.84; 3 vias per net.
- `cargo xtask bench-ax check 6`: pass (all 7 checks).
- `kicad-cli pcb drc` on the saved board: 0 unconnected; 94 `lib_footprint_issues` warnings, the same 94 that the
  untouched demo gives with the private KiCad settings. User KiCad files unchanged.
- Before (0.2.0, the orchestrator's measurement): 18 s, 4 of 5 connections, 8.16 and 17.74 mm, 9 DRC errors.
- The same call in an unoptimised build takes about 16 s.

Second board (test `a_pair_that_splits_around_back_side_pads_is_routed_coupled_and_tuned`): pads on F.Cu, then two
back-side pads 3 mm apart, then unequal F.Cu ends. 4 of 4 connections, skew within 0.15 mm, coupled share at least
0.5, no two tracks of the pair closer than 0.1 mm on one layer.

Near placement, MCP server on a copy of demos/pic_programmer: one `do` places C50 near U2.14, routes both pads and
saves; `kicad-cli pcb drc` 0 violations, 0 unconnected.

Orientation bug, reproduced on pic_programmer with `side:"back"`: without the fix the supply pad of C50 was 4.15 mm
from U2.14 and the ground pad 2.65 mm; with it 1.95 and 2.17 mm.

Tests added since rule 41, each seen to fail with its code broken:

| Broken | Test that failed |
| --- | --- |
| no neck feedback in the pair router | StickHub pair: 3 of 4 connections |
| no zone refill | StickHub pair: zones not filled again |
| tuner measures arcs as chords | split-pair board: skew over the limit |
| `faces` always true | capacitor orientation |
| `net` ignored on a bare point | add_via |
| shortfall left out of the refusal | add_via |

## Does not work / limits

- The pair mode is a search, not a proof: a pair whose two nets cannot be placed by ripping up one leg at a time is
  reported in `passes[0].pairs` with the reason and falls back to single routes.
- The neck feedback only works when the search reports a neck. A path that the router cannot lay gives none, and
  that order is dropped.
- The bench's agent run of task 6 was not repeated in this lane (ax-eff measures it).
- A next step for `board.route_diff_pair` is text only; no alternative is tried for pairs.
- `near` with `side:"back"` can cut a pour off from a pad; DRC reports it and `save` is refused.
