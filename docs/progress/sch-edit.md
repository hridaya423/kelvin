# Stream sch-edit: schematic edit commands

Branch `t3/schematic-edit-commands`. Build directory `D:/kelvin/target-sch-edit`. Every cargo command uses `-j 4`, `TMP=D:/kelvin/tmp`, `TEMP=D:/kelvin/tmp`, and builds `-p kelvin-engine -p kelvin-cli -p xtask`. Oracle work goes to `D:/kelvin/oracle/sch-edit/`.

## Order of work

1. Commit hook: the cleanup after a transaction, and the wire cleanup. Done.
2. Creation commands and `wire.connect`; the scripted build from an empty project (first milestone). Milestone reached on 2026-11-17; the script uses explicit references until annotation exists.
3. Annotation.
4. Edit commands.
5. The rest of the brief.

## Done

- `sch/wires.rs`: `JUNCTION_HELPERS::AnalyzePoint`, `SCH_LINE::MergeOverlap`, `IsParallel`, `IsStrokeEquivalent`, `GetAngleFrom`, the `GetConnectionPoints` and `IsConnected` of every connectable item, and `SCH_SCREEN::IsJunction`, `IsExplicitJunction`, `IsExplicitJunctionNeeded`, `IsExplicitJunctionAllowed`, `GetConnections`, `GetNeededJunctions`, `GetBusesAndWires`, `GetBus`.
- `core/sch_wire.rs`: `SCHEMATIC::CleanUp`, `BreakSegment`, `BreakSegments`, `AddJunction`, `TrimWire`, `simplifyWireList`, `finishSegments`, and the push hook (`pushSchEdit`'s connectivity flags and the cleanup scope of `RecalculateConnections`).
- `Engine::run` calls the hook after the last command of a batch, inside the same transaction.
- `core/sch_create.rs`: `symbol.place` (`LIB_SYMBOL::Flatten`, the `SCH_SYMBOL` constructor with `UpdateFields`, `SetRef` on every sheet path of the screen, `TrimOverLappingWires`, `AddJunctionsIfNeeded`), `wire.add`, `bus.add` (`simplifyWireList` and `finishSegments`), `wire.connect` (straight or L-shaped route between two pins or points; refused when both L-shapes touch another connection point), `label.add` (local, global, hierarchical, netclass flag; on a pin it faces away from the symbol), `junction.add`, `no_connect.add`, `sheet.add` (new or shared file, next free page number, `SCH_SHEET::AutoplaceFields`), `sheet_pin.add`.
- `core/args.rs`: argument kinds `Bool`, `Point`, `Points`, `Anchor` (a point or `REF:PIN`), `Anchors`, `Angle`, each with a JSON Schema.
- `Design` holds the project's enabled symbol libraries and parses a library on first use. `Commit::new_screen` adds a schematic file for a new sheet; its undo hides the screen, and `Engine::save` skips a hidden screen.
- `cargo xtask sch-build` (`xtask/src/sch_edit.rs`, script `xtask/data/sch-build.json`): an empty project (KiCad's `kicad.kicad_pro` template, an empty root, project library tables naming the stock libraries), one batch of 43 calls (connector, ATtiny85, AMS1117 regulator on a sub-sheet `Power`, three capacitors, power symbols, PWR_FLAGs, labels, no-connects), save, then `kicad-cli`.

## Gate numbers

- `cargo xtask sch-build` (2026-11-17): netlist equal to `kicad-cli sch export netlist --format kicadsexpr`; 5 of 5 intended nets present; `kicad-cli sch erc` 0 violations (the port has no ERC on this branch: erc is not merged); `kicad-cli sch upgrade --force` writes both files byte-identical. Drawing checked by eye through `kicad-cli sch export svg`.

## Remaining

- Annotation (item 6 of the brief), then `symbol.place` without a reference in the scripted build, and an `annotate` call in it.
- `AutoplaceFields` for a placed symbol (KiCad autoplaces on placement when `autoplace_fields` is set); fields keep the library positions now.
- Edit commands, item operations, the oracle `sch-edit-oracle`, core-fuzz with the new commands, ported KiCad tests, the command table, parity rows, the in-memory netlist for the oracle.

## Decisions

- The cleanup that KiCad runs when a commit is pushed is part of the same undo entry here. In KiCad, `pushSchEdit` saves the undo list before `RecalculateConnections` cleans up, so KiCad cannot undo the cleanup; Kelvin's undo gives back the exact bytes.
- KiCad's local cleanup cleans the current screen. A Kelvin batch may edit several screens; each screen with a connectable change is cleaned. A sheet in the commit, or a symbol whose pin count changed, cleans every screen of the hierarchy, as KiCad's global cleanup does.
- `HasConnectivityChanges`: a modified symbol always counts, because KiCad also counts a symbol with a dangling pin, and the commit does not track dangling state.
- KiCad visits junctions, no-connects, and lines in R-tree order (`Items().OfType`). The R-tree is not on this branch; the port visits them in item order, then sorts the lines with the MSVC `std::sort` port as KiCad does. Where two duplicates tie, the survivor can differ from KiCad's; no file shows the order, because the writer sorts by type and identifier.
- Wire and bus widths of zero take the default net class widths (6 and 12 mils) for the bounding boxes that `EE_RTREE::Overlapping` tests.
- `Engine::open` does not clean up. KiCad's editor runs a global cleanup at load; Kelvin keeps the file as read, so that open and save give the same bytes.

## Surprises

- `kicad-cli sch upgrade` rewrites only the file it is given: `JobUpgrade` calls `LoadSchematicFile` and `SaveSchematicFile` for that one path. The loaded sheet is not the schematic's first top-level sheet, so `SCH_IO_KICAD_SEXPR::Format` (`sch_io_kicad_sexpr.cpp:537`) skips the top-level `(embedded_fonts ...)` and the embedded files. An untouched corpus root (`demos/complex_hierarchy`) loses its `(embedded_fonts no)` line the same way. The oracle upgrades each file on its own and removes the line `	(embedded_fonts no)` from Kelvin's text before it compares.

- `kicad-cli` does not clean up a schematic. `EESCHEMA_HELPERS::LoadSchematic` calls `RecalculateConnections( &dummyCommit, GLOBAL_CLEANUP )`, but in the CLI the schematic has no schematic holder: `SCHEMATIC::CleanUp` only flags the items (`schematic.cpp:1560`, `if( m_schematicHolder ) RemoveFromScreen`), never adds the merged lines (`schematic.cpp:1713`), and the dummy commit is never pushed. The writer ignores the flags. So `kicad-cli sch upgrade` writes the items as read, and the brief's oracle step 1 checks the file format, not the cleanup. The cleanup is checked by the ported KiCad tests instead.
