# KiCad 10 parity inventory

This file defines what "full parity with KiCad 10" means for Kelvin. It lists every feature of KiCad 10.0.8. The lists come from the KiCad source in `D:/kelvin/ref/kicad` and from the installed program in `D:/KiCad`. A feature that is not in these tables is not ported.

The orchestrator uses this file to brief port streams and to report progress. The `parity` research stream wrote it on 2026-11-17. Scripts generated the tables from the sources named below. The scripts are not in the repository. Run the extraction again to refresh the counts after a KiCad update.

## How the lists were made

| List | Method |
| --- | --- |
| Actions | The parser read every `TOOL_ACTION` definition in the eight files that the brief names. The counts are 353, 226, 189, 32, 10, 26, 40 and 16, which is 892. A scan of the other program directories found no other file that defines actions. 64 actions have no label. They are internal events, and each keeps a row. For platform branches (`__WXMAC__`, `__APPLE__`) the parser takes the non-Apple value. |
| `kicad-cli` | The crawler ran `D:/KiCad/bin/kicad-cli.exe <path> --help` on every subcommand. It found 52 commands, which include groups. 43 of them are leaf commands. 42 leaf commands have a row. The removed `pcb export hpgl` stub has no row. |
| DRC and ERC | The parser read `drc_item.cpp` (67 violation codes), `drc_test_provider_*.cpp` (27 providers and one base file), `drc_rule.h` (36 constraint types and 11 disallow flags), `erc_item.cpp` (51 codes) and `erc.cpp` (21 test functions). |
| Item properties | The parser read the `AddProperty` and `ReplaceProperty` calls in the item classes. It takes the first `_HKI("...")` string of each call. A property that a variable holds before the call can show under another name or be missed. Treat the count as a lower bound. |
| Dialogs | The parser read the generated `*_base.cpp` and `*_base.fbp` of every dialog and panel. The labels of checkboxes, radio buttons, static texts and buttons are the capabilities. |
| Formats, programs, core | The author read the directory listings of `pcbnew/pcb_io`, `eeschema/sch_io`, `pcbnew/exporters`, `eeschema/netlist_exporters`, `common/plotters`, `common/jobs`, `common/git`, `eeschema/sim`, `pcb_calculator`, `gerbview`, `3d-viewer`, `libs/kimath`, `common/font`, `api` and `include/wildcards_and_files_ext.h`. The author wrote one row for each capability. A script checked that every source path in the tables exists. |

## Reading the tables

- **Kelvin stream.** This is a stream from the roadmap in `docs/handoff.md`. It can also be `w5:<topic>` or `unassigned`. A `w5:<topic>` value means that the roadmap names the topic in wave 5 and defines no stream for it.
- **Assignment rule.** A stream is assigned only if its roadmap row names the capability, or names the source directory that implements it. A stream may plausibly absorb a feature that its row does not name. That feature stays `unassigned`. The file [14-unassigned.md](parity/14-unassigned.md) gives it a nearest stream.
- **Two streams in one cell.** A cell such as `pcb-edit, sch-edit` means that both streams need the feature.
- **Oracle.** The oracle is the `kicad-cli` command, or the KiCad QA test under `qa/tests`, that can verify the feature. "none" means that no automated oracle exists. "none (GUI)" means that only the KiCad GUI shows the behaviour.
- **Status.** The status is `not started` or `done`. Only the S-expression formatter and `KIID` are `done`. The repository also has a first S-expression parser (`engine::sexpr`, see `progress.md`). Its gate is not met, because 3 corpus files fail. Its row stays `not started`.
- **Names.** Rows keep the KiCad names of actions, violations and classes.
- **Action rows.** Every action has a default key and a tooltip in KiCad. The `engine-core` command registry must carry the same name, key and description for each action. This applies to all action rows. It is not a separate feature.

## Summary

Each count is a number of feature rows. "Assigned" means a stream of waves 1 to 4. "Wave 5 topic" means that the roadmap names the topic and defines no stream. Every row is `not started`, except the rows that the Done column counts.

| Area | File | Features | not started | done | Assigned (waves 1-4) | Wave 5 topic | Unassigned |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| kicad-cli commands | [01-cli.md](parity/01-cli.md) | 42 | 42 | 0 | 20 | 4 | 18 |
| Actions: PCB editor and footprint editor | [02-actions-pcb.md](parity/02-actions-pcb.md) | 353 | 353 | 0 | 212 | 2 | 139 |
| Actions: schematic editor, symbol editor and simulator | [03-actions-sch.md](parity/03-actions-sch.md) | 226 | 226 | 0 | 104 | 25 | 97 |
| Actions: shared framework | [04-actions-common.md](parity/04-actions-common.md) | 189 | 189 | 0 | 132 | 3 | 54 |
| Actions: Gerber viewer, drawing-sheet editor, project manager, 3D viewer, footprint assignment | [05-actions-apps.md](parity/05-actions-apps.md) | 124 | 124 | 0 | 10 | 86 | 28 |
| Design rule checks | [06-drc.md](parity/06-drc.md) | 186 | 186 | 0 | 155 | 0 | 31 |
| Electrical rule checks | [07-erc.md](parity/07-erc.md) | 79 | 79 | 0 | 79 | 0 | 0 |
| File formats, importers, exporters, plotters, netlists | [08-formats.md](parity/08-formats.md) | 96 | 95 | 1 | 43 | 15 | 38 |
| Item types | [09-items.md](parity/09-items.md) | 59 | 59 | 0 | 58 | 0 | 1 |
| Item properties (`PROPERTY_MANAGER` registrations) | [10-properties.md](parity/10-properties.md) | 360 | 360 | 0 | 360 | 0 | 0 |
| Dialogs and panels | [11-dialogs.md](parity/11-dialogs.md) | 258 | 258 | 0 | 71 | 44 | 143 |
| Other programs and services | [12-programs.md](parity/12-programs.md) | 190 | 190 | 0 | 6 | 119 | 65 |
| Core libraries and engines | [13-core.md](parity/13-core.md) | 137 | 136 | 1 | 112 | 0 | 25 |
| **Total** | | **2299** | **2297** | **2** | **1362** | **298** | **639** |

