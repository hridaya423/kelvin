# The Clipper sweep kernel

`crates/engine/src/geom/clipper` is the sweep kernel of every polygon boolean and offset in the engine. It gives the same output as KiCad's Clipper2 on every input, point by point and in the same order, with the same `z` values. It is faster than a line by line port because three parts of the sweep changed their data structure and kept their result.

## What differs from the reference sweep

| part | reference (KiCad 10.0.8) | here | file |
| --- | --- | --- | --- |
| rings after the sweep (`ProcessHorzJoins`) | `fix_outrec_pts` relabels every point of a ring on each join, and the containment test walks the whole ring | union-find ring tags, the smaller half of a split is relabelled, and the containment test reads a stripe index of the output edges | `horz_index.rs`, `build.rs` |
| active edge list order | `curr_x` of every active edge is rewritten at each scanline and the list is sorted by a pass over all edges | the list is a block list with a rank per edge; the x of an edge is computed when it is needed | `ael.rs`, `ael_blocks.rs` |
| intersections | every scanbeam builds its intersection nodes from a sort of the whole list | a pair of neighbours gets a wake up event at the scanline where its order can first invert, and a scanbeam only builds nodes from the pairs that woke | `scanbeam.rs`, `schedule.rs`, `heap4.rs` |

The reference kernel is kept as a frozen copy in `geom/clipper_oracle`. It is compiled for the tests and with the feature `kernel-oracle`, never into the shipped engine, and there is no switch between the kernels at run time.

## How equality is shown

1. `xtask kernel-diff` (build with `--features kernel-diff`) runs the oracle on the input of every boolean and offset call of every zone fill of the corpus and compares the result tree point by point, with `z`. It fails on one difference and on zero calls.
2. `geom::kernel_fuzz` holds the nine generators that found the 25 differences of the first design (lattice scale coordinates, horizontal runs, collinear overlaps, a small vertex pool, touching rings, huge coordinates up to 4e18). Each case runs both kernels through `execute_tree`, `execute`, open paths, the z callback and the offset plus union pair. A fixed seed is a unit test; `KELVIN_KERNEL_FUZZ_CASES` and `KELVIN_KERNEL_FUZZ_SEEDS` set a large run, and `xtask kernel-fuzz` does the same in the gate.
3. `geom::clipper::tests` runs the inputs that overflow the stack of the reference (`docs/deviations.md`, lane pf-fill) on a 512 KiB stack.

## Where the kinetic list can differ from the reference, and the guard

The reference inserts a new left edge by walking the list from its head and stopping at the first edge `r` for which `is_valid_ael_order(r, e)` is false. The block list finds the same place by binary search on the x of the edges. The two give the same place when the x values along the list do not decrease, for this reason.

Let `x(r)` be the x of an active edge at the current scanline and `nx` the x of the newcomer. `is_valid_ael_order(r, e)` is `nx > x(r)` when the two differ. So every edge with `x(r) < nx` answers true, and every edge with `x(r) > nx` answers false. If the x values do not decrease along the list, the edges with `x(r) < nx` are a prefix, the edges with `x(r) = nx` follow it and the edges with `x(r) > nx` end the list. The reference walk passes the whole first prefix, then walks the run of equal x with the full order function (cross products, slopes, bound flags), and stops at the first false in that run or at the first edge of the third part. `find_last_lt` returns the last edge of the first prefix, and the code then runs the same walk from there. The walk is the reference walk from a point that the reference walk also reaches, so the place is the same.

The binary search is wrong only when the x values decrease somewhere in the list. The only place in the reference that can put an edge out of x order is the skip in `insert_left_edge`: when the edge `e2` before the place has `join_with == Right`, the newcomer goes after the next edge, which can have a larger x than the newcomer. This is the case that the first design missed (25 differences in 5 million fuzz cases, none in real boards).

The guard is a scan at the start of each insertion phase, in `insert_local_minima_into_ael`:

1. If the phase has a local minimum at this scanline, the scan walks the list once and sets `non_monotone` when some x is smaller than the one before it. While `non_monotone` is set, `insert_left_and_right_edges` and `insert_left_edge` use the reference walk from the head and not the binary search.
2. Each skip over a joined edge sets `non_monotone` for the rest of the phase, in both insert functions.
3. The scan runs again at the next phase, so the flag never carries over.

Why this is complete: inside one phase the list changes only through these steps, and each keeps the x values in order while `non_monotone` is false.

