# calculator-ui progress

Last: All slice-1 panels and the nine transmission-line pages are implemented and were snapshotted. The galvanic matrix height fix is in code but not built or re-snapped.
Next: Change `\u{2219}` to `\u{b7}` in `transline_models.rs`, remove unused imports, re-snap galvanic, transline, cable_size and rect_waveguide, run the tests, then start slice 2 (settings save and load, `.pcbcalc` reader and writer, regulator dialogs).
First command on resume: `export TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp CARGO_TARGET_DIR=C:/kelvin-build/target-calculator-ui; cargo build --release -j 4 -p kelvin-app`, then `bash D:/kelvin/calculator-ui/snap.sh c galvanic_corrosion transline_microstrip`.

## Decisions

- The brief names the action `common.SuiteControl.showCalculator`. The engine action table has no such row. The action is `common.Control.showCalculatorTools`.
- Electrical Spacing is two navigation items (IPC 2221, IEC 60664) instead of two tabs.
- Transmission Lines is nine navigation items, one per model, in KiCad's list order.
- The cable-size slider is a 10-option select.
- The C_STRIPLINE model keeps KiCad's settings name `Coupled_MicroStrip`.
- The Color Code panel is a static chart, as in KiCad 10. It runs no calculation.
- The resistor calculator shows input errors as a note, not a message box.
- No bitmaps or legend images are ported.
