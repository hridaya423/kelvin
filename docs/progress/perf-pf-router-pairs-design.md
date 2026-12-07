# Design note: pairs by centreline (for `board.autoroute`, `pairs: true`)

Status: proposed, no code. Owner: lane pf-router.

## The cases

| case | geometry | today |
| --- | --- | --- |
| jetson `CAM0.CSI2_D0±`, `D1±` | 66 to 69 mm, from B.Cu connector pads (0.5 mm pitch) to F.Cu module pads | as singles all four fail (walkaround 0.9 to 1.4 M, shove 0.4 to 3.1 M collision pairs each); with `pairs: true` 10 to 13 of 46 waypoint plans are tried and none reaches the end |
| StickHub `D±` at U1 | QFN at 135 degrees, 0.5 mm diagonal pad pitch, a GND pad of D23 in front, a free band of 17.9 µm on F.Cu | no plan routes it; the designer dropped a via pair before the corridor |

Both fail for the same reason: the waypoint generator asks KiCad's `DiffPairPlacer` to solve the escape, the long run and the layer change in one coupled head, and the placer takes its gateways from the pad geometry and never searches layers or via positions.

## The split

1. **Escape**, once for each end. Candidates, in a fixed order: (a) straight stubs from the two pads to a pair of points at the pair pitch, (b) a via pair: two free via sites at least `via diameter + clearance` apart, mirrored on the pair axis, then staggered along it. Every stub and via is checked with `segment_free` and `via_free` for its own net. An end gives at most 4 candidates, each with its layer and its midpoint.
2. **Centreline**: one single-track route between two escape midpoints with width `2 * width + gap` and the larger of the two clearances, with the existing walkaround router on each signal layer (the layer order of the single-net hops). The two nets of the pair are not obstacles to it.
3. **Offset**: the centreline becomes the P and N polylines at `(width + gap) / 2`, with 45 degree mitres. Every segment is checked for its own net against the world. A violation marks that stretch and the centreline is searched again with a keepout there, at most 3 times.
4. **Join and match**: the offset lines are joined to the escape ends. The length difference from the corners and the escapes is measured; over the pair's skew limit, a trombone is added on the shorter line at the end with room, else the candidate is dropped.

The port stays as it is: `DiffPairPlacer` is not changed. The new code is Kelvin's own layer in `core/`, replaces the waypoint plans of `pcb_route_pairs.rs` (about 300 lines go), and stays behind `pairs: true` until a run adds 0 DRC violations and routes the four CSI nets.

## What it must prove

- `route-bench --set jetson` and `--set pairs` with `--pairs`: the four CSI nets and both StickHub legs routed, DRC added 0 (including `diff_pair_gap_out_of_range`, `diff_pair_uncoupled_length_too_long`, `skew_out_of_range` where the project has rules), the same result on every run.
- Cost: a successful pair under 400 k collision pairs (two single routes); a failing one is bounded by the candidates (4 x 4 x signal layers).

## Where it can fail

- U1: step 2 does not help the 17.9 µm band. Only escape (b), a via pair before the corridor, does. If no mirrored or staggered site pair exists, the leg stays unrouted.
- The offset of a short centreline segment between two corners can invert; such candidates are dropped, not repaired.
- A wide virtual track cannot pass where the pair could pass uncoupled (neck-downs). The result is a failure, not a violation.
