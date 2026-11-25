# Finish: output

Work area `output`, branch `t3/specctra-ses-import`, 2026-11-24.

## Closed

- Board painter, `pcb-scene-compare` on the whole corpus: 220 of 220 layers pass (run `scenefull` of 2026-11-23, 6792 s). The task text named one failing layer and a text-box offset; both were closed that day (microwave F.SilkS: raster threshold; text-box offset: `docs/polish-list.md`). The row was `done` already.
- Generate Drill Files: `fab-export-compare drill` 581 equal, 0 different (323 s).
- Generate Placement Files: `fab-export-compare pos` 269 equal, 0 different (187 s).
- Export ODB++: `fab-export-compare odb` 132 equal, 0 different, 3 KiCad failures on `tinytapeout-demo` (598 s).
- Plot dialog: `board-plot-compare` on the whole corpus, 15 option sets, 0 different, 0 KiCad failures (2141 s).
- BOM and netlist plugin scripts: the package stages a Python runtime (`bin/python-runtime`), the generator command gets it first on `PATH`, `package-check` runs a stock BOM script from the package with an empty environment; the CSV equals the run of KiCad's own `python.exe` except the Generator line.
- Project local settings `.kicad_prl`: the two KiCad-written template files re-save equal except CRLF.
- Job set file `.kicad_jobset`: no KiCad command writes a jobset; key, default and layout audit stands; polish-list line.

## Open, with the reason

- Package of Kelvin: the 3D model part is closed (2026-11-24, Windows package with `--with-3dmodels`: the packaged `kelvin-app` draws the stock bodies in the 3D viewer and in the footprint viewer 3D tab with an empty environment; the same program without the `3dmodels` folder draws none; `package-check` has the step `3d models`). Left: the packaged window on a desktop, `C:/kelvin-build/run-interactive-tests.cmd one interactive_the_packaged_app_opens_a_window` (test in `crates/app/src/package_window_tests.rs`; the user's desktop session).
- Stock data without a KiCad install: the macOS bundle branch needs macOS.
- Update All Tuning Patterns, Rebuild All Generators, Rebuild Selected Generators: the proof is one GUI session of KiCad 10 with the real mouse (`docs/progress/generators.md`, Remains 1); no `kicad-cli` or `pcbnew` call rebuilds a generator.
- Show Datasheet: the native file selector needs the user's desktop session.
- Project archiver: the Unix `chmod` form needs a Unix machine.