The action areas hold 892 rows. The dialog area holds 258 rows. One capability can appear in several areas. A Gerber export is a `kicad-cli` command, an action, a dialog and a format. The totals count rows, not distinct capabilities. The per-stream table counts a row once for each stream that it names.

## Rows per stream

Use this table to size a stream. The first column is the roadmap wave.

| Wave | Stream | Rows |
| --- | --- | ---: |
| 1 | `canvas` | 60 |
| 1 | `clipper` | 1 |
| 1 | `font` | 5 |
| 1 | `gerber` | 2 |
| 1 | `libeval` | 1 |
| 1 | `pcb-io` | 290 |
| 1 | `project-io` | 16 |
| 1 | `sch-io` | 190 |
| 1 | `shapes` | 31 |
| 1 | `shell` | 23 |
| 2 | `app-wire` | 37 |
| 2 | `cli-mcp` | 1 |
| 2 | `connectivity` | 5 |
| 2 | `engine-core` | 16 |
| 2 | `pcb-scene` | 29 |
| 2 | `polyset` | 1 |
| 2 | `sch-connectivity` | 13 |
| 2 | `sch-scene` | 12 |
| 3 | `drc` | 194 |
| 3 | `erc` | 86 |
| 3 | `fab` | 51 |
| 3 | `pcb-edit` | 110 |
| 3 | `sch-edit` | 96 |
| 4 | `editors` | 114 |
| 4 | `router` | 41 |
| 4 | `zones` | 11 |
| 5 (topic only) | `w5:3d-viewer` (3D viewer) | 59 |
| 5 (topic only) | `w5:step-export` (STEP export) | 6 |
| 5 (topic only) | `w5:spice` (SPICE through ngspice) | 46 |
| 5 (topic only) | `w5:importers` (importers (Eagle, Altium, EasyEDA)) | 16 |
| 5 (topic only) | `w5:gerber-viewer-ui` (Gerber viewer UI) | 45 |
| 5 (topic only) | `w5:calculators` (calculators) | 34 |
| 5 (topic only) | `w5:drawing-sheet-editor` (drawing-sheet editor) | 20 |
| 5 (topic only) | `w5:ipc-api` (compatibility with KiCad's IPC API) | 72 |
| none | unassigned | 639 |

## Files

- [1. kicad-cli commands](parity/01-cli.md): 42 rows
- [2. Actions: PCB editor and footprint editor](parity/02-actions-pcb.md): 353 rows
- [3. Actions: schematic editor, symbol editor and simulator](parity/03-actions-sch.md): 226 rows
- [4. Actions: shared framework](parity/04-actions-common.md): 189 rows
- [5. Actions: Gerber viewer, drawing-sheet editor, project manager, 3D viewer, footprint assignment](parity/05-actions-apps.md): 124 rows
- [6. Design rule checks](parity/06-drc.md): 186 rows
- [7. Electrical rule checks](parity/07-erc.md): 79 rows
- [8. File formats, importers, exporters, plotters, netlists](parity/08-formats.md): 96 rows
- [9. Item types](parity/09-items.md): 59 rows
- [10. Item properties (`PROPERTY_MANAGER` registrations)](parity/10-properties.md): 360 rows
- [11. Dialogs and panels](parity/11-dialogs.md): 258 rows
- [12. Other programs and services](parity/12-programs.md): 190 rows
- [13. Core libraries and engines](parity/13-core.md): 137 rows
- [Features with no stream](parity/14-unassigned.md): 639 rows, one table row each

## Not assigned to any stream

639 of 2299 rows have no stream. The table below groups them by theme. Each theme names the roadmap stream whose scope is nearest. The nearest stream is a suggestion, not an assignment. [docs/parity/14-unassigned.md](parity/14-unassigned.md) lists every row with its source file and oracle.

### Themes by nearest stream

| Nearest stream | Theme | Rows | Features |
| --- | --- | ---: | --- |
| `canvas` | Interactive drawing overlays (rulers, assistants, snap indicators, construction geometry) | 2 | Interactive drawing overlays: arc and Bezier assistants, rulers, snap indicator, construct; Space mouse input for the 2D editors (SpaceNav and NavLib) |
| `canvas` | Measure tool | 1 | Measure Tool |
| `libeval` | Text variable and text expression evaluation | 2 | Text variables and expansion; Schematic expression evaluation (net name expressions) |
| `pcb-io` | Embedded files in boards, schematics and libraries | 5 | Embedded Files; Remove File; Extract File; Embedded files in boards, schematics, footprints and symbols (compressed payloads); Embedded file compression |
| `pcb-io` | Append a board file to the open board | 1 | Append Board... |
| `pcb-io` | Board repair | 1 | Repair Board |
| `pcb-io` | Pre-S-expression KiCad formats (not the older S-expression versions) | 1 | Legacy board `.brd` and legacy footprint library `.mod` |
| `pcb-io` | Hashing for file integrity and uuid derivation | 1 | MD5 hash |
| `project-io` | Setup panels (board and schematic constraints, stackup, net classes, formats, library tables, paths) | 20 | **Dielectric Material Characteristics**; **Board finish**; **Board stackup**; **Assign component classes**; **Setup constraints**; **Setup defaults**; **Setup dimensions**; **Setup formatting**; **Setup layers**; **Setup mask and paste**; **Setup rules**; **Setup text and graphics**; **Setup tracks and vias**; **Setup buses**; **Template fieldnames**; **Configure Paths**; **Embedded files**; **Setup netclasses**; **Text variables** |
| `project-io` | Project manager and start dialogs | 15 | **Auto-Save Recovery**; **Data collection**; **Maintenance**; **Packages and updates**; **Startwizard libraries**; **Startwizard privacy**; **Startwizard settings**; **Project Template Selector**; **Update Available**; **Kicad launcher**; **Manage Repositories**; **Plugin And Content Manager**; **Applying Package Changes**; **Packages view**; **Package** |
| `project-io` | Project templates, archives, demos and git-backed projects | 8 | Clone Project from Repository...; Open Demo Project...; Archive Project...; Unarchive Project...; Browse Project Files; Project manager: Project templates (create project from template, template selector); Project manager: Project import of non-KiCad projects; Project archiver (zip of project files) |
| `project-io` | Version control integration | 6 | **Git Authentication Required**; **Git Repository**; **Git repos**; Project manager: Version control: init, clone, commit, branch, switch, push, pull, revert,; Board merge for version control; Git integration core (libgit2 backend, status, commit, branches, push, pull, clone, revert |
| `project-io` | Local history | 4 | Restore Project from Local History...; Local History; Project manager: Local history pane (project snapshots, restore); Local history (autosave snapshots, restore) |
| `project-io` | Autosave, backups, lock files | 3 | Rescue; Autosave, backup zip and lock file; Atomic save and file lock |
| `project-io` | Plugin and content manager | 3 | Project manager: Update manager (new release notice); Project manager: Plugin and Content Manager: repositories, package install, update, remove; Project manager: Start wizard (libraries, privacy, settings) |
| `project-io` | Board setup (stackup, constraints, rules, net classes) as an editing surface | 1 | Board Setup... |
| `project-io` | Net class assignment from the canvas | 1 | Assign Netclass... |
| `project-io` | Schematic setup (formatting, field templates, constraints, net classes) as an editing surface | 1 | Schematic Setup... |
| `project-io` | Project manager | 1 | Project manager: Project tree (files, directories, open with, rename, delete, copy) |
| `project-io` | Remote symbol providers | 1 | Project manager: Remote providers (OAuth, secure token store, remote symbols) |
| `project-io` | Design variants | 1 | Design variants (default variant, per-variant DNP and fields) |
| `sch-io` | Database and HTTP symbol libraries | 3 | Database library `.kicad_dbl` (symbol source from a database); HTTP library `.kicad_httplib`; HTTP and database library connections (fields from a remote or SQL source) |
| `sch-io` | Pre-S-expression KiCad formats (not the older S-expression versions) | 2 | Legacy schematic `.sch` and legacy symbol library `.lib` + `.dcm`; Legacy symbol library reader |
| `sch-io` | Save sheet copy | 1 | Save Current Sheet Copy As... |
| `shapes` | Board outline and shape repair | 1 | Board outline repair and shape fixing |
| `shell` | Preferences and appearance panels | 20 | **Display options**; **Edit options**; **Pcbnew action plugins**; **Pcbnew display origin**; **Eeschema display options**; **Eeschema editing options**; **Color Picker**; **Grid settings**; **Page Settings**; **Plugin options**; **Title**; **Color settings**; **Common settings**; **Gal options**; **Mouse settings**; **Plugin settings**; **Spacemouse**; **Toolbar customization**; **About** |
| `shell` | Generic common dialogs | 8 | **Report**; **Display html text**; **Paste Special**; **Text entry**; **Eda list dialog**; **Eda reorderable list dialog**; **Image editor** |
| `shell` | Help, about, donate and bug report | 7 | Show Bus Syntax Help; Getting Started with KiCad; Help; About KiCad; Get Involved; Donate; Report Bug |
| `shell` | Drag-and-drop import | 5 | `pcbnew.Control.DdAppendBoard` (internal event, no label); `pcbnew.Control.ddImportFootprint` (internal event, no label); `eeschema.EditorControl.ddAppendFile` (internal event, no label); `eeschema.EditorControl.ddAddImage` (internal event, no label); `eeschema.EditorControl.ddImportGraphics` (internal event, no label) |
| `shell` | Internal events | 4 | `common.Interactive.updateMenu` (internal event, no label); `common.Control.activatePointEditor` (internal event, no label); `common.Control.updateFind` (internal event, no label); Select Columns... |
| `shell` | External text editor integration | 2 | Edit in a Text Editor...; Open Text Editor |
| `shell` | Application settings and colour themes | 2 | Application settings JSON; Settings manager (load, save, migrate, backup of JSON settings) |
| `shell` | Properties panel | 1 | Properties |
| `shell` | Open datasheet link | 1 | Show Datasheet |
| `shell` | Plugin and content manager | 1 | Plugin and Content Manager |
| `shell` | Process architecture for multi-program suite | 1 | Embedded kiface / kiway plugin architecture (frames talk through KIWAY) |
| `app-wire` | Cross-probe between schematic and board (switch editor, select on the other side, selection sync) | 10 | Switch to Schematic Editor; `pcbnew.InteractiveSelection.SyncSelection` (internal event, no label); `pcbnew.InteractiveSelection.SyncSelectionWithNets` (internal event, no label); Sheet; Items in Same Hierarchical Sheet; Select on Schematic; `eeschema.InteractiveSelection.SyncSelection` (internal event, no label); Switch to PCB Editor; Select on PCB; Cross-probing between schematic and board |
| `app-wire` | Hierarchy navigation | 9 | Change Sheet; Enter Sheet; Leave Sheet; Navigate Up; Navigate Back; Navigate Forward; Previous Sheet; Next Sheet; Hierarchy Navigator |
| `app-wire` | Find, search and replace | 8 | Search; Find; Find and Replace; Find Next; Find Previous; Find Next Marker; Replace and Find Next; Replace All |
| `app-wire` | Net navigator panel | 2 | Net Navigator; Net navigator |
| `app-wire` | Net inspector panel | 1 | Net Inspector |
| `cli-mcp` | Jobsets | 39 | `kicad-cli jobset run` : Runs a jobset file; New Jobset File...; Open Jobset File...; Job set file `.kicad_jobset`; Job type `export_pcb_3d`; Job type `export_pcb_drill`; Job type `export_pcb_dxf`; Job type `export_pcb_gencad`; Job type `export_pcb_gerber`; Job type `export_pcb_gerbers`; Job type `export_pcb_ipc2581`; Job type `export_pcb_ipcd356`; Job type `export_pcb_odb`; Job type `export_pcb_pdf`; Job type `export_pcb_plot`; Job type `export_pcb_pos`; Job type `export_pcb_ps`; Job type `export_pcb_stats`; Job type `export_pcb_svg`; Job type `export_sch_bom`; Job type `export_sch_netlist`; Job type `export_sch_plot`; Job type `export_sch_pythonbom`; Job type `fp_export_svg`; Job type `fp_upgrade`; Job type `pcb_drc`; Job type `pcb_import`; Job type `pcb_render`; Job type `pcb_upgrade`; Job type `sch_erc`; Job type `sch_upgrade`; Job type `special_copyfiles`; Job type `special_execute`; Job type `sym_export_svg`; Job type `sym_upgrade`; Jobsets: Jobset runner (sequential jobs, stop on error, per-output selection); Jobsets: Jobs output: folder and archive; Jobsets: Job registry and dispatcher; Jobsets: Jobset editor panel |
| `cli-mcp` | Jobset dialogs | 7 | **Board stats job**; **Render PCB Job Options**; **Rc job**; **Copy Files Job Settings**; **%s Destination**; **Execute Command Job Settings**; **Jobset Run Log** |
| `cli-mcp` | Reports (board statistics, `.rpt` board report) | 3 | `kicad-cli pcb export stats` : Generate a board statistics report; Show Board Statistics; Board statistics report |
| `connectivity` | Multichannel layout and from-to cache | 1 | From-to cache and topology match (multichannel) |
| `engine-core` | Macro record and replay | 1 | Macro file `.mcr` |
| `engine-core` | Property manager (reflection used by the properties panel, multi-edit, DRC expressions) | 1 | Property manager: `PROPERTY_MANAGER`, inspectable items, property holders |
| `pcb-scene` | Internal events | 1 | `pcbnew.Control.rehatchShapes` (internal event, no label; scope context) |
| `sch-connectivity` | BOM plugin scripts | 3 | `kicad-cli sch export python-bom` : Export the legacy BOM XML format used in the schematic; Legacy Python BOM XML; BOM and netlist plugin scripts shipped with KiCad (CSV, HTML, TXT BOMs, round-robin value, |
| `sch-connectivity` | Net item navigation | 2 | Next Net Item; Previous Net Item |
| `sch-scene` | Internal events | 2 | `eeschema.EditorControl.restartMove` (internal event, no label); `eeschema.EditorControl.updateNetHighlighting` (internal event, no label) |
| `sch-scene` | Clipboard export of the sheet | 1 | Export Drawing to Clipboard |
| `drc` | DRC rule editor | 35 | DRC Rule Editor; DRC rule editor: dialog drc rule editor; DRC rule editor: abs length two overlay panel; DRC rule editor: allowed orientation overlay panel; DRC rule editor: bitmap overlay panel; DRC rule editor: bool input overlay panel; DRC rule editor: condition group panel; DRC rule editor: condition row panel; DRC rule editor: custom rule panel; DRC rule editor: matched length diff pair overlay panel; DRC rule editor: min txt ht th overlay panel; DRC rule editor: numeric input overlay panel; DRC rule editor: object selector panel; DRC rule editor: overlay field; DRC rule editor: panel matcher; DRC rule editor: permitted layers overlay panel; DRC rule editor: routing width overlay panel; DRC rule editor: rtg diff pair overlay panel; DRC rule editor: rule loader; DRC rule editor: rule saver; DRC rule editor: validator checkbox list; DRC rule editor: validator combo ctrl; DRC rule editor: validator min max ctrl; DRC rule editor: validator min preferred max ctrl; DRC rule editor: validator numeric ctrl; DRC rule editor: via style overlay panel; DRC rule editor: vias under smd overlay panel; DRC rule editor: drc rule editor utils; DRC rule editor: panel drc group header; DRC rule editor: panel drc group header base; DRC rule editor: panel drc rule editor; DRC rule editor: panel drc rule editor base; **Drc group header**; **Drc rule editor**; **Rule editor dialog** |
| `drc` | Component classes | 1 | Component classes: assignment rules, cache and manager |
| `fab` | Interchange exports not named by the fab stream (GenCAD, IDF, Hyperlynx, VRML, footprint associations) | 13 | `kicad-cli pcb export gencad` : Export the PCB in Gencad format; Export GenCAD...; Export VRML...; Export IDFv3...; Export Footprint Association (.cmp) File...; Hyperlynx...; GenCAD export; IDF export; Hyperlynx export; VRML export; Footprint associations export; **Export IDFv3**; **VRML Export Options** |
| `fab` | Printing and schematic plotting (system printer, SVG, PDF, PS, DXF, HPGL) | 12 | `kicad-cli sch export dxf` : Export DXF; `kicad-cli sch export hpgl` : Export HPGL; `kicad-cli sch export pdf` : Export PDF; `kicad-cli sch export ps` : Export PS; `kicad-cli sch export svg` : Export SVG; Print...; Fab plot of the schematic (SVG, PDF, PS, DXF, HPGL); **Plot Schematic**; **Print**; **Printer list**; Board print (printer output) |
| `fab` | Reports (board statistics, `.rpt` board report) | 3 | Footprint Report (.rpt)...; Show Footprint Associations; Board report file `.rpt` |
| `fab` | Drill and place-file origin | 3 | Drill/Place File Origin; Reset Drill Origin; `pcbnew.EditorControl.drillSetOrigin` (internal event, no label; scope context) |
| `fab` | Library item SVG export | 2 | `kicad-cli sym export svg` : Exports the symbol or entire symbol library to SVG; Footprint and symbol SVG export |
| `pcb-edit` | PCB editor dialogs and panels not named by a stream | 36 | **Barcode Properties**; **Geographical Reannotation**; **Board Statistics**; **Cleanup Graphics**; **Cleanup Tracks and Vias**; **Create Array**; **Pad Enumeration Settings**; **Update Footprints from Library**; **Filter Selected Items**; **Find**; **Footprint Associations**; **Delete Items**; **Edit Text and Graphic Properties**; **Set Track and Via Properties**; **Edit Mapping of Imported Layers**; **Select Layer**; **Migrate 3D Models**; **Move Item**; **Generate Multichannel Rule Areas**; **Repeat Multichannel Layout**; **Offset Item**; **Outset Items**; **Position Relative To Reference Item**; **Produce pcb**; **Push Pad Properties**; **Reference Image Properties**; **Swap Layers**; **Table Cell Properties**; **Table Properties**; **Target Properties**; **Unused Pads**; **Rule area properties keepout**; **Rule area properties placement**; **Import Vector Graphics File**; **Appearance controls**; **Selection filter** |
| `pcb-edit` | Global edit and cleanup operations (update/change footprints, swap layers, bulk edit, delete, cleanup, migrate 3D models) | 13 | Update Footprint...; Update Footprints from Library...; Migrate 3D Models...; Remove Unused Pads...; Change Footprint...; Change Footprints...; Swap Layers...; Edit Track & Via Properties...; Edit Text & Graphics Properties...; Global Deletions...; Cleanup Tracks & Vias...; Cleanup Graphics...; Track and graphics cleanup |
| `pcb-edit` | Geometry editing tools (fillet, chamfer, dogbone, polygon boolean, heal, extend, vertex edit) | 11 | Fillet Tracks; Fillet Lines...; Chamfer Lines...; Dogbone Corners...; Simplify Polygons; Edit Corners...; Heal Shapes; Extend Lines to Meet; Merge Polygons; Subtract Polygons; Intersect Polygons |
| `pcb-edit` | Align and distribute | 10 | Align to Top; Align to Bottom; Align to Left; Align to Right; Align to Vertical Center; Align to Horizontal Center; Distribute Horizontally by Centers; Distribute Horizontally with Even Gaps; Distribute Vertically with Even Gaps; Distribute Vertically by Centers |
| `pcb-edit` | Tables | 10 | Add Row Above; Add Row Below; Add Column Before; Add Column After; Delete Row(s); Delete Column(s); Merge Cells; Unmerge Cells; Edit Table...; Export Table to CSV |
| `pcb-edit` | Groups | 8 | Group Items; Ungroup Items; Add Items; Remove Items; Enter Group; Leave Group; `common.Groups.groupProperties` (internal event, no label); `common.Groups.selectNewGroupMember` (internal event, no label) |
| `pcb-edit` | Convert tools (selection to polygon, zone, rule area, lines, arc, tracks, outsets) | 7 | Create Polygon from Selection...; Create Zone from Selection...; Create Rule Area from Selection...; Create Lines from Selection...; Create Arc from Selection; Create Tracks from Selection; Create Outsets from Selection... |
| `pcb-edit` | Items the pcb-edit scope does not name (barcode, characteristics table, stackup table, point, reference image, table) | 7 | Add Barcode; Add Board Characteristics; Add Stackup Table; Place Point; Place Reference Images; Draw Tables; Board tables: board characteristics table and stackup table items |
| `pcb-edit` | Microwave tools (gap, stub, shape, line) | 6 | Draw Microwave Gaps; Draw Microwave Stubs; Draw Microwave Arc Stubs; Draw Microwave Polygonal Shapes; Draw Microwave Lines; Microwave footprints: gap, stub, arc stub, polygonal shape, inductor |
| `pcb-edit` | Swap and pack tools | 4 | Swap; Swap Pad Nets; Swap Gate Nets; Pack and Move Footprints |
| `pcb-edit` | Import of DXF and SVG graphics | 3 | Import Graphics...; `pcbnew.InteractiveDrawing.ddImportGraphics` (internal event, no label); Graphics import (DXF, SVG) into the board, schematic, footprint, symbol |
| `pcb-edit` | Find-and-move, duplicate with pad increment | 3 | Get and Move Footprint; Duplicate and Increment; Skip |
| `pcb-edit` | Autoplacer | 3 | Place Selected Footprints; Place Off-Board Footprints; Autoplacer and footprint spreading |
| `pcb-edit` | Array creation | 2 | Create Array...; Array number providers and array options |
| `pcb-edit` | Position relative to a reference | 2 | Position Relative To...; Interactive Offset Tool |
| `pcb-edit` | Multichannel layout (placement rule areas, repeat layout) | 2 | Generate Placement Rule Areas...; Repeat Layout... |
| `pcb-edit` | Board reannotation | 1 | Geographical Reannotate... |
| `pcb-edit` | Clipboard | 1 | Clipboard formats (KiCad clipboard for boards, schematics, symbols, footprints) |
| `sch-edit` | Footprint assignment tool (CvPcb) | 21 | `cvpcb.Control` (internal event, no label); View Selected Footprint; Manage Footprint Association Files...; Save to Schematic; Save to Schematic and File; `cvpcb.Control.changeFocusRight` (internal event, no label; key Tab); `cvpcb.Control.changeFocusLeft` (internal event, no label; key Shift+static_cast<int>( WXK; Select Next Unassigned Symbol; Select Previous Unassigned Symbol; Assign Footprint; Automatically Assign Footprints; Delete Footprint Assignment; Delete All Footprint Assignments; Use symbol footprint filters; Filter by pin count; Filter by library; Footprint assignment file `.cmp` and equivalence file `.equ`; **Config equfiles**; **Footprint Assignment Conflicts**; Footprint assignment: auto-association by footprint filters and equivalence files; Footprint assignment: footprint viewer with 3D preview |
| `sch-edit` | Schematic editor dialogs and panels not named by a stream | 13 | **Update Symbols from Library**; **Database Library Settings**; **Edit Text and Graphic Properties**; **Image Properties**; **Migrate Buses**; **Find**; **Symbol Fields Table**; **Table Cell Properties**; **Table Properties**; **Import Vector Graphics File**; **Synchronize sheet pins and hierarchical labels**; **Sync sheet pins**; **Sch selection filter** |
| `sch-edit` | Schematic text, graphics, tables, images and rule areas | 9 | Draw Text; Draw Text Boxes; Draw Tables; Draw Rectangles; Draw Circles; Draw Arcs; Draw Bezier Curve; Place Images; Draw Rule Areas |
| `sch-edit` | Other schematic edit tools (repeat, autoplace fields, net class, break wire, slice, cleanup) | 9 | Repeat Last Item; Autoplace Fields; Assign Netclass...; Find in Net Navigator; Cleanup Sheet Pins; Edit Text & Graphics Properties...; Break; Slice; Autoplace fields |
| `sch-edit` | Align and distribute | 7 | Align Items to Grid; Align to Top; Align to Bottom; Align to Left; Align to Right; Align to Horizontal Center; Align to Vertical Center |
| `sch-edit` | Convert between label and text types | 6 | Change to Label; Change to Directive Label; Change to Hierarchical Label; Change to Global Label; Change to Text; Change to Text Box |
| `sch-edit` | Hierarchical sheet management (from file, sync pins, import) | 5 | Draw Sheet from File; Autoplace All Sheet Pins; Sync Selected Sheet Pins...; Sync All Sheet Pins...; Import Sheet... |
| `sch-edit` | Increment and decrement of text | 5 | Increment; Increment Primary; Decrement Primary; Increment Secondary; Decrement Secondary |
| `sch-edit` | Swap tools | 4 | Swap; Swap Pins; Swap Pin Labels; Swap Unit Labels |
| `sch-edit` | Change and update symbols from library | 4 | Change Symbols...; Update Symbols from Library...; Change Symbol...; Update Symbol... |
| `sch-edit` | Pin tools (stacked pins, pin table, De Morgan) | 4 | Cycle Body Style; Pin Table...; Convert Stacked Pins; Explode Stacked Pin |
| `sch-edit` | Design variants | 3 | Add Design Variant...; Remove Design Variant...; Edit Variant Description... |
| `sch-edit` | Text justification actions | 3 | Left Justify; Center Justify; Right Justify |
| `sch-edit` | Footprint assignment | 2 | Assign Footprints...; Import Footprint Assignments... |
| `sch-edit` | Symbol unit cycling | 2 | Previous Symbol Unit; Next Symbol Unit |
| `sch-edit` | Bus unfold and graphic lines | 2 | Unfold from Bus; Draw Lines |
| `sch-edit` | Netlist file import into the board | 1 | Import Netlist... |
| `sch-edit` | Page numbering and sheet settings | 1 | Edit Sheet Page Number... |
| `sch-edit` | Import of DXF and SVG graphics | 1 | Import Graphics... |
| `sch-edit` | Page settings and title block | 1 | Page Settings... |
| `sch-edit` | Back-annotation from board to schematic | 1 | Update Schematic from PCB... |
| `sch-edit` | Field tables and templates | 1 | Field data model (symbol fields table, library fields table, field templates) |
| `sch-edit` | Clipboard | 1 | Schematic clipboard (copy, paste, paste special, sheet copy) |
| `editors` | Design blocks | 29 | Place Design Block; Place Linked Design Block; Apply Design Block Layout; Save to Linked Design Block; Design Blocks; Save Board as Design Block...; Save Selection as Design Block...; Update Design Block from Board; Update Design Block from Selection; Delete Design Block; Properties...; Save Current Sheet as Design Block...; Update Design Block from Current Sheet; Draw Sheet from Design Block; Design block `.kicad_block` and library `.kicad_blocks`; **Design Block Properties**; **Group Properties**; **Design block lib table**; Design blocks: Design block library (read, write, tree, search, info); Design blocks: Design block panel (place, save from sheet or selection, update from board ; Design blocks: Linked design blocks (apply layout, save to linked block) |
| `editors` | Image converter | 6 | Image Converter; **Bitmap2cmp panel**; Image converter: Bitmap to footprint (silkscreen or other layers, threshold, negative, sca; Image converter: Bitmap to symbol; Image converter: Bitmap to drawing sheet; Image converter: Bitmap to PCB layer image |
| `editors` | Footprint wizards | 5 | Show wizards selector; Reset wizard parameters; Select previous wizard page; Select next wizard page; Export footprint to editor |
| `editors` | Remote symbol providers | 3 | Remote Symbols; Authentication for remote providers: OAuth loopback server, PKCE, session, secure token st; Remote symbol download and import |
| `editors` | Symbol rescue and remap | 3 | Rescue Symbols...; Remap Legacy Library Symbols...; Project rescue of cached symbols |
| `editors` | Footprint cycling in the footprint editor | 2 | Display previous footprint; Display next footprint |
| `editors` | Symbol library link editing | 1 | Bulk Edit Symbol Library Links... |
| `router` | Generator framework (tuning patterns and other parametric items) | 9 | Update All Tuning Patterns; Rebuild All Generators; Rebuild Selected Generators; `pcbnew.Generator.genStartEdit` (internal event, no label; scope context); `pcbnew.Generator.genUpdateEdit` (internal event, no label; scope context); `pcbnew.Generator.genFinishEdit` (internal event, no label; scope context); `pcbnew.Generator.genCacnelEdit` (internal event, no label; scope context); `pcbnew.Generator.genRemove` (internal event, no label; scope context); Generators Manager |
| `router` | Unroute selected tracks | 2 | Unroute Selected; Unroute Segment |
| `zones` | Zone management (merge, duplicate, priority order) | 7 | Merge Zones; Duplicate Zone onto Layer...; Move to Top; Raise; Lower; Move to Bottom; Zone utilities: merge, outline fix, undo helpers |
| `zones` | Zone and rule-area dialogs (not fill) | 6 | **Non Copper Zone Properties**; **Rule Area Properties**; **Setup zones**; **Setup zone hatch offsets**; **Zone properties**; **Zone Manager** |
| `zones` | Zone and rule-area outline drawing (the zones stream owns fills only) | 4 | Draw Filled Zones; Draw Rule Areas; Add a Zone Cutout; Add a Similar Zone |
| `zones` | Zone manager panel | 1 | Zone Manager... |
| `w5:3d-viewer` | Collect 3D model files | 1 | Collect And Embed 3D Models |
| `w5:drawing-sheet-editor` | Drawing sheet model and renderer (used by plots, not only by the editor) | 2 | Drawing sheet file `.kicad_wks` (parser, model, writer); Other item: Drawing sheet items WSG_LINE, WSG_RECT, WSG_POLY, WSG_TEXT, WSG_BITMAP, WSG_PA |
| `w5:importers` | Importers outside the roadmap list (Eagle, Altium, EasyEDA) | 13 | Import: EasyEDA (JLCEDA) Pro project; Import: Solidworks PCB `.SWPcbDoc`; Import: CADSTAR PCB archive `.cpa`; Import: Allegro `.brd`; Import: Fabmaster `.txt`, `.fab`; Import: P-CAD 200x ASCII `.pcb`; Import: PADS ASCII and binary `.pcb`; Import: gEDA / Lepton PCB `.pcb` and footprint `.fp`; Import: EasyEDA (JLCEDA) Pro schematic and library; Import: CADSTAR schematic archive `.csa` and parts library; Import: LTspice schematic `.asc`; Import: PADS Logic schematic and library; Import: gEDA / Lepton schematic `.sch` |
| `w5:ipc-api` | Python scripting and action plugins | 3 | Open Plugin Directory; Scripting Console; Python scripting: embedded interpreter, `pcbnew` module (SWIG), action plugins, scripting console |
| `w5:step-export` | 3D mesh and CAD exports other than STEP | 9 | `kicad-cli pcb export 3dpdf` : Export PDF; `kicad-cli pcb export brep` : Export BREP; `kicad-cli pcb export glb` : Export GLB (binary GLTF); `kicad-cli pcb export ply` : Export PLY; `kicad-cli pcb export stl` : Export STL; `kicad-cli pcb export u3d` : Export U3D; `kicad-cli pcb export vrml` : Export VRML; `kicad-cli pcb export xao` : Export XAO; 3D mesh and CAD exports: BREP, XAO, PLY, STL, GLB, U3D, 3D PDF |

### Wave 5 topics that have no stream

The roadmap names these eight topics for wave 5. It defines no stream, owner, gate or source list for them. Their rows are not in the unassigned count, because the roadmap does name the topic. Each topic needs a stream definition before a delegate can start.

| Topic | Rows | Source directories |
| --- | ---: | --- |
| 3D viewer | 59 | `3d-viewer/`, `plugins/3d/` |
| STEP export | 6 | `pcbnew/exporters/step/` |
| SPICE through ngspice | 46 | `eeschema/sim/`, `eeschema/netlist_exporters/netlist_exporter_spice*.cpp` |
| importers (Eagle, Altium, EasyEDA) | 16 | `pcbnew/pcb_io/{eagle,altium,easyeda}`, `eeschema/sch_io/{eagle,altium,easyeda}`, `common/io/{eagle,altium,easyeda}` |
| Gerber viewer UI | 45 | `gerbview/` |
| calculators | 34 | `pcb_calculator/` |
| drawing-sheet editor | 20 | `pagelayout_editor/`, `common/drawing_sheet/` |
| compatibility with KiCad's IPC API | 72 | `api/`, `common/api/`, `pcbnew/api/`, `eeschema/api/` |

### Gaps in the roadmap that need a decision

These gaps follow from the theme table. They are ordered by the size of the missing KiCad scope.

1. **Dialog and panel contents.** The roadmap has no stream for setup, preferences, properties and tool dialogs. They hold most of what the user can set. Decide whether each editing stream owns the dialogs of its items, or whether one UI stream owns all dialogs.
2. **Item kinds that the pcb-edit and sch-edit scope text does not name.** These are barcodes, tables, reference images, points, groups, design blocks, rule areas, generators and schematic graphics.
3. **Edit tools beyond move, rotate, flip, delete and properties.** These are align and distribute, arrays, fillet and chamfer, polygon booleans, global edits, cleanup, swap, pack, multichannel, microwave, the autoplacer and the wizards.
4. **Interchange formats.** These are GenCAD, IDF, Hyperlynx, VRML, GLB, STL, PLY, BREP, XAO, U3D, 3D PDF, the board report, schematic plots (SVG, PDF, PS, DXF, HPGL), and the SVG export of footprints and symbols.
5. **Suite services.** These are jobsets, design variants, local history, version control, project templates and archives, the plugin and content manager, the text-variable expression evaluator, settings and colour themes, autosave and lock files, embedded files, printing and scripting.
6. **Importers outside Eagle, Altium and EasyEDA.** These are CADSTAR, PADS, P-CAD, Fabmaster, Allegro, gEDA, LTspice, Solidworks, EasyEDA Pro and the pre-S-expression KiCad formats.
7. **Cross-probe and hierarchy navigation.** These are selection sync between schematic and board, the net navigator, sheet navigation, and find and replace.
8. **The footprint assignment tool (CvPcb) and the image converter.**

## Stream pitfalls the oracles expose

- `kicad-cli` has no schematic importer, no zone-fill export, no router command and no calculator command. These features verify only by eye or by a KiCad QA test.
- `kicad-cli pcb drc --refill-zones` refills zones before it checks the board. It gives a fresh KiCad fill result for a board that stores no fill, but it does not write the fill polygons. The stored fills in the board file are the primary oracle for `zones`.
- `pcb export gerbers` and `pcb export drill` cover Gerber and Excellon. Specctra DSN, Specctra SES, IPC-2581 and ODB++ have no second oracle. The `fab` gate needs the independent raster compare from the plan.
- The netlist formats of `sch export netlist` are the only oracle for `sch-connectivity`. The option `pcb drc --schematic-parity` checks the board side of the netlist update.
