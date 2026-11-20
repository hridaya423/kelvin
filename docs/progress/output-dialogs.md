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

Nothing built yet in this scope. Order 1 of the orchestrator (ledger rows of my streams) comes first.
