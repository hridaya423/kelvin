# Stream calc: PCB Calculator port

Branch: `t3/pcb-calculator-port`. Code: `crates/engine/src/calc/`, one file per calculator.
Build and test: `CARGO_TARGET_DIR=D:/kelvin/target-calc cargo test -j 4 -p kelvin-engine --lib calc::`, one cargo process at a time.

Gate result: 91 tests pass, 0 fail (`calc::` filter, `kelvin-engine` lib).

## Findings

- KiCad 10.0.8 has no tests for the PCB Calculator under `qa/`. Every test here comes from an independent source or a hand derivation, and its name states the source.
- The microstrip, stripline, coupled microstrip and coupled stripline math lives in `common/transline_calculations/`, not in `pcb_calculator/transline/`. Coax, coplanar, rectangular waveguide and twisted pair live in `pcb_calculator/transline/`.
- `pcb_calculator/transline/coax.cpp` uses `MUR_PRM` (insulator permeability) where the cutoff formulas need the inner diameter. The port keeps this behaviour.
- KiCad's own default stripline inputs (H 0.2 mm, a 0.2 mm, T 0.035 mm) break its rule `a + T < H`. Analysis returns NaN and flags the parameters. `StriplineInput::default()` keeps these values. The tests use a valid stack (H 0.435 mm).
- IEC 60664 creepage in KiCad: for pollution degree 2, material group IIIa/IIIb, the code uses `voltage / 100` mm. At 230 V this gives 2.3 mm, where the standard table gives 2.5 mm at 250 V. The port keeps KiCad's rule as a fallback after the table lookup.
- KiCad's AWG table has `AWG20` at diameter 0.8092 mm. The ASTM B258 formula gives 0.8118 mm. The port keeps KiCad's value. The test allows 0.5 % against the formula.
- Newton synthesis of a diameter or gap can step to an invalid value and fail, for example twisted pair outer diameter at 100 ohm from the 8 mm start, or coplanar gap at 50 ohm with width 0.2 mm. KiCad behaves the same way. `Synthesis.converged` is false in those cases.
- The galvanic corrosion table uses `abs( diff )` on a double. The port assumes the double overload, as the grid colours in KiCad show.
- The colour code panel has no computation in the source. The bands are bitmaps. `color_code.rs` implements the IEC 60062 decoding instead, so its tests cite IEC 60062 and not KiCad.

## Public API

Transmission lines (SI units, units in field names). Each file has `XInput` (serde, `Default` = KiCad UI defaults in SI), `XOutput` (with `statuses: Vec<ParamStatus>`), `analyse(&XInput) -> XOutput`, and `synthesize` as listed. `Synthesis { converged, result }` carries KiCad's return value, and `result` holds what the panel shows even when the solver did not converge.

| File | Functions |
| --- | --- |
| `microstrip.rs` | `analyse`, `synthesize(&in) -> Synthesis` |
| `stripline.rs` | `analyse`, `synthesize(&in) -> Synthesis` |
| `coupled_microstrip.rs` | `analyse`, `synthesize(&in, SynthesisTarget::{EvenAndOdd, FixWidth, FixSpacing}) -> Synthesis` |
| `coupled_stripline.rs` | `analyse`, `synthesize(&in, SynthesisTarget) -> Synthesis` |
| `coplanar.rs` | `analyse`, `synthesize(&in, CoplanarSolveFor::{Width, Gap}) -> Synthesis`; `back_metal: bool` selects the grounded variant |
| `twisted_pair.rs` | `analyse`, `synthesize(&in, TwistedPairSolveFor::{InnerDiameter, OuterDiameter}) -> Synthesis` |
| `coax.rs` | `analyse`, `synthesize(&in, CoaxSolveFor) -> CoaxOutput` |
| `rect_waveguide.rs` | `analyse`, `synthesize(&in) -> RectWaveguideOutput` (solves width a) |

Other calculators:

