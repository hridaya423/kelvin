# import-cadstar-pads

Stream: port the KiCad 10.0.8 CADSTAR and PADS importers. Brief: `docs/briefs/wave5.md`, section `import-cadstar-pads`.
Branch `t3/import-cadstar-pads`. Build directory `C:/kelvin-build/target-import-cadstar-pads`. Oracle and scratch files are in `D:/kelvin/oracle/import-cadstar-pads/`.

## Gate

`cargo xtask import-cadstar-pads [filter]` (`xtask/src/import_cadstar_pads.rs`). For every file of
`qa/data/pcbnew/plugins/cadstar` that the plugin reads, the gate runs `kicad-cli pcb import --format cadstar` on a
private copy and Kelvin's `pcb_io::load_board`, then saves the board with Kelvin's writer. It compares:

- the exit codes;
- the messages that wxLog writes, with the time stamps removed. For an import that fails, every Kelvin message must occur in KiCad's output;
- the boards, with uuids masked. The children of the board, of each footprint, of each group, and of each members list are compared as multisets.

Render caches come from two font rasterisers, so the gate compares them separately: the text, the angle, and the polygon and point counts must be equal, and the points must be within 0.05 mm. The gate also runs the checks of KiCad's QA test `test_cadstar_footprints.cpp`. The library footprints are compared to the `.kicad_mod` reference by the properties that `KI_TEST::CheckFootprint` checks. The revision 7 track widths are checked too. The PADREASSIGN/VIAREASSIGN unknown-shape test is a unit test in `pcb_parser.rs`.

Slice 1 result, on head `e48c33b` (dev-next merged):

- boards: equal 3 of 3. This count includes the library archive, which both tools refuse with the same message.
- render caches: 8 of 8 within tolerance on each of the two boards. The largest point delta is 0.0024 mm.
- QA checks: all pass. `CP_32_7` matches its reference.
- tests: see the slice 1 report below.

## Done

- Slice 1, CADSTAR PCB: archive parser (`archive*.rs`, `pcb_parser.rs`, `pcb_layout.rs`), board loader (`pcb_loader.rs` stackup/layers/rules/getters, `pcb_loader_draw.rs`, `pcb_loader_layout.rs`, `pcb_loader_footprints.rs`, `pcb_loader_nets.rs`), plugin entry `pcb_io.rs`.
- Shared fix: `Lset::cu_stack` returned the user layers too, because they share the even layer ids. It now filters to copper. `build_default_stackup_list` built extra copper items for any board that had user layers enabled.
- `FoundFont::name` in `font/fontconfig.rs`, for the substitution message.

## Public API

- `kelvin_engine::import::cadstar::pcb_io::{FORMAT_NAME, can_read_board, load_board, load_library}`.
  `load_board(path) -> Result<(Board, Log), (IoError, Log)>`; `Log` holds the wxLog messages in order.

## Remaining

- CLI hookup: `kelvin pcb import --format cadstar` needs the plugin table that import-eagle adds (`import/common/pcbnew_jobs_handler.rs`). Register `pcb_io` there once that table is on dev-next.
- Split the files over 1,000 lines: `archive_items.rs`, `archive_parser.rs`, `pcb_layout.rs`, `pcb_parser.rs`.
- Slice 2: CADSTAR schematic archive and parts library (`eeschema/sch_io/cadstar/`, `common/io/cadstar/cadstar_parts_lib_*`).
- Slice 3: PADS board, ASCII and binary (`pcbnew/pcb_io/pads/`), and PADS Logic schematic (`eeschema/sch_io/pads/`).

## Decisions

- The importer runs without a project, as `kicad-cli pcb import` does, so `loadTextVariables` always logs its "no project loaded" error.
- Net classes and design rules other than the minimum clearance are project data. A board file does not hold them, so they are not stored. For that reason `get_route_code` is unused for now.
- A track whose CADSTAR net is empty gets net 0, which is KiCad's orphaned net.
- `pcb_io` fills the render caches of outline-font texts after the load. KiCad's writer builds them; Kelvin's writer saves only a cache that the item holds.
- `calculateZonePriorities` sorts with `std::sort` and a comparator that is not a strict weak ordering. The port uses an insertion sort. The corpus has no templates, so no file pins this down.

## KiCad behaviour kept

- `getJunctionSize` computes `std::max( INT_MAX, s )`, so a junction that another routed connection meets keeps `INT_MAX`.
- `intersectionAreaOfZoneOutlines` inflates zone A twice and never uses zone B.
- `loadNets` tests `PadID - 1 > Pads().size()`, which is off by one. `getPadReference` then fails, as it does in KiCad.
- `addAttribute` for a "Value" attribute copies the old Value field, with its VALUE id, into a second field.
- `PADSTACK::SetRoundRectRadius` runs before `SetSize` for ROUNDED_RECT pads, so the ratio uses the default pad size.
