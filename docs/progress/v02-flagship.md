# v0.2 flagship lane

Branch `lane/flagship` from `v02`, `v02` merged at `74fe66a45`. Six first-party plugins on `crates/plugins`.

## The user's tasks (design-bar section 5)

| Plugin | Who, how often | Shortest path |
| --- | --- | --- |
| Via Stitching | A designer with ground pours, once or twice per board after routing | `⌘K`, "Via Stitching", pick net, read the preview on the canvas, `Enter` |
| Part Import | Anyone adding a part, several times per design | `⌘K`, "Part Import", paste the LCSC number, `Enter`; or drop a datasheet |
| Fab Bundle | Anyone ordering boards, once per order | `⌘K`, "Fab Bundle", pick the house, `Enter`, read the preflight sheet |
| Interactive Assembly BOM | Whoever solders the board, at bring-up | `⌘K`, "Assembly", search a part, tick it as placed |
| Open in Blender | Whoever makes a picture of the board, rarely | `⌘K`, "Open in Blender", `Enter` |
| Panelizer | Whoever orders boards in volume, once per order | `⌘K`, "Panelizer", set rows and columns, read the panel preview, `Enter` |

## Decisions

- Built-in plugins ship inside the binary (`crates/plugins/builtin/<id>`, scope "built-in"); a user or
  project plugin of the same id wins. `crates/plugins/examples/via-stitch` stays as the SDK example.
- A plugin may name a `preview` script (JavaScript). It returns shapes, facts and problems and writes
  nothing. `kelvin plugin test` and `kelvin plugin preview` draw it.
- File and program side effects (exports, part import, Blender) are host operations gated by new
  permissions (`files.read`, `files.write`, `network`, `programs.open`). A preview writes nothing.
  Blender is opened only from a real run (never from `plugin test`, a headless app or a snapshot).
- `part.import` is an engine command that cannot run inside a script draft (it writes files), so the
  plugin API has `kelvin.parts.import` and `kelvin.parts.create` over the same engine functions.
- Zone stitching places vias along the zone outline clipped to the board outline: real pours overshoot
  the board, and the unclipped outline gave 1 via of 140 places on StickHub.
- Blender stills render with `--factory-startup` on the processor for glTF: on this Mac, Cycles with
  Metal spent more than 9 minutes and 10 GB of compiler memory building kernels.
- Datasheet reader: SOIC and SOT-23 (3, 5, 6 pins); land patterns from TI "example board layout"
  drawings, Microchip "recommended land pattern" tables and "suggested pad layout" tables of C, X, Y, Z.
  Anything else is refused with the reason; `kelvin.parts.create` takes a hand-written spec.
- Datasheet fixtures are hand-made positioned-text transcriptions of the table facts
  (`crates/engine/src/parts/datasheet/fixtures`); no PDF is committed.
- New dependency `pdf-extract` 0.12 (MIT, with `lopdf` MIT) for PDF text positions.
- Panels are written as `<board>-panel.kicad_pcb` with its project beside the board. The first board
  keeps its place; nets get the prefix `B<n>-`, references the suffix `_<n>`; net classes follow as
  per-net assignments. Zone outlines are cut to their own board; tab panels refill the zones around the
  mouse-bite holes. V-score needs rectangular outlines and a full grid; lines go on User.Comments.
- Full builds and tests run on the PC through `pc-sh` since 2026-12-04 (orchestrator, Mac disk floor);
  the build dir is `C:/kelvin-build/target-v02-flagship` since 2026-12-04 20:40.
- A panel keeps the printed designators: the reference field becomes `R1_2` and is hidden, and a silk
  text `R1` stands in its place. A mouse-bite hole closer than the board's hole-to-hole minimum to a
  drilled hole is left out and named in the preview. Panel-only footprints allow a missing courtyard.
- A headless app never opens a program.

## Status

| Item | State |
| --- | --- |
| Plugin host extensions, built-ins, preview, exports | done |
| Via Stitching plugin | CLI done; app overlay pending |
| Fab Bundle plugin | CLI done; app result view pending |
| Assembly BOM plugin (HTML export and sheet) | CLI done; native app assembly view pending |
| Open in Blender plugin | done (CLI); app run pending |
| Part Import plugin and Datasheet-to-Part | done (CLI); app run pending |
| Panelizer (engine `fab/panel`, host `kelvin.panel`, built-in plugin) | written; PC tests pending |
| App UI (preview overlay, result block, file choosing, assembly view) | written; PC build and snapshots pending |

## Evidence

Mac, debug build, `kelvin plugin test` on copies in `~/kelvin-build/tmp-flagship`. The board file is
unchanged by every test (`shasum`).

| Plugin | Run | Result | Strip judged |
| --- | --- | --- | --- |
| via-stitch | StickHub, along the edge | 20 placed of 54, DRC new 0; preview "20 places have room, 34 do not" | yes: 20 preview vias are the 20 placed |
| via-stitch | StickHub, zones, 2 mm | 23 placed, DRC new 0; preview 23 | yes: preview and result agree |
| fab-bundle | StickHub, JLCPCB | 17 pass, 3 warn, 1 fail (copper to edge at the USB fingers, real), zip, BOM, CPL, sheet with 3D view | yes |
| fab-bundle | pic_programmer, PCBWay / OSHPark / JLCPCB | 14/15/17 pass, 3 warn, 0 fail, 36 BOM lines, 56 placements | OSHPark sheet |
| ibom | StickHub | 94 parts, 31 lines, 79 912 bytes HTML; headless Chrome screenshot judged | yes |
| blender | StickHub, render, porcelain and dark | Blender 5.0.0, background, CPU, 1600x1000 at 32 samples, 27 s, peak 1.5 GB | yes |
| blender | pcb3d render without the add-on | fails with "the pcb2blender add-on is not installed in this Blender: export .glb instead" | |
| part-import | NE555 (TI), MCP73831 (Microchip), AP2112 (Diodes) real PDFs | symbol and footprint checker-clean for all three; pins and pads match the datasheets | AP2112 and NE555 sheets |
| part-import, KiCad 10.0.8 on the PC | the three parts placed (symbols, footprint fields, no-connect flags on every pin), board updated from the schematic | ERC 0, DRC 0 violations, 0 unconnected, schematic parity 0 (`--severity-all`); user settings unchanged | |
| engine tests | `lane-cargo flagship test -p kelvin-engine --lib -- parts::` | 31 passed, 0 failed (5 of them the datasheet reader) | |
| plugin tests | `lane-cargo flagship test -p kelvin-plugins` | 29 passed, 0 failed (before the part host operations) | |

## What does not work

- Via stitching: the diff of a run lists every footprint as modified after the zone refill; the saved
  file differs from a plain format upgrade only in the 5 zones and the new vias.
- Panel of two different boards: the panel has one project, so rule severities, minimum spokes and the
  default net class (copper without a net) come from the first board. The panel DRC names what differs.
- Datasheet reader: QFN, QFP, BGA and drawings without text are refused. The AP2112 body outline is
  estimated from the pads (its outline table uses unlabeled letters); the note says so.
