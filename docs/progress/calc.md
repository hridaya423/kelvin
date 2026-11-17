# Stream calc: PCB Calculator port

Branch: `t3/pcb-calculator-port`. Code: `crates/engine/src/calc/`, one file per calculator.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-calc cargo test -j 4 -p kelvin-engine`, one cargo process at a time.

## Findings

- KiCad 10.0.8 has no tests for the PCB Calculator under `qa/`. Every test here comes from an independent source or a hand derivation, and its name states the source.
- The microstrip, stripline, coupled microstrip and coupled stripline math lives in `common/transline_calculations/`, not in `pcb_calculator/transline/`. Coax, coplanar, rectangular waveguide and twisted pair live in `pcb_calculator/transline/`.
- `pcb_calculator/transline/coax.cpp` uses `MUR_PRM` (insulator permeability) where the cutoff formulas need the inner diameter. The port keeps this behaviour.

## Public API convention

Each transmission line file has `XInput` (SI units, units in field names), `XOutput` (with `statuses`), `analyse(&XInput) -> XOutput` and `synthesize(&XInput[, target]) -> Synthesis<XOutput>`. `Synthesis.converged` is KiCad's return value; `result` holds what KiCad's panel shows even when the solver did not converge.

## Deviations from KiCad

- `COUPLED_MICROSTRIP::synth_width` loops with no iteration cap in KiCad. The port stops after 10,000 iterations.

## Status

| Calculator | File | State |
| --- | --- | --- |
| Microstrip | `microstrip.rs` | ported, untested |
| Stripline | `stripline.rs` | ported, untested |
| Coupled microstrip | `coupled_microstrip.rs` | ported, untested |
| Coupled stripline | `coupled_stripline.rs` | ported, untested |
| Coplanar, grounded coplanar | `coplanar.rs` | ported, untested |
| Twisted pair | `twisted_pair.rs` | ported, untested |
| Coax, rectangular waveguide | | to do |
| Regulator, attenuators, E-series, track width, via size, electrical spacing (IPC-2221, IEC 60664), board class, fusing current, cable size, wavelength, galvanic corrosion, colour code, unit conversion | | to do |
