# pf-route2: the second autorouter lane

Branch `t3/pf-route2`, from `2a2a1f179` (pf-router's head).

## Done

- Plan step 3, the reader: `core/pcb_route_spec.rs` (`Spec`, `NetSpec`, `Window`, `Sizes`), commit `fc6d8917e` and the fixes after it.
- Plan step 6: `core/pcb_route_tune.rs` (`Tuned`, `measure`, `tune`). `measure` runs the same code as the DRC `length` test (`pcb/drc/matched_length.rs`: `length_records`, `connection`, `matched_rules`).
- App half of plan step 11: neck markers and rows from `failed[].neck`, the tick "May move existing tracks" with "Route again" (`"shove": true`).
- Autoroute off the frame: this branch's base already does it (pf-router: `autoroute_input` on its own thread, progress card, Esc and close button cancel, result taken only while the engine `Stamp` holds, stopped by `forget_work_beside_the_frame`). `autoroute_continue`, which pf-ux reported, exists on `v02` only. Added the two tests that were missing: an edit during the run drops the result; leaving the project stops the run.

## The user's task in the app

Who: a designer who ran the autorouter and got failures. How often: several times a day while routing. Shortest path: read which nets failed and why, see on the board where it is too narrow, then either route those by hand (the router already waits at the first one) or tick "May move existing tracks" and press "Route again". The tick is on the result card, not a setting: moving the user's tracks is asked for each time and is off for a new run.

## Gate numbers

Mac, debug build, `lane-cargo pf-route2 test -p kelvin-engine --lib`:

| set | result |
| --- | --- |
| `core::pcb_route_spec` | 10 / 10 |
| `core::pcb_route_tune` | 7 / 7 |
| `pcb::drc` (includes the matched length tests) | 225 / 225 |
| `from_to_paths_follow_kicad` | 1 / 1 |

Corpus boards: vme-wren, jetson, stickhub, pic_programmer, issue18045, skew_within_diff_pairs_drc, length_calculations, via_off_center, issue22536, and eight qa boards with length, skew and pair rules.

- Cache, cached answer equal to an uncached one: vme-wren 5,328 questions in 2,082 rule engine runs, jetson 6,384 in 2,632, stickhub 72 in 10, fixture 8,640 in 618.
- Planned `fromTo` paths on vme-wren with the tracks removed name the same rules as the DRC on the routed board: 73 DDR4 nets, 69 with a length window.
- `measure` equals the DRC on 54 windows of five boards (a window of zero width passes, 10 um to either side fails), 12 of them the two `fromTo` windows of vme-wren command nets.
- `tune`: 12 mm two-pad net to 29.930 mm (window 29.5 to 30.5); a three-pad fly-by net with two `fromTo` windows to 18.000 and 22.000 mm; pic_programmer `/VPP{slash}MCLR` 242.687 to 251.187 mm in 2.3 to 5.9 s, DRC after a zone refill equal to before.

PC (drive C), 2026-12-08:

- `drc-compare` on every corpus board with a `length` or `skew` rule, plus jetson (10 boards): each equal to KiCad, and each report byte-identical (date line removed) to v02's `xtask.exe` of 12-08 09:19. vme-wren (`length_out_of_range` 34 / 34), jetson, via_off_center, skew_group_matched_drc (skew 5 / 5), issue22536, skew_within_diff_pairs_drc (2 / 2), time_calculations, length_calculations, drc_skew, issue18045 (3 / 3). No corpus rule file has a `via_count` constraint.
- `xtask comments`: 0 forbidden.
- `cargo test -p kelvin-app -- autoroute frame_touch` on `46ec8e85e`: 15 / 16. The failure is `a_real_run_that_fails_...`, which expects `board.autoroute_selected`'s result; pf-router's `3b50c8867` fixes it.
- Frames during a run: `frames_run_under_16_ms_and_esc_stops_while_an_autoroute_routes_beside_them` passes.
- The same tests on the head (`b66b3eef2`, code of `93da65ddc`): 15 / 16 with the same one failure; `xtask comments` 0 forbidden.

Snapshots judged (`D:/kelvin/snaps/pf-route2/`, `--scale 1 --size 1440x900`; the 2x default draws a blank canvas on that PC, also in scenes of other lanes): `route-autoroute-failed.png`, `route-autoroute-running.png`, of `46ec8e85e` and again of the head. Faults found and corrected: "Route again" ran past the card edge (own line, before `46ec8e85e`); net names in the sans face, an unbounded list, and "48 µm short at GND" reading as a short circuit (`93da65ddc`). Left: the neck ring and the router's anchor dots are close in colour.

## Merge notes

`crates/engine/src/core/mod.rs` conflicts with `t3/perf-router-bench-speed-quality` at the `mod` lines: keep all of `pcb_route_limits`, `pcb_route_spec`, `pcb_route_tune`.

## Remaining

- Lane closed. pf-router merges this branch and the third router critic reviews the whole.
- `spec` is not shown in the app before a run: plan step 11 asks for it, this lane's brief did not, and `board.autoroute` has no `spec` output until pf-router wires step 3.
- A neck marker stays until the card closes, also after the user routes that connection by hand.

## For pf-router

The interface changes decided on 2026-12-08 (`perf-pf-router.md`, "Changes decided 2026-12-08") are applied:

- `NetSpec.length: Vec<Window>`, one per rule, in file order. `NetSpec.skew: Option<Skew { window, within_pair }>`. `via_count_max` is the smallest maximum. `json` prints `"length": [..]` and `"skew": {.., "within_pair"}`.
- `measure(board, file, project, net, window)`; `None` when the net has no copper or the rule matches none of it.
- `tune(board, inputs, laid, net, windows)`. `Reached.length` is the length of `windows[0]`. `Short.length` and `Long.length` are the length of the rule that the reason names. An empty `windows` and a rule that matches no laid copper are errors.

Still true:

1. `length` and `skew` rules in the time domain give no window.
2. `sizes` follows an area rule that sets only a minimum: a rule with a geometry condition that sets `min` and no `opt` lowers the width or via there (vme-wren under the FPGA: via 0.4 / 0.2 mm).
3. `tune` gets no board path: it takes the rules path from `RouterInputs` and gives it the `.kicad_pcb` extension.
4. Files touched beside the new ones: `core/pcb_route.rs` (two accessors on `RouterInputs`), `pcb/drc/matched_length.rs` (shared measurement, behaviour unchanged), `pcb/connectivity/from_to_cache.rs` and `pcb/expr/mod.rs` (planned `fromTo` paths for nets without copper).
5. The new modules warn as dead code until `pcb_route_auto.rs` calls them.

## Attack first

- Planned `fromTo` paths (`FromToCache::take_nets_as_routed`): a net without copper is treated as if all its pads were joined. Compare with the DRC on a routed copy of a board with branches.
- `sizes` cache key near an area edge, and rules that read `x` / `y`.
- `tune`: the greedy meander loop gives up where KiCad's user would pick another stretch; `Short` is then a false negative.
- `tune`'s violation check covers placement codes only, with zones hidden, on the tracks within 10 mm of the new copper. It does not see a meander that cuts another net's zone in two: `pcb_route_verify` must run on tuned copper.
- `tune` with several windows meets them one after another and never takes back a meander: a later window can come out `Short` where another order would fit.
- `tune` time on a large board: each try measures the net and runs the DRC. Measured only on pic_programmer.
