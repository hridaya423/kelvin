# Lane `shell`: the app shell, palette, tools, inspector, layers, setup, project manager, dialogs

Read `lanes.md` first, then `ui.md`, section "Rules for these streams", and `docs/progress/app-wire.md`, sections "Directory map for UI streams" and "Decisions". Build directory: `C:/kelvin-build/target-shell` (release profile only). Lane index: `docs/progress/lane-shell.md`.

## The design bar

`docs/design-bar.md` is the standard of this lane; rule 13 of `lanes.md` says what is in force now. The first pass of each slice is your best pass (the five steps of `docs/design-bar.md`, section 5). No repeated polish loop on a finished slice, no reference collection, no wordmark and no intro film now: these wait for the user's phase, which starts after full parity.

In force now for tools and dialogs (app-tools, dialogs-pcb, dialogs-sch, setup-panels), because placement is structure: KiCad is the function list, not the model of interaction. A property changes in the inspector or in place on the canvas; a dialog is for a task with its own flow (plot, fab output, board setup); no dialog opens above another dialog; a reversible action has no confirmation; each control label names the action and its scope. For each KiCad dialog, decide first where its functions belong in Kelvin (inspector, canvas, palette, or a dialog), and record the decision with its reason in the progress file of the scope. Every field, default, unit, validation rule and result of the KiCad dialog stays reachable, and the KiCad keymap works.

## Step 0: merge order

| Scope | Branch | Head on 2026-11-18 |
| --- | --- | --- |
| app-wire | `t3/kelvin-app-wire` | `39f8e58` (WIP commit last, progress file only) |
| ui-palette | `t3/ui-palette-implementation` | `f95aec6` |
| app-tools | `t3/implement-app-tools` | `e44a252` |
| ui-inspector | `t3/ui-inspector-slice` | `1896f94` (WIP commit last, progress file only) |
| ui-layers | `t3/ui-layer-visibility` | `03e22ba` (WIP commit last) |
| setup-panels | `t3/implement-setup-panels` | `1e63ede` (WIP commit last, 11 files) |
| project-manager | `t3/project-manager-start-screen` | `f80b633` |

All seven edit the shared files `shell/mod.rs`, `model.rs`, `chrome.rs`, `keymap.rs`, `theme/`: these were append-only by rule, so keep both sides. After step 0, write a snapshot of every scene that the merged shell has and judge each by eye before the "lane base" report: seven streams never ran together.

## Scopes, in order

