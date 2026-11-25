# Finish: checks

## Closed

- Router: PNS regression logs compared with a KiCad 10 log: `cargo xtask pns-regressions` 10 of 10 strict; evidence in the ledger row.
- Router: differential pair to a target on the 45 degree diagonal of the start pad: KiCad 10.0.8 in the container (cases `diffpair_diagonal1`, `diffpair_offdiagonal1`, boards and screenshots in `docs/progress/pns-logs/diagonal/`): the head stops short at the exact diagonal and reaches the pads one millimetre beside it, as Kelvin.
- Update All Tuning Patterns, Rebuild All Generators, Rebuild Selected Generators: KiCad 10.0.8 GUI oracle (`cargo xtask generators-gui`, `docs/progress/tuning-gui/`); 2026-11-25: all 12 boards equal on every generator and track (drc_skew 3 of 3, jetson 167 of 167, vme-wren qa and demos 89 of 89, the others as before). Causes: drc_skew was the order of the obstacles in `find_lines_from_via` (KiCad walks heap addresses; Kelvin now visits arcs first, `docs/deviations.md`); the 1 nm of the vme-wren patterns and the jetson `target_delay` were an artefact of the gate (the oracle file was read with KiCad's cut of mm times 1e6 to an integer). Numbers: `docs/progress/generators.md`.
- `kicad-cli pcb drc` zone-fill digit: `cargo xtask cli-jobs-compare "pcb drc" openair-max` 8 cases, 2 equal, 6 equal apart from the violation order, 0 different (the last digit of a zone point is equal; the lane board fixed the cause on 2026-11-23). `pcbnew-compare` on issue12831: `edit.zone_fill.digest` was equal in the fill; the digest differed in random v4 UUIDs of footprint properties that the source file lacks, which both sides generate at load; the digest of `xtask/fixtures/pcbnew/calls.py` skips them now. 63,043 of 63,045 calls equal; the two others are one crash at `pad2.mut.clone.bad.angle` that the oracle and Kelvin both show (exit code 1 on both sides).

## Moved to other agents (orchestrator, 2026-11-24)

- `pcbnew` board read calls, drc-rules fixtures `geometry` and `via-count` (`matched_length.rs`), DRC rule editor `mains1`.

## Container

- My container work is finished. No container of mine runs.