- Insertion at the place found by the walk (or by the binary search, which is the same place): the edges before the place have x at most `nx`, the edge after it has x at least `nx`, so the order holds. The only exception is the skip, which sets the flag.
- Insertion of the right bound next to the left bound: both have the same bottom point and so the same x at this scanline, so the order holds.
- The loop that swaps the right bound past the neighbours `n` with `is_valid_ael_order(n, rb)` true: with an ordered list `x(n) >= x(rb)`, and the order function is true for a different x only when `x(rb) > x(n)`, so it swaps only edges of equal x, and a swap of equal x keeps the order.
- `add_local_min_poly`, `check_join_left`, `check_join_right`, `intersect_edges`, `set_wind_count_for_*`, `push_horz` and `push_top_event` change the output points, the join flags, the winding counts and the event heaps. None of them changes the order of the list.

So if the scan finds the list ordered at the start of the phase, it is ordered at each insertion of the phase until a skip sets the flag, and the flag then keeps the reference walk for the rest of the phase. The scan costs one pass over the active edges for each scanline that has a local minimum; the first design saved that pass by assuming that nothing between two phases breaks the order, which would need the same argument for the intersection, horizontal and maxima steps, and which the 25 differences already showed to be risky.

The test of the guard is the triangles `(-5,6) (8,-2) (7,-6)`, `(5,-3) (-4,6) (-4,-7)`, `(-10,12) (-13,15) (3,-2)` against the reference over every clip type, fill rule and subject or clip assignment (`geom::clipper::tests`). It fails when the flag of the skip over a joined edge is removed; the 400 case fuzz of the unit test does not, so it must not be removed in favour of the fuzz.

No input is known on which the scan of step 1 finds a list out of order: it found none in the fuzz, the corpus or the second review's generators. Its test builds such a list by hand and requires the place that the reference walk gives. It fails when the scan is removed.

## The block list

Blocks hold 64 edges. In tests and with the feature `kernel-oracle`, the lowered mode of `kernel-fuzz` holds 4, so that small inputs split and empty blocks. A model test compares the list with a `Vec` through random inserts, removals and swaps at both sizes.

## Claims that the intersection scheduling relies on

The claims hold while every input coordinate has a magnitude of at most 2^31, which covers every KiCad coordinate. A `Clipper64` that was given a larger one builds each scanbeam's nodes from a sort of the whole list, as the reference does, and schedules no events. Without that rule, intersections are missed above about 2^54 (a test holds such an input).

`schedule_pair` skips a pair of neighbours only when the order of the pair cannot invert before the scanline where the pair would be visited anyway. It uses four facts, all checked against the oracle by the gates above and by nothing else:

- a pair whose x intervals do not overlap (`max(a1.x) <= min(a2.x)`) never inverts;
- a pair that starts at one point with `dx1 >= dx2` is ordered at every scanline after it, because the rounding of `top_x` is monotone;
- if the exact difference `g` of the two lines is below `-eps` at both ends of the shared range, it stays below, with `eps = 1e-6 + 1e-11 * scale`: in the range above `abs(dx * dy) < 2^32`, so the rounding of one edge is at most 2.4e-7 and two edges at an end and two between total under 9.6e-7, below `eps`. The margin is thin and this argument does not reach past the range;
- parallel edges, and identical edges, never change order.

A wrong claim shows as a difference in the corpus run or in the fuzz; none has shown in 4,132,000 fuzz cases at each of the two modes or in `kernel-diff` over the 159 zone boards (353,211 boolean and 57,678 offset calls) with the memo off and on (2026-12-07).

## Crossing heavy unions

On a union of many large random triangles the kinetic list is slower than a sort of the whole list: 1,000 triangles take 1.69 s against 0.56 s before step C (second review, Mac). A scanbeam with equal intersection points in more than one cluster builds its nodes twice. No corpus fill is slowed in a way that shows. The corpus unions have about one crossing per vertex (jetson 251,032 vertices and 239,728 crossings, vme-wren 935,608 and 950,195); the densest have 37 per vertex at 987 vertices. Zone fills of jetson, vme-wren, `issue5093`, `issue14559` and `connect` on the PC, best of 5, boolean operations only, before step C against step C: 7.47 / 5.81 s, 7.87 / 6.28 s, 1.36 / 0.85 s, 0.58 / 0.61 s, 0.023 / 0.024 s. The worst single rows that got slower are an intersection of 137,985 vertices (41 to 59 ms) and unions of `issue14559` (8 to 13 ms).
