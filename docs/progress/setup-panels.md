# setup-panels

Stream brief: `docs/briefs/ui.md`, section `setup-panels`. Branch `t3/implement-setup-panels`. Build directory
`C:/kelvin-build/target-setup-panels` (release only). Snapshots: `D:/kelvin/snaps/setup-panels/`. Scripts:
`D:/kelvin/setup-panels/` (`snap.sh`, `strip.sh`, `scripts/`).

## State

Slice 1 is written and in the first app build. Slice 2 and slice 3 are not started.

### Done

- Engine: the project file is part of the commit model. `Picker::Project` holds a snapshot of the `.kicad_pro`
  values, so a setup command undoes and redoes like an item edit, a batch with a failing call changes nothing, and a
  preview works. `Commit::edit_project` clones the file once per commit. `Engine::save` writes the project file when a
  command changed it. A diff names each changed section as `ItemChange { document: <name>.kicad_pro, id:
  "board.design_settings.rules", kind: "settings" }`.
- Engine commands in `crates/engine/src/core/setup.rs` (rows of `COMMANDS`):
  - `text_variables.set`, `net_classes.set`, `drc_severities.set`, `erc_severities.set`, `constraints.set`,
    `predefined_sizes.set`.
  - The query `setup {page}` returns each page in the form that its command takes.
- Engine tests: `cargo test --release -j 4 -p kelvin-engine --lib core::` gives 20 passed, 0 failed (7 setup tests on
  a private copy of `demos/pic_programmer`).
- App module `crates/app/src/setup/`: `mod.rs` (dialog, page tree, OK as one transaction, Cancel, page errors),
  `import.rs`, `fields.rs` (length fields as `UNIT_BINDER`), and one file per page: `text_variables.rs`,
  `net_classes.rs`, `severities.rs`, `constraints.rs`, `sizes.rs`.
- Shell: `Action::BoardSetup` (`pcbnew.EditorControl.boardSetup`) and `Action::SchematicSetup`
  (`eeschema.EditorControl.schematicSetup`) in `shell/keymap.rs`; scenes `board-setup*` and `schematic-setup*` in
  `shell/mod.rs`.

### Remaining

- Slice 1: build, snapshots of every page in both themes and at a narrow window, the no-change gate on three corpus
  projects, a scripted change per page against KiCad's bytes, the bench on jetson-agx-thor-baseboard, design-slop,
  then merge `dev-next` and report.
- Slice 1 details not done yet: a colour picker for net class colours (the swatch shows the colour), "Import colors
  from schematic", a file browser for the import (Rune's file dialog needs the `native-file-dialog` feature, which the
  app does not enable; the path is typed).
- Slice 2: stackup with impedance fields, layers, solder mask and paste, teardrops, length tuning patterns, component
  classes, custom rules editor.
- Slice 3: schematic setup pages (formatting, field name templates, buses, annotation, pin conflict map, BOM presets),
  page settings, preferences, paths, library tables.

## Decisions

- Command names have one dot (`noun.verb`), because the registry test of engine-core requires it. The brief's
  examples `board.setup.set` and `project.net_classes.set` have two.
- KiCad's Board Setup has no undo. Kelvin records each OK as one undo step labelled "Board Setup" or "Schematic
  Setup", because the command core makes every change through commits.
- The no-change gate holds by construction: each page keeps the arguments it opened with, and OK sends only the pages
  whose arguments differ. KiCad itself writes the whole project file on OK.
- A severities command rewrites the whole map from the rules that KiCad 10 knows, as the `rule_severities` parameter
  does. Keys of older KiCad versions (`hole_near_hole`, `overlapping_pads`, `bus_label_syntax`, ...) leave the file, and
  new keys enter it.
- The ERC pin-to-pin rule offers "From Pin Conflicts Map" and "Ignore", as KiCad does; a changed page writes it as
  `error` unless it is ignored, as `TransferDataFromWindow` does.
- Constraints send only the fields that changed. The creepage groove row is hidden, as KiCad hides it unless
  `EnableCreepageSlot` is set.
- Net classes show as a list and the fields of the selected class, not as one 15-column grid. The board editor shows
  KiCad's default board columns; the schematic editor shows the schematic columns (`ShowHideColumns`).
- The text-variable name check refuses `{}[]()%~<>"='`;:.,&?/\|$` with "'NAME' contains invalid character(s)". KiCad
  stops these characters at typing; the message is Kelvin's.

## Gate numbers

| Gate | Result |
| --- | --- |
| Engine core tests | 20 passed, 0 failed |
| App build | running |

## Parity rows (docs/parity/14-unassigned.md, assigned stream setup-panels)

19 rows. Slice 1 covers: Board Setup..., Schematic Setup..., Setup constraints, Setup tracks and vias, Setup
netclasses (without "Import colors from schematic"), Text variables. The others are in slices 2 and 3: Assign
Netclass..., Dielectric Material Characteristics, Assign component classes, Setup defaults, Setup formatting (board and
schematic), Setup layers, Setup mask and paste, Setup rules, Setup text and graphics, Setup buses, Template
fieldnames, Configure Paths, Embedded files.
