# Finish: checks

## Closed

- Router: PNS regression logs compared with a KiCad 10 log: `cargo xtask pns-regressions` 10 of 10 strict; evidence in the ledger row.
- Router: differential pair to a target on the 45 degree diagonal of the start pad: KiCad 10.0.8 in the container (cases `diffpair_diagonal1`, `diffpair_offdiagonal1`, boards and screenshots in `docs/progress/pns-logs/diagonal/`): the head stops short at the exact diagonal and reaches the pads one millimetre beside it, as Kelvin.
- Update All Tuning Patterns, Rebuild All Generators, Rebuild Selected Generators: KiCad 10.0.8 GUI oracle (`cargo xtask generators-gui`, `docs/progress/tuning-gui/`); the numbers are in `docs/progress/generators.md`, section "GUI oracle". Residual differences are in `docs/polish-list.md` (1 nm in `last_tuning_length` on 10 vme-wren patterns; drc_skew `8dbb7323`, 86 nm; jetson `6bdc89b0` `target_delay`).

## Moved to other agents (orchestrator, 2026-11-24)

- `pcbnew` board read calls, drc-rules fixtures `geometry` and `via-count` (`matched_length.rs`), `kicad-cli pcb drc` zone-fill digit, DRC rule editor `mains1`.

## Container

- My container work is finished. No container of mine runs.
