# Progress

Master plan: [docs/plans/2026-11-16-agent-native-eda.md](docs/plans/2026-11-16-agent-native-eda.md). Orchestration state and roadmap: [docs/handoff.md](docs/handoff.md). Each stream keeps its own file in `docs/progress/`.

## Done on `dev`

- Workspace with crates `kelvin-engine`, `kelvin-render`, `kelvin-app`, `kelvin-cli`, and `xtask`. Licence GPL-3.0-or-later.
- Rune pinned at rev `eb5ae6c9f77b1a0051d8e1e5ee936ebea086bb90` with its five patch entries. The app builds (16 minutes cold) and `kelvin-app --snap` writes a correct PNG headless.
- `engine::sexpr`: parser with spans, token writer, and a port of KiCad's `Prettify`. Evidence: `cargo xtask roundtrip` reports byte-identical 767, legacy format 349, failed 3 over the 1,119 corpus design files.
- `engine::kiid`: port of KiCad's identifier type.
- `xtask`: `roundtrip`, `oracle drc`, `oracle erc`.
- KiCad 10.0.8 installed at `D:/KiCad`. KiCad source at tag 10.0.8 in `D:/kelvin/ref/kicad`.

- Parity inventory merged: `docs/parity.md` lists 2,299 KiCad 10 features from source; 639 are not assigned to any stream yet.
- `crates/cli/src/mcp.rs`: MCP stdio server plumbing with one end-to-end test.
- `engine::libeval` merged: KiCad's expression compiler, virtual machine, numeric evaluator, and `.kicad_dru` rule reader. Evidence: 19 tests pass, 55 KiCad value cases match, 54 of 54 corpus rule files parse. The board-specific resolver is not written yet.
- `engine::project` merged: `.kicad_pro`, `.kicad_prl`, `.kicad_wks`, `sym-lib-table`, `fp-lib-table`, environment variables, and `Project::open`. Evidence on `dev`: `cargo xtask project-roundtrip` over 447 files reports 323 identical, 123 older-format (each re-reads and re-writes to the same bytes), 1 different (`keepout_disallow.kicad_pro`, which has a key out of sort order that KiCad 10 cannot have written), 0 errors. `Project::open` opens 334 of 334 projects. Not done: schema migration of old project files and default values for missing keys (no oracle).
- `engine::font` merged: stroke font, outline fonts through `rustybuzz` and `fontdb`, markup, text attributes, `ExpandTextVars`. Evidence: stroke font equals `kicad-cli` output with 0 nm difference (7,441 Gerber segments, 4,841 SVG segments); outline fonts are within 19.6 µm at 2 mm text, horizontal extents exact. The residual comes from TrueType hinting, which the port does not run. Engine tests on `dev` after both merges: 58 pass.
- `engine::action` merged: KiCad's actions as a generated table (`cargo xtask gen-actions`) with name, label, tooltip, default key, macOS key, flags, and the hotkey logic (key names, user hotkey file, `HotkeyStore`). Evidence on `dev`: 893 rows (pcb 353, sch 226, common 189, gerbview 32, drawing-sheet editor 10, project manager 26, 3D viewer 41, footprint assignment 16), 0 unresolved key expressions, a second generator run changes nothing, engine and xtask tests: 87 pass. The parity inventory says 892: its parser missed `EDA_3D_ACTIONS:: reloadBoard`.
- `engine::calc` merged: all PCB Calculator computations (ten transmission line models, regulator, attenuators, E-series, track width, via size, electrical spacing, fusing current, cable size, and the smaller ones). Evidence: 91 tests from published formulas and tables; synthesis followed by analysis returns the target impedance for each line model. KiCad has no test and no CLI command for this code, so no KiCad oracle confirms the numbers. Engine tests on `dev`: 176 pass.
- `engine::geom::clipper` merged: a port of Clipper2 as KiCad vendors it (booleans, offset, rectangle clip, Minkowski, poly tree, KiCad's stripe index), with a port of the Microsoft `std::sort` so that tied results keep KiCad's order. Evidence on `dev`: `tools/clipper-oracle` with seed 4 ran 59,560 cases (50,000 random, 9,560 from demo-board zones) against the C++ library: 0 mismatches. The stream ran 439,120 cases before, 0 mismatches. Speed: 1.15 times the C++ total; offsets on random input run at 0.51.
- `engine::specctra` merged: the Specctra DSN and SES model, reader, and writer (port of `pcbnew/specctra_import_export/specctra.cpp`). Evidence on `dev`: 20 of 20 DSN files that KiCad exported (17 demo boards, 3 QA boards) re-save byte-identical; 8 tests pass. The session (SES) tests use hand-written files, because no router is installed. The conversion between a board and the Specctra model (`specctra_export.cpp`, `specctra_import.cpp`) belongs to the fab stream. Engine tests on `dev`: 184 pass.
- `kelvin` command surface merged (`crates/cli/src/cli/`, `engine::jobs`): every `kicad-cli` 10.0.8 command as one table that gives the parser, the help text, a JSON Schema per command, and the `Job` value. Evidence on `dev`: `cargo xtask cli-parity` compares all 53 help texts (root, 9 groups, 43 commands) with `kicad-cli`: 0 differences; the 3 corpus jobset files re-read to equal values; 14 CLI tests pass. Every job still returns "not implemented yet" with exit code 70; each later stream fills its jobs.
- `engine::gerber` merged: Gerber (RS-274X, X2) and Excellon readers, a rasterizer, and the second-opinion fab comparison (`cargo xtask fab-oracle`, `fab-parse`, `fab-compare`, `fab-mutate`, `fab-vs-pbm`). Evidence on `dev`: 833 files that `kicad-cli` exported from the 19 demo boards parse with 0 messages and 0 panics (2,178,882 items); `fab-compare` of pic_programmer X2 against non-X2 pairs 18 files with 0 differing pixels at 2 µm per pixel. The stream showed that a pad moved by 10 µm, a dropped track segment, and a changed drill size each fail in exactly one file. Limit: the independent raster check covers four layers on two boards at 4 µm per pixel (IoU 0.9969 to 0.9999). `.gbrjob` files are not read.
- Oracle store complete: KiCad's expected DRC results for 301 of 307 corpus boards and ERC results for 422 of 424 schematics are in `D:/kelvin/oracle`. KiCad itself fails on the other 8 files.

## Running

- Wave 1 streams, listed in `docs/handoff.md`. Six died at 00:15 on 2026-11-17 from memory exhaustion. All are restarted; every stream now builds with `-j 4`.
- Streams `cli-surface` (every `kicad-cli` command and job definition) and `settings` (KiCad's colour themes and settings files), started 00:50.

## Known gaps

- Clipper2 offsets run at about half the C++ speed on random input. Profile when zone filling shows it matters. Triangulation and the float variants that KiCad does not call are not ported.
- Calculators: `microstrip.rs`, `coupled_microstrip.rs`, and `coplanar.rs` have no independent oracle. Backlog: compile KiCad's `pcb_calculator/transline/*.cpp` into a small C++ harness (as `tools/clipper-oracle` does for Clipper2) and compare on random inputs. The regulator list file (`.pcbcalc`) is not ported. `synth_width` of the coupled microstrip stops at 10,000 iterations; KiCad has no cap.
- Outline-font glyphs differ from KiCad by up to 20 µm, because KiCad loads hinted glyphs. An exact match needs a TrueType bytecode interpreter (`skrifa`). Decide in the fab stream, where the Gerber comparison shows whether it matters.
- The `@{...}` math evaluator in text variables is not ported.
- Three corpus files fail the raw parser. The pcb-io stream must match what KiCad does with them.
- Phase 0 Task 0.3 (canvas at 1,000,000 primitives) is not measured yet. The canvas stream owns it.
- The MacBook Pro is linked. A preparation thread is checking its toolchain; `docs/handoff.md` has the transfer procedure.