| File | Functions |
| --- | --- |
| `attenuators.rs` | `calculate(&AttenuatorInput) -> AttenuatorOutput`; topology `Pi`, `Tee`, `Bridge`, `Splitter` |
| `eseries.rs` | `eseries_values(ESeries)`, `eseries_in_decade` |
| `resistor_combination.rs` | `find_combinations(&ResistorCombinationInput) -> Result<ResistorCombinationOutput, ResistorCombinationError>` |
| `regulator.rs` | `calculate(&RegulatorInput) -> Result<RegulatorOutput, RegulatorError>`, `round_to` |
| `track_width.rs` | `calculate`, `calculate_width_m`, `calculate_current_a` (IPC-2221) |
| `via_size.rs` | `calculate(&ViaSizeInput) -> ViaSizeOutput` |
| `electrical_spacing_ipc2221.rs` | `minimum_spacing_m(voltage_v, Ipc2221Case)`, `spacing_table_m`, `spacing_above_500v_m` |
| `electrical_spacing_iec60664.rs` | `compute(&Iec60664Input) -> Iec60664Output`, `rated_impulse_withstand_voltage_v` |
| `board_class.rs` | `board_classes() -> [BoardClassMinimums; 6]` |
| `fusing_current.rs` | `calculate(&FusingCurrentInput) -> Result<FusingCurrentOutput, FusingCurrentError>` |
| `cable_size.rs` | `calculate(&CableSizeInput) -> CableSizeOutput`, `AWG_SIZES` |
| `wavelength.rs` | `calculate(&WavelengthInput) -> Result<WavelengthOutput, WavelengthError>` |
| `galvanic_corrosion.rs` | `CORROSION_ENTRIES`, `corrosion_cell(row, column, threshold_mv) -> CorrosionCell` |
| `color_code.rs` | `decode(&[Band]) -> Result<ColorCodeResult, ColorCodeError>` |
| `standard_lists.rs` | permittivity, loss tangent, resistivity, cable conductor and temperature coefficient lists |
| `units.rs` | scale constants and unit enums with `scale()` (`units_scales.h`, `unit_selector.cpp`) |

## Deviations from KiCad

- `COUPLED_MICROSTRIP::synth_width` loops with no iteration cap in KiCad. The port stops after 10,000 iterations.
- The panels keep state between edits (for example the cable size panel reuses the temperature-corrected resistivity from the last edit). The ports are stateless: each call computes the corrected resistivity from its own input. The results match a panel that has run `updateAll` once.
- Panel text errors become typed errors (`RegulatorError`, `FusingCurrentError`, `WavelengthError`). The `Display` text equals the panel message where the panel has one.
- Resistor combination uses a stable sort. KiCad uses `std::sort`, whose order for equal keys is not defined.
- IEC 60664 table lookups: the C++ `if` chains fall through between pollution-degree blocks. The port tries the blocks in order and takes the first match.

## Tests per calculator

| Calculator | Tests | Source of expected values |
| --- | --- | --- |
| Transmission lines (10 models) | 18 | Round trip synthesis then analysis for all 10 models; Pozar coax and TE10 formulas; Hammerstad-Jensen microstrip; IPC-2141 stripline; KiCad default stripline flagged invalid |
| Attenuators | 5 | Published design tables |
| E-series | 5 | IEC 60063 |
| Resistor combination | 5 | Hand enumeration |
| Regulator | 6 | LM317 datasheet formula, divider textbook formula, round trips |
| Track width | 4 | IPC-2221 chart value, resistivity formula |
| Via size | 4 | Hand calculation, Johnson capacitance and inductance formulas |
| Electrical spacing IPC-2221 | 3 | IPC-2221 table 6-1 |
| Electrical spacing IEC 60664 | 5 | IEC 60664-1 tables F.1, F.2, F.5, A.2 |
| Board class | 3 | Panel grid values |
| Fusing current | 5 | Adiabatic wire equation (Adam Research white paper 10), inverse-square scaling |
| Cable size | 6 | rho over area, ASTM B258 AWG formula, skin depth at max frequency |
| Wavelength | 4 | CODATA speed of light |
| Galvanic corrosion | 5 | MIL-STD-889 potentials, antisymmetry |
| Colour code | 5 | IEC 60062 |
| Standard lists | 3 | CRC handbook copper values |
| Unit scales | 5 | NIST SI brochure |
| Total | 91 | |

## Not ported, with reason

- `datafile_read_write.cpp` and the regulator list (`class_regulator_data.h`): user data file persistence (`.pcbcalc`), not computation. No `.pcbcalc` file exists in the corpus. The solver in `regulator.rs` takes its inputs directly.
- `panel_eseries_display.cpp`: pure display of the E-series tables. `eseries.rs` holds the tables.
- `panel_transline.cpp`, `transline_dlg_funct.cpp`, `transline_ident.cpp`: UI glue. The parameter defaults and status levels from `transline_ident.cpp` are in the `Default` impls and `statuses`.
- `panel_r_calculator.cpp`: covered by `resistor_combination.rs`.

No calculator was impossible to separate from its panel code. All panels keep their math in a few functions that read `wxTextCtrl` values. The port takes those values as struct fields.

## Remaining

- Oracle comparison with the KiCad binary is not possible: `kicad-cli` has no PCB Calculator command. The transmission line numbers rest on formula tests and round trips only. A second reader should still diff `microstrip.rs`, `coupled_microstrip.rs` and `coplanar.rs` against the C++ line by line, because those carry most of the constants.
