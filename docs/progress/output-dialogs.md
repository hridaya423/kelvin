# Output dialogs (lane output, app side)

Scope since 2026-11-20 22:40 (`docs/briefs/lanes.md` on `dev` `19fe6c78`): the dialogs of fab output, print, BOM, netlist, the job option dialogs, the Jobset editor panel and the image converter. The engine side of every command is in `lane-output.md` and `docs/progress/board-plot.md`, `fab-export.md`, `cli-jobs.md`.

Pattern: the shell's argument form (`shell/palette/form.rs`, `form_export.rs`, `JobSpec` and `ExportSpec`), as in Plot Schematic (`shell/plot.rs`). No second form system.

## The user's task (design bar, section 5, step 2)

Who, how often, shortest path. KiCad's dialog is the list of functions, not the model.

### Plot (board)

- Who: the engineer who sends the board to the fab or to a colleague. Once per board revision, a few times a week; many times in the last hour before a release.
- The task: "give me the files my fab wants". Not "set 40 plot options".
- Shortest path: open Plot, see the layers that the board needs already ticked (copper layers that the stack-up has, mask, paste, silk, edge cuts), see the files that will be written with their names, press Enter. Gerber is the first choice; the drill files are the next dialog in the same flow.
- Layer choice comes first and is a checklist with three quick choices (All, Copper, None); the rest of the options sit under the format, and only the options of the chosen format show (Gerber: X2, netlist attributes, Protel extensions, job file; PDF, SVG, DXF, PostScript: mirror, negative, drawing sheet, one file per layer or one file for all).
- The preview is the list of files with the layer names; the errors come before the write: an unsaved board ("Unsaved changes are not in the plot: save first."), no layer chosen, an output folder that cannot be made.
- Keyboard: Tab through the list; Space toggles a layer; Enter plots; Escape closes. The settings of the last plot of the project stay (the dialog memory of the shell).

### Generate Drill Files

- Who: same engineer, right after Plot; same frequency.
- Shortest path: open, the folder is the folder of the plot, the format is Excellon (the fab default), Enter. The option group of each format shows only for that format.

### Generate Placement Files

- Who: the engineer who sends the board for assembly. Once per assembly order.
- Shortest path: open, units mm, format CSV (KiCad's default is ASCII; the choices stay KiCad's), Enter.

### Jobset editor panel

- Who: the engineer who repeats the same outputs on every release. Once per project to set up, then once per release.
- Shortest path: a list of the jobs with a Run button on each and one on top for all; add a job from the same palette that lists the output commands.

## State of the work

See "Progress" below; updated at each commit.

## Progress

### Round 1 (2026-11-20 23:05): Plot, Generate Drill Files, Generate Placement Files

Built on the shell's argument form. Palette commands: Plot (`Action::Plot`, board view), Generate Drill Files (`Action::GenerateDrill`), Generate Placement Files (`Action::GeneratePosition`). Code: `shell/plot_board.rs`, `shell/fab_board.rs`, `shell/job_run.rs`, `shell/palette/form_many.rs` (a field with one tick per pick: the layer list with All, Copper, None and the count), `form_export.rs` (the options of a job and the preview of what it writes).

