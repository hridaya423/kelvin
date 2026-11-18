# import-cadstar-pads

Stream: port the KiCad 10.0.8 CADSTAR and PADS importers. Brief: `docs/briefs/wave5.md`, section `import-cadstar-pads`.
Branch `t3/import-cadstar-pads`. Build directory `C:/kelvin-build/target-import-cadstar-pads`. Scratch files are in `D:/kelvin/oracle/import-cadstar-pads/`. The oracle cache of the shared harness is `D:/kelvin/oracle/import-cadstar/`.

## Gates

- `cargo xtask import-compare cadstar` is the shared importer harness from import-eagle (`xtask/src/import_compare.rs`). It runs `kicad-cli pcb import` and `kelvin pcb import` on every corpus file that the plugin reads. It compares the board (uuids masked, children as multisets), `report.json`, stdout, stderr, the exit code and the `.kicad_dru` file. This stream extended the harness in four ways:
  - It strips the `HH:MM:SS: ` time stamps that wxLog writes on stderr.
  - It masks the uuids in group `members` lists and sorts the children of `group` and `members`.
  - It compares render caches apart: their text, angle and polygon sizes are part of the board line, and their points must agree within 0.025 mm.
  - It selects a plugin by its CLI token (`ImportPlugin::token`).
- `cargo xtask import-qa-cadstar` runs the checks of KiCad's QA test `test_cadstar_footprints.cpp`: the library footprints against the `.kicad_mod` reference, by the properties that `KI_TEST::CheckFootprint` checks, and the revision 7 track widths. The PADREASSIGN/VIAREASSIGN unknown-shape test is a unit test in `import/cadstar/pcb_parser.rs`.

## Slice 1 (CADSTAR PCB) — numbers on head 5d62887 (dev-next merged at 21:41)

- `import-compare cadstar`: equal 3 of 3. This count includes the library archive, which both tools refuse with the same message and exit code 2. The largest render-cache point delta seen is 0.0024 mm.
- `import-qa-cadstar`: 0 failures.
- tests (`cargo test -p kelvin-engine -p kelvin-cli -p xtask`): 977 passed, 1 failed. The failure is `geom::tests::test_poly_triangulation::performance_regression`, a timing assertion that failed under machine load ("size 500 scale 196.8") and passes when run alone. This stream does not touch that code.
- `import-compare eagle` after the harness changes: equal 4 of 4.

## Done

- CADSTAR PCB: the archive parser (`archive*.rs`, `pcb_parser.rs`, `pcb_layout.rs`), the board loader (`pcb_loader.rs` for the stackup, layers, rules and getters, plus `pcb_loader_draw.rs`, `pcb_loader_layout.rs`, `pcb_loader_footprints.rs`, `pcb_loader_nets.rs`), and the plugin entry `pcb_io.rs`.
- The shared importer table (`import/common/pcbnew_jobs_handler.rs`) has a CADSTAR row. `ImportPlugin::load_board` now also takes a sink for wxLog lines, which the job prints on stderr as kicad-cli does. The Eagle row passes through `load_eagle`, which logs nothing.
- `FoundFont::name` in `font/fontconfig.rs`, for the substitution message.

## Public API

- `kelvin_engine::import::cadstar::pcb_io::{FORMAT_NAME, can_read_board, load_board, load_library}`.
  `load_board(path, &mut wx_log) -> Result<Board, String>`. `load_library(path) -> Result<Vec<Footprint>, IoError>`.

## Remaining

- Split the files over 1,000 lines: `archive_items.rs`, `archive_parser.rs`, `pcb_layout.rs`, `pcb_parser.rs`.
- Slice 2: CADSTAR schematic archive and parts library (`eeschema/sch_io/cadstar/`, `common/io/cadstar/cadstar_parts_lib_*`). The parts-library grammar is PEGTL (625 lines) and is to become a hand-written parser.
- Slice 3: PADS board, ASCII and binary (`pcbnew/pcb_io/pads/`, 10.8k lines), and PADS Logic schematic (`eeschema/sch_io/pads/`, 6.5k lines).

## Decisions

- Kelvin's stderr lines carry no wxLog time stamp, because the standard library gives no local time. The harness strips KiCad's time stamps.
- When the archive parser fails, the warnings it logged before the error are lost, because `CadstarPcbArchive::parse` returns no log with its error. No corpus file shows this case.
- The importer runs without a project, as `kicad-cli pcb import` does, so `loadTextVariables` always logs its "no project loaded" error.
- Net classes and design rules other than the minimum clearance are project data. A board file does not hold them, so they are not stored. `getRouteCode` serves only the route-code net classes of `getKiCadNet`, and `kicad-cli pcb import` writes no project, so `get_route_code` was removed (lane interchange, 2026-11-18). It comes back with the net classes, when a project write needs them.
- A track whose CADSTAR net is empty gets net 0, which is KiCad's orphaned net.
- The render caches of outline-font texts are filled after the load by the shared `import/common/render_cache.rs` (since 2026-11-18; before, by a copy in `pcb_io`). KiCad's writer builds them; Kelvin's writer saves only a cache that the item holds. `import-compare cadstar` on `feaef499`: equal 3 of 3.
- `calculateZonePriorities` sorts with `std::sort` and a comparator that is not a strict weak ordering. The port uses an insertion sort. The corpus has no templates, so no file pins this down.

## Surprises

- `LSET::AllLayersMask` sets all 128 bits, including the even ids above `In30_Cu`, which name no layer. `LSET::ClearCopperLayers` clears every even id. Kelvin's `Lset::all_cu()` covers only the 32 copper ids, so a port that enables `AllLayersMask` must clear the even ids itself. `CadstarPcbArchiveLoader::set_copper_layer_count` does that.

## KiCad behaviour kept

- `getJunctionSize` computes `std::max( INT_MAX, s )`, so a junction that another routed connection meets keeps `INT_MAX`.
- `intersectionAreaOfZoneOutlines` inflates zone A twice and never uses zone B.
- `loadNets` tests `PadID - 1 > Pads().size()`, which is off by one. `getPadReference` then fails, as it does in KiCad.
- `addAttribute` for a "Value" attribute copies the old Value field, with its VALUE id, into a second field.
- In `getKiCadPad`, `SetRoundRectCornerRadius` runs before `SetSize` for ROUNDED_RECT pads, so the radius ratio uses the default pad size.
