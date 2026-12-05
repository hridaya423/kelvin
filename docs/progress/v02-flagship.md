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
  per-net assignments. Custom rules (`.kicad_dru`) are carried by `fab/panel/rules.rs`: net names,
  diff-pair names, class names, references and from-to pads are rewritten, and a rewrite is accepted only
  when it matches exactly the images of what the rule matched on its board. Anything else (a position,
  a net on the right of a comparison, an unknown function) refuses the run and names the rule. A mixed
  panel merges both files; a rule that only one board has must test a name that only that board has.
  Component class assignments follow the renamed references (both boards' on a mix), and a rule that
  tests a class is checked like a net class: it must hold the same footprints per copy, or the run
  refuses. A class that differs and that no rule tests gets a note. The panel project has no net class
  patterns: every panel net carries its classes by name.
  The DRC comparison reports violations the panel loses as well as those it adds. Edge-clearance losses
  on a V-score panel are expected and do not clear `clean`. Zone outlines are cut to their own board; tab panels refill the zones around the
  mouse-bite holes. V-score needs rectangular outlines and a full grid; lines go on User.Comments.
- Full builds and tests run on the PC through `pc-sh` since 2026-12-04 (orchestrator, Mac disk floor);
  the build dir is `C:/kelvin-build/target-v02-flagship` since 2026-12-04 20:40.
- A panel keeps the printed designators: the reference field becomes `R1_2` and is hidden, and a silk
  text `R1` stands in its place. A mouse-bite hole closer than the board's hole-to-hole minimum to a
  drilled hole is left out and named in the preview. Panel-only footprints allow a missing courtyard.
- A headless app never opens a program.
- A run that fails after writing a panel (time limit, cancel, script error) takes the panel files back:
  new ones are removed, replaced ones are put back, and the failure says so.
- Kelvin's `pcb drc` and KiCad's differ on hole clearance only when the 499-row clearance limit is hit.
  A reported clearance error ends the tests of that track layer before its hole test
  (`drc_test_provider_copper_clearance.cpp:316-324`), the limit turns clearance tests off (`:199`), and
  KiCad checks tracks on a thread pool (`:706`), so which tracks still get a hole test depends on thread
  order. KiCad varies by itself: StickHub with min clearance 0.4 and hole clearance 0.25 gave 5, 7 and 7
  hole violations in three runs (Kelvin 2). Under the limit the two match row for row (clearance 382,
  hole 7), and with only hole clearance on, the issue24543 panel gives 9 and 9. Not a missing check, so
  nothing to port; `engine/src/pcb/drc/copper_clearance.rs` keeps the single-thread order.
- An MCP `plugin run` opens Blender only with `open: true`; the app form and the CLI keep their default.
- A parameter may say what its 0 stands for (`zero = "Board default"`); the form shows that, not "0".
- KiCad has no check for a part that hangs over the next board or a rail, so its DRC of a V-score panel
  of ecc83 is clean while the P4 screw terminals (body 1.2 mm past the board edge, courtyard 1.46 mm)
  reach over the neighbour. Kelvin reports these as errors and names them in the first summary line.
- A built-in script returns `summary`, a list of plain lines; the panel shows those instead of the raw
  result keys. The preview or the run result is pinned above the Run button.

## Status

All six built-ins are done, with both surfaces (app panel and CLI/MCP). Nothing in the lane's list is
open.

## Evidence

PC, debug build of the merged lane (2026-12-05), `kelvin plugin test` on a StickHub copy. Every run:
`passed`, DRC new 0, board file unchanged (SHA-256), strip opened and judged.

| Plugin | Result |
| --- | --- |
| via-stitch | 20 vias placed along the edge; preview shows the same 20 |
| fab-bundle | JLCPCB: 17 pass, 3 warn, 1 fail (copper to edge at the USB fingers, real); zip, BOM, CPL, sheet with 3D view |
| ibom | 94 parts, 31 BOM lines, HTML and sheet |
| blender | .glb of 86 parts and the rig script; Blender not opened from a test |
| part-import | NE555 datasheet PDF to SOIC-8 symbol and footprint, library checks clean |
| part-import, real network | `plugin run` of C25804 and of the name NE555DR (resolved to C7593): symbol, footprint, 3D model, library checks clean |
| panelizer | 35 x 96 mm 2x2 tab panel, preview and written board |

Earlier, on the Mac: fab-bundle for PCBWay and OSHPark on pic_programmer (0 fail); Blender 5.0.0
background render with the generated rig (porcelain and dark); pcb3d without the add-on fails with the
reason; the exported iBOM HTML opened in headless Chrome.

Part Import with KiCad 10.0.8 (NE555, MCP73831, AP2112): placed, wired with no-connects, board updated
from the schematic: ERC 0, DRC 0, 0 unconnected, parity 0 (`--severity-all`).

Panels in `kicad-cli` (`--severity-all`), Gerbers (21 files) and drill exported for each:

| Panel | KiCad DRC | Against the sources |
| --- | --- | --- |
| StickHub 2x2, mouse-bite tabs | 0 violations, 0 unconnected | sources 0 |
| ecc83 2x2, V-score | 0 violations | silk-to-edge warnings of the single board disappear |
| ecc83 x3 + pic_programmer, tabs, rails on all sides | 98, 0 unconnected | 69 inherited; added: 16 NPTH inside a courtyard (tab under an overhanging connector, named in the preview), 7 silk to edge, 4 starved thermals, 2 clearance (one project for two boards) |
| StickHub, V-score | refused | outline is not rectangular |

Kelvin's own panel DRC comparison matched KiCad's counts on the tab and mixed panels.

Final critic fixes (`~/kelvin-build/critic/flagship-final.md`: B1, I1, M1, M3, M4, M6, M8), checked
on the PC:

- Rules on StickHub, KiCad `pcb drc --severity-all`. KiCad stops at 199 violations of one type, so each
  copy of the 2x2 panel is counted with a rule that names only that copy: `+5V` width rule 120 per copy
  (source 120), `inDiffPair('/U1D')` 60 per copy (source 60). With ecc83 as the fourth board: 120/120/120/0
  and 60/60/60/0. Kelvin's comparison: 480 and 240 inherited, 0 new, 0 lost.
- A rule only StickHub has and that names nothing, on a mix: refused, rule named, nothing written.
- KiCad `pcb upgrade --force` on the written panel changes 0 of 189,780 lines.
- MCP `plugin run blender` with a stand-in program: not started by default, started with `open: true`.
- Via form snapshot shows "Automatic" and "Board default".

Re-check fixes (`~/kelvin-build/critic/flagship-recheck.md`), checked on the PC with KiCad 10.0.8:

- Component classes: the critic's `silent2.sh` panel gives 84 hole violations within 3 mm
  (`CONN5_3` 52, `JMP_3` 32), as the hand-renamed panel did. issue24211's Inductor keepout alone, all
  track errors: source 8, panel 32 (8 in each copy, none between copies), 0 with the source's
  assignments.
- Mixed issue24543 + StickHub: no pad of any net reaches `Cervene` through the dropped patterns.
- `network-check` on a cleared log: 0 attempts, guard active.

Tests after the re-check: `kelvin-plugins` 31/31 on the PC; engine `offline fab pcb::expr libeval parts`
107/107; app plugin tests 12/12; `xtask comments` 0 forbidden.

Headless snapshots (1440x900, light and dark) judged: stitch preview, panel preview, V-score preview and
refusal, panel written, fab written, part form, assembly (list, search, no match).

## What does not work

- Via stitching: the diff of a run lists every footprint as modified after the zone refill; the saved
  file differs from a plain format upgrade only in the 5 zones and the new vias.
- Live preview runs on the UI thread (after a 150 ms pause). A large panel preview would stall typing.
- Panel of two different boards: one project, so rule severities, minimum spokes and the default net
  class (copper without a net) come from the first board. The panel DRC names what differs.
- V-score of a board with overhanging connectors is written with the failures listed; nothing moves the
  boards apart.
- The panel picture in the run result includes the drawing-sheet frame, so the panel looks small.
- Datasheet reader: QFN, QFP, BGA and drawings without text are refused. The AP2112 body outline is
  estimated from the pads (its outline table uses unlabeled letters); the note says so.
- Part import by number or part name needs the network, so no test covers it. A first import took 52 s
  on the PC (one run).
- No interactive window run: file choosing, "Open" links and opening Blender are untested on a desktop.

## Follow-up rows (from the final critic, not in this merge)

| Row | What | Where |
| --- | --- | --- |
| I2 | Run the live preview on the plugin worker, with progress and a cancel command past 100 ms (21 ms on StickHub today) | `app/src/shell/plugins/preview.rs` |
| M2 | A via-stitch diff lists 90 footprints as modified; ignore fill-derived state | engine diff |
| M5 | Crop the panel result picture to the board; give the fab sheet thumbnail a readable height | `plugins/src/panel.rs`, app result view |
| Benchmark | Panel DRC time: Kelvin took 1,215 s on the issue24543+StickHub panel where KiCad took about 170 s; issue21482 2x2 passed 40 minutes and 15 GB | `pcb/drc` |
| DRC progress | Show progress and a cancel command while the panel DRC runs; report "DRC did not finish" and keep the panel when only the check runs out of time | `plugins/src/panel.rs` |
| Skew | A shared skew rule on a mixed panel can hide a short net behind the other board's longer ones; the result only says that skew spans the copies | `fab/panel/rules.rs` |
| M7 | Part libraries are written LF on Windows; KiCad writes CRLF | `engine/src/parts/library.rs` (v02) |

## Build notes

`pc-sh` prunes each target dir after a command to the two newest files per crate, which forces long
rebuild chains when a lane runs several commands. Chain them in one call.