1. **app-wire** (blocks `ui-checks` of lane `checks`). Brief `app-wire.md`. Slice 2: DRC and ERC results reach the shell with markers on the canvas, and the four faults of slice 1 are fixed (hidden footprint fields drawn on the board, the toast over the violation detail, the inspector's cut last row, low contrast of the schematic at fit zoom). Report the functions and types that a checks panel uses.
2. **ui-palette** (blocks `dialogs-pcb` and `dialogs-sch`). Brief `ui.md`, section `ui-palette`. Slice 1: the palette and the argument form (`palette/form.rs`); report the function that shows a form for one command with defaults, validation text and remembered state. Then the hotkey editor and the menus.
3. **app-tools** (blocks the editor UIs of lanes `board` and `schematic`). Brief `ui.md`, section `app-tools`. Slice 1: the tool framework, selection, one move tool on the engine's `board_item.*` and schematic commands (do not write an edit in the app); name the module paths and the function that another editor uses to host the tools. The route tool starts when router-board slice 1 of lane `board` is on `dev-next`.
4. **ui-inspector**. Brief `ui.md`, section `ui-inspector`.
5. **ui-layers**. Brief `ui.md`, section `ui-layers`.
6. **setup-panels**. Brief `ui.md`, section `setup-panels`. It created `crates/app/src/setup/`; lane `checks` adds `setup/rule_editor/` there.
7. **project-manager**. Brief `ui.md`, section `project-manager`. The version control UI of lane `interchange` gives it one function for the status mark and the menu rows of a path.
8. **dialogs-pcb** and 9. **dialogs-sch** (new; start when slice 1 of ui-palette is in your lane). Brief `ui.md`, section "dialogs-pcb and dialogs-sch".

## Scope move of 2026-11-21 08:30

The orchestrator moved three scopes away from this lane, because it held about 770 of the 1,969 open ledger weight: `project-manager` goes to lane `output`; `dialogs-sch` and `ui-layers` go to lane `views`. Finish and tag the slice that you have in flight in one of them, name it in your report, and start no further row of those scopes. Your scopes are now `app-wire`, `ui-palette`, `app-tools`, `ui-inspector`, `setup-panels` and `dialogs-pcb`. A shared part of the shell that a moved scope needs (the form system, the palette, the inspector) stays yours: the other lane writes the need in its report.

## Scope move of 2026-11-22 16:21

The orchestrator moved the scope `setup-panels` to lane `checks`: this lane held 276 of the 1,138 open ledger weight and lane `checks` held 59. Start no row of `setup-panels`. No commit of this lane after the tag `3398aab1` touches the scope. Your scopes are now `app-wire`, `ui-palette` and `app-tools`. A shared part of the shell that the moved scope needs stays yours: lane `checks` asks for it in its progress file.

## Scope move of 2026-11-22 20:21

By the relay's order of 20:14: 15 open rows of `app-wire` go to lane output as the stream `app-files` (New, Open, Save As, Save a Copy, the three drop events, the two library browsers, Get Involved, Donate, Report Bug, unit handling, origin transforms, background jobs), and 24 go to lane plugins as the stream `app-events` (the internal events, the zoom actions of the plot area, Undo and Redo Last Zoom, Click, Double-click, Select Columns, Edit Grids, Search, the kiway architecture, cross-probing). The stream cell of each row names its owner.

## Scope move of 2026-11-23 03:14

12 open rows go to lane output as the stream `app-menus` (weight 27): the context menu of the schematic editor, the default hotkeys of the board editor, the Eeschema editing options, Toolbar customization, Collapse All, Expand All, Show Context Menu, Show Datasheet, Draw Bounding Boxes, the space mouse of the 2D editors, the 3D viewer preset colours, the board painter layers that differ. Lane shell keeps the selection tool, the tool framework, the grid helper, the rendering abstraction and the drawing overlays; the rows named "Kelvin speed target" wait for the polish phase.

## Scope move of 2026-11-23 08:00

Two rows of lane plugins are yours, in the stream `ui-palette`: the Scripting Console (`pcbnew.Control.showPythonConsole`) and Frame menu: Set Language (lane plugins made the translation engine `kelvin_engine::i18n`; the open part is in the row).

## Scope move of 2026-11-23 08:02

Rune change (the relay's decision of 2026-11-23 08:05; lane shell does it when its other rows are closed). Rune is MIT (file `LICENSE` of the pinned revision `eb5ae6c9`, read by the orchestrator). Put a copy of the Rune crates that must change, at the pinned revision, inside the repository under `vendor/rune` with its `LICENSE` file (source: `D:/kelvin/ref/rune`, read only), and point Cargo at it with a `[patch]` entry in the root `Cargo.toml`. Make the smallest change for each of four items: the repeat flag of a key event (row Tool framework: drop key auto-repeat), a drag with the secondary button (row Mouse settings: the right button drag action), styled spans in the text input (row Setup rules: syntax colouring and line numbers), the present mode of the window (row Rendering: present mode). The display size for Render PCB may use the same route if it is a few lines. Nothing goes to the Rune project: no issue, no pull request. List each changed Rune file and the reason in `vendor/rune/KELVIN-CHANGES.md`. The two rows Mouse settings: the right button drag action and Setup rules: syntax colouring come to you from lane views (stream `app-tools`).

## Scope move of 2026-11-23 12:56

The stream `setup-panels` is yours again (from lane checks, which works on the `pcbnew` board read calls): its rows whose note starts `unverified: ` (the Plugin settings rows, the colour settings, the common settings and the others), largest first. The Spacemouse row of the stream waits for a device.

## Scope move of 2026-11-23 16:58

Work order of the relay, 2026-11-23 16:50 and 16:54 (the user: "ok hmu as soon as its 100"; "i want to make sure 100% means like fully 100% is done"). 100 % means: every row is `done`; no row has an `unverified: ` note (its full gate ran on the whole corpus and passed, or its interactive test ran); the row list is complete against KiCad's own lists. Order of work in a lane: feature rows, then the set-aside rows (speed rows, database drivers, the 5 zone fills as an exact port, the Board painter layer), then the `unverified: ` list. The one exception: a Space mouse row closes with `unverified: no 3Dconnexion device`. No route round the session boundary (rule 31). Yours: the speed rows (Select item(s) click frame time, Board painter scene build time, GPU culling, per-layer primitive limit, level of detail, and the measured part of Window resize, present mode, adapter choice). For the measurement only, you may build the release profile in `C:/kelvin-build/target-shell-release` when drive C has 30 GB free; delete that folder when the rows are closed.