- Plot: the format comes first, then the layer list (ticked from the board's plot settings, swatch of the layer colour), then the options of the chosen format only (Gerber: X2, netlist attributes, Protel extensions, job file; PDF, SVG, DXF, PostScript: their own), then the options common to all formats, then the DNP choice. The footer names the files that the plot writes, or the error: no layer chosen, board has unsaved changes.
- Drill: Excellon or Gerber X2; each format shows its own options.
- Placement: plain text, CSV, Gerber X3; the design variant field shows only when the board has variants.
- Test: `the_fab_forms_write_gerber_layers_drill_files_and_placement_files_and_name_errors_before_the_write` (`dialog_tests.rs`). `cargo test -p kelvin-app`: 222 pass.
- Snapshots judged (`D:/kelvin/snaps/output/`): `plot-board-1x.png`, `plot-board-pdf-1x.png`, `plot-board-none-1x.png`, `drill-files-1x.png`, `drill-files-gerber-1x.png`, `placement-files-1x.png`.
- Faults corrected after the first look: the layer swatches were missing on copper layers and shifted the labels of the others (the swatch now comes from the layer id and its slot is always reserved); the Gerber options sat below the fold behind the common options (format options now come first); the placement form showed an empty design-variant box on a board without variants (now hidden).
- Faults left: the drill form in Excellon mode is longer than the dialog and scrolls (the last rows meet the footer line without a scroll cue; the cue belongs to the shell's form component); the toggle rows keep the shell form's 58 px rhythm.

### Round 2 (2026-11-21 04:20): Jobset panel, IPC-2581, ODB++, 3D model, Export Netlist, worker jobs

- Jobs of the output forms now run on a worker thread (`Runner::Worker` in `palette/form.rs`; `form_export::poll` collects the result). The button reads "Working" until the job ends; Enter is ignored meanwhile. No cancel yet: closing the dialog does not stop the files that are written, and the line under the form says so. Headless runs and tests run the task inline.
- Jobset panel (`project_manager/jobset.rs`, pane `Pane::Jobset`): opens on a double click of a `.kicad_jobset` file; lists jobs with order and remove buttons, Add job (every registered type), Save, Run all, and one Generate button per destination. Test: `the_jobset_panel_adds_orders_removes_and_saves_the_jobs_of_a_jobset_file`. The tree menu keeps KiCad's rows (the test `several_rows_of_the_tree_...` pins them): no extra "Edit Jobs" row.
- Forms: Export IPC-2581 (`pcb.export_ipc2581`, file), Export ODB++ (file or folder), Export 3D Model (folder, format, origin, 20 options), Export Netlist (schematic view, eight formats, folder). Palette commands: `pcbnew.EditorControl.generateIPC2581File`, `generateODBPPFile`, `exportSTEP`, `eeschema.EditorControl.exportNetlist`.
- Snapshots judged: `export-ipc2581-1x.png`, `export-odb-1x.png`, `export-3d-model-1x.png`, `export-netlist-1x.png`, `manager-jobset-1x.png`, `manager-tree-jobs-1x.png`.
- Design-slop audit: no gradients, no decoration; one accent (the primary action); labels name the user's task; helper lines state units and defaults; every toggle shows On or Off in words.
- Faults found: in the manager scenes the board tool strip floats over the header of the pane and the project menu stays at the left (all manager scenes, also those that I did not touch; the manager lane owns it). The 3D form scrolls past "Export zones" without a scroll cue (shell form component, as in the drill form). The IPC-2581 form shows four empty BOM field boxes; they stay because the engine job takes them.

### Round 3 (2026-11-21 07:50): orchestrator's two items, job options in the jobset panel

- Plot form, PDF and SVG: "Output mode" is a choice of two (Color, Black and white), no switch (`plot_board.rs`; the board's plot setting picks the start value).
- Form scroll cue: the field area of every argument form fades at the edge that hides content (`scroll_edge_fade(24.0)` in `palette/form.rs`); the drill form shows "Map file format" fading under the footer.
- Jobset panel: a click on a job opens its description and every option of the job (toggles for booleans, text wells for the rest; numbers are checked, a bad value names the field). Test `the_jobset_panel_adds_orders_removes_and_saves_the_jobs_of_a_jobset_file` types a description and the output file name and reads them back from the saved file. Snapshot `manager-jobset-1x.png` judged: first look had no well around empty text fields, a duplicated Description row and a cut label; all three corrected.
- Faults left: option names come from the job keys (humanised), not KiCad's labels; choices of a job (drill shape, units) are free text; no per-job dialog like `dialog_render_job` yet.

### Round 4 (2026-11-21 08:20): Image converter

- Who, how often, shortest path: a designer who puts a logo or a drawing on a board, a symbol or a drawing sheet; a few times a project. Shortest path: Ctrl+B (or the manager's Image Converter row, or the palette), Load Source Image, look at the black and white picture while the slider moves, Export to File or to Clipboard. The format sits next to the picture, not behind a menu; the layer choice is live only for the footprint format.
- Engine `bitmap2component/`: potrace port (`potrace/decompose.rs`, `trace.rs`, `curve_fit.rs`, `mod.rs`) with KiCad's parameters (turdsize 0, opttolerance 0.2), the five writers, `BezierToPolyline`, `ImageSize`, the greyscale and the binarize step. Check: the curves equal the potracer 0.0.4 Python port to 1e-9 on two test bitmaps (a ring with an island, a blob with two holes: signs, areas, corner or curve tags and control points). The path order of potracer differs (it has no tree), so the first test also pins the C++ order (outline, hole, second outline, island) read from `pathlist_to_tree`.
- App `image_converter/`: three pictures (original, greyscale, black and white) drawn from `rune::Pixels`; the threshold slider and Negative update the pictures at once; size in mm, inch or DPI with the locked ratio of `OnSizeChangeX/Y`; format radio group; layer choice; export to file (native save dialog, extension added) and to clipboard (symbol paste format). Files: PNG with its PPI (pHYs), others (JPEG, BMP, GIF) through the `image` crate at 300 PPI.
- Snapshots judged: `image-converter-1x.png` (empty), `image-converter-loaded-1x.png`, `image-converter-footprint-1x.png` (inch, threshold 62, footprint layer choice live), `image-converter-greyscale-1x.png` (negative).
- Faults found and corrected: the left column ran into the footer (the layer row overlapped the status line): the dialog is taller, the column scrolls with a fade cue; the radio group repeated the "Output Format" label; the slider was a stub of the column width; the empty size fields read "0.0".
- Design-slop audit: no decoration, one accent (Export to File), every label is KiCad's wording, the empty state says what to do. Letterbox bars around the picture are the well colour, not part of the image.
- Open: see the ledger note of rows 12-programs "Image converter" (no oracle; wx greyscale rounding; density of non-PNG files; settings across runs; drop target).

Next: Jobset editor panel (`panel_jobset`), then Export 2581, ODB++, IDFv3, 3D model with progress, VRML options, Print, Bill of Materials, Export Netlist, the job option dialogs, the image converter.
